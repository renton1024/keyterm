//! GPUI 前端的独立应用状态与业务编排。不引用 cpui 的任何类型或绘制逻辑。

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::config::{self, Config, ConnectionMode, Settings};
use crate::embedded::history::{HistorySource, HistoryStore, load_local_histories};
use crate::embedded::session::{self, AuthPrompt, Control, SessionStatus};
use crate::embedded::sftp::{RemoteEntry, SftpEvent, TransferKind};
use crate::embedded::termwiz_screen::{Selection, clamp_font_size};
use crate::embedded::tmux::{self, TmuxRequest};
use crate::embedded::{Credentials, SessionManager, SessionOptions};
use crate::ipc::{IpcCommand, IpcServer};
use crate::latency::{self, LatencyProber};
use crate::model::{Host, TreeKey, now_secs};
use crate::ssh;
use crate::ssh_config;

/// `Model::tick` 的结果：只有确有变化时前端才请求重绘。
#[derive(Clone, Copy, Debug, Default)]
pub struct TickOutcome {
    pub redraw: bool,
    pub focus_window: bool,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub message: String,
    pub error: bool,
}

impl Notice {
    pub fn ok(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            error: false,
        }
    }
    pub fn err(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            error: true,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct EditorFields {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: String,
    pub user: String,
    pub identity: String,
    pub group: String,
    pub jump: String,
    pub extra_args: String,
    pub forwards: Vec<crate::model::PortForward>,
    pub note: String,
    pub favorite: bool,
    pub remember_password: bool,
    pub password: String,
    pub passphrase: String,
    pub is_edit: bool,
}

impl EditorFields {
    pub fn new() -> Self {
        Self {
            port: "22".into(),
            ..Self::default()
        }
    }

    pub fn from_host(host: &Host) -> Self {
        let mut extra_args = host.extra_args.clone();
        let mut forwards = host.forwards.clone();
        if forwards.is_empty() {
            forwards = crate::model::extract_forwards(&mut extra_args);
        }
        Self {
            id: host.id.clone(),
            name: host.name.clone(),
            host: host.host.clone(),
            port: host.port.to_string(),
            user: host.user.clone(),
            identity: host.identity.clone(),
            group: host.group.clone(),
            jump: host.jump.clone(),
            extra_args,
            forwards,
            note: host.note.clone(),
            favorite: host.favorite,
            remember_password: host.password.is_some() || host.passphrase.is_some(),
            password: host.password.clone().unwrap_or_default(),
            passphrase: host.passphrase.clone().unwrap_or_default(),
            is_edit: true,
        }
    }

    pub fn to_host(&self) -> Result<Host, String> {
        let name = self.name.trim();
        let address = self.host.trim();
        if name.is_empty() || address.is_empty() {
            return Err(crate::tr!("请填写主机名称").to_string());
        }
        let port: u16 = self
            .port
            .trim()
            .parse()
            .map_err(|_| crate::tr!("端口需为 1–65535 的数字").to_string())?;
        if port == 0 {
            return Err(crate::tr!("端口需为 1–65535 的数字").to_string());
        }
        let mut host = Host {
            id: if self.id.is_empty() {
                crate::model::new_id()
            } else {
                self.id.clone()
            },
            name: name.to_string(),
            host: address.to_string(),
            port,
            user: self.user.trim().to_string(),
            identity: self.identity.trim().to_string(),
            password: if self.remember_password && !self.password.is_empty() {
                Some(self.password.clone())
            } else {
                None
            },
            passphrase: if self.remember_password && !self.passphrase.is_empty() {
                Some(self.passphrase.clone())
            } else {
                None
            },
            note: self.note.clone(),
            group: self.group.trim().to_string(),
            favorite: self.favorite,
            jump: self.jump.trim().to_string(),
            extra_args: self.extra_args.clone(),
            forwards: self.forwards.clone(),
            ..Host::default()
        };
        host.validate()?;
        // 保留原有连接统计。
        if let Some(existing) = HOST_STATS.lock().unwrap().get(&host.id) {
            host.last_used = existing.0;
            host.connect_count = existing.1;
        }
        Ok(host)
    }
}

static HOST_STATS: std::sync::LazyLock<Mutex<std::collections::HashMap<String, (u64, u64)>>> =
    std::sync::LazyLock::new(|| Mutex::new(std::collections::HashMap::new()));

pub fn remember_stats(hosts: &[Host]) {
    if let Ok(mut map) = HOST_STATS.lock() {
        map.clear();
        for h in hosts {
            map.insert(h.id.clone(), (h.last_used, h.connect_count));
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CredentialFields {
    pub host: Option<Host>,
    pub password: String,
    pub passphrase: String,
    pub remember: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dialog {
    None,
    Editor,
    Credential,
    /// 会话认证提示（主机密钥确认、密码、keyboard-interactive），按会话 ID 定位。
    Prompt(String),
    Delete(String),
    Settings,
    About,
    TmuxSessions,
    TmuxNew,
    TmuxRename(String),
    TmuxKeys,
    SftpDelete,
    SftpDownload,
    SftpInput(SftpInputKind),
    SftpFilePicker(bool),
    SftpDownloadDir,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SftpInputKind {
    Mkdir,
    Rename(String),
}

#[derive(Clone, Debug, Default)]
pub struct TransferProgress {
    pub active: bool,
    pub kind: TransferKind,
    pub file: String,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub files_done: usize,
    pub files_total: usize,
    pub speed_bps: f64,
    pub eta_secs: Option<f64>,
    pub cancel_requested: bool,
}

#[derive(Clone, Debug)]
pub struct SftpState {
    pub open: bool,
    pub session_id: Option<String>,
    pub label: String,
    pub current_dir: String,
    pub path_input: String,
    pub entries: Vec<RemoteEntry>,
    pub selected: BTreeSet<usize>,
    pub anchor: Option<usize>,
    pub drag_hover: bool,
    pub last_click: Option<(String, Instant)>,
    pub error: Option<String>,
    pub transfer: TransferProgress,
    pub pending_download: Vec<RemoteEntry>,
    pub pending_delete: Vec<RemoteEntry>,
    pub input_text: String,
    pub sync_cwd_pending: bool,
}

impl Default for SftpState {
    fn default() -> Self {
        Self {
            open: false,
            session_id: None,
            label: String::new(),
            current_dir: "/".into(),
            path_input: "/".into(),
            entries: Vec::new(),
            selected: BTreeSet::new(),
            anchor: None,
            drag_hover: false,
            last_click: None,
            error: None,
            transfer: TransferProgress::default(),
            pending_download: Vec::new(),
            pending_delete: Vec::new(),
            input_text: String::new(),
            sync_cwd_pending: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct TerminalState {
    pub scroll_offset: usize,
    pub selection: Option<Selection>,
    pub select_anchor: Option<crate::embedded::termwiz_screen::CellPos>,
    pub render_font_size: f32,
    pub target_font_size: f32,
    pub font_dirty: bool,
    pub last_font_change: Option<Instant>,
    /// 终端正文可用区域 (高度, 宽度)，单位逻辑像素。
    pub viewport: (f32, f32),
    pub last_mouse_cell: Option<(usize, usize)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    Appearance,
    Connection,
    Terminal,
}

impl SettingsTab {
    pub fn index(self) -> usize {
        match self {
            Self::Appearance => 0,
            Self::Connection => 1,
            Self::Terminal => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Appearance => crate::tr!("外观与字体"),
            Self::Connection => crate::tr!("连接方式"),
            Self::Terminal => crate::tr!("终端交互"),
        }
    }
}

/// 两前端共享的纯业务状态；所有修改都在此处集中完成。
pub struct Model {
    pub config: Config,
    pub settings: Settings,
    pub config_path: PathBuf,
    pub query: String,
    pub tree_selected: Option<TreeKey>,
    pub tree_expanded: BTreeSet<TreeKey>,
    pub sidebar_width: f32,
    pub sftp_width: f32,
    pub sidebar_collapsed: bool,
    pub latency: LatencyProber,
    pub last_probe: Instant,
    pub ipc: Option<IpcServer>,
    pub pending_connect: Option<String>,
    pub sessions: SessionManager,
    pub terminal_open: bool,
    pub notice: Option<Notice>,
    pub toasts: Vec<Notice>,
    pub dialog: Dialog,
    pub settings_tab: SettingsTab,
    pub editor: EditorFields,
    pub credential: CredentialFields,
    pub sftp: SftpState,
    pub terminal: TerminalState,
    pub tmux_name: String,
    pub tmux_error: Option<String>,
    pub wake_flag: Arc<AtomicBool>,
}

/// 根据终端正文可用区域 (高度, 宽度) 与字号计算终端行列数。
/// 字符宽度按等宽字体 0.6em 估算，与 GPUI 前端点击坐标换算保持一致。
pub fn terminal_grid(viewport: (f32, f32), font_size: f32) -> (u16, u16) {
    let font = font_size.max(1.0);
    let rows = (viewport.0 / crate::embedded::termwiz_screen::line_height(font)).floor() as u16;
    let cols = (viewport.1 / (font * 0.6)).floor() as u16;
    (rows.clamp(8, 120), cols.clamp(24, 320))
}

impl Model {
    /// 更新终端视口尺寸；行列数变化时同步所有活跃会话的本地屏幕与远端 PTY。
    pub fn set_terminal_viewport(&mut self, viewport: (f32, f32)) {
        if (self.terminal.viewport.0 - viewport.0).abs() < 0.5
            && (self.terminal.viewport.1 - viewport.1).abs() < 0.5
        {
            return;
        }
        self.terminal.viewport = viewport;
        let (rows, cols) = terminal_grid(viewport, self.terminal.target_font_size);
        self.sessions.resize_all(rows, cols);
    }

    pub fn new(
        ipc: Option<IpcServer>,
        initial_connect: Option<String>,
        wake_flag: Arc<AtomicBool>,
    ) -> Self {
        let latency = LatencyProber::new();
        let settings = config::load_settings();
        let config_path = config::hosts_path(&settings).unwrap_or_else(|_| {
            config::config_path().unwrap_or_else(|_| PathBuf::from("hosts.json"))
        });
        let (config, notice) = match config::load_from(&config_path) {
            Ok(config) => (config, None),
            Err(err) => (
                Config::default(),
                Some(Notice::err(
                    crate::tfn!("{err}；已以空列表启动", err => err),
                )),
            ),
        };
        remember_stats(&config.hosts);
        if settings.auto_probe {
            latency.probe_all(&config.hosts);
        }
        let font_size = clamp_font_size(settings.terminal_font_size);
        Self {
            config,
            settings,
            config_path,
            query: String::new(),
            tree_selected: None,
            tree_expanded: BTreeSet::from([TreeKey::All, TreeKey::Groups]),
            sidebar_width: 264.0,
            sftp_width: 400.0,
            sidebar_collapsed: false,
            latency,
            last_probe: Instant::now(),
            ipc,
            pending_connect: initial_connect,
            sessions: SessionManager::new(),
            terminal_open: false,
            notice,
            toasts: Vec::new(),
            dialog: Dialog::None,
            settings_tab: SettingsTab::default(),
            editor: EditorFields::new(),
            credential: CredentialFields::default(),
            sftp: SftpState::default(),
            terminal: TerminalState {
                render_font_size: font_size,
                target_font_size: font_size,
                ..TerminalState::default()
            },
            tmux_name: String::new(),
            tmux_error: None,
            wake_flag,
        }
    }

    pub fn toast(&mut self, notice: Notice) {
        self.toasts.push(notice);
    }

    pub fn persist(&mut self, message: impl Into<String>) {
        let result = config::save_to(&self.config, &self.config_path);
        self.notice = Some(match result {
            Ok(()) => Notice::ok(message),
            Err(err) => Notice::err(err),
        });
    }

    pub fn persist_silent(&mut self) {
        if let Err(err) = config::save_to(&self.config, &self.config_path) {
            self.notice = Some(Notice::err(err));
        }
    }

    pub fn save_settings(&mut self) {
        if let Err(err) = config::save_settings(&self.settings) {
            self.notice = Some(Notice::err(err));
        }
    }

    pub fn selected_host(&self) -> Option<Host> {
        match self.tree_selected.as_ref()? {
            TreeKey::Host(id) => self.config.hosts.iter().find(|h| &h.id == id).cloned(),
            _ => None,
        }
    }

    pub fn visible_hosts(&self) -> Vec<Host> {
        let q = self.query.trim().to_lowercase();
        let mut hosts: Vec<Host> = self
            .config
            .hosts
            .iter()
            .filter(|h| {
                if q.is_empty() {
                    return true;
                }
                h.name.to_lowercase().contains(&q)
                    || h.host.to_lowercase().contains(&q)
                    || h.user.to_lowercase().contains(&q)
                    || h.group.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        match self.tree_selected.as_ref() {
            Some(TreeKey::Favorites) => hosts.retain(|h| h.favorite),
            Some(TreeKey::Group(g)) => hosts.retain(|h| h.group == *g),
            Some(TreeKey::Ungrouped) => hosts.retain(|h| h.group.trim().is_empty()),
            Some(TreeKey::Recent) => {
                hosts.retain(|h| h.last_used > 0);
                hosts.sort_by_key(|h| std::cmp::Reverse(h.last_used));
            }
            _ => {
                hosts.sort_by(|a, b| {
                    b.favorite
                        .cmp(&a.favorite)
                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                });
            }
        }
        hosts
    }

    pub fn groups(&self) -> Vec<String> {
        let mut groups: Vec<String> = self
            .config
            .hosts
            .iter()
            .map(|h| h.group.trim())
            .filter(|g| !g.is_empty())
            .map(str::to_string)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        groups.sort();
        groups
    }

    pub fn favorite_count(&self) -> usize {
        self.config.hosts.iter().filter(|h| h.favorite).count()
    }

    pub fn recent_count(&self) -> usize {
        self.config.hosts.iter().filter(|h| h.last_used > 0).count()
    }

    pub fn find_host(&self, query: &str) -> Option<Host> {
        let q = query.trim();
        if q.is_empty() {
            return None;
        }
        self.config
            .hosts
            .iter()
            .find(|h| h.id == q || h.name.eq_ignore_ascii_case(q))
            .or_else(|| {
                self.config
                    .hosts
                    .iter()
                    .find(|h| h.host.eq_ignore_ascii_case(q))
            })
            .or_else(|| {
                let lower = q.to_lowercase();
                self.config
                    .hosts
                    .iter()
                    .find(|h| h.name.to_lowercase().starts_with(&lower))
            })
            .cloned()
    }

    fn resolve_jump(&self, host: &Host) -> Host {
        let jump = host.jump.trim();
        if jump.is_empty() {
            return host.clone();
        }
        let Some(target) = self
            .config
            .hosts
            .iter()
            .find(|h| h.id == jump || h.name.eq_ignore_ascii_case(jump))
        else {
            return host.clone();
        };
        let mut resolved = host.clone();
        resolved.jump = if target.user.trim().is_empty() {
            format!("{}:{}", target.host.trim(), target.port)
        } else {
            format!(
                "{}@{}:{}",
                target.user.trim(),
                target.host.trim(),
                target.port
            )
        };
        resolved
    }

    pub fn connect_with(&mut self, host: &Host, credentials: Credentials) {
        let resolved = self.resolve_jump(host);
        let result = match self.settings.connection_mode {
            ConnectionMode::Embedded => {
                let (rows, cols) =
                    terminal_grid(self.terminal.viewport, self.terminal.target_font_size);
                let (history, fetch_remote) = if self.settings.history_suggest {
                    let mut store = HistoryStore::new();
                    if self.settings.history_source != HistorySource::Remote {
                        store.merge(load_local_histories());
                    }
                    (store, self.settings.history_source != HistorySource::Local)
                } else {
                    (HistoryStore::new(), false)
                };
                self.sessions.open(
                    &resolved,
                    SessionOptions {
                        connect_timeout: self.settings.connect_timeout,
                        rows,
                        cols,
                        history,
                        fetch_remote_history: fetch_remote,
                        credentials,
                        auto_reconnect: self.settings.auto_reconnect,
                    },
                );
                self.terminal_open = true;
                self.terminal.scroll_offset = 0;
                self.terminal.selection = None;
                if let Some(session) = self.sessions.active_mut() {
                    session.probe_cwd();
                }
                Ok(())
            }
            ConnectionMode::SystemTerminal => ssh::launch(&resolved, &self.settings),
        };
        match result {
            Ok(()) => {
                let now = now_secs();
                if let Some(stored) = self.config.hosts.iter_mut().find(|h| h.id == host.id) {
                    stored.last_used = now;
                    stored.connect_count = stored.connect_count.saturating_add(1);
                }
                remember_stats(&self.config.hosts);
                self.persist_silent();
                let message = match self.settings.connection_mode {
                    ConnectionMode::Embedded => crate::tf!("已在内嵌终端连接「{}」", host.name),
                    ConnectionMode::SystemTerminal => {
                        crate::tf!("已在系统终端中连接「{}」", host.name)
                    }
                };
                self.toast(Notice::ok(message));
            }
            Err(err) => self.toast(Notice::err(err)),
        }
    }

    pub fn begin_connect(&mut self, host: Host) {
        if self.settings.connection_mode == ConnectionMode::Embedded
            && !host.has_saved_credentials()
        {
            self.credential = CredentialFields {
                host: Some(host),
                ..CredentialFields::default()
            };
            self.dialog = Dialog::Credential;
        } else {
            let credentials = if self.settings.connection_mode == ConnectionMode::Embedded {
                Credentials {
                    password: host.password.clone(),
                    passphrase: host.passphrase.clone(),
                }
            } else {
                Credentials::default()
            };
            self.connect_with(&host, credentials);
        }
    }

    pub fn submit_credential(&mut self) {
        let Some(host) = self.credential.host.clone() else {
            self.dialog = Dialog::None;
            return;
        };
        let password = if self.credential.password.is_empty() {
            None
        } else {
            Some(self.credential.password.clone())
        };
        let passphrase = if self.credential.passphrase.is_empty() {
            None
        } else {
            Some(self.credential.passphrase.clone())
        };
        let (save_password, save_passphrase) = if self.credential.remember {
            (password.clone(), passphrase.clone())
        } else {
            (None, None)
        };
        if config::store_credentials(
            &mut self.config.hosts,
            &host.id,
            save_password,
            save_passphrase,
        ) {
            self.persist_silent();
        }
        let mut connected = host.clone();
        connected.password = password.clone();
        connected.passphrase = passphrase.clone();
        self.dialog = Dialog::None;
        self.credential.clear();
        self.connect_with(
            &connected,
            Credentials {
                password,
                passphrase,
            },
        );
    }

    /// 读取当前需要界面回答的认证提示，供模态弹窗渲染。
    pub fn active_prompt(&self, session_id: &str) -> Option<AuthPrompt> {
        self.sessions
            .sessions
            .iter()
            .find(|s| s.id == session_id)
            .and_then(|s| s.prompt.as_ref())
            .map(|p| p.prompt.clone())
    }

    /// 回答会话的认证提示；`trust` 会由 embedded 层写回 known_hosts。
    pub fn answer_prompt(&mut self, session_id: &str, answers: Vec<String>) {
        if let Some(index) = self
            .sessions
            .sessions
            .iter()
            .position(|s| s.id == session_id)
        {
            self.sessions.active = Some(index);
            if let Some(prompt) = self.sessions.sessions[index].prompt.take() {
                prompt.answer(answers);
            }
        }
        self.dialog = Dialog::None;
    }

    /// 放弃回答认证提示：丢弃 oneshot 发送端，让后台 SSH 会话安全取消。
    pub fn cancel_prompt(&mut self, session_id: &str) {
        if let Some(index) = self
            .sessions
            .sessions
            .iter()
            .position(|s| s.id == session_id)
        {
            self.sessions.active = Some(index);
            drop(self.sessions.sessions[index].prompt.take());
        }
        self.dialog = Dialog::None;
    }

    pub fn save_editor(&mut self) {
        let host = match self.editor.to_host() {
            Ok(host) => host,
            Err(err) => {
                self.notice = Some(Notice::err(err));
                return;
            }
        };
        if self.settings.auto_probe {
            self.latency.probe(&host);
        }
        let id = host.id.clone();
        let is_edit = self.editor.is_edit;
        if is_edit {
            if let Some(existing) = self.config.hosts.iter_mut().find(|h| h.id == host.id) {
                *existing = host;
            }
        } else {
            self.config.hosts.push(host);
        }
        remember_stats(&self.config.hosts);
        self.persist(if is_edit {
            crate::tr!("主机已更新")
        } else {
            crate::tr!("主机已添加")
        });
        self.tree_selected = Some(TreeKey::Host(id));
        self.dialog = Dialog::None;
    }

    pub fn confirm_delete(&mut self, id: String) {
        self.config.hosts.retain(|h| h.id != id);
        self.latency.forget(&id);
        remember_stats(&self.config.hosts);
        if self.tree_selected == Some(TreeKey::Host(id)) {
            self.tree_selected = None;
        }
        self.dialog = Dialog::None;
        self.persist(crate::tr!("主机已删除"));
    }

    pub fn toggle_favorite(&mut self, id: String) {
        if let Some(host) = self.config.hosts.iter_mut().find(|h| h.id == id) {
            host.favorite = !host.favorite;
            self.persist_silent();
        }
    }

    pub fn copy_command(&mut self, host: Host) -> String {
        host.display_command(self.settings.connect_timeout)
    }

    pub fn open_sftp_for_active(&mut self) {
        let Some(session) = self.sessions.active() else {
            return;
        };
        let label = format!(
            "{}@{}:{}",
            session.host.user, session.host.host, session.host.port
        );
        let id = session.id.clone();
        let cwd = session.remote_cwd.clone();
        self.sftp.open = true;
        self.sftp.session_id = Some(id);
        self.sftp.label = label;
        self.sftp.current_dir = cwd.clone().unwrap_or_else(|| "/".into());
        self.sftp.path_input = self.sftp.current_dir.clone();
        self.sftp.entries.clear();
        self.sftp.selected.clear();
        self.sftp.anchor = None;
        self.sftp.error = None;
        self.sftp.sync_cwd_pending = true;
        if let Some(session) = self.sessions.active_mut() {
            session.probe_cwd();
        }
        if let Some(session) = self.sessions.active() {
            session.start_sftp_list(self.sftp.current_dir.clone());
        }
    }

    pub fn close_active_session(&mut self) {
        self.terminal.selection = None;
        if let Some(id) = self.sessions.active().map(|s| s.id.clone()) {
            self.sessions.close(&id);
        }
        if self.sessions.is_empty() {
            self.terminal_open = false;
            self.sftp.open = false;
        } else {
            let active_id = self.sessions.active().map(|s| s.id.clone());
            if self.sftp.open && self.sftp.session_id != active_id {
                self.sftp.open = false;
            }
        }
    }

    pub fn load_config(&mut self, path: PathBuf) {
        match config::load_from(&path) {
            Ok(cfg) => {
                self.config = cfg;
                self.config_path = path.clone();
                self.settings.config_file = Some(path.to_string_lossy().into_owned());
                self.latency.probe_all(&self.config.hosts);
                self.last_probe = Instant::now();
                remember_stats(&self.config.hosts);
                self.tree_selected = None;
                self.save_settings();
                self.dialog = Dialog::None;
                self.persist(crate::tr!("已加载配置文件"));
            }
            Err(err) => self.notice = Some(Notice::err(err)),
        }
    }

    pub fn reset_default_config(&mut self) {
        let path = config::config_path().unwrap_or_else(|_| PathBuf::from("hosts.json"));
        self.settings.config_file = None;
        self.save_settings();
        self.load_config(path);
    }

    pub fn import_ssh_config(&mut self, path: Option<PathBuf>) {
        let result = match path.as_deref() {
            Some(path) => ssh_config::load_from(path),
            None => ssh_config::load_from_home(),
        };
        match result {
            Ok((hosts, skipped)) => {
                let added = config::merge_hosts(&mut self.config.hosts, hosts);
                remember_stats(&self.config.hosts);
                self.latency.probe_all(&self.config.hosts);
                self.persist(crate::tfn!("从 ~/.ssh/config 导入 {added} 台主机（跳过 {skipped} 条）", added => added, skipped => skipped));
                self.dialog = Dialog::None;
            }
            Err(err) => self.notice = Some(Notice::err(err)),
        }
    }

    pub fn import_json(&mut self, path: PathBuf) {
        match config::load_from(&path) {
            Ok(cfg) => {
                for mut host in cfg.hosts {
                    if self.config.hosts.iter().any(|h| h.id == host.id) {
                        host.id = crate::model::new_id();
                    }
                    self.config.hosts.push(host);
                }
                remember_stats(&self.config.hosts);
                self.latency.probe_all(&self.config.hosts);
                self.persist(crate::tr!("已导入主机配置"));
                self.dialog = Dialog::None;
            }
            Err(err) => self.notice = Some(Notice::err(err)),
        }
    }

    pub fn export_json(&mut self, path: PathBuf) {
        match config::save_to(&self.config, &path) {
            Ok(()) => {
                self.notice = Some(Notice::ok(crate::tr!("已导出主机配置")));
                self.dialog = Dialog::None;
            }
            Err(err) => self.notice = Some(Notice::err(err)),
        }
    }

    pub fn tmux_list(&mut self) {
        let Some(session) = self.sessions.active() else {
            return;
        };
        let _ = session.tmux_tx.send(TmuxRequest::List);
    }

    pub fn tmux_create(&mut self, name: String) {
        let Some(session) = self.sessions.active() else {
            return;
        };
        let name = name.trim();
        if name.is_empty() {
            self.tmux_error = Some(crate::tr!("会话名称不能为空").to_string());
            return;
        }
        session.send_command(&tmux::create_command(name));
        self.dialog = Dialog::None;
        self.tmux_name.clear();
        self.tmux_error = None;
    }

    pub fn tmux_rename(&mut self, from: String, to: String) {
        let Some(session) = self.sessions.active() else {
            return;
        };
        let to = to.trim();
        if to.is_empty() {
            self.tmux_error = Some(crate::tr!("会话名称不能为空").to_string());
            return;
        }
        let _ = session.tmux_tx.send(TmuxRequest::Rename {
            old: from,
            new: to.to_string(),
        });
        self.dialog = Dialog::None;
        self.tmux_error = None;
    }

    pub fn tmux_attach(&mut self, name: String) {
        let Some(session) = self.sessions.active_mut() else {
            return;
        };
        session.send_command(&tmux::switch_command(&name));
        self.dialog = Dialog::None;
    }

    pub fn tmux_kill(&mut self, name: String) {
        let Some(session) = self.sessions.active() else {
            return;
        };
        session.send_command(&format!(
            "tmux kill-session -t '{}' 2>/dev/null",
            name.replace('\'', "")
        ));
    }

    /// 每 50ms 调用一次：消费会话事件、IPC 命令、延迟探测结果与剪贴板动作。
    /// 仅返回是否需要重绘，避免空闲时无谓的全树重建与 GPU 提交。
    pub fn tick(
        &mut self,
        clipboard_read: impl Fn() -> Option<String>,
        clipboard_write: impl FnMut(&str),
    ) -> TickOutcome {
        let mut clipboard_write = clipboard_write;
        let mut redraw = false;
        let mut focus_window = false;

        if let Some(ipc) = &self.ipc {
            while let Some(cmd) = ipc.try_recv() {
                redraw = true;
                match cmd {
                    IpcCommand::Activate => focus_window = true,
                    IpcCommand::Connect(query) => {
                        focus_window = true;
                        self.pending_connect = Some(query);
                    }
                }
            }
        }

        if self.settings.auto_probe && self.last_probe.elapsed() >= latency::REFRESH_INTERVAL {
            self.latency.probe_all(&self.config.hosts);
            self.last_probe = Instant::now();
            redraw = true;
        }
        if self.latency.has_pending() {
            redraw = true;
        }
        if self.sessions.drain_all() {
            redraw = true;
        }
        if self.terminal.font_dirty
            && self
                .terminal
                .last_font_change
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(400))
        {
            self.terminal.font_dirty = false;
            self.settings.terminal_font_size = self.terminal.target_font_size;
            self.save_settings();
        }

        let mut sftp_events = Vec::new();
        for session in self.sessions.sessions.iter_mut() {
            while let Ok(event) = session.events.try_recv() {
                redraw = true;
                match event {
                    session::SessionEvent::Status(status) => {
                        if matches!(status, SessionStatus::Connected)
                            && self.sftp.open
                            && self.sftp.session_id.as_deref() == Some(session.id.as_str())
                        {
                            session.start_sftp_list(self.sftp.current_dir.clone());
                        }
                        session.status = status;
                    }
                    session::SessionEvent::Output(bytes) => {
                        session.screen.process(&bytes);
                    }
                    session::SessionEvent::Prompt(prompt) => session.prompt = Some(prompt),
                    session::SessionEvent::Banner(banner) => session.banner = Some(banner),
                    session::SessionEvent::History(items) => session.history.merge(items),
                    session::SessionEvent::Sftp(event) => {
                        sftp_events.push((session.id.clone(), event));
                    }
                    session::SessionEvent::TmuxList(result) => match result {
                        Ok(list) => {
                            session.tmux_sessions = Some(list);
                            session.tmux_error = None;
                        }
                        Err(err) => session.tmux_error = Some(err),
                    },
                    session::SessionEvent::TmuxRename(result) => {
                        session.tmux_rename_result = Some(result);
                    }
                }
            }
            for text in session.clipboard_writes.drain(..) {
                clipboard_write(&text);
            }
            while session.clipboard_queries > 0 {
                session.clipboard_queries -= 1;
                if let Some(text) = clipboard_read() {
                    let encoded = base64::Engine::encode(
                        &base64::engine::general_purpose::STANDARD,
                        text.as_bytes(),
                    );
                    let _ = session.control.send(Control::Stdin(
                        format!("\x1b]52;c;{encoded}\x07").into_bytes(),
                    ));
                }
            }
            if self.sftp.sync_cwd_pending
                && self.sftp.open
                && let Some(cwd) = session.remote_cwd.clone()
            {
                self.sftp.current_dir = cwd.clone();
                self.sftp.path_input = cwd.clone();
                self.sftp.sync_cwd_pending = false;
                let _ = session
                    .sftp_tx
                    .send(crate::embedded::sftp::SftpRequest::List { path: cwd });
            }
        }

        for (sid, event) in sftp_events {
            self.handle_sftp_event(&sid, event);
        }

        // 认证提示（主机密钥确认 / 密码 / keyboard-interactive）以模态弹窗呈现。
        let prompt_session = self
            .sessions
            .sessions
            .iter()
            .find(|s| s.prompt.is_some())
            .map(|s| s.id.clone());
        if let Some(id) = prompt_session {
            if self.dialog != Dialog::Prompt(id.clone()) {
                self.dialog = Dialog::Prompt(id);
                redraw = true;
            }
        } else if matches!(self.dialog, Dialog::Prompt(_)) {
            self.dialog = Dialog::None;
            redraw = true;
        }

        if let Some(target) = self.pending_connect.take()
            && let Some(host) = self.find_host(&target)
        {
            self.begin_connect(host);
            redraw = true;
        }
        if self.wake_flag.swap(false, Ordering::AcqRel) {
            redraw = true;
        }
        TickOutcome {
            redraw,
            focus_window,
        }
    }

    fn handle_sftp_event(&mut self, session_id: &str, event: SftpEvent) {
        use crate::embedded::sftp::SftpRequest;
        let is_active = self.sftp.open && self.sftp.session_id.as_deref() == Some(session_id);
        match event {
            SftpEvent::Listed {
                path,
                entries,
                error,
            } => {
                if is_active && path == self.sftp.current_dir {
                    self.sftp.entries = entries;
                    self.sftp.selected.clear();
                    self.sftp.anchor = None;
                    self.sftp.error = error;
                }
            }
            SftpEvent::Started { kind, files, bytes } => {
                if is_active {
                    self.sftp.transfer = TransferProgress {
                        active: true,
                        kind,
                        files_total: files,
                        files_done: 0,
                        total_bytes: bytes,
                        cancel_requested: false,
                        ..TransferProgress::default()
                    };
                }
            }
            SftpEvent::Progress {
                kind,
                file,
                done_bytes,
                total_bytes,
                files_done,
                files_total,
                speed_bps,
                eta_secs,
            } => {
                if is_active {
                    let cancel_requested = self.sftp.transfer.cancel_requested;
                    self.sftp.transfer = TransferProgress {
                        active: true,
                        kind,
                        file,
                        done_bytes,
                        total_bytes,
                        files_done,
                        files_total,
                        speed_bps,
                        eta_secs,
                        cancel_requested,
                    };
                }
            }
            SftpEvent::Finished {
                kind,
                files,
                bytes,
                elapsed_secs,
                avg_speed_bps,
            } => {
                if is_active {
                    self.sftp.transfer.active = false;
                    let label = match kind {
                        TransferKind::Upload => crate::tr!("上传"),
                        TransferKind::Download => crate::tr!("下载"),
                    };
                    let _ = (elapsed_secs, avg_speed_bps);
                    self.notice = Some(Notice::ok(crate::tfn!(
                        "{label}完成：{files} 个文件，{bytes} 字节",
                        label => label,
                        files => files,
                        bytes => bytes,
                    )));
                    if let Some(session) = self
                        .sessions
                        .sessions
                        .iter_mut()
                        .find(|s| s.id == session_id)
                    {
                        let _ = session.sftp_tx.send(SftpRequest::List {
                            path: self.sftp.current_dir.clone(),
                        });
                    }
                }
                self.sftp.transfer.cancel_requested = false;
            }
            SftpEvent::Cancelled { .. } => {
                self.sftp.transfer.active = false;
                self.sftp.transfer.cancel_requested = false;
                self.notice = Some(Notice::ok(crate::tr!("传输已取消")));
            }
            SftpEvent::ActionDone(message) => {
                if is_active {
                    self.notice = Some(Notice::ok(message.clone()));
                    if let Some(session) = self
                        .sessions
                        .sessions
                        .iter_mut()
                        .find(|s| s.id == session_id)
                    {
                        let _ = session.sftp_tx.send(SftpRequest::List {
                            path: self.sftp.current_dir.clone(),
                        });
                    }
                }
            }
            SftpEvent::Failed(err) => {
                if is_active {
                    self.sftp.error = Some(err.clone());
                    self.notice = Some(Notice::err(err));
                }
                self.sftp.transfer.active = false;
                self.sftp.transfer.cancel_requested = false;
            }
        }
    }
}

impl CredentialFields {
    pub fn clear(&mut self) {
        *self = CredentialFields::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedded::known_hosts::HostKeyInfo;
    use crate::embedded::session::{ActivePrompt, EmbeddedSession};
    use tokio::sync::oneshot;

    fn model_with_prompt(prompt: AuthPrompt) -> (Model, oneshot::Receiver<Vec<String>>) {
        let mut model = Model::new(None, None, Arc::new(AtomicBool::new(false)));
        let (session, _rx) = EmbeddedSession::for_ui_test(Host::default(), &[], "");
        let (tx, reply) = oneshot::channel();
        let mut session = session;
        session.prompt = Some(ActivePrompt {
            prompt,
            reply: Some(tx),
        });
        model.sessions.insert_test_session(session);
        (model, reply)
    }

    fn host_key_prompt() -> AuthPrompt {
        AuthPrompt::HostKey {
            info: HostKeyInfo {
                fingerprint: "SHA256:example".into(),
                key_type: "ssh-ed25519".into(),
                entry_line: "example ssh-ed25519 AAAA".into(),
            },
            changed_from: None,
        }
    }

    #[test]
    fn host_key_prompt_surfaces_as_dialog_and_trust_answers() {
        let (mut model, mut reply) = model_with_prompt(host_key_prompt());
        let outcome = model.tick(|| None, |_| {});
        assert!(outcome.redraw);
        assert!(matches!(&model.dialog, Dialog::Prompt(id) if id == "test-session"));
        assert!(matches!(
            model.active_prompt("test-session"),
            Some(AuthPrompt::HostKey { .. })
        ));

        model.answer_prompt("test-session", vec!["trust".into()]);
        assert_eq!(model.dialog, Dialog::None);
        assert_eq!(reply.try_recv().ok(), Some(vec!["trust".to_string()]));
    }

    #[test]
    fn cancelling_prompt_drops_reply_so_session_aborts() {
        let (mut model, mut reply) = model_with_prompt(AuthPrompt::Password {
            instruction: "输入密码".into(),
        });
        assert!(model.tick(|| None, |_| {}).redraw);
        model.cancel_prompt("test-session");
        assert_eq!(model.dialog, Dialog::None);
        assert!(reply.try_recv().is_err());
    }
}
