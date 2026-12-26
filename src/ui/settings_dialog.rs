//! 设置与数据管理对话框：外观与字体、连接、配置文件与导入导出。

use cpui::{Appearance, FileDialog, IconName, TextScale, Ui};

use crate::config::{
    AppearanceMode, ConnectionMode, MonoFont, RenderBackend, Settings, TerminalChoice,
    TextScaleMode, UiFont,
};
use crate::embedded::history::HistorySource;
use crate::i18n::{self, Language};

use super::{
    Action, CONFIG_FILE_DIALOG, EXPORT_FILE_DIALOG, IMPORT_FILE_DIALOG, SETTINGS_DIALOG,
    SSH_CONFIG_FILE_DIALOG,
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    Appearance,
    Connection,
    Config,
}

/// 设置对话框：`tab` 由外层持有，关闭再打开仍停留在上次浏览的分组。
pub fn show(
    ui: &mut Ui<'_>,
    settings: &mut Settings,
    config_path: &str,
    tab: &mut SettingsTab,
    has_ssh_config: bool,
) -> Action {
    let mut action = Action::None;

    ui.dialog(SETTINGS_DIALOG)
        .title(tr!("设置与数据"))
        .children(|ui| {
            ui.column().w_fill().gap(14).children(|ui| {
                // 分组导航
                ui.row().w_fill().gap(6).children(|ui| {
                    for (value, label) in [
                        (SettingsTab::Appearance, tr!("外观与字体")),
                        (SettingsTab::Connection, tr!("连接")),
                        (SettingsTab::Config, tr!("配置与数据")),
                    ] {
                        let mut btn = ui.button(label);
                        if *tab == value {
                            btn = btn.primary();
                        }
                        if btn.clicked() {
                            *tab = value;
                        }
                    }
                });
                ui.separator();

                match *tab {
                    SettingsTab::Appearance => appearance_tab(ui, settings, &mut action),
                    SettingsTab::Connection => connection_tab(ui, settings, &mut action),
                    SettingsTab::Config => {
                        config_tab(ui, settings, config_path, has_ssh_config, &mut action);
                    }
                }

                ui.separator();
                ui.row().w_fill().justify_end().children(|ui| {
                    if ui.button(tr!("完成")).primary().clicked() {
                        ui.close_dialog(SETTINGS_DIALOG);
                    }
                })
            })
        });

    if let Some([path]) = ui.file_dialog_result(CONFIG_FILE_DIALOG) {
        action = Action::LoadConfig(path.clone());
    }
    if let Some([path]) = ui.file_dialog_result(IMPORT_FILE_DIALOG) {
        action = Action::ImportJson(path.clone());
    }
    if let Some([path]) = ui.file_dialog_result(EXPORT_FILE_DIALOG) {
        action = Action::ExportJson(path.clone());
    }
    if let Some([path]) = ui.file_dialog_result(SSH_CONFIG_FILE_DIALOG) {
        action = Action::ImportSshConfigFrom(path.clone());
    }

    action
}

