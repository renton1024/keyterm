//! GPUI 前端统一的 Emoji 图标集。
//!
//! 图标文案与界面语言无关，因此集中定义在这里而不是放进 i18n 翻译表；
//! 优先选择默认以彩色呈现的单码点 Emoji，避免字体回退丢失变体选择符。

/// 品牌与导航
pub(crate) const BRAND: &str = "K";
pub(crate) const ALL_HOSTS: &str = "🖥";
pub(crate) const FAVORITES: &str = "⭐";
pub(crate) const RECENT: &str = "🕒";
pub(crate) const GROUPS: &str = "📁";
pub(crate) const GROUP: &str = "📂";
pub(crate) const UNGROUPED: &str = "📭";
pub(crate) const HOST: &str = "💻";
pub(crate) const SEARCH: &str = "🔍";

/// 常用操作
pub(crate) const ADD: &str = "➕";
pub(crate) const CONNECT: &str = "🔌";
pub(crate) const COPY: &str = "📋";
pub(crate) const EDIT: &str = "✏";
pub(crate) const DELETE: &str = "🗑";
pub(crate) const REFRESH: &str = "🔄";
pub(crate) const UPLOAD: &str = "📤";
pub(crate) const DOWNLOAD: &str = "📥";
pub(crate) const RENAME: &str = "🔤";
pub(crate) const SETTINGS: &str = "⚙";
pub(crate) const ABOUT: &str = "💡";
pub(crate) const TERMINAL: &str = "💻";
pub(crate) const TMUX: &str = "🧩";
pub(crate) const SFTP: &str = "📂";
pub(crate) const EXPORT: &str = "💾";
pub(crate) const IMPORT: &str = "📥";
pub(crate) const FOLDER: &str = "📁";
pub(crate) const FILE: &str = "📄";

/// 连接与状态
pub(crate) const KEY: &str = "🔑";
pub(crate) const LOCK: &str = "🔒";
pub(crate) const JUMP: &str = "🚀";
pub(crate) const FORWARD: &str = "🔀";
pub(crate) const NOTE: &str = "📝";
pub(crate) const GLOBE: &str = "🌐";
pub(crate) const CLOCK: &str = "🕒";
pub(crate) const RADAR: &str = "📡";
pub(crate) const MOON: &str = "🌙";
pub(crate) const SUN: &str = "☀";
pub(crate) const AUTO: &str = "◐";
pub(crate) const OK: &str = "✅";
pub(crate) const WARN: &str = "⚠";
pub(crate) const ERR: &str = "❌";
pub(crate) const DOT_OK: &str = "🟢";
pub(crate) const EMPTY: &str = "📭";
