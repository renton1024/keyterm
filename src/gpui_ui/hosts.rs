//! GPUI 前端主机列表与主机详情视图。
use gpui_kit::component::ActiveTheme as _;

use gpui::prelude::*;
use gpui::{Context, MouseButton, Window, div};
use gpui_kit::component::button::{Button, ButtonVariants};

use crate::model::Host;

use super::{RootView, accent, border_color, muted, success};

impl RootView {
    pub fn hosts(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.model.terminal_open {
            return div().id("gpu-hosts-empty").flex_1().h_full().hidden();
        }
        let visible = self.model.visible_hosts();
        let latencies = self.model.latency.snapshot();
        let selected = self.model.selected_host();
        let mut col = div()
            .id("gpu-hosts")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(cx.theme().colors.background)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_5()
                    .pt_4()
                    .pb_3()
                    .text_lg()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(match self.model.tree_selected.as_ref() {
                        Some(crate::model::TreeKey::Favorites) => {
                            crate::tr!("收藏主机").to_string()
                        }
                        Some(crate::model::TreeKey::Recent) => crate::tr!("最近连接").to_string(),
                        Some(crate::model::TreeKey::Group(g)) => g.clone(),
                        Some(crate::model::TreeKey::Ungrouped) => crate::tr!("未分组").to_string(),
                        _ => crate::tr!("全部主机").to_string(),
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted(cx))
                            .child(crate::tf!("{} 台主机", visible.len())),
                    ),
            );

        if let Some(host) = selected {
            col = col.child(self.host_detail(host, window, cx));
        }

