//! russh 客户端会话：主机密钥校验、认证、PTY shell 与双向数据流。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::ChannelOpenFailure;
use russh::client::{self, ChannelOpenHandle, Handle, Msg};
use russh::keys::PublicKeyOrCertificate;
use russh::{Channel, ChannelMsg, Disconnect, Error as RusshError};
use russh_sftp::client::SftpSession;
use tokio::net::TcpStream;
use tokio::sync::{mpsc as tokio_mpsc, oneshot};

#[path = "session_commands.rs"]
mod session_commands;

use crate::model::Host;

use super::cwd::{self, CwdFilter};
use super::history::{self, HistoryStore};
use super::jump;
use super::known_hosts::{self, HostKeyInfo, HostKeyStatus};
use super::options::SshOptions;
use super::port_forward::{self, RemoteForwardTable};
use super::session_auth;
use super::sftp::{SftpDownloadRequest, SftpEvent, SftpRequest, SftpUploadRequest};
use super::termwiz_screen::TerminalScreen;
use super::termwiz_screen::{ClipboardAction, MouseEventKind, MouseMods};
use super::tmux::{TmuxRequest, TmuxSession};

pub type EventSender = Sender<SessionEvent>;
pub type ControlReceiver = tokio_mpsc::UnboundedReceiver<Control>;

/// 本次连接使用的凭证；可能来自用户在弹窗中临时输入，或来自已记住的主机配置。
#[derive(Default, Clone)]
pub struct Credentials {
    pub password: Option<String>,
    pub passphrase: Option<String>,
}

/// 创建内嵌会话所需的启动参数。
pub struct SessionOptions {
    pub connect_timeout: u64,
    pub rows: u16,
    pub cols: u16,
    pub history: HistoryStore,
    pub fetch_remote_history: bool,
    pub credentials: Credentials,
    /// 意外断线时自动重连（用户主动断开或认证失败不重试）。
    pub auto_reconnect: bool,
}

/// 自动重连上限与退避基数。
const MAX_RECONNECT_ATTEMPTS: u32 = 5;
const RECONNECT_BASE_DELAY: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionStatus {
    Connecting,
    Verifying,
    Authenticating,
    Connected,
    Reconnecting {
        attempt: u32,
        max: u32,
        reason: String,
    },
    Disconnected(String),
}

impl SessionStatus {
    pub fn label(&self) -> String {
        match self {
            Self::Connecting => tr!("连接中").into(),
            Self::Verifying => tr!("校验主机密钥").into(),
            Self::Authenticating => tr!("认证中").into(),
            Self::Connected => tr!("已连接").into(),
            Self::Reconnecting {
                attempt,
                max,
                reason,
            } => tfn!(
                "重连中 {attempt}/{max} · {reason}",
                attempt => attempt, max => max, reason => reason
            ),
            Self::Disconnected(reason) => tfn!("已断开 · {reason}", reason => reason),
        }
    }
}

#[derive(Debug, Clone)]
pub enum AuthPrompt {
    HostKey {
        info: HostKeyInfo,
        changed_from: Option<String>,
    },
    Password {
        instruction: String,
    },
    KeyboardInteractive {
        name: String,
        instruction: String,
        prompts: Vec<(String, bool)>,
    },
}

pub struct ActivePrompt {
    pub prompt: AuthPrompt,
    pub reply: Option<oneshot::Sender<Vec<String>>>,
}

impl ActivePrompt {
    pub fn answer(mut self, answers: Vec<String>) {
        if let Some(tx) = self.reply.take() {
            let _ = tx.send(answers);
        }
    }
}

pub enum SessionEvent {
    Status(SessionStatus),
    Output(Vec<u8>),
    Prompt(ActivePrompt),
    Banner(String),
    History(Vec<String>),
    Sftp(SftpEvent),
    TmuxList(Result<Vec<TmuxSession>, String>),
    TmuxRename(Result<String, String>),
}

pub enum Control {
    Stdin(Vec<u8>),
    Resize { rows: u16, cols: u16 },
    Disconnect,
}

