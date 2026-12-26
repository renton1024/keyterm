use cpui::{IconName, Key, Shortcut, Ui};

use crate::config;
use crate::embedded::session::SessionStatus;
use crate::embedded::tmux;
use crate::model::new_id;
use crate::ssh_config;
use crate::ui::cpui_terminal as terminal;
use crate::ui::sftp_panel::SftpPanelAction;
use crate::ui::terminal_view::TerminalAction;
use crate::ui::tmux_dialog::{TmuxAction, TmuxFormAction};
use crate::ui::{
    self, ABOUT_DIALOG, Action, CREDENTIAL_DIALOG, DELETE_DIALOG, EDITOR_DIALOG, SETTINGS_DIALOG,
    SFTP_DELETE_DIALOG, SFTP_DOWNLOAD_DIALOG, SFTP_FILES_DIALOG, SFTP_FOLDER_DIALOG,
    TMUX_CREATE_DIALOG, TMUX_KEYS_DIALOG, TMUX_RENAME_DIALOG, TMUX_SESSIONS_DIALOG,
};

use super::{Launcher, Notice, NoticeKind};

const COLLAPSED_WIDTH: f32 = 40.0;
const MIN_SIDEBAR_WIDTH: f32 = 200.0;
const MAX_SIDEBAR_WIDTH: f32 = 420.0;

impl Launcher {
    /// 全局快捷键；弹窗打开时不响应，避免与表单输入冲突。
    pub(super) fn handle_shortcuts(&mut self, ui: &mut Ui<'_>, toasts: &mut Vec<Notice>) {
        if ui.is_dialog_open(EDITOR_DIALOG)
            || ui.is_dialog_open(CREDENTIAL_DIALOG)
            || ui.is_dialog_open(DELETE_DIALOG)
            || ui.is_dialog_open(SETTINGS_DIALOG)
            || ui.is_dialog_open(SFTP_FILES_DIALOG)
            || ui.is_dialog_open(SFTP_FOLDER_DIALOG)
            || ui.is_dialog_open(SFTP_DOWNLOAD_DIALOG)
            || ui.is_dialog_open(SFTP_DELETE_DIALOG)
            || ui.is_dialog_open(TMUX_SESSIONS_DIALOG)
            || ui.is_dialog_open(TMUX_CREATE_DIALOG)
            || ui.is_dialog_open(TMUX_RENAME_DIALOG)
            || ui.is_dialog_open(TMUX_KEYS_DIALOG)
            || ui.is_dialog_open(ABOUT_DIALOG)
        {
            return;
        }
        if ui.shortcut_pressed(Shortcut::command('0')) {
            self.dispatch(ui, Action::ResetFontSize, toasts);
        }
        if self.terminal_open && !self.sessions.is_empty() {
            if ui.shortcut_pressed(Shortcut::command('t').shift()) {
                self.dispatch(ui, Action::TmuxNew, toasts);
            } else if ui.shortcut_pressed(Shortcut::command('t')) {
                self.dispatch(ui, Action::TmuxSessions, toasts);
            }
            if ui.shortcut_pressed(Shortcut::command('w')) {
                self.terminal_view.clear_selection();
                if let Some(id) = self.sessions.active().map(|s| s.id.clone()) {
                    self.sessions.close(&id);
                }
                if self.sessions.is_empty() {
                    self.terminal_open = false;
                }
            }
            if ui.shortcut_pressed(Shortcut::command('s').shift()) {
                self.dispatch(ui, Action::ToggleSftp, toasts);
            }
            return;
        }
        let active = self.selected_host();
        if ui.shortcut_pressed(Shortcut::command('n')) {
            self.dispatch(ui, Action::BeginAdd, toasts);
        } else if ui.shortcut_pressed(Shortcut::command('e'))
            && let Some(host) = active.clone()
        {
            self.dispatch(ui, Action::BeginEdit(host), toasts);
        } else if ui.shortcut_pressed(Shortcut::command(Key::Delete))
            && let Some(host) = active.clone()
        {
            self.dispatch(ui, Action::Delete(host.id), toasts);
        } else if ui.shortcut_pressed(Shortcut::command('c'))
            && let Some(host) = active.clone()
        {
            self.dispatch(ui, Action::CopyCommand(host), toasts);
        } else if ui.shortcut_pressed(Shortcut::command('r')) {
            self.dispatch(ui, Action::RefreshLatency, toasts);
        } else if ui.shortcut_pressed(Shortcut::command(',')) {
            self.dispatch(ui, Action::OpenSettings, toasts);
        }
    }