fn appearance_tab(ui: &mut Ui<'_>, settings: &mut Settings, action: &mut Action) {
    let appearance_options = [
        (AppearanceMode::System, tr!("跟随系统")),
        (AppearanceMode::Light, tr!("浅色")),
        (AppearanceMode::Dark, tr!("深色")),
    ];
    let scale_options = [
        (TextScaleMode::System, tr!("系统文字大小")),
        (TextScaleMode::Compact, tr!("紧凑（90%）")),
        (TextScaleMode::Normal, tr!("标准（100%）")),
        (TextScaleMode::Large, tr!("大号（115%）")),
        (TextScaleMode::ExtraLarge, tr!("特大（130%）")),
    ];
    let ui_font_options = [
        (UiFont::System, tr!("系统默认")),
        (UiFont::PingFang, tr!("苹方 / PingFang SC")),
        (UiFont::SFPro, "SF Pro Text"),
        (UiFont::HelveticaNeue, "Helvetica Neue"),
        (UiFont::Arial, "Arial"),
    ];
    let mono_font_options = [
        (MonoFont::System, tr!("系统默认")),
        (MonoFont::Menlo, "Menlo"),
        (MonoFont::SFMono, "SF Mono"),
        (MonoFont::Monaco, "Monaco"),
        (MonoFont::JetBrainsMono, "JetBrains Mono"),
        (MonoFont::FiraCode, "Fira Code"),
        (MonoFont::Consolas, "Consolas"),
        (MonoFont::DejaVuSansMono, "DejaVu Sans Mono"),
    ];

    let language_options = [
        (Language::System, Language::System.label()),
        (Language::ZhCn, Language::ZhCn.label()),
        (Language::ZhTw, Language::ZhTw.label()),
        (Language::En, Language::En.label()),
        (Language::Ja, Language::Ja.label()),
        (Language::Ko, Language::Ko.label()),
    ];
    ui.text(tr!("语言")).text_sm().font_medium().muted();
    labeled(ui, tr!("界面语言"), |ui| {
        if ui
            .select(&mut settings.language, &language_options)
            .w(170)
            .changed()
        {
            let locale =
                i18n::set_resolved(crate::ui::cpui_theme::preferred_lang(settings.language))
                    .to_cpui();
            ui.set_locale(locale);
            *action = Action::SaveSettings(settings.clone());
        }
    });

    ui.text(tr!("绘制后端")).text_sm().font_medium().muted();
    let backend_options = [
        (RenderBackend::Gpui, tr!("GPUI（独立原生控件，默认）")),
        (RenderBackend::Cpui, tr!("CPUI（即时模式 CPU 绘制）")),
    ];
    labeled(ui, tr!("窗口与绘制库"), |ui| {
        if ui
            .select(&mut settings.render_backend, &backend_options)
            .w(190)
            .changed()
        {
            *action = Action::SaveSettings(settings.clone());
            crate::app::RESTART_FOR_BACKEND.store(true, std::sync::atomic::Ordering::Release);
            ui.quit();
        }
    });

    ui.text(tr!("外观")).text_sm().font_medium().muted();
    labeled(ui, tr!("主题外观"), |ui| {
        if ui
            .select(&mut settings.appearance, &appearance_options)
            .w(170)
            .changed()
        {
            apply_appearance(ui, settings);
            *action = Action::SaveSettings(settings.clone());
        }
    });
    labeled(ui, tr!("界面文字大小"), |ui| {
        if ui
            .select(&mut settings.text_scale, &scale_options)
            .w(170)
            .changed()
        {
            ui.set_text_scale(to_cpui_scale(settings.text_scale));
            *action = Action::SaveSettings(settings.clone());
        }
    });
    labeled(ui, tr!("界面缩放"), |ui| {
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            if ui
                .slider(&mut settings.ui_zoom, 0.85..=1.25)
                .step(0.05)
                .w(180)
                .changed()
            {
                ui.set_zoom(settings.ui_zoom);
                *action = Action::SaveSettings(settings.clone());
            }
            ui.text(format!("{:.0}%", settings.ui_zoom * 100.0))
                .text_sm();
        });
    });

    ui.separator();
    ui.text(tr!("字体")).text_sm().font_medium().muted();
    labeled(ui, tr!("界面字体"), |ui| {
        if ui
            .select(&mut settings.ui_font, &ui_font_options)
            .w(190)
            .changed()
        {
            *action = Action::SaveSettings(settings.clone());
        }
    });
    labeled(ui, tr!("终端等宽字体"), |ui| {
        if ui
            .select(&mut settings.mono_font, &mono_font_options)
            .w(190)
            .changed()
        {
            *action = Action::SaveSettings(settings.clone());
        }
    });
    labeled(ui, tr!("终端字号"), |ui| {
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            if ui
                .slider(&mut settings.terminal_font_size, 9.0..=24.0)
                .step(0.01)
                .w(150)
                .changed()
            {
                *action = Action::SaveSettings(settings.clone());
            }
            ui.text(format!("{:.2} px", settings.terminal_font_size))
                .text_sm();
            if settings.terminal_font_size != crate::ui::cpui_terminal::DEFAULT_FONT_SIZE
                && ui
                    .button(tr!("恢复默认"))
                    .icon(IconName::RotateCcw)
                    .ghost()
                    .tooltip(tr!("恢复默认终端字号（⌘0）"))
                    .clicked()
            {
                reset_font_size(settings);
                *action = Action::SaveSettings(settings.clone());
            }
        });
    });

    ui.text(tr!(
        "终端内按住 Ctrl + 滚轮可无极平滑缩放字号（macOS 也支持 ⌘ + 滚轮 / 触控板捏合）；\n\
         字体族更改在重启应用后生效，字号、缩放与主题即时生效。"
    ))
    .text_sm()
    .muted();
}

