use cpui::{Appearance, IconName, Ui};

use crate::config::{AppearanceMode, Settings};
use crate::ui::cpui_terminal as terminal;

use super::Action;

/// 底部状态栏：左下角为设置、外观、字号恢复与 tmux 快捷操作，右侧显示连接状态。
pub fn show(
    ui: &mut Ui<'_>,
    settings: &mut Settings,
    status: Option<&str>,
    tmux_available: bool,
) -> Action {
    let t = ui.theme();
    let mut action = Action::None;

    ui.row()
        .w_fill()
        .px(14)
        .py(8)
        .items_center()
        .gap(6)
        .children(|ui| {
            if ui
                .button("")
                .icon(IconName::Gear)
                .icon_only()
                .ghost()
                .tooltip(tr!("设置与数据导入导出（⌘,）"))
                .clicked()
            {
                action = Action::OpenSettings;
            }

            let appearance_icon = match settings.appearance {
                AppearanceMode::System => IconName::Monitor,
                AppearanceMode::Light => IconName::Sun,
                AppearanceMode::Dark => IconName::Moon,
            };
            if ui
                .button("")
                .icon(appearance_icon)
                .icon_only()
                .ghost()
                .tooltip(tr!("切换外观（跟随系统 / 浅色 / 深色）"))
                .clicked()
            {
                settings.appearance = match settings.appearance {
                    AppearanceMode::System => AppearanceMode::Light,
                    AppearanceMode::Light => AppearanceMode::Dark,
                    AppearanceMode::Dark => AppearanceMode::System,
                };
                let appearance = match settings.appearance {
                    AppearanceMode::System => Appearance::System,
                    AppearanceMode::Light => Appearance::Light,
                    AppearanceMode::Dark => Appearance::Dark,
                };
                ui.set_appearance(appearance);
                action = Action::SaveSettings(settings.clone());
            }

            if ui
                .button("")
                .icon(IconName::Font)
                .icon_only()
                .ghost()
                .tooltip(tf!(
                    "恢复终端默认字号 {} px（⌘0）；当前 {} px",
                    terminal::DEFAULT_FONT_SIZE as u32,
                    format!("{:.2}", settings.terminal_font_size)
                ))
                .clicked()
            {
                action = Action::ResetFontSize;
            }
            if (settings.terminal_font_size - terminal::DEFAULT_FONT_SIZE).abs() > 0.05 {
                ui.text(format!("{:.2}", settings.terminal_font_size))
                    .text_sm()
                    .muted();
            }

            ui.vertical_separator();

            if ui
                .button("")
                .icon(IconName::FolderOpen)
                .icon_only()
                .ghost()
                .disabled(!tmux_available)
                .tooltip(if tmux_available {
                    tr!("SFTP 文件管理（⌘⇧S）")
                } else {
                    tr!("SFTP 文件管理（需先在内嵌终端连接主机）")
                })
                .clicked()
            {
                action = Action::ToggleSftp;
            }

            if ui
                .button("")
                .icon(IconName::Layers)
                .icon_only()
                .ghost()
                .disabled(!tmux_available)
                .tooltip(if tmux_available {
                    tr!("切换 tmux 会话（⌘T）")
                } else {
                    tr!("切换 tmux 会话（需先在内嵌终端连接主机）")
                })
                .clicked()
            {
                action = Action::TmuxSessions;
            }
            if ui
                .button("")
                .icon(IconName::PlusCircle)
                .icon_only()
                .ghost()
                .disabled(!tmux_available)
                .tooltip(if tmux_available {
                    tr!("新建 tmux 会话（⌘⇧T）")
                } else {
                    tr!("新建 tmux 会话（需先在内嵌终端连接主机）")
                })
                .clicked()
            {
                action = Action::TmuxNew;
            }
            if ui
                .button("")
                .icon(IconName::Keyboard)
                .icon_only()
                .ghost()
                .tooltip(tr!("tmux 快捷键速查"))
                .clicked()
            {
                action = Action::TmuxKeys;
            }

            ui.vertical_separator();

            if ui
                .button("")
                .icon(IconName::Info)
                .icon_only()
                .ghost()
                .tooltip(tf!("关于 Keyterm（v{}）", env!("CARGO_PKG_VERSION")))
                .clicked()
            {
                action = Action::OpenAbout;
            }

            if let Some(status) = status {
                ui.icon(IconName::Circle).size(8).text_color(t.success);
                ui.text(status).text_sm().font_medium();
            } else {
                ui.text(tr!(
                    "双击主机连接 · 拖拽分隔条调整面板宽度 · ⌘F 搜索 · ⌘N 新增"
                ))
                .text_sm()
                .muted()
                .truncate();
            }
            ui.spacer();
        });

    action
}