    /// 打开当前会话的右侧 SFTP 面板，并定位到终端所在目录。
    pub(super) fn open_sftp_for_active(&mut self) {
        let Some(session) = self.sessions.active() else {
            return;
        };
        let label = format!(
            "{}@{}:{}",
            session.host.user, session.host.host, session.host.port
        );
        let id = session.id.clone();
        let cwd = session.remote_cwd.clone();
        self.sftp.open(id, label, cwd);
        self.sftp.sync_cwd_pending = true;
        if let Some(session) = self.sessions.active_mut() {
            session.probe_cwd();
        }
        if let Some(session) = self.sessions.active() {
            session.start_sftp_list(self.sftp.current_dir.clone());
        }
    }

    /// 渲染主窗口与各对话框，并把用户意图交给 `dispatch`。
    pub(super) fn render(&mut self, ui: &mut Ui<'_>, toasts: &mut Vec<Notice>) {
        // 消费 OSC 52 剪贴板写回与查询。
        for session in self.sessions.sessions.iter_mut() {
            for text in session.clipboard_writes.drain(..) {
                ui.copy_text(&text);
            }
            while session.clipboard_queries > 0 {
                session.clipboard_queries -= 1;
                let encoded = ui
                    .clipboard_text()
                    .map(|text| {
                        base64::Engine::encode(
                            &base64::engine::general_purpose::STANDARD,
                            text.as_bytes(),
                        )
                    })
                    .unwrap_or_default();
                session.send_input(format!("\x1b]52;c;{encoded}\x07").into_bytes());
            }
        }

        let dropped_files = ui.dropped_files().to_vec();
        let active_session_id = self.sessions.active().map(|s| s.id.clone());
        if self.sftp.open && active_session_id.as_deref() != self.sftp.session_id.as_deref() {
            self.sftp.close();
        }
        let sftp_events = self
            .sessions
            .active_mut()
            .map(|s| std::mem::take(&mut s.sftp_events))
            .unwrap_or_default();
        for event in sftp_events {
            if let Some(id) = &active_session_id
                && self.sftp.apply_event(event, id)
                && let Some(session) = self.sessions.active()
            {
                session.start_sftp_list(self.sftp.current_dir.clone());
            }
        }
        if self.sftp.open
            && self.sftp.sync_cwd_pending
            && let Some(cwd) = self.sessions.active().and_then(|s| s.remote_cwd.clone())
        {
            self.sftp.sync_cwd_pending = false;
            if cwd != self.sftp.current_dir {
                self.sftp.navigate(cwd.clone());
                if let Some(session) = self.sessions.active() {
                    session.start_sftp_list(cwd);
                }
            }
        }

        let latencies = self.latency.snapshot();
        let probing = self.latency.has_pending();
        let collapsed = self.sidebar_collapsed;
        let mut shown = if collapsed {
            COLLAPSED_WIDTH
        } else {
            self.sidebar_width
        };
        let mut sidebar_action = Action::None;
        let status_line = if self.terminal_open {
            self.sessions.active().map(|session| {
                let host = &session.host;
                format!(
                    "{}@{}:{}  {}",
                    host.user,
                    host.host,
                    host.port,
                    session.status.label()
                )
            })
        } else {
            None
        };

        ui.set_text_scale(ui::settings_dialog::to_cpui_scale(self.settings.text_scale));
        ui.set_zoom(self.settings.ui_zoom);

        ui.column().fill().children(|ui| {
            ui.resizable(&mut shown)
                .min(if collapsed {
                    COLLAPSED_WIDTH
                } else {
                    MIN_SIDEBAR_WIDTH
                })
                .max(MAX_SIDEBAR_WIDTH)
                .min_rest(360.0)
                .first(|ui| {
                    if collapsed {
                        ui.column()
                            .w_fill()
                            .h_fill()
                            .items_center()
                            .px(6)
                            .py(12)
                            .children(|ui| {
                                if ui
                                    .button("")
                                    .icon(IconName::Sidebar)
                                    .icon_only()
                                    .ghost()
                                    .tooltip(tr!("展开主机面板"))
                                    .clicked()
                                {
                                    sidebar_action = Action::ToggleSidebar;
                                }
                            })
                    } else {
                        let mut state = ui::sidebar::SidebarState {
                            query: &mut self.query,
                            selected: &mut self.tree_selected,
                            expanded: &mut self.tree_expanded,
                        };
                        sidebar_action = ui::sidebar::show(
                            ui,
                            &self.config.hosts,
                            &mut state,
                            &latencies,
                            self.settings.connect_timeout,
                            probing,
                        );
                    }
                })
                .second(|ui| {
                    let mut terminal_action = TerminalAction::None;
                    let mut main_action = Action::None;
                    let mut sftp_action = SftpPanelAction::None;
                    if self.sftp.open && self.sftp.session_id.is_some() {
                        let mut sftp_width = self.sftp.width;
                        ui.resizable(&mut sftp_width)
                            .size_second()
                            .min(280.0)
                            .max(620.0)
                            .min_rest(420.0)
                            .first(|ui| {
                                if self.terminal_open && !self.sessions.is_empty() {
                                    terminal_action = ui::terminal_view::show(
                                        ui,
                                        &mut self.sessions,
                                        &mut self.terminal_view,
                                        self.settings.terminal_font_size,
                                        self.settings.history_suggest,
                                    );
                                } else {
                                    self.terminal_open = false;
                                    let selected = self.selected_host();
                                    main_action = ui::host_detail::show(
                                        ui,
                                        selected.as_ref(),
                                        &latencies,
                                        self.config.hosts.len(),
                                        self.favorite_count(),
                                        self.group_count(),
                                        self.settings.connect_timeout,
                                    );
                                }
                            })
                            .second(|ui| {
                                sftp_action =
                                    ui::sftp_panel::show(ui, &mut self.sftp, &dropped_files);
                            });
                        self.sftp.width = sftp_width;
                    } else if self.terminal_open && !self.sessions.is_empty() {
                        terminal_action = ui::terminal_view::show(
                            ui,
                            &mut self.sessions,
                            &mut self.terminal_view,
                            self.settings.terminal_font_size,
                            self.settings.history_suggest,
                        );
                    } else {
                        self.terminal_open = false;
                        let selected = self.selected_host();
                        main_action = ui::host_detail::show(
                            ui,
                            selected.as_ref(),
                            &latencies,
                            self.config.hosts.len(),
                            self.favorite_count(),
                            self.group_count(),
                            self.settings.connect_timeout,
                        );
                    }
                    self.dispatch_terminal(ui, terminal_action, toasts);
                    self.dispatch(ui, main_action, toasts);
                    self.dispatch_sftp(ui, sftp_action, toasts);
                });

            if !collapsed {
                self.sidebar_width = shown;
            }
            self.dispatch(ui, sidebar_action, toasts);

            ui.separator();
            let tmux_available = self
                .sessions
                .active()
                .is_some_and(|session| session.status == SessionStatus::Connected);
            let action = ui::footer::show(
                ui,
                &mut self.settings,
                status_line.as_deref(),
                tmux_available,
            );
            self.dispatch(ui, action, toasts);
        });

        let action = ui::editor::show(ui, &mut self.editor);
        self.dispatch(ui, action, toasts);

        let action = ui::credential_dialog::show(ui, &mut self.credential);
        self.dispatch(ui, action, toasts);
        if self.credential.host.is_some() && !ui.is_dialog_open(CREDENTIAL_DIALOG) {
            self.credential.clear();
        }

        let target = self
            .pending_delete
            .as_deref()
            .and_then(|id| self.config.hosts.iter().find(|h| h.id == *id));
        let action = ui::delete_dialog::show(ui, target);
        self.dispatch(ui, action, toasts);
        if self.pending_delete.is_some() && !ui.is_dialog_open(DELETE_DIALOG) {
            self.pending_delete = None;
        }

        let has_ssh_config = ssh_config::default_path().is_some_and(|p| p.exists());
        let action = ui::settings_dialog::show(
            ui,
            &mut self.settings,
            &self.config_path.display().to_string(),
            &mut self.settings_tab,
            has_ssh_config,
        );
        self.dispatch(ui, action, toasts);

        let (tmux_sessions, tmux_error) = match self.sessions.active() {
            Some(session) => (
                session.tmux_sessions.as_deref(),
                session.tmux_error.as_deref(),
            ),
            None => (None, None),
        };
        match ui::tmux_dialog::show_sessions(ui, &mut self.tmux, tmux_sessions, tmux_error) {
            TmuxAction::None => {}
            TmuxAction::Close => {
                ui.close_dialog(TMUX_SESSIONS_DIALOG);
                self.tmux.clear();
            }
            TmuxAction::Refresh => {
                if let Some(session) = self.sessions.active_mut() {
                    session.query_tmux_sessions();
                }
            }
            TmuxAction::BeginCreate => {
                ui.close_dialog(TMUX_SESSIONS_DIALOG);
                self.tmux.clear();
                self.dispatch(ui, Action::TmuxNew, toasts);
            }
            TmuxAction::BeginRename(name) => {
                ui.close_dialog(TMUX_SESSIONS_DIALOG);
                self.tmux.begin_rename(name);
                ui.open_dialog(TMUX_RENAME_DIALOG);
            }
            TmuxAction::Switch(name) => {
                if let Some(session) = self.sessions.active_mut() {
                    session.send_command(&tmux::switch_command(&name));
                    self.terminal_view.clear_selection();
                    self.terminal_view.focused_session_id = None;
                    toasts.push(Notice::success(
                        tfn!("已切换到 tmux 会话「{name}」", name => name),
                    ));
                }
                ui.close_dialog(TMUX_SESSIONS_DIALOG);
                self.tmux.clear();
            }
        }
        if self.tmux.session_id.is_some()
            && !ui.is_dialog_open(TMUX_SESSIONS_DIALOG)
            && !ui.is_dialog_open(TMUX_RENAME_DIALOG)
        {
            self.tmux.clear();
        }
        if let Some(session) = self.sessions.active_mut()
            && let Some(result) = session.tmux_rename_result.take()
        {
            match result {
                Ok(new) => toasts.push(Notice::success(tfn!("已重命名为「{new}」", new => new))),
                Err(err) => toasts.push(Notice::danger(tfn!("重命名失败：{err}", err => err))),
            }
        }
        match ui::tmux_dialog::show_create(ui, &mut self.tmux) {
            TmuxFormAction::None => {}
            TmuxFormAction::Cancel => {
                ui.close_dialog(TMUX_CREATE_DIALOG);
            }
            TmuxFormAction::Submit { old: _, new } => {
                ui.close_dialog(TMUX_CREATE_DIALOG);
                self.dispatch(ui, Action::TmuxCreate(new), toasts);
            }
        }
        match ui::tmux_dialog::show_rename(ui, &mut self.tmux) {
            TmuxFormAction::None => {}
            TmuxFormAction::Cancel => {
                ui.close_dialog(TMUX_RENAME_DIALOG);
                self.tmux.clear();
            }
            TmuxFormAction::Submit { old, new } => {
                ui.close_dialog(TMUX_RENAME_DIALOG);
                if let (Some(old), Some(session)) = (old, self.sessions.active_mut()) {
                    session.rename_tmux_session(old, new);
                }
                self.dispatch(ui, Action::TmuxSessions, toasts);
            }
        }
        if ui::tmux_dialog::show_keys(ui) {
            ui.close_dialog(TMUX_KEYS_DIALOG);
        }
        if ui::about_dialog::show(ui) {
            ui.close_dialog(ABOUT_DIALOG);
        }

        for notice in toasts.drain(..) {
            match notice.kind {
                NoticeKind::Success => {
                    ui.toast(notice.message).key(new_id()).success();
                }
                NoticeKind::Danger => {
                    ui.toast(notice.message).key(new_id()).danger();
                }
            }
        }
    }

