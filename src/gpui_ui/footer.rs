//! GPUI 前端底部状态栏。

use gpui::prelude::*;
use gpui::{Context, Window, div, px};
use gpui_component::button::{Button, ButtonVariants};

use crate::config::{AppearanceMode, RenderBackend};

use super::{Dialog, RootView, border_color, muted, success};

impl RootView {
    pub fn footer(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let weak_theme = self.weak.clone();
        let weak_settings = self.weak.clone();
        let weak_about = self.weak.clone();
        let weak_tmux = self.weak.clone();
        let weak_sftp = self.weak.clone();
        let weak_font = self.weak.clone();
        let session_status = self
            .model
            .sessions
            .active()
            .map(|s| format!("{} · {}", s.host.name, s.status.label()))
            .unwrap_or_default();
        let notice = self
            .model
            .toasts
            .first()
            .cloned()
            .or_else(|| self.model.notice.clone());
        let appearance_label = match self.model.settings.appearance {
            AppearanceMode::System => "◐",
            AppearanceMode::Light => "☀",
            AppearanceMode::Dark => "☾",
        };
        let font_label = format!(
            "A {}px",
            self.model.terminal.target_font_size.round() as u32
        );

        div()
            .id("gpu-footer")
            .h(px(32.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .px_3()
            .border_t_1()
            .border_color(border_color())
            .bg(gpui::rgb(0x0f_14_20))
            .text_xs()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("footer-settings")
                            .ghost()
                            .compact()
                            .label(format!("⚙ {}", crate::tr!("设置与数据")))
                            .on_click(move |_, _window, cx| {
                                let _ =
                                    super::update_root(&weak_settings, cx, |view, _window, cx| {
                                        view.model.dialog = Dialog::Settings;
                                        cx.notify();
                                    });
                            }),
                    )
                    .child(
                        Button::new("footer-theme")
                            .ghost()
                            .compact()
                            .label(appearance_label)
                            .on_click(move |_, _window, cx| {
                                let _ = super::update_root(&weak_theme, cx, |view, _window, cx| {
                                    view.model.settings.appearance =
                                        match view.model.settings.appearance {
                                            AppearanceMode::System => AppearanceMode::Light,
                                            AppearanceMode::Light => AppearanceMode::Dark,
                                            AppearanceMode::Dark => AppearanceMode::System,
                                        };
                                    super::apply_appearance(&view.model.settings.appearance, cx);
                                    view.model.save_settings();
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("footer-font")
                            .ghost()
                            .compact()
                            .label(font_label)
                            .on_click(move |_, _window, cx| {
                                let _ = super::update_root(&weak_font, cx, |view, _window, cx| {
                                    view.model.terminal.target_font_size =
                                        crate::embedded::termwiz_screen::DEFAULT_FONT_SIZE;
                                    view.model.terminal.font_dirty = true;
                                    view.model.terminal.last_font_change =
                                        Some(std::time::Instant::now());
                                    cx.notify();
                                });
                            }),
                    )
                    .child(div().px_2().text_color(muted()).child(
                        if self.model.settings.render_backend == RenderBackend::Gpui {
                            "GPUI"
                        } else {
                            "CPUI"
                        },
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(if let Some(n) = notice {
                        div()
                            .text_color(if n.error { super::danger() } else { success() })
                            .child(n.message)
                    } else {
                        div().text_color(muted()).child(session_status.clone())
                    })
                    .child(
                        Button::new("footer-tmux")
                            .ghost()
                            .compact()
                            .label("tmux")
                            .on_click(move |_, _window, cx| {
                                let _ = super::update_root(&weak_tmux, cx, |view, _window, cx| {
                                    if view.model.terminal_open {
                                        view.model.tmux_list();
                                        view.model.dialog = Dialog::TmuxSessions;
                                    } else {
                                        view.model.toast(super::Notice::err(crate::tr!(
                                            "请先在内嵌终端连接主机"
                                        )));
                                    }
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("footer-sftp")
                            .ghost()
                            .compact()
                            .label("SFTP")
                            .on_click(move |_, _window, cx| {
                                let _ = super::update_root(&weak_sftp, cx, |view, _window, cx| {
                                    if view.model.sftp.open {
                                        view.model.sftp.open = false;
                                    } else {
                                        view.model.open_sftp_for_active();
                                    }
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("footer-about")
                            .ghost()
                            .compact()
                            .label(crate::tr!("关于 Keyterm"))
                            .on_click(move |_, _window, cx| {
                                let _ = super::update_root(&weak_about, cx, |view, _window, cx| {
                                    view.model.dialog = Dialog::About;
                                    cx.notify();
                                });
                            }),
                    ),
            )
    }
}
