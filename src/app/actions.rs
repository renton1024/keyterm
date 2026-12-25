use std::time::Instant;

use cpui::Ui;

use crate::config::{self, ConnectionMode};
use crate::embedded::Credentials;
use crate::embedded::session::SessionStatus;
use crate::embedded::tmux;
use crate::ssh_config;
use crate::ui::{
    ABOUT_DIALOG, Action, CREDENTIAL_DIALOG, EDITOR_DIALOG, SETTINGS_DIALOG, TMUX_CREATE_DIALOG,
    TMUX_KEYS_DIALOG, TMUX_SESSIONS_DIALOG, TreeKey, editor::EditorState,
};

use super::{Launcher, Notice, NoticeKind};

impl Launcher {
    /// 集中处理视图层上报的意图：状态变更、配置持久化与提示。
    pub(super) fn dispatch(&mut self, ui: &mut Ui<'_>, action: Action, toasts: &mut Vec<Notice>) {
        match action {
            Action::None => {}
            Action::BeginAdd => {
                self.editor = EditorState::new();
                ui.open_dialog(EDITOR_DIALOG);
            }
            Action::BeginAddInGroup(group) => {
                self.editor = EditorState::new_in_group(group);
                ui.open_dialog(EDITOR_DIALOG);
            }
            Action::BeginEdit(host) => {
                self.editor = EditorState::from_host(&host);
                ui.open_dialog(EDITOR_DIALOG);
            }
            Action::Delete(id) => self.pending_delete = Some(id),
            Action::Connect(host) => {
                if self.settings.connection_mode == ConnectionMode::Embedded
                    && !host.has_saved_credentials()
                {
                    self.credential.begin(host);
                    ui.open_dialog(CREDENTIAL_DIALOG);
                } else {
                    // 已记住凭证的主机直接自动登录；系统终端模式仍由 ssh 交互提示。
                    let credentials = if self.settings.connection_mode == ConnectionMode::Embedded {
                        Credentials {
                            password: host.password.clone(),
                            passphrase: host.passphrase.clone(),
                        }
                    } else {
                        Credentials::default()
                    };
                    self.connect_with(&host, credentials, toasts);
                }
            }
            Action::SubmitCredential {
                host,
                password,
                passphrase,
                remember,
            } => {
                ui.close_dialog(CREDENTIAL_DIALOG);
                let (save_password, save_passphrase) = if remember {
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
                self.connect_with(
                    &host,
                    Credentials {
                        password,
                        passphrase,
                    },
                    toasts,
                );
            }
            Action::CancelCredential => {
                ui.close_dialog(CREDENTIAL_DIALOG);
                self.credential.clear();
            }
            Action::Save { host, is_edit } => {
                if self.settings.auto_probe {
                    self.latency.probe(&host);
                }
                let host_id = host.id.clone();
                self.upsert(host, is_edit);
                if self
                    .notice
                    .as_ref()
                    .is_some_and(|n| n.kind == NoticeKind::Success)
                {
                    ui.close_dialog(EDITOR_DIALOG);
                    self.tree_selected = Some(TreeKey::Host(host_id));
                }
            }
            Action::ConfirmDelete(id) => {
                self.pending_delete = None;
                self.config.hosts.retain(|h| h.id != id);
                self.latency.forget(&id);
                self.tree_selected = None;
                self.persist(tr!("主机已删除"));
            }
            Action::RefreshLatency => {
                self.latency.probe_all(&self.config.hosts);
                self.last_probe = Instant::now();
            }
            Action::ToggleFavorite(id) => {
                let is_favorite =
                    if let Some(host) = self.config.hosts.iter_mut().find(|h| h.id == id) {
                        host.favorite = !host.favorite;
                        Some(host.favorite)
                    } else {
                        None
                    };
                if let Some(favorite) = is_favorite {
                    self.persist(if favorite {
                        tr!("已收藏置顶")
                    } else {
                        tr!("已取消收藏")
                    });
                }
            }
            Action::CopyCommand(host) => {
                let command = host.display_command(self.settings.connect_timeout);
                ui.copy_text(&command);
                toasts.push(Notice::success(tr!("已复制 ssh 命令到剪贴板")));
            }
            Action::ToggleSidebar => {
                self.sidebar_collapsed = !self.sidebar_collapsed;
            }
            Action::OpenSettings => ui.open_dialog(SETTINGS_DIALOG),
            Action::SaveSettings(settings) => {
                if let Err(err) = config::save_settings(&settings) {
                    self.notice = Some(Notice::danger(err));
                }
                self.settings = settings;
                self.font_dirty = false;
                self.terminal_view.zoom_size = 0.0;
            }
            Action::LoadConfig(path) => match config::load_from(&path) {
                Ok(loaded) => {
                    self.config = loaded;
                    self.config_path = path.clone();
                    self.settings.config_file = Some(path.display().to_string());
                    self.tree_selected = None;
                    self.query.clear();
                    if self.settings.auto_probe {
                        self.latency.probe_all(&self.config.hosts);
                    }
                    if let Err(err) = config::save_settings(&self.settings) {
                        self.notice = Some(Notice::danger(err));
                    }
                    ui.close_dialog(SETTINGS_DIALOG);
                    toasts.push(Notice::success(tf!(
                        "已加载配置「{}」（{} 台主机）",
                        path.display(),
                        self.config.hosts.len()
                    )));
                }
                Err(err) => self.notice = Some(Notice::danger(err)),
            },
            Action::ResetDefaultConfig => match config::config_path() {
                Ok(default_path) => {
                    self.config_path = default_path;
                    self.settings.config_file = None;
                    match config::load_from(&self.config_path) {
                        Ok(loaded) => self.config = loaded,
                        Err(err) => {
                            self.config = config::Config::default();
                            self.notice = Some(Notice::danger(err));
                        }
                    }
                    self.tree_selected = None;
                    self.query.clear();
                    if self.settings.auto_probe {
                        self.latency.probe_all(&self.config.hosts);
                    }
                    if let Err(err) = config::save_settings(&self.settings) {
                        self.notice = Some(Notice::danger(err));
                    }
                    ui.close_dialog(SETTINGS_DIALOG);
                    toasts.push(Notice::success(tr!("已切换回默认主机配置")));
                }
                Err(err) => self.notice = Some(Notice::danger(err)),
            },
            Action::ResetFontSize => {
                crate::ui::settings_dialog::reset_font_size(&mut self.settings);
                self.font_dirty = false;
                self.terminal_view.zoom_size = 0.0;
                if let Err(err) = config::save_settings(&self.settings) {
                    self.notice = Some(Notice::danger(err));
                }
                toasts.push(Notice::success(tr!("已恢复终端默认字号")));
            }
            Action::ImportSshConfig => match ssh_config::load_from_home() {
                Ok((hosts, skipped)) => {
                    let added = self.merge_incoming(hosts);
                    ui.close_dialog(SETTINGS_DIALOG);
                    self.persist(tfn!("从 ~/.ssh/config 导入 {added} 台主机（跳过 {skipped} 条）", added => added, skipped => skipped));
                }
                Err(err) => self.notice = Some(Notice::danger(err)),
            },
            Action::ImportSshConfigFrom(path) => match ssh_config::load_from(&path) {
                Ok((hosts, skipped)) => {
                    let added = self.merge_incoming(hosts);
                    ui.close_dialog(SETTINGS_DIALOG);
                    self.persist(tfn!("从 {} 导入 {added} 台主机（跳过 {skipped} 条）", added => added, skipped => skipped ; path.display()));
                }
                Err(err) => self.notice = Some(Notice::danger(err)),
            },
            Action::ImportJson(path) => match config::import_from(&path) {
                Ok((hosts, skipped)) => {
                    let added = self.merge_incoming(hosts);
                    ui.close_dialog(SETTINGS_DIALOG);
                    self.persist(tfn!("导入 {added} 台主机（跳过 {skipped} 条无效记录）", added => added, skipped => skipped));
                }
                Err(err) => self.notice = Some(Notice::danger(err)),
            },
            Action::ExportJson(path) => match config::export_to(&self.config, &path) {
                Ok(()) => toasts.push(Notice::success(tf!(
                    "已导出 {} 台主机到 {}",
                    self.config.hosts.len(),
                    path.display()
                ))),
                Err(err) => self.notice = Some(Notice::danger(err)),
            },
            Action::TmuxSessions => {
                if let Some(session) = self.sessions.active_mut()
                    && session.status == SessionStatus::Connected
                {
                    let label = format!(
                        "{}@{}:{}",
                        session.host.user, session.host.host, session.host.port
                    );
                    session.query_tmux_sessions();
                    self.tmux.begin(session.id.clone(), label);
                    ui.open_dialog(TMUX_SESSIONS_DIALOG);
                } else {
                    toasts.push(Notice::danger(tr!("请先在内嵌终端连接主机")));
                }
            }
            Action::TmuxNew => {
                if let Some(session) = self.sessions.active()
                    && session.status == SessionStatus::Connected
                {
                    let label = format!(
                        "{}@{}:{}",
                        session.host.user, session.host.host, session.host.port
                    );
                    self.tmux.begin(session.id.clone(), label);
                    self.tmux.begin_create();
                    ui.open_dialog(TMUX_CREATE_DIALOG);
                } else {
                    toasts.push(Notice::danger(tr!("请先在内嵌终端连接主机")));
                }
            }
            Action::TmuxCreate(name) => {
                if let Some(session) = self.sessions.active() {
                    session.send_command(&tmux::create_command(&name));
                    self.terminal_view.clear_selection();
                    self.terminal_view.focused_session_id = None;
                    toasts.push(Notice::success(
                        tfn!("正在新建 tmux 会话「{name}」", name => name),
                    ));
                }
            }
            Action::TmuxKeys => ui.open_dialog(TMUX_KEYS_DIALOG),
            Action::ToggleSftp => {
                if self.sftp.open {
                    self.sftp.close();
                } else {
                    self.open_sftp_for_active();
                }
            }
            Action::OpenAbout => ui.open_dialog(ABOUT_DIALOG),
        }
    }

    fn merge_incoming(&mut self, incoming: Vec<crate::model::Host>) -> usize {
        let added = config::merge_hosts(&mut self.config.hosts, incoming);
        if self.settings.auto_probe {
            self.latency.probe_all(&self.config.hosts);
        }
        added
    }
}
