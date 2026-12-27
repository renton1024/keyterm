//! GPUI 前端统一的单色线性图标集（Lucide，由 gpui-kit 资源包提供）。
//!
//! 图标与界面语言无关，因此集中定义在这里而不是放进 i18n 翻译表；
//! 统一使用柔和的 muted 前景色与小尺寸，避免彩色 Emoji 破坏界面的克制感。

use gpui::{App, Hsla, IntoElement, Styled, px};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable};

pub(crate) const ALL_HOSTS: IconName = IconName::Globe;
pub(crate) const FAVORITES: IconName = IconName::Star;
pub(crate) const RECENT: IconName = IconName::Clock;
pub(crate) const GROUPS: IconName = IconName::Layers;
pub(crate) const GROUP: IconName = IconName::Folder;
pub(crate) const UNGROUPED: IconName = IconName::FolderClosed;
pub(crate) const HOST: IconName = IconName::Server;

pub(crate) const ADD: IconName = IconName::Plus;
pub(crate) const CONNECT: IconName = IconName::Plug;
pub(crate) const COPY: IconName = IconName::Copy;
pub(crate) const EDIT: IconName = IconName::Pencil;
pub(crate) const DELETE: IconName = IconName::Trash;
pub(crate) const REFRESH: IconName = IconName::RefreshCw;
pub(crate) const UPLOAD: IconName = IconName::Upload;
pub(crate) const DOWNLOAD: IconName = IconName::Download;
pub(crate) const RENAME: IconName = IconName::Pencil;
pub(crate) const SETTINGS: IconName = IconName::Settings;
pub(crate) const ABOUT: IconName = IconName::Info;
pub(crate) const TERMINAL: IconName = IconName::SquareTerminal;
pub(crate) const TMUX: IconName = IconName::Layers;
pub(crate) const SFTP: IconName = IconName::FolderOpen;
pub(crate) const EXPORT: IconName = IconName::Save;
pub(crate) const IMPORT: IconName = IconName::Import;
pub(crate) const FOLDER: IconName = IconName::Folder;
pub(crate) const FILE: IconName = IconName::FileText;

pub(crate) const KEY: IconName = IconName::KeyRound;
pub(crate) const LOCK: IconName = IconName::Lock;
pub(crate) const JUMP: IconName = IconName::Waypoints;
pub(crate) const FORWARD: IconName = IconName::ArrowRightLeft;
pub(crate) const MOON: IconName = IconName::Moon;
pub(crate) const SUN: IconName = IconName::Sun;
pub(crate) const AUTO: IconName = IconName::SunMoon;
pub(crate) const OK: IconName = IconName::CircleCheck;
pub(crate) const ERR: IconName = IconName::CircleX;
pub(crate) const EMPTY: IconName = IconName::SquareTerminal;

/// `gpui_kit::assets::Assets` 默认只内嵌约 100 个常用图标；其余本项目使用的
/// Lucide 图标以 SVG 数据形式随二进制内嵌，避免图标静默留白。
pub(crate) fn ic(name: IconName) -> Icon {
    let data: Option<&'static [u8]> = match name {
        IconName::Clock => Some(include_bytes!("icons/clock.svg")),
        IconName::Layers => Some(include_bytes!("icons/layers.svg")),
        IconName::Server => Some(include_bytes!("icons/server.svg")),
        IconName::Plug => Some(include_bytes!("icons/plug.svg")),
        IconName::Pencil => Some(include_bytes!("icons/pencil.svg")),
        IconName::Trash => Some(include_bytes!("icons/trash.svg")),
        IconName::Upload => Some(include_bytes!("icons/upload.svg")),
        IconName::Download => Some(include_bytes!("icons/download.svg")),
        IconName::Save => Some(include_bytes!("icons/save.svg")),
        IconName::Import => Some(include_bytes!("icons/import.svg")),
        IconName::KeyRound => Some(include_bytes!("icons/key-round.svg")),
        IconName::Lock => Some(include_bytes!("icons/lock.svg")),
        IconName::Waypoints => Some(include_bytes!("icons/waypoints.svg")),
        IconName::ArrowRightLeft => Some(include_bytes!("icons/arrow-right-left.svg")),
        IconName::SunMoon => Some(include_bytes!("icons/sun-moon.svg")),
        _ => None,
    };
    match data {
        Some(bytes) => Icon::default().data(bytes),
        None => Icon::new(name),
    }
}

/// 以统一的 14px 与柔和前景色渲染图标。
pub(crate) fn icon(name: IconName, cx: &App) -> impl IntoElement {
    sized(name, 14.0, super::muted(cx))
}

/// 指定尺寸与颜色的图标。
pub(crate) fn sized(name: IconName, size: f32, color: Hsla) -> Icon {
    ic(name).with_size(px(size)).text_color(color)
}