    fn dispatch_terminal(
        &mut self,
        ui: &mut Ui<'_>,
        action: TerminalAction,
        toasts: &mut Vec<Notice>,
    ) {
        match action {
            TerminalAction::None => {}
            TerminalAction::Switch(index) => {
                self.terminal_view.clear_selection();
                self.terminal_view.focused_session_id = None;
                self.sessions.active = Some(index);
            }
            TerminalAction::Close(id) => {
                self.terminal_view.clear_selection();
                self.sessions.close(&id);
                if self.sessions.is_empty() {
                    self.terminal_open = false;
                }
            }
            TerminalAction::CopyOutput(text) => {
                ui.copy_text(&text);
                toasts.push(Notice::success(tr!("已复制终端内容到剪贴板")));
            }
            TerminalAction::CopySelection { text, notify } => {
                ui.copy_text(&text);
                if notify {
                    toasts.push(Notice::success(tr!("已复制选中的终端文本")));
                }
            }
            TerminalAction::SetFontSize(size) => {
                self.settings.terminal_font_size = terminal::clamp_font_size(size);
                self.font_dirty = true;
                self.last_font_change = std::time::Instant::now();
            }
            TerminalAction::RememberPassword { host_id, password } => {
                let existing_passphrase = self
                    .config
                    .hosts
                    .iter()
                    .find(|h| h.id == host_id)
                    .and_then(|h| h.passphrase.clone());
                if config::store_credentials(
                    &mut self.config.hosts,
                    &host_id,
                    Some(password),
                    existing_passphrase,
                ) {
                    self.persist(tr!("已记住登录密码，下次连接将自动登录"));
                }
            }
            TerminalAction::OpenSftp => self.open_sftp_for_active(),
            TerminalAction::OpenLink(uri) => match open_uri(&uri) {
                Ok(()) => {}
                Err(err) => toasts.push(Notice::danger(err)),
            },
        }
    }

