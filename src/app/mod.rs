mod actions;
mod view;

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cpui::{App, AppControl, Ui, Window};

use crate::config::{self, Config, ConnectionMode, Settings};
use crate::embedded::history::{HistorySource, HistoryStore, load_local_histories};
use crate::embedded::{Credentials, SessionManager, SessionOptions};
use crate::ipc::{IpcCommand, IpcServer};
use crate::latency::{self, LatencyProber};
use crate::model::{Host, now_secs};
use crate::ssh;
use crate::ui::TreeKey;
use crate::ui::credential_dialog::CredentialState;
use crate::ui::editor::EditorState;
use crate::ui::settings_dialog::SettingsTab;
use crate::ui::sftp_panel::SftpPanelState;
use crate::ui::terminal_view::{self, TerminalViewState};
use crate::ui::tmux_dialog::TmuxState;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NoticeKind {
    Success,
    Danger,
}

pub(super) struct Notice {
    pub(super) message: String,
    pub(super) kind: NoticeKind,
}

impl Notice {
    pub(super) fn success(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            kind: NoticeKind::Success,
        }
    }

    pub(super) fn danger(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            kind: NoticeKind::Danger,
        }
    }
}

/// 应用状态与事件编排：各 UI 模块只渲染并上报 `Action`，此处集中处理状态变更与持久化。
pub struct Launcher {
    pub(super) config: Config,
    pub(super) settings: Settings,
    pub(super) query: String,
    pub(super) tree_selected: Option<TreeKey>,
    pub(super) tree_expanded: BTreeSet<TreeKey>,
    pub(super) sidebar_width: f32,
    pub(super) sidebar_collapsed: bool,
    pub(super) editor: EditorState,
    pub(super) credential: CredentialState,
    pub(super) pending_delete: Option<String>,
    pub(super) notice: Option<Notice>,
    pub(super) config_path: PathBuf,
    pub(super) settings_tab: SettingsTab,
    pub(super) latency: LatencyProber,
    pub(super) last_probe: Instant,
    pub(super) ipc: Option<IpcServer>,
    pub(super) pending_connect: Option<String>,
    pub(super) sessions: SessionManager,
    pub(super) terminal_open: bool,
    pub(super) terminal_view: TerminalViewState,
    pub(super) sftp: SftpPanelState,
    pub(super) tmux: TmuxState,
    /// 滚轮缩放产生的新字号待防抖落盘，避免每帧写 settings.json。
    pub(super) font_dirty: bool,
    pub(super) last_font_change: Instant,
    /// cpui 前端注册的事件循环唤醒器。
    pub(super) waker: Option<cpui::Waker>,
}

pub use crate::config::RESTART_FOR_BACKEND;

impl Launcher {
    pub fn new(ipc: Option<IpcServer>, initial_connect: Option<String>) -> Self {
        let latency = LatencyProber::new();
        let settings = config::load_settings();
        let config_path = config::hosts_path(&settings).unwrap_or_else(|_| {
            config::config_path().unwrap_or_else(|_| PathBuf::from("hosts.json"))
        });
        let (config, notice) = match config::load_from(&config_path) {
            Ok(config) => (config, None),
            Err(err) => (
                Config::default(),
                Some(Notice::danger(tfn!("{err}；已以空列表启动", err => err))),
            ),
        };
        if settings.auto_probe {
            latency.probe_all(&config.hosts);
        }
        let tree_expanded = BTreeSet::from([TreeKey::All, TreeKey::Groups]);
        Self {
            config,
            settings,
            query: String::new(),
            tree_selected: None,
            tree_expanded,
            sidebar_width: 264.0,
            sidebar_collapsed: false,
            editor: EditorState::new(),
            credential: CredentialState::default(),
            pending_delete: None,
            notice,
            config_path,
            settings_tab: SettingsTab::default(),
            latency,
            last_probe: Instant::now(),
            ipc,
            pending_connect: initial_connect,
            sessions: SessionManager::new(),
            terminal_open: false,
            terminal_view: TerminalViewState::default(),
            sftp: SftpPanelState::default(),
            tmux: TmuxState::default(),
            font_dirty: false,
            last_font_change: Instant::now(),
            waker: None,
        }
    }

    pub(super) fn selected_host(&self) -> Option<Host> {
        match self.tree_selected.as_ref()? {
            TreeKey::Host(id) => self.config.hosts.iter().find(|h| &h.id == id).cloned(),
            _ => None,
        }
    }