/// UI 侧会话对象：事件队列 + 屏幕状态 + 向后台任务发送输入。
pub struct EmbeddedSession {
    pub id: String,
    pub host: Host,
    pub status: SessionStatus,
    pub screen: TerminalScreen,
    pub events: Receiver<SessionEvent>,
    pub control: tokio_mpsc::UnboundedSender<Control>,
    pub sftp_tx: tokio_mpsc::UnboundedSender<SftpRequest>,
    /// 待 UI 消费的 SFTP 列表与传输事件。
    pub sftp_events: Vec<SftpEvent>,
    /// 当前传输的取消标志（上传/下载共用）。
    pub sftp_cancel: Arc<AtomicBool>,
    /// 待 UI 写入系统剪贴板的 OSC 52 内容。
    pub clipboard_writes: Vec<String>,
    /// 待 UI 回应的 OSC 52 剪贴板查询次数。
    pub clipboard_queries: usize,
    /// 远端 shell 当前工作目录（由 OSC 7 上报）。
    pub remote_cwd: Option<String>,
    cwd_filter: CwdFilter,
    pub tmux_tx: tokio_mpsc::UnboundedSender<TmuxRequest>,
    pub tmux_sessions: Option<Vec<TmuxSession>>,
    pub tmux_error: Option<String>,
    pub tmux_rename_result: Option<Result<String, String>>,
    pub prompt: Option<ActivePrompt>,
    pub banner: Option<String>,
    pub revision: u64,
    /// 本机与远端合并的命令历史；用于输入时的幽灵提示。
    pub history: HistoryStore,
    /// 自动学习到的 shell 提示符前缀。
    pub prompt_prefix: Option<String>,
    /// 当前正在输入的命令（从屏幕光标行减去提示符得到）。
    pub input_line: String,
    /// 刚提交命令、正在等待 shell 输出下一个提示符。
    pub awaiting_prompt: bool,
    /// 当前高亮的历史候选索引。
    pub suggestion_index: usize,
    /// 按 Esc 暂时收起候选框，直到输入内容变化或提交命令。
    pub suggestions_dismissed: bool,
}

impl EmbeddedSession {
    /// 构造一个仅用于 UI 测试的已连接会话，不启动后台 SSH 任务。
    #[cfg(test)]
    pub(crate) fn for_ui_test(
        host: Host,
        history: &[&str],
        typed: &str,
    ) -> (Self, ControlReceiver) {
        let (control, rx) = tokio_mpsc::unbounded_channel();
        let (sftp_tx, _) = tokio_mpsc::unbounded_channel();
        let (tmux_tx, _) = tokio_mpsc::unbounded_channel();
        let (_, events) = mpsc::channel();
        let mut screen = TerminalScreen::new(24, 80);
        screen.process(format!("$ {typed}").as_bytes());
        let mut store = HistoryStore::new();
        store.merge(history.iter().copied());
        let session = Self {
            id: "test-session".into(),
            host,
            status: SessionStatus::Connected,
            screen,
            events,
            control,
            sftp_tx,
            sftp_events: Vec::new(),
            sftp_cancel: Arc::new(AtomicBool::new(false)),
            clipboard_writes: Vec::new(),
            clipboard_queries: 0,
            remote_cwd: None,
            cwd_filter: CwdFilter::default(),
            tmux_tx,
            tmux_sessions: None,
            tmux_error: None,
            tmux_rename_result: None,
            prompt: None,
            banner: None,
            revision: 0,
            history: store,
            prompt_prefix: Some("$ ".into()),
            input_line: typed.into(),
            awaiting_prompt: false,
            suggestion_index: 0,
            suggestions_dismissed: false,
        };
        (session, rx)
    }

    pub fn send_input(&mut self, bytes: Vec<u8>) {
        if bytes.is_empty() {
            return;
        }
        if bytes.contains(&b'\r') || bytes.contains(&b'\n') {
            let command = std::mem::take(&mut self.input_line);
            self.history.record(command);
            self.awaiting_prompt = true;
            self.reset_suggestions();
        }
        let _ = self.control.send(Control::Stdin(bytes));
    }

    pub fn send_resize(&self, rows: u16, cols: u16) {
        let _ = self.control.send(Control::Resize { rows, cols });
    }

    pub fn disconnect(&self) {
        let _ = self.control.send(Control::Disconnect);
    }

    /// 请求后台 SFTP 任务列出远端目录。
    pub fn start_sftp_list(&self, path: String) {
        let _ = self.sftp_tx.send(SftpRequest::List { path });
    }

    /// 将文件/文件夹上传请求交给后台 SFTP 任务。
    pub fn start_sftp_upload(&self, paths: Vec<std::path::PathBuf>, remote_dir: String) {
        self.sftp_cancel.store(false, Ordering::Relaxed);
        let _ = self.sftp_tx.send(SftpRequest::Upload {
            paths,
            remote_dir,
            cancel: Arc::clone(&self.sftp_cancel),
        });
    }

    /// 下载远端文件或目录到本地目录。
    pub fn start_sftp_download(
        &self,
        entries: Vec<crate::embedded::sftp::RemoteEntry>,
        local_dir: std::path::PathBuf,
    ) {
        self.sftp_cancel.store(false, Ordering::Relaxed);
        let _ = self.sftp_tx.send(SftpRequest::Download {
            entries,
            local_dir,
            cancel: Arc::clone(&self.sftp_cancel),
        });
    }

