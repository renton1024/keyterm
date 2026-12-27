//! Keyterm 的 gpui-kit 主题：统一原生控件与自绘区域的配色、对比度与层次。
//!
//! 通过 `ThemeRegistry` 注册两套主题并替换全局 `light_theme` / `dark_theme`，
//! 之后所有 gpui-kit 原生控件（Button / Input / Select / Checkbox / TabBar / Tooltip）
//! 与自绘 div 都读取同一套语义令牌，避免深浅主题混搭导致的低对比度问题。

use gpui::{App, Background, linear_color_stop, linear_gradient};
use gpui_kit::component::{ActiveTheme as _, Theme, ThemeRegistry};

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

/// 运行时切换界面字体与终端等宽字体，立即反映到所有 gpui-kit 控件与终端画布。
pub(crate) fn apply_fonts(settings: &crate::config::Settings, cx: &mut App) {
    let theme = Theme::global_mut(cx);
    let ui = settings.ui_font.family();
    let mono = settings.mono_font.family();
    let dark = std::rc::Rc::make_mut(&mut theme.dark_theme);
    dark.font_family = ui.map(Into::into);
    dark.mono_font_family = mono.map(Into::into);
    let light = std::rc::Rc::make_mut(&mut theme.light_theme);
    light.font_family = ui.map(Into::into);
    light.mono_font_family = mono.map(Into::into);
}

/// Keyterm 品牌蓝紫渐变（用于 K 徽标与主行动按钮），与浅/深主题自适应。
pub(crate) fn brand_gradient(cx: &App) -> Background {
    let primary = cx.theme().colors.primary;
    let accent = cx.theme().colors.accent;
    linear_gradient(
        135.0,
        linear_color_stop(primary, 0.0),
        linear_color_stop(accent, 1.0),
    )
}

/// 主机头像的柔和蓝紫渐变。
pub(crate) fn avatar_gradient(cx: &App) -> Background {
    let primary = cx.theme().colors.primary;
    let accent = cx.theme().colors.accent;
    linear_gradient(
        135.0,
        linear_color_stop(primary.alpha(0.36), 0.0),
        linear_color_stop(accent.alpha(0.14), 1.0),
    )
}