    pub(super) fn favorite_count(&self) -> usize {
        self.config.hosts.iter().filter(|h| h.favorite).count()
    }

    pub(super) fn group_count(&self) -> usize {
        self.config
            .hosts
            .iter()
            .map(|h| h.group.trim())
            .filter(|g| !g.is_empty())
            .collect::<HashSet<_>>()
            .len()
    }

    fn find_host(&self, query: &str) -> Option<Host> {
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

    pub(super) fn persist(&mut self, message: impl Into<String>) {
        self.notice = Some(match config::save_to(&self.config, &self.config_path) {
            Ok(()) => Notice::success(message),
            Err(err) => Notice::danger(err),
        });
    }

    fn persist_silent(&mut self) {
        if let Err(err) = config::save_to(&self.config, &self.config_path) {
            self.notice = Some(Notice::danger(err));
        }
    }

    pub(super) fn upsert(&mut self, host: Host, is_edit: bool) {
        if is_edit {
            if let Some(existing) = self.config.hosts.iter_mut().find(|h| h.id == host.id) {
                *existing = host;
            }
        } else {
            self.config.hosts.push(host);
        }
        self.persist(if is_edit {
            tr!("主机已更新")
        } else {
            tr!("主机已添加")
        });
    }

    /// 若跳板机填写的是本启动器中的主机别名，则展开为 `user@host:port`。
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

    pub(super) fn connect_with(
        &mut self,
        host: &Host,
        credentials: Credentials,
        toasts: &mut Vec<Notice>,
    ) {
        let resolved = self.resolve_jump(host);
        let result = match self.settings.connection_mode {
            ConnectionMode::Embedded => {
                let (rows, cols) = self
                    .terminal_view
                    .dimensions(self.settings.terminal_font_size);
                let (rows, cols) = if rows <= 8 || cols <= 24 {
                    (terminal_view::DEFAULT_ROWS, terminal_view::DEFAULT_COLS)
                } else {
                    (rows, cols)
                };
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
                self.persist_silent();
                let message = match self.settings.connection_mode {
                    ConnectionMode::Embedded => tf!("已在内嵌终端连接「{}」", host.name),
                    ConnectionMode::SystemTerminal => {
                        tf!("已在系统终端中连接「{}」", host.name)
                    }
                };
                toasts.push(Notice::success(message));
            }
            Err(err) => toasts.push(Notice::danger(err)),
        }
    }
}

impl App for Launcher {
    fn update(&mut self, app: &mut AppControl<'_>) {
        let Some(ipc) = &self.ipc else {
            return;
        };
        if let Some(waker) = &self.waker {
            ipc.set_waker({
                let w = waker.clone();
                Arc::new(move || w.wake())
            });
        } else {
            ipc.set_waker(Arc::new({
                let w = app.waker();
                move || w.wake()
            }));
        }
        let mut commands = Vec::new();
        while let Some(cmd) = ipc.try_recv() {
            commands.push(cmd);
        }
        for cmd in commands {
            match cmd {
                IpcCommand::Activate => app.focus_window(Window::MAIN),
                IpcCommand::Connect(query) => {
                    app.focus_window(Window::MAIN);
                    self.pending_connect = Some(query);
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui<'_>) {
        let sessions_changed = self.sessions.drain_all();
        if self.settings.auto_probe && self.last_probe.elapsed() >= latency::REFRESH_INTERVAL {
            self.latency.probe_all(&self.config.hosts);
            self.last_probe = Instant::now();
        }
        if sessions_changed || self.latency.has_pending() {
            ui.request_repaint();
        } else if !self.sessions.is_empty() {
            ui.request_repaint_after(Duration::from_millis(50));
        } else if self.settings.auto_probe {
            ui.request_repaint_after(latency::REFRESH_INTERVAL);
        }

        // 字号连续变化防抖落盘：滚轮停止约 400ms 后写一次 settings.json。
        if self.font_dirty && self.last_font_change.elapsed() >= Duration::from_millis(400) {
            self.font_dirty = false;
            if let Err(err) = config::save_settings(&self.settings) {
                self.notice = Some(Notice::danger(err));
            }
        }

        let mut toasts = Vec::new();
        if let Some(notice) = self.notice.take() {
            toasts.push(notice);
        }
        if let Some(target) = self.pending_connect.take()
            && let Some(host) = self.find_host(&target)
        {
            self.dispatch(ui, crate::ui::Action::Connect(host), &mut toasts);
        }

        self.handle_shortcuts(ui, &mut toasts);
        self.render(ui, &mut toasts);
    }
}