    fn dispatch_sftp(
        &mut self,
        ui: &mut Ui<'_>,
        action: SftpPanelAction,
        toasts: &mut Vec<Notice>,
    ) {
        match action {
            SftpPanelAction::None => {}
            SftpPanelAction::Close => self.sftp.close(),
            SftpPanelAction::List(path) => {
                if let Some(session) = self.sessions.active() {
                    session.start_sftp_list(path);
                }
            }
            SftpPanelAction::Upload { paths, remote_dir } => {
                if let Some(session) = self.sessions.active() {
                    session.start_sftp_upload(paths, remote_dir);
                } else {
                    toasts.push(Notice::danger(tr!("请先在内嵌终端连接主机")));
                }
            }
            SftpPanelAction::Download { entries, local_dir } => {
                if let Some(session) = self.sessions.active() {
                    session.start_sftp_download(entries, local_dir);
                }
            }
            SftpPanelAction::Delete(entries) => {
                if let Some(session) = self.sessions.active() {
                    session.start_sftp_delete(entries);
                }
            }
            SftpPanelAction::Rename { from, to } => {
                if let Some(session) = self.sessions.active() {
                    session.start_sftp_rename(from, to);
                }
            }
            SftpPanelAction::Mkdir { parent, name } => {
                if let Some(session) = self.sessions.active() {
                    session.start_sftp_mkdir(parent, name);
                }
            }
            SftpPanelAction::Cancel => {
                if let Some(session) = self.sessions.active() {
                    session.cancel_sftp();
                }
            }
            SftpPanelAction::SyncCwd => {
                self.sftp.sync_cwd_pending = true;
                if let Some(session) = self.sessions.active_mut() {
                    session.probe_cwd();
                    session.start_sftp_list(self.sftp.current_dir.clone());
                }
            }
            SftpPanelAction::CopyText(text) => {
                ui.copy_text(&text);
                toasts.push(Notice::success(tr!("已复制远端路径到剪贴板")));
            }
        }
    }
}

/// 打开终端 OSC 8 超链接；仅允许常见安全协议，避免执行任意本地命令。
fn open_uri(uri: &str) -> Result<(), String> {
    let lower = uri.trim().to_ascii_lowercase();
    if !lower.starts_with("https://")
        && !lower.starts_with("http://")
        && !lower.starts_with("mailto:")
    {
        return Err(tr!("不支持的链接协议").into());
    }
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(uri);
        c
    };
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", uri]);
        c
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(uri);
        c
    };
    cmd.stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| tfn!("打开链接失败：{err}", err => err))
}
