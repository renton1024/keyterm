//! GPUI 前端底部状态栏：单色线性图标 + 快捷键提示。
use gpui_kit::component::ActiveTheme as _;

use gpui::prelude::*;
use gpui::{Context, Window, div, px};
use gpui_kit::component::button::{Button, ButtonVariants};

use crate::config::{AppearanceMode, RenderBackend};

use super::{Dialog, RootView, border_color, icons, motion, muted, success};

impl RootView {
    pub fn footer(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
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
        let appearance_icon = match self.model.settings.appearance {
            AppearanceMode::System => icons::AUTO,
            AppearanceMode::Light => icons::SUN,
            AppearanceMode::Dark => icons::MOON,
        };
        let font_size = self.model.terminal.target_font_size.round() as u32;

        div()
            .id("gpu-footer")
            .h(px(32.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .px_3()
            .border_t_1()
            .border_color(border_color(cx))
            .bg(cx.theme().colors.tab_bar)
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
                            .tooltip(crate::tr!("设置与数据"))
                            .icon(icons::ic(icons::SETTINGS))
                            .on_click(move |_, _window, cx| {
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
                            .tooltip(crate::tr!("切换主题外观"))
                            .icon(appearance_icon)
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_theme, cx, |view, _window, cx| {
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
                            .tooltip(crate::tr!("恢复默认终端字号"))
                            .label(format!("A  {font_size}"))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_font, cx, |view, _window, cx| {
                                    view.model.terminal.target_font_size =
                                        crate::embedded::termwiz_screen::DEFAULT_FONT_SIZE;
                                    view.model.terminal.font_dirty = true;
                                    view.model.terminal.last_font_change =
                                        Some(std::time::Instant::now());
                                    cx.notify();
                                });
                            }),
                    )
                    .child(icons::icon(icons::GROUPS, cx))
                    .child(div().text_color(muted(cx)).child(
                        if self.model.settings.render_backend == RenderBackend::Gpui {
                            "GPUI"
                        } else {
                            "CPUI"
                        },
                    ))
                    .child(
                        div()
                            .pl_2()
                            .text_color(if let Some(n) = notice.as_ref() {
                                if n.error {
                                    super::danger(cx)
                                } else {
                                    success(cx)
                                }
                            } else {
                                muted(cx)
                            })
                            .child(if let Some(n) = notice {
                                motion::slide_in_right(
                                    div().child(n.message.clone()),
                                    format!("gpu-notice-{}", n.message),
                                    0,
                                    18.0,
                                    360,
                                )
                                .into_any_element()
                            } else {
                                div()
                                    .child(crate::tr!(
                                        "双击主机即可连接 · 拖拽分隔条调整宽度 · ⌘F 搜索 · ⌘N 新增"
                                    ))
                                    .into_any_element()
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(if !session_status.is_empty() {
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(motion::pulse(
                                div().w(px(6.0)).h(px(6.0)).rounded_full().bg(success(cx)),
                                "gpu-status-dot",
                            ))
                            .child(div().text_color(muted(cx)).child(session_status))
                            .into_any_element()
                    } else {
                        div().into_any_element()
                    })
                    .child(
                        Button::new("footer-tmux")
                            .ghost()
                            .compact()
                            .tooltip(crate::tr!("tmux 会话管理"))
                            .icon(icons::ic(icons::TMUX))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_tmux, cx, |view, _window, cx| {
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
                            .tooltip(crate::tr!("打开 / 关闭 SFTP 文件管理器"))
                            .icon(icons::ic(icons::SFTP))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_sftp, cx, |view, _window, cx| {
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
                            .tooltip(crate::tr!("关于 Keyterm"))
                            .icon(icons::ic(icons::ABOUT))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_about, cx, |view, _window, cx| {
                                    view.model.dialog = Dialog::About;
                                    cx.notify();
                                });
                            }),
                    ),
            )
    }
}