    /// 递归删除远端文件或目录。
    pub fn start_sftp_delete(&self, entries: Vec<crate::embedded::sftp::RemoteEntry>) {
        let _ = self.sftp_tx.send(SftpRequest::Delete { entries });
    }

    /// 重命名远端文件或目录。
    pub fn start_sftp_rename(&self, from: String, to: String) {
        let _ = self.sftp_tx.send(SftpRequest::Rename { from, to });
    }

    /// 在远端当前目录下新建子目录。
    pub fn start_sftp_mkdir(&self, parent: String, name: String) {
        let _ = self.sftp_tx.send(SftpRequest::Mkdir { parent, name });
    }

    /// 请求取消当前上传/下载；后台在下一个数据块边界退出并保留已传部分。
    pub fn cancel_sftp(&self) {
        self.sftp_cancel.store(true, Ordering::Relaxed);
    }

    /// 根据终端鼠标模式生成 xterm 上报序列并发送至 PTY。
    pub fn send_mouse(
        &self,
        kind: MouseEventKind,
        col: usize,
        row: usize,
        mods: MouseMods,
    ) -> bool {
        let Some(bytes) = self.screen.mouse_report(kind, col, row, mods) else {
            return false;
        };
        let _ = self.control.send(Control::Stdin(bytes));
        true
    }

    /// 焦点变化时上报 `\x1b[I` / `\x1b[O`（DECSET 1004）。
    pub fn send_focus(&self, gained: bool) -> bool {
        let Some(bytes) = self.screen.focus_report(gained) else {
            return false;
        };
        let _ = self.control.send(Control::Stdin(bytes));
        true
    }

    /// 主动向 shell 查询一次当前目录；CwdFilter 只剥离探测回显与 OSC 7，
    /// 不影响登录时服务器打印的欢迎词 / MOTD。
    pub fn probe_cwd(&mut self) {
        if self.status == SessionStatus::Connected {
            self.send_command(cwd::CWD_PROBE);
        }
    }

    /// 发送一条完整的远端命令（不写入本地命令历史、不干扰候选提示）。
    pub fn send_command(&self, command: &str) {
        let line = format!("{command}\r");
        let _ = self.control.send(Control::Stdin(line.into_bytes()));
    }

    /// 通过独立 exec 通道查询远端 tmux 会话列表。
    pub fn query_tmux_sessions(&mut self) {
        self.tmux_sessions = None;
        self.tmux_error = None;
        let _ = self.tmux_tx.send(TmuxRequest::List);
    }

    /// 通过独立 exec 通道重命名远端 tmux 会话，完成后自动刷新列表。
    pub fn rename_tmux_session(&self, old: String, new: String) {
        let _ = self.tmux_tx.send(TmuxRequest::Rename { old, new });
    }

    pub fn reset_suggestions(&mut self) {
        self.suggestion_index = 0;
        self.suggestions_dismissed = false;
    }

    /// 当前输入行对应的历史候选列表与高亮索引。
    pub fn suggestion_popup(&self) -> Option<(Vec<String>, usize)> {
        if self.status != SessionStatus::Connected
            || self.prompt_prefix.is_none()
            || self.suggestions_dismissed
            || !self.screen.cursor_at_line_end()
            || self.input_line.trim().is_empty()
        {
            return None;
        }
        let items: Vec<String> = self
            .history
            .suggestions(&self.input_line, super::termwiz_screen::MAX_SUGGESTIONS)
            .into_iter()
            .map(str::to_string)
            .collect();
        if items.is_empty() {
            return None;
        }
        let selected = self.suggestion_index.min(items.len() - 1);
        Some((items, selected))
    }

    /// 在候选列表中循环移动高亮项。
    pub fn move_suggestion(&mut self, delta: isize) {
        let Some((items, _)) = self.suggestion_popup() else {
            return;
        };
        let len = items.len() as isize;
        self.suggestion_index = ((self.suggestion_index as isize + delta).rem_euclid(len)) as usize;
    }

    pub fn dismiss_suggestions(&mut self) {
        self.suggestions_dismissed = true;
    }