fn connection_tab(ui: &mut Ui<'_>, settings: &mut Settings, action: &mut Action) {
    let timeout_options = [
        (0usize, tr!("5 秒")),
        (1, tr!("10 秒")),
        (2, tr!("20 秒")),
        (3, tr!("30 秒")),
    ];
    let mut timeout_index = match settings.connect_timeout {
        5 => 0,
        20 => 2,
        30 => 3,
        _ => 1,
    };
    let mode_options = [
        (ConnectionMode::Embedded, tr!("内置客户端（内嵌终端）")),
        (ConnectionMode::SystemTerminal, tr!("系统终端 + ssh 命令")),
    ];
    let terminal_options = terminal_options();

    ui.text(tr!("SSH 连接")).text_sm().font_medium().muted();
    labeled(ui, tr!("连接方式"), |ui| {
        if ui
            .select(&mut settings.connection_mode, &mode_options)
            .w(210)
            .changed()
        {
            *action = Action::SaveSettings(settings.clone());
        }
    });
    labeled(ui, tr!("SSH 连接超时"), |ui| {
        if ui
            .select(&mut timeout_index, &timeout_options)
            .w(150)
            .changed()
        {
            settings.connect_timeout = match timeout_index {
                0 => 5,
                2 => 20,
                3 => 30,
                _ => 10,
            };
            *action = Action::SaveSettings(settings.clone());
        }
    });
    labeled(ui, tr!("终端程序"), |ui| {
        if ui
            .select(&mut settings.terminal, &terminal_options)
            .w(170)
            .disabled(settings.connection_mode != ConnectionMode::SystemTerminal)
            .changed()
        {
            *action = Action::SaveSettings(settings.clone());
        }
    });
    let auto_probe_before = settings.auto_probe;
    ui.checkbox(
        &mut settings.auto_probe,
        tr!("自动探测延迟（启动与每 30 秒刷新）"),
    );
    if settings.auto_probe != auto_probe_before {
        *action = Action::SaveSettings(settings.clone());
    }
    let auto_reconnect_before = settings.auto_reconnect;
    ui.checkbox(
        &mut settings.auto_reconnect,
        tr!("内嵌 SSH 意外断线时自动重连（最多 5 次，指数退避）"),
    );
    if settings.auto_reconnect != auto_reconnect_before {
        *action = Action::SaveSettings(settings.clone());
    }

    ui.separator();
    ui.text(tr!("历史命令提示")).text_sm().font_medium().muted();
    let suggest_before = settings.history_suggest;
    ui.checkbox(
        &mut settings.history_suggest,
        tr!("输入命令时自动提示历史命令（灰色预览）"),
    );
    if settings.history_suggest != suggest_before {
        *action = Action::SaveSettings(settings.clone());
    }
    let source_options = [
        (HistorySource::Both, tr!("本机 + 远端主机")),
        (HistorySource::Local, tr!("仅本机历史文件")),
        (HistorySource::Remote, tr!("仅远端主机历史")),
    ];
    labeled(ui, tr!("历史来源"), |ui| {
        if ui
            .select(&mut settings.history_source, &source_options)
            .w(190)
            .disabled(!settings.history_suggest)
            .changed()
        {
            *action = Action::SaveSettings(settings.clone());
        }
    });
    ui.text(tr!(
        "读取 ~/.bash_history、~/.zsh_history、fish_history，并通过独立 SSH 通道静默读取远端历史；\n\
         输入时显示轻量候选框，↑↓ 选择、Tab 或 → 接受、Esc 暂时收起；Ctrl+R 仍可反向搜索。"
    ))
    .text_sm()
    .muted();

    ui.separator();
    ui.text(tr!("快捷键")).text_sm().font_medium().muted();
    for (keys, desc) in [
        ("⌘N / ⌘E / ⌘⌫", tr!("新增 / 编辑 / 删除主机")),
        ("⌘F / ⌘R", tr!("搜索主机 / 刷新延迟")),
        ("⌘C / ⌘,", tr!("复制 ssh 命令 / 打开设置")),
        ("⌘0", tr!("恢复终端默认字号")),
        ("⌘W", tr!("关闭当前终端会话")),
        ("↑↓ / Tab / →", tr!("选择并接受历史命令提示")),
        ("Esc", tr!("暂时收起历史候选框")),
        (tr!("↑↓ / 回车"), tr!("在主机树中浏览与连接")),
    ] {
        ui.row().w_fill().gap(12).children(|ui| {
            ui.text(keys).text_sm().font_medium().w(130);
            ui.text(desc).text_sm().muted();
        });
    }
}