        let mut list = div()
            .id("gpu-host-list")
            .flex_1()
            .overflow_y_scroll()
            .px_4()
            .pb_4();
        for host in visible.clone() {
            let id = host.id.clone();
            let lat = latencies.get(&host.id).copied();
            let is_selected =
                self.model.tree_selected == Some(crate::model::TreeKey::Host(id.clone()));
            let weak_fav = self.weak.clone();
            let fav_id = id.clone();
            let weak_open = self.weak.clone();
            let connect_host = host.clone();
            let weak_sel = self.weak.clone();
            let sel_id = id.clone();
            let address = format!("{}@{}:{}", host.user, host.host, host.port);
            let group = if host.group.trim().is_empty() {
                crate::tr!("未分组").to_string()
            } else {
                host.group.clone()
            };
            let (lat_text, lat_color) = match lat {
                Some(crate::latency::Latency::Ok(ms)) => {
                    let ms = ms / 1_000_000;
                    let color = if ms < 80 {
                        success(cx)
                    } else if ms < 250 {
                        gpui::hsla(0.13, 0.85, 0.62, 1.0)
                    } else {
                        super::danger(cx)
                    };
                    (format!("{ms} ms"), color)
                }
                Some(crate::latency::Latency::Unreachable) => ("—".into(), super::danger(cx)),
                _ => ("…".into(), muted(cx)),
            };

            let row = div()
                .id(gpui::ElementId::Name(format!("host-{id}").into()))
                .flex()
                .items_center()
                .justify_between()
                .px_4()
                .py_3()
                .mt_2()
                .rounded_lg()
                .border_1()
                .border_color(if is_selected {
                    accent(cx)
                } else {
                    border_color(cx)
                })
                .bg(if is_selected {
                    gpui::hsla(0.66, 0.5, 0.32, 0.2)
                } else {
                    gpui::rgb(0x11_17_24).into()
                })
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
                    if event.click_count >= 2 {
                        let host = connect_host.clone();
                        let _ = super::update_root(&weak_open, cx, move |view, _window, cx| {
                            view.model.begin_connect(host);
                            cx.notify();
                        });
                    } else {
                        let id = sel_id.clone();
                        let _ = super::update_root(&weak_sel, cx, move |view, _window, cx| {
                            view.model.tree_selected = Some(crate::model::TreeKey::Host(id));
                            cx.notify();
                        });
                    }
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_sm()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .child(host.name.clone())
                                .child(
                                    div()
                                        .text_xs()
                                        .px_1()
                                        .rounded_sm()
                                        .bg(gpui::hsla(0.66, 0.4, 0.3, 0.25))
                                        .text_color(accent(cx))
                                        .child(group),
                                ),
                        )
                        .child(div().text_xs().text_color(muted(cx)).child(address)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().text_xs().text_color(lat_color).child(lat_text))
                        .child(
                            Button::new(gpui::ElementId::Name(format!("fav-{fav_id}").into()))
                                .ghost()
                                .compact()
                                .label(if host.favorite { "★" } else { "☆" })
                                .on_click(move |_, _window, cx| {
                                    let id = fav_id.clone();
                                    let _ = super::update_root(
                                        &weak_fav,
                                        cx,
                                        move |view, _window, cx| {
                                            view.model.toggle_favorite(id);
                                            cx.notify();
                                        },
                                    );
                                }),
                        ),
                );
            list = list.child(row);
        }
        if visible.is_empty() {
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .py_16()
                    .text_color(muted(cx))
                    .child(crate::tr!("没有匹配的主机，双击左侧新增或搜索")),
            );
        }
        col.child(list)
    }

    fn host_detail(
        &mut self,
        host: Host,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak_connect = self.weak.clone();
        let connect_host = host.clone();
        let weak_edit = self.weak.clone();
        let edit_host = host.clone();
        let weak_del = self.weak.clone();
        let del_id = host.id.clone();
        let weak_copy = self.weak.clone();
        let copy_host = host.clone();
        let identity = if host.identity.trim().is_empty() {
            crate::tr!("默认密钥").to_string()
        } else {
            host.identity.clone()
        };
        div()
            .id("gpu-host-detail")
            .mx_4()
            .mt_2()
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(border_color(cx))
            .bg(gpui::rgb(0x11_17_24))
            .flex()
            .justify_between()
            .items_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child(host.name.clone()),
                    )
                    .child(div().text_xs().text_color(muted(cx)).child(format!(
                        "{}@{}:{}  ·  {}",
                        host.user, host.host, host.port, identity
                    )))
                    .child(div().text_xs().text_color(muted(cx)).child(
                        if host.note.trim().is_empty() {
                            String::new()
                        } else {
                            host.note.clone()
                        },
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("detail-connect")
                            .primary()
                            .label(crate::tr!("连接"))
                            .on_click(move |_, _window, cx| {
                                let host = connect_host.clone();
                                let _ = super::update_root(
                                    &weak_connect,
                                    cx,
                                    move |view, _window, cx| {
                                        view.model.begin_connect(host);
                                        cx.notify();
                                    },
                                );
                            }),
                    )
                    .child(
                        Button::new("detail-copy")
                            .label(crate::tr!("复制命令"))
                            .on_click(move |_, _window, cx| {
                                let host = copy_host.clone();
                                let _ =
                                    super::update_root(&weak_copy, cx, move |view, _window, cx| {
                                        let cmd = view.model.copy_command(host);
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(cmd));
                                        view.model.toast(super::Notice::ok(crate::tr!(
                                            "已复制 ssh 命令到剪贴板"
                                        )));
                                        cx.notify();
                                    });
                            }),
                    )
                    .child(
                        Button::new("detail-edit")
                            .label(crate::tr!("编辑…"))
                            .on_click(move |_, _window, cx| {
                                let host = edit_host.clone();
                                let _ =
                                    super::update_root(&weak_edit, cx, move |view, _window, cx| {
                                        view.model.editor = super::EditorFields::from_host(&host);
                                        view.model.dialog = super::Dialog::Editor;
                                        cx.notify();
                                    });
                            }),
                    )
                    .child(
                        Button::new("detail-delete")
                            .danger()
                            .label(crate::tr!("删除"))
                            .on_click(move |_, _window, cx| {
                                let id = del_id.clone();
                                let _ =
                                    super::update_root(&weak_del, cx, move |view, _window, cx| {
                                        view.model.dialog = super::Dialog::Delete(id);
                                        cx.notify();
                                    });
                            }),
                    ),
            )
    }
}
