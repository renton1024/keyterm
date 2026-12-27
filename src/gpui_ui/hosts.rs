//! GPUI 前端主机列表与主机详情视图。
use gpui_kit::component::ActiveTheme as _;

use gpui::prelude::*;
use gpui::{App, Context, Window, div, px};
use gpui_kit::component::button::{Button, ButtonVariants};

use crate::model::{Host, IdentityStatus, format_last_used};

use super::{
    RootView, accent, border_color, chip_background, foreground, icons, muted, selected_border,
    selected_surface, success, surface, surface_hover, theme, warning,
};

impl RootView {
    pub fn hosts(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.model.terminal_open {
            return div().id("gpu-hosts-empty").flex_1().h_full().hidden();
        }
        let visible = self.model.visible_hosts();
        let latencies = self.model.latency.snapshot();
        let selected = self.model.selected_host();
        let col = div()
            .id("gpu-hosts")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(cx.theme().colors.background)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(24.0))
                    .pt(px(22.0))
                    .pb(px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(foreground(cx))
                                    .child(match self.model.tree_selected.as_ref() {
                                        Some(crate::model::TreeKey::Favorites) => icons::FAVORITES,
                                        Some(crate::model::TreeKey::Recent) => icons::RECENT,
                                        Some(crate::model::TreeKey::Group(_))
                                        | Some(crate::model::TreeKey::Ungrouped) => icons::GROUP,
                                        _ => icons::ALL_HOSTS,
                                    })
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
                                    .text_color(muted(cx))
                                    .child(crate::tr!("双击主机即可连接 · 单击查看详情")),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded_full()
                            .bg(chip_background(cx))
                            .text_color(muted(cx))
                            .child(format!(
                                "{} {}",
                                icons::HOST,
                                crate::tf!("{} 台主机", visible.len())
                            )),
                    ),
            );

        let mut list = div().id("gpu-host-list").px_4().pb(px(4.0));
        for host in visible.clone() {
            let id = host.id.clone();
            let lat = latencies.get(&host.id).copied();
            let is_selected =
                self.model.tree_selected == Some(crate::model::TreeKey::Host(id.clone()));
            let weak_fav = self.weak.clone();
            let fav_id = id.clone();
            let weak_open = self.weak.clone();
            let weak_connect = self.weak.clone();
            let connect_host = host.clone();
            let connect_now = host.clone();
            let click_key = format!("host:{id}");
            let connect_key = format!("connect-{id}");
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
            let mut badges: Vec<String> = Vec::new();
            if !host.identity.trim().is_empty() {
                badges.push(format!("{} {}", icons::KEY, crate::tr!("密钥")));
            }
            if !host.jump.trim().is_empty() {
                badges.push(format!("{} {}", icons::JUMP, crate::tr!("跳板机")));
            }
            if !host.forwards.is_empty() {
                badges.push(format!("{} {}", icons::FORWARD, crate::tr!("端口转发")));
            }
            if host.password.as_deref().is_some_and(|v| !v.is_empty())
                || host.passphrase.as_deref().is_some_and(|v| !v.is_empty())
            {
                badges.push(format!("{} {}", icons::LOCK, crate::tr!("已记住凭证")));
            }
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

            let mut info = div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_base()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(foreground(cx))
                                .truncate()
                                .child(host.name.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded_full()
                                .bg(chip_background(cx))
                                .text_color(muted(cx))
                                .child(format!("{} {}", icons::FOLDER, group)),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_color(muted(cx))
                        .truncate()
                        .child(address),
                );
            if !badges.is_empty() {
                let mut badges_row = div().flex().items_center().flex_wrap().gap(px(5.0));
                for badge in badges {
                    badges_row = badges_row.child(
                        div()
                            .text_xs()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded_sm()
                            .bg(accent(cx).alpha(0.10))
                            .text_color(accent(cx))
                            .child(badge),
                    );
                }
                info = info.child(badges_row);
            }

            let row = div()
                .id(gpui::ElementId::Name(format!("host-{id}").into()))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .px(px(16.0))
                .py(px(13.0))
                .mt(px(10.0))
                .rounded(px(12.0))
                .border_1()
                .border_l(px(3.0))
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
                        .gap(px(12.0))
                        .min_w_0()
                        .child(
                            div()
                                .w(px(40.0))
                                .h(px(40.0))
                                .rounded(px(11.0))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(theme::avatar_gradient(cx))
                                .border_1()
                                .border_color(accent(cx).alpha(0.28))
                                .text_color(foreground(cx))
                                .text_base()
                                .font_weight(gpui::FontWeight::BOLD)
                                .child(initial),
                        )
                        .child(info),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .flex_shrink_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded_full()
                                .bg(chip_background(cx))
                                .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(lat_color))
                                .child(div().text_xs().text_color(lat_color).child(lat_text)),
                        )
                        .child(
                            Button::new(gpui::ElementId::Name(format!("fav-{fav_id}").into()))
                                .ghost()
                                .compact()
                                .label(if host.favorite {
                                    icons::FAVORITES
                                } else {
                                    "☆"
                                })
                                .on_click(move |_, _window, cx| {
                                    let id = fav_id.clone();
                                    super::update_root(&weak_fav, cx, move |view, _window, cx| {
                                        view.model.toggle_favorite(id);
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new(gpui::ElementId::Name(connect_key.into()))
                                .primary()
                                .compact()
                                .label(format!("{} {}", icons::CONNECT, crate::tr!("连接")))
                                .on_click(move |_, _window, cx| {
                                    let host = connect_now.clone();
                                    super::update_root(&weak_connect, cx, move |view, _, cx| {
                                        view.model.begin_connect(host);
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
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(10.0))
                    .py(px(64.0))
                    .text_color(muted(cx))
                    .child(div().text_2xl().child(icons::EMPTY))
                    .child(crate::tr!("没有匹配的主机，双击左侧新增或搜索")),
            );
        }
        // 列表与详情卡片共享同一个滚动容器：避免详情把列表挤出可视区域或遮挡底部状态栏。
        let mut scroll = div()
            .id("gpu-host-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(list);
        if let Some(host) = selected {
            scroll = scroll.child(self.host_detail(host, window, cx));
        }
        col.child(scroll)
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
                format!("{} {}", icons::GLOBE, crate::tr!("主机地址")),
                &host.host,
                foreground(cx),
            ))
            .child(detail_field(
                cx,
                format!("{} {}", icons::CONNECT, crate::tr!("端口 / 用户")),
                &format!("{} / {}", host.port, host.user),
                foreground(cx),
            ))
            .child(detail_field(
                cx,
                format!("{} {}", icons::FOLDER, crate::tr!("分组")),
                &group,
                foreground(cx),
            ))
            .child(detail_field(
                cx,
                format!("{} {}", icons::RADAR, crate::tr!("延迟")),
                &latency_text,
                foreground(cx),
            ))
            .child(detail_field(
                cx,
                format!("{} {}", icons::CLOCK, crate::tr!("最近连接")),
                &format_last_used(host.last_used),
                foreground(cx),
            ))
            .child(detail_field(
                cx,
                format!("{} {}", icons::RADAR, crate::tr!("连接次数")),
                &host.connect_count.to_string(),
                foreground(cx),
            ))
            .child(detail_field(
                cx,
                format!("{} {}", icons::KEY, crate::tr!("证书 / 密钥")),
                &identity_label,
                identity_color,
            ))
            .child(detail_field(
                cx,
                format!("{} {}", icons::LOCK, crate::tr!("已记住凭证")),
                &saved_label,
                foreground(cx),
            ));
        if !host.jump.trim().is_empty() {
            fields = fields.child(detail_field(
                cx,
                format!("{} {}", icons::JUMP, crate::tr!("跳板机")),
                host.jump.trim(),
                foreground(cx),
            ));
        }
        if !host.forwards.is_empty() {
            fields = fields.child(detail_field(
                cx,
                format!("{} {}", icons::FORWARD, crate::tr!("端口转发")),
                &host.describe_forwards(),
                foreground(cx),
            ));
        }
        if !host.extra_args.trim().is_empty() {
            fields = fields.child(detail_field(
                cx,
                format!("{} {}", icons::SETTINGS, crate::tr!("附加参数")),
                host.extra_args.trim(),
                foreground(cx),
            ));
        }
        if !host.note.trim().is_empty() {
            fields = fields.child(detail_field(
                cx,
                format!("{} {}", icons::NOTE, crate::tr!("备注")),
                host.note.trim(),
                muted(cx),
            ));
        }
        fields = fields.child(
            div()
                .pt(px(6.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(div().text_color(muted(cx)).child(format!(
                    "{} {}",
                    icons::TERMINAL,
                    crate::tr!("登录命令")
                )))
                .child(
                    div()
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded_md()
                        .border_1()
                        .border_color(border_color(cx))
                        .bg(cx.theme().colors.tab_bar)
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_color(accent(cx))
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
                            .child(format!("{} {}", icons::HOST, host.name.clone())),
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
                                    .label(format!("{} {}", icons::CONNECT, crate::tr!("连接")))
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
                                    .label(format!("{} {}", icons::COPY, crate::tr!("复制命令")))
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
                                    .label(format!("{} {}", icons::EDIT, crate::tr!("编辑…")))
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
                                    .label(format!("{} {}", icons::DELETE, crate::tr!("删除")))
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

fn detail_field(
    cx: &App,
    label: impl Into<gpui::SharedString>,
    value: &str,
    color: gpui::Hsla,
) -> impl IntoElement {
    div()
        .flex()
        .items_start()
        .gap(px(8.0))
        .py(px(3.0))
        .child(
            div()
                .w(px(124.0))
                .flex_shrink_0()
                .text_color(muted(cx))
                .truncate()
                .child(label.into()),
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