    /// 根据终端画面同步当前输入行，自动兼容方向键、Ctrl+R、退格与粘贴。
    fn sync_input_line(&mut self) {
        let previous = self.input_line.as_str();
        let prefix = self.screen.cursor_line_prefix();
        if let Some(prompt) = self.prompt_prefix.as_deref()
            && prefix.starts_with(prompt)
        {
            let rest = prefix[prompt.len()..].to_string();
            if rest != previous {
                self.reset_suggestions();
            }
            self.input_line = rest.clone();
            if !rest.trim().is_empty() {
                self.awaiting_prompt = false;
            }
            return;
        }
        if !self.input_line.is_empty() {
            self.reset_suggestions();
        }
        self.input_line.clear();
        if (self.awaiting_prompt || self.prompt_prefix.is_none())
            && history::is_prompt_like(&prefix)
        {
            self.prompt_prefix = Some(prefix);
            self.awaiting_prompt = false;
        }
    }

    /// 拉取后台事件并更新终端屏幕，返回是否有变化需要重绘。
    pub fn drain_events(&mut self) -> bool {
        let mut changed = false;
        while let Ok(event) = self.events.try_recv() {
            changed = true;
            self.revision = self.revision.wrapping_add(1);
            match event {
                SessionEvent::Status(status) => self.status = status,
                SessionEvent::Output(bytes) => {
                    let (filtered, cwd) = self.cwd_filter.feed(&bytes);
                    if let Some(cwd) = cwd {
                        self.remote_cwd = Some(cwd);
                    }
                    // 只剥离 CWD 探测的回显与 OSC 7；欢迎词、MOTD 等其余输出照常显示。
                    if !filtered.is_empty() {
                        self.screen.process(&filtered);
                        for action in self.screen.take_clipboard_actions() {
                            match action {
                                ClipboardAction::Set(text) => self.clipboard_writes.push(text),
                                ClipboardAction::Query => self.clipboard_queries += 1,
                            }
                        }
                        self.sync_input_line();
                    }
                }
                SessionEvent::Prompt(prompt) => self.prompt = Some(prompt),
                SessionEvent::Banner(banner) => {
                    // SSH 认证前横幅（sshd Banner / PAM 欢迎信息）不会经过 PTY，
                    // 需要直接写入终端屏幕，否则用户看不到服务器的欢迎词。
                    self.banner = Some(banner.clone());
                    let mut text = banner.replace("\r\n", "\n").replace('\n', "\r\n");
                    if !text.is_empty() && !text.ends_with("\r\n") {
                        text.push_str("\r\n");
                    }
                    self.screen.process(text.as_bytes());
                }
                SessionEvent::History(lines) => self.history.merge(lines),
                SessionEvent::Sftp(event) => {
                    match &event {
                        SftpEvent::Finished {
                            kind, files, bytes, ..
                        } => {
                            let label = kind.label();
                            let line = tfn!(
                                "\r\n\x1b[90m[SFTP {label}完成：{files} 个文件，{} 字节]\x1b[0m\r\n",
                                label => label, files => files ; bytes
                            );
                            self.screen.process(line.as_bytes());
                        }
                        SftpEvent::Cancelled { kind, .. } => {
                            let label = kind.label();
                            let line = tfn!(
                                "\r\n\x1b[33m[SFTP {}已取消]\x1b[0m\r\n",
                                label => label
                            );
                            self.screen.process(line.as_bytes());
                        }
                        SftpEvent::Failed(err) => {
                            let line =
                                tfn!("\r\n\x1b[31m[SFTP 操作失败：{err}]\x1b[0m\r\n", err => err);
                            self.screen.process(line.as_bytes());
                        }
                        _ => {}
                    }
                    self.sftp_events.push(event);
                }
                SessionEvent::TmuxList(result) => match result {
                    Ok(sessions) => {
                        self.tmux_sessions = Some(sessions);
                        self.tmux_error = None;
                    }
                    Err(err) => {
                        self.tmux_sessions = Some(Vec::new());
                        self.tmux_error = Some(err);
                    }
                },
                SessionEvent::TmuxRename(result) => {
                    self.tmux_rename_result = Some(result);
                    self.query_tmux_sessions();
                }
            }
        }
        changed
    }
}

pub(crate) struct ClientHandler {
    host: Host,
    events: EventSender,
    prompt_label: Option<String>,
    remote_forwards: RemoteForwardTable,
}

impl client::Handler for ClientHandler {
    type Error = RusshError;

