//! Keyterm 的 gpui-kit 主题：统一原生控件与自绘区域的配色、对比度与层次。
//!
//! 通过 `ThemeRegistry` 注册两套主题并替换全局 `light_theme` / `dark_theme`，
//! 之后所有 gpui-kit 原生控件（Button / Input / Select / Checkbox / TabBar / Tooltip）
//! 与自绘 div 都读取同一套语义令牌，避免深浅主题混搭导致的低对比度问题。

use gpui::App;
use gpui_kit::component::{Theme, ThemeRegistry};

const KEYTERM_THEMES: &str = include_str!("keyterm_themes.json");

/// 在 `gpui_kit::init(cx)` 之后调用，注册并启用 Keyterm 主题。
pub(crate) fn install(cx: &mut App) {
    let registry = ThemeRegistry::global_mut(cx);
    if let Err(err) = registry.load_themes_from_str(KEYTERM_THEMES) {
        eprintln!("[keyterm] failed to load built-in themes: {err:#}");
        return;
    }
    let dark = registry.themes().get("Keyterm Dark").cloned();
    let light = registry.themes().get("Keyterm Light").cloned();
    let theme = Theme::global_mut(cx);
    if let Some(dark) = dark {
        theme.dark_theme = dark;
    }
    if let Some(light) = light {
        theme.light_theme = light;
    }
}
