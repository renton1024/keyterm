//! 「关于 Keyterm」对话框：展示应用图标、版本与开源信息。

use cpui::{Key, Ui};

use crate::icon;

use super::ABOUT_DIALOG;

/// 显示关于对话框；返回是否应关闭。
pub fn show(ui: &mut Ui<'_>) -> bool {
    let mut close = false;
    let icon = icon::app_icon();

    ui.dialog(ABOUT_DIALOG)
        .title(tr!("关于 Keyterm"))
        .children(|ui| {
            ui.column().w_fill().gap(14).children(|ui| {
                ui.row().w_fill().items_center().gap(14).children(|ui| {
                    ui.image(&icon).size(64, 64).alt(tr!("Keyterm 图标"));
                    ui.column().gap(3).children(|ui| {
                        ui.text("Keyterm").font_semibold();
                        ui.text(tf!("版本 {}", env!("CARGO_PKG_VERSION")))
                            .text_sm()
                            .mono()
                            .muted();
                        ui.text(tr!("基于 Rust + cpui 的原生 SSH 终端启动器"))
                            .text_sm()
                            .muted();
                    });
                });

                ui.separator();

                ui.column().w_fill().gap(4).children(|ui| {
                    ui.text(tr!("内置客户端")).font_medium().text_sm();
                    ui.text("russh · termwiz · russh-sftp · ssh2-config")
                        .text_sm()
                        .mono()
                        .muted();
                    ui.text(tr!(
                        "支持内置 SSH 与系统终端、SFTP 上传、tmux 会话、历史命令提示"
                    ))
                    .text_sm()
                    .muted();
                });

                ui.column().w_fill().gap(4).children(|ui| {
                    ui.text(tr!("开源许可")).font_medium().text_sm();
                    ui.text("MIT License  © 2026 renton").text_sm().muted();
                    ui.text(tr!("UI 框架：cpui (github.com/DEEIX-AI/cpui)"))
                        .text_sm()
                        .muted();
                });

                ui.row().w_fill().justify_end().children(|ui| {
                    close = ui.button(tr!("关闭")).clicked();
                });
            });
        });

    if ui.take_key(Key::Escape) {
        close = true;
    }
    close
}