    async fn auth_banner(
        &mut self,
        banner: &str,
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        let _ = self.events.send(SessionEvent::Banner(banner.to_string()));
        Ok(())
    }

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let _ = self
            .events
            .send(SessionEvent::Status(SessionStatus::Verifying));
        if let Some(label) = &self.prompt_label {
            let _ = self.events.send(SessionEvent::Output(
                tf!("\x1b[90m[校验跳板机 {} 的主机密钥]\x1b[0m\r\n", label).into_bytes(),
            ));
        }
        let status = known_hosts::check(
            &self.host.host,
            self.host.port,
            &self.host.user,
            server_public_key,
        );
        let (info, changed_from) = match status {
            HostKeyStatus::Trusted => return Ok(true),
            HostKeyStatus::Revoked(info) => {
                let _ = self.events.send(SessionEvent::Output(
                    tf!(
                        "\x1b[31m拒绝连接：服务器主机密钥已被 @revoked 撤销（{}）\x1b[0m\r\n",
                        info.fingerprint
                    )
                    .into_bytes(),
                ));
                return Ok(false);
            }
            HostKeyStatus::Unknown(info) => (info, None),
            HostKeyStatus::Changed {
                info,
                previous_fingerprint,
            } => (info, Some(previous_fingerprint)),
        };
        let answers = session_auth::ask(
            &self.events,
            AuthPrompt::HostKey {
                info: info.clone(),
                changed_from: changed_from.clone(),
            },
        )
        .await;
        match answers.as_deref().map(|v| v.first().map(String::as_str)) {
            Some(Some("trust")) => {
                if let Err(err) = known_hosts::trust(
                    &self.host.host,
                    self.host.port,
                    &info,
                    changed_from.is_some(),
                ) {
                    let _ = self.events.send(SessionEvent::Output(
                        tfn!("\x1b[33m写入 known_hosts 失败：{err}\x1b[0m\r\n", err => err)
                            .into_bytes(),
                    ));
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// 远端端口转发（`-R`）收到新连接时，连接到本地目标并转发数据。
    #[allow(clippy::too_many_arguments)]
    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: Channel<Msg>,
        connected_address: &str,
        connected_port: u32,
        _originator_address: &str,
        _originator_port: u32,
        reply: ChannelOpenHandle,
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        let target = {
            let table = self
                .remote_forwards
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            table
                .iter()
                .find(|(bind, port, _)| {
                    u32::from(*port) == connected_port
                        && (bind == connected_address
                            || bind == "0.0.0.0"
                            || bind == "::"
                            || connected_address == "127.0.0.1"
                            || connected_address == "::1")
                })
                .map(|(_, _, spec)| spec.clone())
        };
        let Some(spec) = target else {
            reply
                .reject(ChannelOpenFailure::AdministrativelyProhibited)
                .await;
            return Ok(());
        };
        let Ok(local) = TcpStream::connect((spec.target_host.as_str(), spec.target_port)).await
        else {
            reply.reject(ChannelOpenFailure::ConnectFailed).await;
            return Ok(());
        };
        reply.accept().await;
        tokio::spawn(async move {
            super::tunnel::bridge(local, super::tunnel::ChannelStream::new(channel)).await;
        });
        Ok(())
    }
}

/// 启动后台异步任务，返回 UI 侧会话句柄。
pub fn spawn(host: Host, options: SessionOptions) -> (EmbeddedSession, tokio::runtime::Runtime) {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect(tr!("创建 Tokio 运行时失败"));

    let (event_tx, event_rx) = mpsc::channel();
    let (control_tx, control_rx) = tokio_mpsc::unbounded_channel();
    let (sftp_tx, sftp_rx) = tokio_mpsc::unbounded_channel();
    let (tmux_tx, tmux_rx) = tokio_mpsc::unbounded_channel();
    let id = crate::model::new_id();

    let greeting = tf!(
        "\x1b[90mKeyterm 内置客户端 · 正在连接 {}@{}:{}\x1b[0m\r\n",
        host.user,
        host.host,
        host.port
    );
    let mut screen = TerminalScreen::new(options.rows, options.cols);
    screen.process(greeting.as_bytes());

    let session = EmbeddedSession {
        id: id.clone(),
        host: host.clone(),
        status: SessionStatus::Connecting,
        screen,
        events: event_rx,
        control: control_tx,
        sftp_tx,
        sftp_events: Vec::new(),
        sftp_cancel: Arc::new(AtomicBool::new(false)),
        clipboard_writes: Vec::new(),
        clipboard_queries: 0,
        remote_cwd: None,
        cwd_filter: CwdFilter::default(),
        tmux_tx,
        tmux_sessions: None,
        tmux_error: None,
        tmux_rename_result: None,
        prompt: None,
        banner: None,
        revision: 1,
        history: options.history.clone(),
        prompt_prefix: None,
        input_line: String::new(),
        awaiting_prompt: true,
        suggestion_index: 0,
        suggestions_dismissed: false,
    };

    let task_host = host.clone();
    let task_events = event_tx.clone();
    runtime.spawn(async move {
        run(
            task_host,
            options,
            task_events,
            control_rx,
            sftp_rx,
            tmux_rx,
        )
        .await;
    });

    (session, runtime)
}

/// 单次成功建立的 SSH 会话与其后台附属通道。
struct ActiveConnection {
    channel: Channel<Msg>,
    sftp_tx: tokio_mpsc::UnboundedSender<SftpRequest>,
    tmux_tx: tokio_mpsc::UnboundedSender<TmuxRequest>,
    disconnect_tx: oneshot::Sender<()>,
}

#[allow(clippy::too_many_arguments)]
async fn establish(
    final_host: &Host,
    opts: &SshOptions,
    config: Arc<client::Config>,
    events: &EventSender,
    credentials: &Credentials,
    rows: u16,
    cols: u16,
    fetch_remote_history: bool,
    remote_table: RemoteForwardTable,
) -> Result<ActiveConnection, String> {
    let make_handler = |h: Host, label: Option<String>| ClientHandler {
        host: h,
        events: events.clone(),
        prompt_label: label,
        remote_forwards: Arc::clone(&remote_table),
    };
    let connect = tokio::time::timeout(Duration::from_secs(opts.connect_timeout), async {
        let (hop_handles, stream) =
            jump::open_target_stream(opts, config.clone(), events, credentials, make_handler)
                .await?;
        let handle = client::connect_stream(config, stream, make_handler(final_host.clone(), None))
            .await
            .map_err(|e| e.to_string())?;
        Ok::<_, String>((hop_handles, handle))
    });
    let (hop_handles, mut session) = match connect.await {
        Ok(Ok(pair)) => pair,
        Ok(Err(err)) => return Err(tfn!("连接失败：{err}", err => err)),
        Err(_) => {
            return Err(tfn!(
                "连接超时（{timeout} 秒）",
                timeout => opts.connect_timeout
            ));
        }
    };

    let _ = events.send(SessionEvent::Status(SessionStatus::Authenticating));
    session_auth::authenticate(
        &mut session,
        &opts.user,
        &opts.host,
        &opts.identity,
        events,
        credentials.clone(),
    )
    .await?;

    let session = Arc::new(session);
    let channel = session
        .channel_open_session()
        .await
        .map_err(|err| tfn!("打开会话通道失败：{err}", err => err))?;
    channel
        .request_pty(
            false,
            "xterm-256color",
            u32::from(cols),
            u32::from(rows),
            0,
            0,
            &[],
        )
        .await
        .map_err(|err| tfn!("请求 PTY 失败：{err}", err => err))?;
    channel
        .request_shell(false)
        .await
        .map_err(|err| tfn!("启动 shell 失败：{err}", err => err))?;

    // 独立任务持有 Handle：主循环只通过 channel 与远端交互，
    // 因此可以在后台静默拉取远端历史，不干扰主 shell 的 PTY。
    let (disconnect_tx, mut disconnect_rx) = oneshot::channel::<()>();
    let (conn_sftp_tx, mut conn_sftp_rx) = tokio_mpsc::unbounded_channel();
    let (conn_tmux_tx, mut conn_tmux_rx) = tokio_mpsc::unbounded_channel();
    let history_events = events.clone();
    let sftp_events = events.clone();
    let mut sftp_session: Option<SftpSession> = None;
    let opts = opts.clone();
    tokio::spawn(async move {
        // 保持跳板机会话句柄存活直至本次 SSH 会话结束。
        let _hop_handles = hop_handles;
        if fetch_remote_history {
            let lines = session_commands::fetch_remote_history_cmd(&session).await;
            let _ = history_events.send(SessionEvent::History(lines));
        }
        let forward = port_forward::ForwardRuntime::start(
            &opts,
            Arc::clone(&session),
            &history_events,
            &remote_table,
        )
        .await;
        loop {
            tokio::select! {
                _ = &mut disconnect_rx => break,
                request = conn_sftp_rx.recv() => {
                    match request {
                        Some(SftpRequest::List { path }) => {
                            if let Some(sftp) = ensure_sftp(&session, &mut sftp_session, &sftp_events).await {
                                super::sftp::list(sftp, &path, &sftp_events).await;
                            }
                        }
                        Some(SftpRequest::Upload { paths, remote_dir, cancel }) => {
                            if let Some(sftp) = ensure_sftp(&session, &mut sftp_session, &sftp_events).await {
                                super::sftp::upload(
                                    sftp,
                                    SftpUploadRequest { paths, remote_dir, cancel },
                                    &sftp_events,
                                ).await;
                            }
                        }
                        Some(SftpRequest::Download { entries, local_dir, cancel }) => {
                            if let Some(sftp) = ensure_sftp(&session, &mut sftp_session, &sftp_events).await {
                                super::sftp::download(
                                    sftp,
                                    SftpDownloadRequest { entries, local_dir, cancel },
                                    &sftp_events,
                                ).await;
                            }
                        }
                        Some(SftpRequest::Delete { entries }) => {
                            if let Some(sftp) = ensure_sftp(&session, &mut sftp_session, &sftp_events).await {
                                super::sftp::delete(sftp, &entries, &sftp_events).await;
                            }
                        }
                        Some(SftpRequest::Rename { from, to }) => {
                            if let Some(sftp) = ensure_sftp(&session, &mut sftp_session, &sftp_events).await {
                                super::sftp::rename(sftp, &from, &to, &sftp_events).await;
                            }
                        }
                        Some(SftpRequest::Mkdir { parent, name }) => {
                            if let Some(sftp) = ensure_sftp(&session, &mut sftp_session, &sftp_events).await {
                                super::sftp::mkdir(sftp, &parent, name, &sftp_events).await;
                            }
                        }
                        None => break,
                    }
                }
                request = conn_tmux_rx.recv() => {
                    match request {
                        Some(TmuxRequest::List) => {
                            let result = session_commands::fetch_tmux_sessions(&session).await;
                            let _ = history_events.send(SessionEvent::TmuxList(result));
                        }
                        Some(TmuxRequest::Rename { old, new }) => {
                            let result = session_commands::rename_tmux_session(&session, &old, &new).await;
                            let _ = history_events.send(SessionEvent::TmuxRename(result));
                            let list = session_commands::fetch_tmux_sessions(&session).await;
                            let _ = history_events.send(SessionEvent::TmuxList(list));
                        }
                        None => {}
                    }
                }
            }
        }
        forward.stop().await;
        let _ = session
            .disconnect(Disconnect::ByApplication, "", "English")
            .await;
    });

    Ok(ActiveConnection {
        channel,
        sftp_tx: conn_sftp_tx,
        tmux_tx: conn_tmux_tx,
        disconnect_tx,
    })
}

async fn run(
    host: Host,
    options: SessionOptions,
    events: EventSender,
    mut control: ControlReceiver,
    mut sftp_requests: tokio_mpsc::UnboundedReceiver<SftpRequest>,
    mut tmux_requests: tokio_mpsc::UnboundedReceiver<TmuxRequest>,
) {
    let SessionOptions {
        connect_timeout,
        rows,
        cols,
        fetch_remote_history,
        credentials,
        auto_reconnect,
        ..
    } = options;
    let opts = match SshOptions::resolve(&host, connect_timeout) {
        Ok(opts) => opts,
        Err(err) => {
            finish(&events, err);
            return;
        }
    };
    for warning in &opts.warnings {
        let _ = events.send(SessionEvent::Output(
            tfn!("\x1b[33m[{warning}]\x1b[0m\r\n", warning => warning).into_bytes(),
        ));
    }
    let mut config = client::Config::default();
    config.inactivity_timeout = None;
    config.keepalive_interval = opts.keepalive_interval;
    config.keepalive_max = opts.keepalive_max;
    let config = Arc::new(config);
    let mut final_host = host.clone();
    final_host.user = opts.user.clone();
    final_host.host = opts.host.clone();
    final_host.port = opts.port;
    final_host.identity = opts.identity.clone();
    let remote_table: RemoteForwardTable = Arc::new(Mutex::new(Vec::new()));

    let mut attempt = 0u32;
    let mut last_reason = String::new();
    let mut reconnected = false;
    loop {
        if attempt > 0 {
            let delay =
                RECONNECT_BASE_DELAY * 2u32.saturating_pow(attempt.saturating_sub(1)).min(16);
            let secs = delay.as_secs();
            let _ = events.send(SessionEvent::Status(SessionStatus::Reconnecting {
                attempt,
                max: MAX_RECONNECT_ATTEMPTS,
                reason: last_reason.clone(),
            }));
            let line = tfn!(
                "\r\n\x1b[33m[连接中断：{reason}，{secs} 秒后自动重连（{attempt}/{max}）]\x1b[0m\r\n",
                reason => last_reason, secs => secs, attempt => attempt, max => MAX_RECONNECT_ATTEMPTS
            );
            let _ = events.send(SessionEvent::Output(line.into_bytes()));
            tokio::select! {
                msg = control.recv() => match msg {
                    Some(Control::Disconnect) | None => {
                        finish(&events, tr!("会话结束").to_string());
                        return;
                    }
                    _ => {}
                },
                _delay_done = tokio::time::sleep(delay) => {}
            }
        } else if !reconnected {
            let _ = events.send(SessionEvent::Status(SessionStatus::Connecting));
        }

        let established = establish(
            &final_host,
            &opts,
            Arc::clone(&config),
            &events,
            &credentials,
            rows,
            cols,
            fetch_remote_history,
            Arc::clone(&remote_table),
        )
        .await;
        let ActiveConnection {
            mut channel,
            sftp_tx,
            tmux_tx,
            disconnect_tx,
        } = match established {
            Ok(conn) => conn,
            Err(err) => {
                if !auto_reconnect {
                    finish(&events, err);
                    return;
                }
                last_reason = err;
                attempt += 1;
                if attempt > MAX_RECONNECT_ATTEMPTS {
                    finish(&events, tfn!("重连失败：{reason}", reason => last_reason));
                    return;
                }
                continue;
            }
        };
        attempt = 0;
        let _ = events.send(SessionEvent::Status(SessionStatus::Connected));
        if reconnected {
            let _ = events.send(SessionEvent::Output(
                tr!("\r\n\x1b[32m[已重新连接]\x1b[0m\r\n")
                    .as_bytes()
                    .to_vec(),
            ));
        }
        let mut clean_exit = false;
        let outcome = loop {
            tokio::select! {
                msg = control.recv() => {
                    match msg {
                        Some(Control::Stdin(bytes)) => {
                            if channel.data_bytes(bytes).await.is_err() {
                                break Err(tr!("连接已中断").to_string());
                            }
                        }
                        Some(Control::Resize { rows, cols }) => {
                            let _ = channel.window_change(u32::from(cols), u32::from(rows), 0, 0).await;
                        }
                        Some(Control::Disconnect) | None => break Ok(()),
                    }
                }
                msg = channel.wait() => {
                    match msg {
                        Some(ChannelMsg::Data { data }) => {
                            let _ = events.send(SessionEvent::Output(data.to_vec()));
                        }
                        Some(ChannelMsg::ExtendedData { data, .. }) => {
                            let _ = events.send(SessionEvent::Output(data.to_vec()));
                        }
                        Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => {
                            break Err(if clean_exit {
                                tr!("会话结束").to_string()
                            } else {
                                tr!("连接已关闭").to_string()
                            });
                        }
                        Some(ChannelMsg::ExitStatus { exit_status }) => {
                            if exit_status == 0 {
                                clean_exit = true;
                            } else {
                                let _ = events.send(SessionEvent::Output(format!(
                                    "\r\n\x1b[90m[shell exited with code {exit_status}]\x1b[0m\r\n"
                                ).into_bytes()));
                            }
                        }
                        Some(ChannelMsg::ExitSignal { signal_name, .. }) => {
                            clean_exit = true;
                            let _ = events.send(SessionEvent::Output(format!(
                                "\r\n\x1b[90m[shell terminated by {signal_name:?}]\x1b[0m\r\n"
                            ).into_bytes()));
                        }
                        _ => {}
                    }
                }
                req = sftp_requests.recv() => {
                    if let Some(req) = req {
                        let _ = sftp_tx.send(req);
                    }
                }
                req = tmux_requests.recv() => {
                    if let Some(req) = req {
                        let _ = tmux_tx.send(req);
                    }
                }
            }
        };
        let _ = disconnect_tx.send(());
        drop(sftp_tx);
        drop(tmux_tx);
        match outcome {
            Ok(()) => {
                finish(&events, tr!("会话结束").to_string());
                return;
            }
            Err(reason) => {
                if clean_exit || !auto_reconnect {
                    finish(&events, reason);
                    return;
                }
                last_reason = reason;
                attempt += 1;
                if attempt > MAX_RECONNECT_ATTEMPTS {
                    finish(&events, tfn!("重连失败：{reason}", reason => last_reason));
                    return;
                }
                reconnected = true;
            }
        }
    }
}

/// 懒加载并复用持久 SFTP 子系统会话。
async fn ensure_sftp<'a>(
    session: &Handle<ClientHandler>,
    slot: &'a mut Option<SftpSession>,
    events: &EventSender,
) -> Option<&'a SftpSession> {
    if slot.is_none() {
        match super::sftp::open(session).await {
            Ok(sftp) => *slot = Some(sftp),
            Err(err) => {
                let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(err)));
                return None;
            }
        }
    }
    slot.as_ref()
}

fn finish(events: &EventSender, reason: String) {
    let line = format!("\r\n\x1b[90m[{reason}]\x1b[0m\r\n");
    let _ = events.send(SessionEvent::Output(line.into_bytes()));
    let _ = events.send(SessionEvent::Status(SessionStatus::Disconnected(reason)));
}

pub(super) fn expand_home(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
    {
        return std::path::PathBuf::from(home)
            .join(rest)
            .display()
            .to_string();
    }
    path.to_string()
}

#[cfg(test)]
#[path = "session_e2e.rs"]
mod session_e2e;
