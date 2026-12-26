//! 视图层：每个模块只负责渲染一片界面，并通过 `Action` 向上报告用户意图。

pub mod about_dialog;
pub mod credential_dialog;
pub mod delete_dialog;
pub mod editor;
pub mod footer;
pub mod host_detail;
pub mod settings_dialog;
pub mod sftp_panel;
pub mod sidebar;
pub mod terminal_view;
pub mod tmux_dialog;

use std::path::PathBuf;

use crate::config::Settings;
use crate::model::Host;

pub const ABOUT_DIALOG: &str = "about";
pub const EDITOR_DIALOG: &str = "editor";
pub const CREDENTIAL_DIALOG: &str = "credential";
pub const DELETE_DIALOG: &str = "delete";
pub const IDENTITY_FILE_DIALOG: &str = "identity";
pub const SETTINGS_DIALOG: &str = "settings";
pub const IMPORT_FILE_DIALOG: &str = "import-json";
pub const EXPORT_FILE_DIALOG: &str = "export-json";
pub const CONFIG_FILE_DIALOG: &str = "load-config";
pub const SSH_CONFIG_FILE_DIALOG: &str = "import-ssh-config";
pub const SFTP_FILES_DIALOG: &str = "sftp-files";
pub const SFTP_FOLDER_DIALOG: &str = "sftp-folder";
pub const SFTP_DOWNLOAD_DIALOG: &str = "sftp-download";
pub const SFTP_DELETE_DIALOG: &str = "sftp-delete";
pub const TMUX_SESSIONS_DIALOG: &str = "tmux-sessions";
pub const TMUX_CREATE_DIALOG: &str = "tmux-create";
pub const TMUX_RENAME_DIALOG: &str = "tmux-rename";
pub const TMUX_KEYS_DIALOG: &str = "tmux-keys";

/// 左侧树形主机面板的节点标识。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TreeKey {
    All,
    Favorites,
    Groups,
    Recent,
    Group(String),
    Ungrouped,
    Host(String),
}

/// 视图层向应用编排层报告的用户意图。
#[derive(Debug)]
pub enum Action {
    None,
    BeginAdd,
    BeginAddInGroup(String),
    BeginEdit(Host),
    Delete(String),
    Connect(Host),
    SubmitCredential {
        host: Host,
        password: Option<String>,
        passphrase: Option<String>,
        remember: bool,
    },
    CancelCredential,
    Save {
        host: Host,
        is_edit: bool,
    },
    ConfirmDelete(String),
    RefreshLatency,
    ToggleFavorite(String),
    CopyCommand(Host),
    ToggleSidebar,
    OpenSettings,
    OpenAbout,
    SaveSettings(Settings),
    LoadConfig(PathBuf),
    ResetDefaultConfig,
    ResetFontSize,
    ImportSshConfig,
    ImportSshConfigFrom(PathBuf),
    ImportJson(PathBuf),
    ExportJson(PathBuf),
    TmuxSessions,
    TmuxNew,
    TmuxCreate(String),
    TmuxKeys,
    ToggleSftp,
}
