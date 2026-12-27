//! GPUI 前端主机列表与主机详情视图。
use gpui_kit::component::ActiveTheme as _;

use gpui::prelude::*;
use gpui::{App, Context, Window, div, px};
use gpui_kit::component::button::{Button, ButtonVariants};

use crate::model::{Host, IdentityStatus, format_last_used};

use super::{
    RootView, accent, border_color, chip_background, foreground, muted, selected_border,
    selected_surface, success, surface, surface_hover, warning,
};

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
                    .px_6()
                    .pt_5()
                    .pb_4()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(foreground(cx))
                            .child(match self.model.tree_selected.as_ref() {
                                Some(crate::model::TreeKey::Favorites) => {
                                    crate::tr!("收藏主机").to_string()
                                }
                                Some(crate::model::TreeKey::Recent) => {
                                    crate::tr!("最近连接").to_string()
                                }
                                Some(crate::model::TreeKey::Group(g)) => g.clone(),
                                Some(crate::model::TreeKey::Ungrouped) => {
                                    crate::tr!("未分组").to_string()
                                }
                                _ => crate::tr!("全部主机").to_string(),
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .px_2()
                            .py_1()
                            .rounded_full()
                            .bg(chip_background(cx))
                            .text_color(muted(cx))
                            .child(crate::tf!("{} 台主机", visible.len())),
                    ),
            );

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
            let click_key = format!("host:{id}");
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
                        warning(cx)
                    } else {
                        super::danger(cx)
                    };
                    (format!("{ms} ms"), color)
                }
                Some(crate::latency::Latency::Unreachable) => ("—".into(), super::danger(cx)),
                _ => ("…".into(), muted(cx)),
            };
            let initial = host
                .name
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .to_string();
            let row_bg = if is_selected {
                selected_surface(cx)
            } else {
                surface(cx)
            };
            let row_hover_bg = if is_selected {
                selected_surface(cx)
            } else {
                surface_hover(cx)
            };

            let row = div()
                .id(gpui::ElementId::Name(format!("host-{id}").into()))
                .flex()
                .items_center()
                .justify_between()
                .px_4()
                .py_3()
                .mt_3()
                .rounded_lg()
                .border_1()
                .border_color(if is_selected {
                    selected_border(cx)
                } else {
                    border_color(cx)
                })
                .bg(row_bg)
                .hover(move |d| d.bg(row_hover_bg))
                .cursor_pointer()
                .on_click(move |event, _window, cx| {
                    let host = connect_host.clone();
                    let key = click_key.clone();
                    let sel_id = id.clone();
                    let native = event.click_count();
                    super::update_root(&weak_open, cx, move |view, _window, cx| {
                        let double = super::is_double_click(&mut view.last_host_click, key, native);
                        view.model.tree_selected = Some(crate::model::TreeKey::Host(sel_id));
                        if double {
                            view.model.begin_connect(host);
                        }
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w(px(36.0))
                                .h(px(36.0))
                                .rounded_lg()
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(accent(cx).alpha(0.14))
                                .text_color(accent(cx))
                                .text_sm()
                                .font_weight(gpui::FontWeight::BOLD)
                                .child(initial),
                        )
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
                                        .text_color(foreground(cx))
                                        .child(host.name.clone())
                                        .child(
                                            div()
                                                .text_xs()
                                                .px_2()
                                                .py_1()
                                                .rounded_sm()
                                                .bg(chip_background(cx))
                                                .text_color(muted(cx))
                                                .child(group),
                                        ),
                                )
                                .child(div().text_xs().text_color(muted(cx)).child(address)),
                        ),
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
                                    super::update_root(&weak_fav, cx, move |view, _window, cx| {
                                        view.model.toggle_favorite(id);
                                        cx.notify();
                                    });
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
        // 详情卡片置于列表下方：选中主机时列表行不会位移，双击落点保持稳定。
        col = col.child(list);
        if let Some(host) = selected {
            col = col.child(self.host_detail(host, window, cx));
        }
        col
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
        let lat = self.model.latency.snapshot().get(&host.id).copied();
        let latency_text = match lat {
            Some(crate::latency::Latency::Ok(ms)) => format!("{} ms", ms / 1_000_000),
            Some(crate::latency::Latency::Unreachable) => crate::tr!("不可达").to_string(),
            _ => crate::tr!("探测中…").to_string(),
        };
        let (identity_label, identity_color) = match host.identity_status() {
            IdentityStatus::Default => (crate::tr!("默认密钥").to_string(), muted(cx)),
            IdentityStatus::Ok => (host.identity.clone(), success(cx)),
            IdentityStatus::Missing => (
                format!("{} · {}", host.identity, crate::tr!("文件不存在")),
                super::danger(cx),
            ),
            IdentityStatus::Insecure => (
                format!(
                    "{} · {}",
                    host.identity,
                    crate::tr!("权限过宽，建议 chmod 600")
                ),
                warning(cx),
            ),
            IdentityStatus::Invalid => (
                format!("{} · {}", host.identity, crate::tr!("不是有效文件")),
                super::danger(cx),
            ),
        };
        let mut saved = Vec::new();
        if host.password.as_deref().is_some_and(|v| !v.is_empty()) {
            saved.push(crate::tr!("登录密码"));
        }
        if host.passphrase.as_deref().is_some_and(|v| !v.is_empty()) {
            saved.push(crate::tr!("私钥口令"));
        }
        let saved_label = if saved.is_empty() {
            crate::tr!("未保存").to_string()
        } else {
            saved.join("、")
        };
        let command = host.display_command(self.model.settings.connect_timeout);
        let group = if host.group.trim().is_empty() {
            crate::tr!("未分组").to_string()
        } else {
            host.group.clone()
        };

        let mut fields = div()
            .flex()
            .flex_col()
            .gap_1()
            .text_xs()
            .child(detail_field(
                cx,
                crate::tr!("主机地址"),
                &host.host,
                foreground(cx),
            ))
            .child(detail_field(
                cx,
                crate::tr!("端口 / 用户"),
                &format!("{} / {}", host.port, host.user),
                foreground(cx),
            ))
            .child(detail_field(cx, crate::tr!("分组"), &group, foreground(cx)))
            .child(detail_field(
                cx,
                crate::tr!("延迟"),
                &latency_text,
                foreground(cx),
            ))
            .child(detail_field(
                cx,
                crate::tr!("最近连接"),
                &format_last_used(host.last_used),
                foreground(cx),
            ))
            .child(detail_field(
                cx,
                crate::tr!("连接次数"),
                &host.connect_count.to_string(),
                foreground(cx),
            ))
            .child(detail_field(
                cx,
                crate::tr!("证书 / 密钥"),
                &identity_label,
                identity_color,
            ))
            .child(detail_field(
                cx,
                crate::tr!("已记住凭证"),
                &saved_label,
                foreground(cx),
            ));
        if !host.jump.trim().is_empty() {
            fields = fields.child(detail_field(
                cx,
                crate::tr!("跳板机"),
                host.jump.trim(),
                foreground(cx),
            ));
        }
        if !host.forwards.is_empty() {
            fields = fields.child(detail_field(
                cx,
                crate::tr!("端口转发"),
                &host.describe_forwards(),
                foreground(cx),
            ));
        }
        if !host.extra_args.trim().is_empty() {
            fields = fields.child(detail_field(
                cx,
                crate::tr!("附加参数"),
                host.extra_args.trim(),
                foreground(cx),
            ));
        }
        if !host.note.trim().is_empty() {
            fields = fields.child(detail_field(
                cx,
                crate::tr!("备注"),
                host.note.trim(),
                muted(cx),
            ));
        }
        fields = fields.child(
            div()
                .pt_1()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_color(muted(cx)).child(crate::tr!("登录命令")))
                .child(
                    div()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_color(foreground(cx))
                        .truncate()
                        .child(command),
                ),
        );

        div()
            .id("gpu-host-detail")
            .flex_shrink_0()
            .mx_4()
            .mt_2()
            .mb_2()
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(border_color(cx))
            .bg(surface(cx))
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(foreground(cx))
                            .child(host.name.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("detail-connect")
                                    .primary()
                                    .compact()
                                    .label(crate::tr!("连接"))
                                    .on_click(move |_, _window, cx| {
                                        let host = connect_host.clone();
                                        super::update_root(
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
                                    .compact()
                                    .label(crate::tr!("复制命令"))
                                    .on_click(move |_, _window, cx| {
                                        let host = copy_host.clone();
                                        super::update_root(
                                            &weak_copy,
                                            cx,
                                            move |view, _window, cx| {
                                                let cmd = view.model.copy_command(host);
                                                cx.write_to_clipboard(
                                                    gpui::ClipboardItem::new_string(cmd),
                                                );
                                                view.model.toast(super::Notice::ok(crate::tr!(
                                                    "已复制 ssh 命令到剪贴板"
                                                )));
                                                cx.notify();
                                            },
                                        );
                                    }),
                            )
                            .child(
                                Button::new("detail-edit")
                                    .compact()
                                    .label(crate::tr!("编辑…"))
                                    .on_click(move |_, _window, cx| {
                                        let host = edit_host.clone();
                                        super::update_root(
                                            &weak_edit,
                                            cx,
                                            move |view, _window, cx| {
                                                view.model.editor =
                                                    super::EditorFields::from_host(&host);
                                                view.model.dialog = super::Dialog::Editor;
                                                cx.notify();
                                            },
                                        );
                                    }),
                            )
                            .child(
                                Button::new("detail-delete")
                                    .danger()
                                    .compact()
                                    .label(crate::tr!("删除"))
                                    .on_click(move |_, _window, cx| {
                                        let id = del_id.clone();
                                        super::update_root(
                                            &weak_del,
                                            cx,
                                            move |view, _window, cx| {
                                                view.model.dialog = super::Dialog::Delete(id);
                                                cx.notify();
                                            },
                                        );
                                    }),
                            ),
                    ),
            )
            .child(fields)
    }
}

fn detail_field(cx: &App, label: &'static str, value: &str, color: gpui::Hsla) -> impl IntoElement {
    div()
        .flex()
        .items_baseline()
        .gap_2()
        .child(
            div()
                .w(px(78.0))
                .flex_shrink_0()
                .text_color(muted(cx))
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(color)
                .truncate()
                .child(value.to_string()),
        )
}