fn config_tab(
    ui: &mut Ui<'_>,
    settings: &mut Settings,
    config_path: &str,
    has_ssh_config: bool,
    action: &mut Action,
) {
    ui.text(tr!("当前加载的主机配置文件"))
        .text_sm()
        .font_medium()
        .muted();
    let path_label = ui
        .text(config_path)
        .text_sm()
        .mono()
        .truncate()
        .w_fill()
        .response();
    ui.tooltip_with(&path_label, config_path);

    ui.row().w_fill().gap(8).children(|ui| {
        if ui
            .button(tr!("加载其他配置…"))
            .icon(IconName::FolderOpen)
            .clicked()
        {
            ui.show_file_dialog(
                CONFIG_FILE_DIALOG,
                FileDialog::open_file()
                    .title(tr!("加载主机配置文件"))
                    .filter("JSON", &["json"]),
            );
        }
        if ui
            .button(tr!("打开所在目录"))
            .icon(IconName::ExternalLink)
            .ghost()
            .clicked()
        {
            reveal_in_file_manager(config_path);
        }
        if settings.config_file.is_some()
            && ui
                .button(tr!("恢复默认配置"))
                .icon(IconName::RotateCcw)
                .ghost()
                .clicked()
        {
            *action = Action::ResetDefaultConfig;
        }
    });
    ui.text(tr!(
        "加载其他配置会切换当前生效的主机文件，之后的增删改都会写回该文件；设置始终保存在默认目录。"
    ))
    .text_sm()
    .muted();

    ui.separator();
    ui.text(tr!("导入与导出")).text_sm().font_medium().muted();

    ui.row().w_fill().gap(8).children(|ui| {
        if ui
            .button(tr!("导入 ~/.ssh/config"))
            .icon(IconName::FileConfig)
            .disabled(!has_ssh_config)
            .tooltip(if has_ssh_config {
                tr!("只读解析并合并本机 OpenSSH 配置")
            } else {
                tr!("未找到 ~/.ssh/config")
            })
            .clicked()
        {
            *action = Action::ImportSshConfig;
        }
        if ui
            .button(tr!("导入其他 SSH 配置…"))
            .icon(IconName::FolderOpen)
            .ghost()
            .clicked()
        {
            ui.show_file_dialog(
                SSH_CONFIG_FILE_DIALOG,
                FileDialog::open_file().title(tr!("导入 OpenSSH 配置文件")),
            );
        }
        if ui.button(tr!("导入 JSON")).icon(IconName::Upload).clicked() {
            ui.show_file_dialog(
                IMPORT_FILE_DIALOG,
                FileDialog::open_file()
                    .title(tr!("导入主机配置"))
                    .filter("JSON", &["json"]),
            );
        }
        if ui
            .button(tr!("导出 JSON"))
            .icon(IconName::Download)
            .clicked()
        {
            ui.show_file_dialog(
                EXPORT_FILE_DIALOG,
                FileDialog::save_file()
                    .title(tr!("导出主机配置"))
                    .file_name("hosts.json")
                    .filter("JSON", &["json"]),
            );
        }
    });
    ui.text(tr!(
        "导入时按「地址 + 端口 + 用户名」自动去重；每次保存会自动保留 .bak 备份。"
    ))
    .text_sm()
    .muted();
}

pub(crate) fn apply_appearance(ui: &mut Ui<'_>, settings: &Settings) {
    ui.set_appearance(match settings.appearance {
        AppearanceMode::System => Appearance::System,
        AppearanceMode::Light => Appearance::Light,
        AppearanceMode::Dark => Appearance::Dark,
    });
}

pub(crate) fn to_cpui_scale(mode: TextScaleMode) -> TextScale {
    match mode.factor() {
        Some(factor) => TextScale::Fixed(factor),
        None => TextScale::System,
    }
}

pub(crate) fn reset_font_size(settings: &mut Settings) {
    settings.terminal_font_size = crate::ui::cpui_terminal::DEFAULT_FONT_SIZE;
}

fn reveal_in_file_manager(path: &str) {
    let file = std::path::Path::new(path);
    let target = file.parent().unwrap_or(file);
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open").arg(target).status();
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("explorer").arg(target).status();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = std::process::Command::new("xdg-open").arg(target).status();
    if let Err(err) = result {
        eprintln!("打开配置目录失败: {err}");
    }
}

fn labeled(ui: &mut Ui<'_>, label: &str, content: impl FnOnce(&mut Ui<'_>)) {
    ui.row().w_fill().items_center().gap(12).children(|ui| {
        ui.text(label).text_sm().font_medium().w(130);
        content(ui);
    });
}

fn terminal_options() -> Vec<(TerminalChoice, &'static str)> {
    #[cfg(target_os = "macos")]
    {
        vec![
            (TerminalChoice::Auto, tr!("Terminal.app（默认）")),
            (TerminalChoice::TerminalApp, "Terminal.app"),
            (TerminalChoice::Iterm2, tr!("iTerm2（需授权）")),
        ]
    }
    #[cfg(target_os = "windows")]
    {
        vec![
            (TerminalChoice::Auto, tr!("系统默认")),
            (TerminalChoice::Cmd, tr!("命令提示符")),
            (TerminalChoice::Powershell, "PowerShell"),
            (TerminalChoice::WindowsTerminal, "Windows Terminal"),
        ]
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        vec![
            (TerminalChoice::Auto, tr!("自动探测")),
            (TerminalChoice::GnomeTerminal, "GNOME Terminal"),
            (TerminalChoice::Konsole, "Konsole"),
            (TerminalChoice::Xterm, "xterm"),
        ]
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", unix)))]
    {
        vec![(TerminalChoice::Auto, tr!("系统默认"))]
    }
}
