//! russh 客户端会话：主机密钥校验、认证、PTY shell 与双向数据流。

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use russh::client::{self, Handle};
#[cfg(unix)]
use russh::keys::agent::AgentIdentity;
#[cfg(unix)]
use russh::keys::agent::client::{AgentClient, AgentStream};
use russh::keys::{PrivateKeyWithHashAlg, PublicKeyOrCertificate, load_secret_key};
use russh::{ChannelMsg, Disconnect, Error as RusshError, Signer};
use tokio::sync::{mpsc as tokio_mpsc, oneshot};

use crate::model::Host;

use super::history::{self, HistoryStore};
use super::known_hosts::{self, HostKeyInfo, HostKeyStatus};
use super::sftp::{SftpEvent, SftpUploadRequest};
use super::terminal::TerminalScreen;
use super::tmux::{self, TmuxRequest, TmuxSession};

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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionStatus {
    Connecting,
    Verifying,
    Authenticating,
    Connected,
    Disconnected(String),
}

impl SessionStatus {
    pub fn label(&self) -> String {
        match self {
            Self::Connecting => tr!("连接中").into(),
            Self::Verifying => tr!("校验主机密钥").into(),
            Self::Authenticating => tr!("认证中").into(),
            Self::Connected => tr!("已连接").into(),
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
    pub sftp_tx: tokio_mpsc::UnboundedSender<SftpUploadRequest>,
    pub sftp_status: Option<SftpEvent>,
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

    /// 将文件/文件夹上传请求交给后台 SFTP 任务。
    pub fn start_sftp_upload(&self, paths: Vec<std::path::PathBuf>, remote_dir: String) {
        let _ = self.sftp_tx.send(SftpUploadRequest { paths, remote_dir });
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
            .suggestions(&self.input_line, super::terminal::MAX_SUGGESTIONS)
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
                    self.screen.process(&bytes);
                    self.sync_input_line();
                }
                SessionEvent::Prompt(prompt) => self.prompt = Some(prompt),
                SessionEvent::Banner(banner) => self.banner = Some(banner),
                SessionEvent::History(lines) => self.history.merge(lines),
                SessionEvent::Sftp(event) => {
                    match &event {
                        SftpEvent::Finished { files, bytes } => {
                            let line = tfn!("\r\n\x1b[90m[SFTP 上传完成：{files} 个文件，{} 字节]\x1b[0m\r\n", files => files ; bytes);
                            self.screen.process(line.as_bytes());
                        }
                        SftpEvent::Failed(err) => {
                            let line =
                                tfn!("\r\n\x1b[31m[SFTP 上传失败：{err}]\x1b[0m\r\n", err => err);
                            self.screen.process(line.as_bytes());
                        }
                        _ => {}
                    }
                    self.sftp_status = Some(event);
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
        let answers = ask(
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
}

async fn ask(events: &EventSender, prompt: AuthPrompt) -> Option<Vec<String>> {
    let (tx, rx) = oneshot::channel();
    let _ = events.send(SessionEvent::Prompt(ActivePrompt {
        prompt,
        reply: Some(tx),
    }));
    rx.await.ok()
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
        sftp_status: None,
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

async fn run(
    host: Host,
    options: SessionOptions,
    events: EventSender,
    mut control: ControlReceiver,
    mut sftp_requests: tokio_mpsc::UnboundedReceiver<SftpUploadRequest>,
    mut tmux_requests: tokio_mpsc::UnboundedReceiver<TmuxRequest>,
) {
    let SessionOptions {
        connect_timeout,
        rows,
        cols,
        fetch_remote_history,
        credentials,
        ..
    } = options;
    let target = (host.host.as_str(), host.port);
    let mut config = client::Config::default();
    config.inactivity_timeout = None;
    config.keepalive_interval = Some(Duration::from_secs(30));
    config.keepalive_max = 3;
    let config = std::sync::Arc::new(config);

    let connect = tokio::time::timeout(
        Duration::from_secs(connect_timeout.max(1)),
        client::connect(
            config,
            target,
            ClientHandler {
                host: host.clone(),
                events: events.clone(),
            },
        ),
    );
    let mut session = match connect.await {
        Ok(Ok(handle)) => handle,
        Ok(Err(err)) => {
            finish(&events, tfn!("连接失败：{err}", err => err));
            return;
        }
        Err(_) => {
            finish(
                &events,
                tfn!("连接超时（{connect_timeout} 秒）", connect_timeout => connect_timeout),
            );
            return;
        }
    };

    let _ = events.send(SessionEvent::Status(SessionStatus::Authenticating));
    if let Err(err) = authenticate(&mut session, &host, &events, credentials).await {
        finish(&events, err);
        return;
    }

    let mut channel = match session.channel_open_session().await {
        Ok(channel) => channel,
        Err(err) => {
            finish(&events, tfn!("打开会话通道失败：{err}", err => err));
            return;
        }
    };
    if let Err(err) = channel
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
    {
        finish(&events, tfn!("请求 PTY 失败：{err}", err => err));
        return;
    }
    if let Err(err) = channel.request_shell(false).await {
        finish(&events, tfn!("启动 shell 失败：{err}", err => err));
        return;
    }

    // 独立任务持有 Handle：主循环只通过 channel 与远端交互，
    // 因此可以在后台静默拉取远端历史，不干扰主 shell 的 PTY。
    let (disconnect_tx, mut disconnect_rx) = oneshot::channel::<()>();
    let history_events = events.clone();
    tokio::spawn(async move {
        if fetch_remote_history {
            let lines = fetch_remote_history_cmd(&mut session).await;
            let _ = history_events.send(SessionEvent::History(lines));
        }
        loop {
            tokio::select! {
                _ = &mut disconnect_rx => break,
                request = sftp_requests.recv() => {
                    match request {
                        Some(request) => {
                            super::sftp::upload(&mut session, request, history_events.clone()).await;
                        }
                        None => break,
                    }
                }
                request = tmux_requests.recv() => {
                    match request {
                        Some(TmuxRequest::List) => {
                            let result = fetch_tmux_sessions(&mut session).await;
                            let _ = history_events.send(SessionEvent::TmuxList(result));
                        }
                        Some(TmuxRequest::Rename { old, new }) => {
                            let result = rename_tmux_session(&mut session, &old, &new).await;
                            let _ = history_events.send(SessionEvent::TmuxRename(result));
                            let list = fetch_tmux_sessions(&mut session).await;
                            let _ = history_events.send(SessionEvent::TmuxList(list));
                        }
                        None => {}
                    }
                }
            }
        }
        let _ = session
            .disconnect(Disconnect::ByApplication, "", "English")
            .await;
    });

    let _ = events.send(SessionEvent::Status(SessionStatus::Connected));
    let mut disconnect_requested = false;

    loop {
        tokio::select! {
            msg = control.recv() => {
                match msg {
                    Some(Control::Stdin(bytes)) => {
                        if channel.data_bytes(bytes).await.is_err() {
                            break;
                        }
                    }
                    Some(Control::Resize { rows, cols }) => {
                        let _ = channel.window_change(u32::from(cols), u32::from(rows), 0, 0).await;
                    }
                    Some(Control::Disconnect) | None => {
                        disconnect_requested = true;
                        break;
                    }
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
                    Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) => break,
                    Some(ChannelMsg::ExitStatus { exit_status }) => {
                        if exit_status != 0 {
                            let _ = events.send(SessionEvent::Output(format!(
                                "\r\n\x1b[90m[shell exited with code {exit_status}]\x1b[0m\r\n"
                            ).into_bytes()));
                        }
                    }
                    Some(ChannelMsg::ExitSignal { signal_name, .. }) => {
                        let _ = events.send(SessionEvent::Output(format!(
                            "\r\n\x1b[90m[shell terminated by {signal_name:?}]\x1b[0m\r\n"
                        ).into_bytes()));
                    }
                    None => break,
                    _ => {}
                }
            }
        }
    }

    if disconnect_requested {
        let _ = disconnect_tx.send(());
    }
    finish(&events, tr!("会话结束").to_string());
}

/// 通过独立 exec 通道读取远端 shell 历史，带 4 秒超时与 2MB 上限。
async fn fetch_remote_history_cmd(session: &mut Handle<ClientHandler>) -> Vec<String> {
    let Ok(mut channel) = session.channel_open_session().await else {
        return Vec::new();
    };
    if channel
        .exec(true, history::remote_history_command())
        .await
        .is_err()
    {
        return Vec::new();
    }
    let mut buf = Vec::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    while buf.len() < 2 * 1024 * 1024 {
        let Ok(Some(msg)) = tokio::time::timeout_at(deadline, channel.wait()).await else {
            break;
        };
        match msg {
            ChannelMsg::Data { data } => buf.extend_from_slice(&data),
            ChannelMsg::ExtendedData { data, .. } => buf.extend_from_slice(&data),
            ChannelMsg::Eof | ChannelMsg::Close => break,
            _ => {}
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines = history::parse_history_text(&text);
    lines.reverse();
    lines
}

/// 通过独立 exec 通道只读查询远端 tmux 会话列表，带 4 秒超时与 256KB 上限。
async fn fetch_tmux_sessions(
    session: &mut Handle<ClientHandler>,
) -> Result<Vec<TmuxSession>, String> {
    let mut channel = session
        .channel_open_session()
        .await
        .map_err(|e| tfn!("打开 tmux 查询通道失败：{e}", e => e))?;
    channel
        .exec(true, tmux::list_command())
        .await
        .map_err(|e| tfn!("执行 tmux list-sessions 失败：{e}", e => e))?;
    let mut buf = Vec::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    while buf.len() < 256 * 1024 {
        let Ok(Some(msg)) = tokio::time::timeout_at(deadline, channel.wait()).await else {
            break;
        };
        match msg {
            ChannelMsg::Data { data } => buf.extend_from_slice(&data),
            ChannelMsg::ExtendedData { data, .. } => buf.extend_from_slice(&data),
            ChannelMsg::Eof | ChannelMsg::Close => break,
            _ => {}
        }
    }
    Ok(tmux::parse_sessions(&String::from_utf8_lossy(&buf)))
}

/// 通过独立 exec 通道执行 `tmux rename-session`，带 4 秒超时与 stderr 错误提取。
async fn rename_tmux_session(
    session: &mut Handle<ClientHandler>,
    old: &str,
    new: &str,
) -> Result<String, String> {
    tmux::validate_session_name(new)?;
    let mut channel = session
        .channel_open_session()
        .await
        .map_err(|e| tfn!("打开 tmux 改名通道失败：{e}", e => e))?;
    channel
        .exec(true, tmux::rename_command(old, new))
        .await
        .map_err(|e| tfn!("执行 tmux rename-session 失败：{e}", e => e))?;
    let mut stderr = String::new();
    let mut status = 0u32;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    loop {
        let Ok(Some(msg)) = tokio::time::timeout_at(deadline, channel.wait()).await else {
            break;
        };
        match msg {
            ChannelMsg::Data { .. } => {}
            ChannelMsg::ExtendedData { data, .. } => {
                if stderr.len() < 8192 {
                    stderr.push_str(&String::from_utf8_lossy(&data));
                }
            }
            ChannelMsg::ExitStatus { exit_status } => status = exit_status,
            ChannelMsg::Eof | ChannelMsg::Close => break,
            _ => {}
        }
    }
    if status != 0 {
        let msg = stderr.trim();
        return Err(if msg.is_empty() {
            tfn!("tmux 改名失败（退出码 {status}）", status => status)
        } else {
            msg.to_string()
        });
    }
    Ok(new.trim().to_string())
}

fn finish(events: &EventSender, reason: String) {
    let line = format!("\r\n\x1b[90m[{reason}]\x1b[0m\r\n");
    let _ = events.send(SessionEvent::Output(line.into_bytes()));
    let _ = events.send(SessionEvent::Status(SessionStatus::Disconnected(reason)));
}

fn expand_home(path: &str) -> String {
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

async fn authenticate(
    session: &mut Handle<ClientHandler>,
    host: &Host,
    events: &EventSender,
    credentials: Credentials,
) -> Result<(), String> {
    let user = host.user.clone();
    let rsa_hash = session
        .best_supported_rsa_hash()
        .await
        .map_err(|e| e.to_string())?
        .flatten();

    // 0. 弹窗输入或已记住的密码：优先尝试，失败后继续走 keyboard-interactive、密钥与交互认证。
    if let Some(password) = credentials.password.as_deref()
        && !password.is_empty()
    {
        if session
            .authenticate_password(&user, password)
            .await
            .map_err(|e| e.to_string())?
            .success()
        {
            return Ok(());
        }
        // 不少服务器（如 PAM / 2FA 前的密码认证）只开放 keyboard-interactive。
        if try_keyboard_interactive_with_password(session, &user, password).await {
            return Ok(());
        }
    }

    // 1. 配置了私钥文件：优先使用证书或私钥认证
    let identity = host.identity.trim();
    if !identity.is_empty() {
        let path = expand_home(identity);
        let passphrase = credentials.passphrase.as_deref().filter(|s| !s.is_empty());
        let private = match load_secret_key(&path, passphrase) {
            Ok(key) => key,
            Err(err) if passphrase.is_some() => load_secret_key(&path, None)
                .map_err(|_| tfn!("读取私钥 {} 失败：{err}", err => err ; path))?,
            Err(err) => return Err(tfn!("读取私钥 {} 失败：{err}", err => err ; path)),
        };
        let key = PrivateKeyWithHashAlg::new(std::sync::Arc::new(private), rsa_hash);
        let cert_path = format!("{path}-cert.pub");
        let cert = if std::path::Path::new(&cert_path).exists() {
            Some(russh::keys::load_openssh_certificate(&cert_path).map_err(
                |e| tfn!("读取 OpenSSH 证书 {cert_path} 失败：{e}", cert_path => cert_path, e => e),
            )?)
        } else {
            None
        };
        let result = if let Some(cert) = cert {
            session
                .authenticate_openssh_cert(&user, key, cert)
                .await
                .map_err(|e| e.to_string())?
        } else {
            session
                .authenticate_publickey(&user, key)
                .await
                .map_err(|e| e.to_string())?
        };
        if result.success() {
            return Ok(());
        }
    }

    // 2. 尝试本机 ssh-agent 中的密钥
    #[cfg(unix)]
    if let Ok(mut agent) = AgentClient::connect_env().await
        && let Ok(identities) = agent.request_identities().await
    {
        for identity in identities {
            let public = identity.public_key().into_owned();
            let mut signer = AgentSigner {
                agent: &mut agent,
                identity,
            };
            let result = session
                .authenticate_publickey_with(&user, public, rsa_hash, &mut signer)
                .await;
            if let Ok(auth) = result
                && auth.success()
            {
                return Ok(());
            }
        }
    }

    // 3. 密码 / keyboard-interactive（由界面交互输入，可勾选记住密码）
    let mut tried_keyboard_interactive = false;
    for _ in 0..3 {
        let answers = ask(
            events,
            AuthPrompt::Password {
                instruction: tf!("输入 {}@{} 的密码", user, host.host),
            },
        )
        .await;
        let Some(password) = answers.and_then(|mut a| a.pop()) else {
            return Err(tr!("用户取消认证").into());
        };
        let result = session
            .authenticate_password(&user, password)
            .await
            .map_err(|e| e.to_string())?;
        if result.success() {
            return Ok(());
        }
        if !tried_keyboard_interactive {
            tried_keyboard_interactive = true;
            if keyboard_interactive(session, &user, events).await.is_ok() {
                return Ok(());
            }
        }
    }
    Err(tr!("认证失败：密码错误或服务器拒绝登录").into())
}

/// 用已保存的密码静默应答 keyboard-interactive 认证，不弹出输入框。
async fn try_keyboard_interactive_with_password(
    session: &mut Handle<ClientHandler>,
    user: &str,
    password: &str,
) -> bool {
    let Ok(mut response) = session
        .authenticate_keyboard_interactive_start(user, None)
        .await
    else {
        return false;
    };
    for _ in 0..3 {
        match response {
            russh::client::KeyboardInteractiveAuthResponse::Success => return true,
            russh::client::KeyboardInteractiveAuthResponse::Failure { .. } => return false,
            russh::client::KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => {
                let answers = vec![password.to_string(); prompts.len()];
                let Ok(next) = session
                    .authenticate_keyboard_interactive_respond(answers)
                    .await
                else {
                    return false;
                };
                response = next;
            }
        }
    }
    false
}

async fn keyboard_interactive(
    session: &mut Handle<ClientHandler>,
    user: &str,
    events: &EventSender,
) -> Result<(), String> {
    let mut response = session
        .authenticate_keyboard_interactive_start(user, None)
        .await
        .map_err(|e| e.to_string())?;
    for _ in 0..8 {
        match response {
            russh::client::KeyboardInteractiveAuthResponse::Success => return Ok(()),
            russh::client::KeyboardInteractiveAuthResponse::Failure { .. } => {
                return Err(tr!("keyboard-interactive 认证失败").into());
            }
            russh::client::KeyboardInteractiveAuthResponse::InfoRequest {
                name,
                instructions,
                prompts,
            } => {
                let items: Vec<(String, bool)> =
                    prompts.iter().map(|p| (p.prompt.clone(), p.echo)).collect();
                let Some(answers) = ask(
                    events,
                    AuthPrompt::KeyboardInteractive {
                        name,
                        instruction: instructions,
                        prompts: items,
                    },
                )
                .await
                else {
                    return Err(tr!("用户取消认证").into());
                };
                if answers.len() != prompts.len() {
                    return Err(tr!("认证响应数量不匹配").into());
                }
                response = session
                    .authenticate_keyboard_interactive_respond(answers)
                    .await
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Err(tr!("keyboard-interactive 认证轮次过多").into())
}

#[cfg(unix)]
struct AgentSigner<'a, S: AgentStream> {
    agent: &'a mut AgentClient<S>,
    identity: AgentIdentity,
}

#[cfg(unix)]
impl<S: AgentStream + Send + Unpin> Signer for AgentSigner<'_, S> {
    type Error = russh::SendError;

    async fn auth_sign(
        &mut self,
        _key: &AgentIdentity,
        hash_alg: Option<russh::keys::HashAlg>,
        to_sign: Vec<u8>,
    ) -> Result<Vec<u8>, Self::Error> {
        self.agent
            .sign_request(&self.identity, hash_alg, to_sign)
            .await
            .map_err(|_| russh::SendError {})
    }
}
