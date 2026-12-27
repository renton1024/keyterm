//! GPUI 前端左侧树形主机面板。
use gpui_kit::component::ActiveTheme as _;

use gpui::prelude::*;
use gpui::{Context, Window, div, px};
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    input::Input,
};

use crate::model::TreeKey;

use super::{RootView, accent, foreground, muted, surface_hover, warning};

impl RootView {
    pub fn sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = self.weak.clone();
        let weak_brand = self.weak.clone();
        let collapsed = self.model.sidebar_collapsed;
        let width = if collapsed {
            px(44.0)
        } else {
            px(self.model.sidebar_width)
        };
        let mut col = div()
            .id("gpu-sidebar")
            .w(width)
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(cx.theme().colors.sidebar_border)
            .bg(cx.theme().colors.sidebar)
            .child(if collapsed {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .px_2()
                    .pt_4()
                    .pb_3()
                    .child(
                        Button::new("collapse-sidebar")
                            .ghost()
                            .compact()
                            .label("»")
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_brand, cx, |view, _window, cx| {
                                    view.model.sidebar_collapsed = false;
                                    cx.notify();
                                });
                            }),
                    )
            } else {
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_4()
                    .pt_4()
                    .pb_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .rounded_md()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(accent(cx))
                                    .text_color(cx.theme().colors.accent_foreground)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child("K"),
                            )
                            .child(
                                gpui::div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(foreground(cx))
                                    .child("Keyterm"),
                            ),
                    )
                    .child(
                        Button::new("collapse-sidebar")
                            .ghost()
                            .compact()
                            .label("«")
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak, cx, |view, _window, cx| {
                                    view.model.sidebar_collapsed = true;
                                    cx.notify();
                                });
                            }),
                    )
            });

        if collapsed {
            let weak_expand = self.weak.clone();
            return col.child(
                div().flex().flex_col().items_center().gap_2().px_2().child(
                    Button::new("expand-add")
                        .ghost()
                        .label("+")
                        .on_click(move |_, _window, cx| {
                            super::update_root(&weak_expand, cx, |view, _window, cx| {
                                view.model.editor = super::EditorFields::new();
                                view.model.dialog = super::Dialog::Editor;
                                cx.notify();
                            });
                        }),
                ),
            );
        }

        let weak_search = self.weak.clone();
        let search = self.search_input.clone();
        col = col.child(
            div()
                .px_3()
                .pb_2()
                .child(Input::new(&search).cleanable(true))
                .on_key_down(move |event, _window, cx| {
                    if event.keystroke.key == "escape" {
                        super::update_root(&weak_search, cx, |view, window, cx| {
                            view.search_input
                                .update(cx, |i, cx| i.set_value("", window, cx));
                            view.model.query.clear();
                            cx.notify();
                        });
                    }
                }),
        );

        // 搜索框内容变化同步到模型。
        let query = self.search_input.read(cx).value().to_string();
        if self.model.query != query {
            self.model.query = query;
        }

        let weak_add = self.weak.clone();
        col = col.child(
            div().px_3().pb_2().child(
                Button::new("add-host")
                    .primary()
                    .w_full()
                    .label(crate::tr!("新增主机"))
                    .on_click(move |_, _window, cx| {
                        super::update_root(&weak_add, cx, |view, _window, cx| {
                            view.model.editor = super::EditorFields::new();
                            view.model.dialog = super::Dialog::Editor;
                            cx.notify();
                        });
                    }),
            ),
        );

        let mut tree = div().id("gpu-tree").flex_1().overflow_hidden().px_2();
        for (key, label, depth) in self.tree_rows() {
            tree = tree.child(self.tree_row(key, label, depth, window, cx));
        }
        col.child(tree)
    }

    fn tree_rows(&self) -> Vec<(TreeKey, String, usize)> {
        let mut rows = vec![
            (
                TreeKey::All,
                format!(
                    "{}  · {}",
                    crate::tr!("全部主机"),
                    self.model.config.hosts.len()
                ),
                0,
            ),
            (
                TreeKey::Favorites,
                format!(
                    "{}  · {}",
                    crate::tr!("收藏主机"),
                    self.model.favorite_count()
                ),
                0,
            ),
            (TreeKey::Recent, crate::tr!("最近连接").to_string(), 0),
        ];
        let expanded = &self.model.tree_expanded;
        let groups = self.model.groups();
        if expanded.contains(&TreeKey::Groups) {
            rows.push((TreeKey::Groups, crate::tr!("分组").to_string(), 0));
            for g in &groups {
                let key = TreeKey::Group(g.clone());
                let count = self
                    .model
                    .config
                    .hosts
                    .iter()
                    .filter(|h| h.group == *g)
                    .count();
                if expanded.contains(&key) {
                    rows.push((TreeKey::Group(g.clone()), format!("{g} · {count}"), 1));
                    for host in self.model.config.hosts.iter().filter(|h| h.group == *g) {
                        rows.push((TreeKey::Host(host.id.clone()), host.name.clone(), 2));
                    }
                } else {
                    rows.push((key, format!("{g} · {count}"), 1));
                }
            }
            let ungrouped = self
                .model
                .config
                .hosts
                .iter()
                .filter(|h| h.group.trim().is_empty())
                .count();
            if expanded.contains(&TreeKey::Ungrouped) {
                rows.push((
                    TreeKey::Ungrouped,
                    format!("{} · {ungrouped}", crate::tr!("未分组")),
                    1,
                ));
                for host in self
                    .model
                    .config
                    .hosts
                    .iter()
                    .filter(|h| h.group.trim().is_empty())
                {
                    rows.push((TreeKey::Host(host.id.clone()), host.name.clone(), 2));
                }
            } else {
                rows.push((
                    TreeKey::Ungrouped,
                    format!("{} · {ungrouped}", crate::tr!("未分组")),
                    1,
                ));
            }
        } else {
            rows.push((TreeKey::Groups, crate::tr!("分组").to_string(), 0));
        }
        rows
    }

    fn tree_row(
        &self,
        key: TreeKey,
        label: String,
        depth: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = self.weak.clone();
        let selected = self.model.tree_selected.as_ref() == Some(&key);
        let is_host = matches!(key, TreeKey::Host(_));
        let expandable = matches!(
            key,
            TreeKey::Groups | TreeKey::Group(_) | TreeKey::Ungrouped
        );
        let expanded = self.model.tree_expanded.contains(&key);
        let latency = match &key {
            TreeKey::Host(id) => match self.model.latency.snapshot().get(id) {
                Some(crate::latency::Latency::Ok(ms)) => Some(*ms / 1_000_000),
                Some(crate::latency::Latency::Unreachable) => Some(u128::MAX),
                _ => None,
            },
            _ => None,
        };
        let latency_label = match latency {
            Some(ms) if ms == u128::MAX => "—".to_string(),
            Some(ms) => format!("{ms}ms"),
            None => String::new(),
        };
        let dot_color = match latency {
            Some(ms) if ms < 80 => Some(super::success(cx)),
            Some(ms) if ms < 250 => Some(warning(cx)),
            Some(_) => Some(super::danger(cx)),
            None => None,
        };

        let mut row = div()
            .id(gpui::ElementId::Name(format!("tree-{:?}", key).into()))
            .flex()
            .items_center()
            .justify_between()
            .pl(px(6.0 + depth as f32 * 14.0))
            .pr_2()
            .py_1()
            .rounded_md()
            .text_sm()
            .cursor_pointer()
            .on_click(move |event, _window, cx| {
                let key = key.clone();
                let native = event.click_count();
                super::update_root(&weak, cx, move |view, _window, cx| {
                    if expandable {
                        if !view.model.tree_expanded.insert(key.clone()) {
                            view.model.tree_expanded.remove(&key);
                        }
                    } else {
                        let double = super::is_double_click(
                            &mut view.last_host_click,
                            format!("tree:{key:?}"),
                            native,
                        );
                        view.model.tree_selected = Some(key.clone());
                        if let TreeKey::Host(id) = &key
                            && double
                            && let Some(host) = view
                                .model
                                .config
                                .hosts
                                .iter()
                                .find(|h| &h.id == id)
                                .cloned()
                        {
                            view.model.begin_connect(host);
                        }
                    }
                    cx.notify();
                });
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(if expandable {
                        gpui::div().child(if expanded { "▾" } else { "▸" })
                    } else if is_host {
                        gpui::div().child("·")
                    } else {
                        gpui::div()
                    })
                    .child(label.clone()),
            );

        if let Some(color) = dot_color {
            row = row.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(color))
                    .child(
                        gpui::div()
                            .text_xs()
                            .text_color(muted(cx))
                            .child(latency_label),
                    ),
            );
        } else if selected {
            row = row.child(gpui::div().text_xs().text_color(accent(cx)).child("●"));
        }

        if selected {
            row.bg(cx.theme().colors.sidebar_accent)
                .text_color(cx.theme().colors.sidebar_accent_foreground)
        } else {
            row.text_color(cx.theme().colors.sidebar_foreground)
                .hover(|d| d.bg(surface_hover(cx)))
        }
    }
}
