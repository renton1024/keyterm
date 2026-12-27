//! GPUI 前端左侧树形主机面板（可伸缩、右键菜单、键盘导航）。
use gpui_kit::component::ActiveTheme as _;

use gpui::prelude::*;
use gpui::{Context, Window, div, px};
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    input::Input,
    menu::{ContextMenuExt as _, PopupMenuItem},
};

use crate::model::TreeKey;

use super::{RootView, accent, foreground, icons, motion, muted, surface_hover};

/// 树键盘导航方向。
#[derive(Clone, Copy, Debug)]
pub enum TreeNav {
    Up,
    Down,
    Left,
    Right,
}

/// 侧栏启动 / 折叠切换的弹性展开动画：宽度从 44px 弹到目标宽度并淡入。
fn sidebar_motion<E: gpui::IntoElement + gpui::Styled + 'static>(
    element: E,
    collapsed: bool,
    target_width: f32,
) -> impl gpui::IntoElement + use<E> {
    motion::enter(
        element,
        format!("gpu-sidebar-enter-{collapsed}"),
        0,
        480,
        motion::ease_out_back,
        move |el, t| {
            let width = if collapsed {
                44.0
            } else {
                44.0 + (target_width - 44.0) * t
            };
            el.w(px(width))
                .opacity(t.clamp(0.0, 1.0))
                .ml(px(-22.0 * (1.0 - t)))
        },
    )
}

impl RootView {
    pub fn sidebar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let weak = self.weak.clone();
        let weak_brand = self.weak.clone();
        let weak_add = self.weak.clone();
        let weak_probe = self.weak.clone();
        let collapsed = self.model.sidebar_collapsed;
        let mut col = div()
            .id("gpu-sidebar")
            .w_full()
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
                            .icon(icons::ic(icons::FOLDER))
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
                    .px(px(14.0))
                    .pt(px(14.0))
                    .pb(px(12.0))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(foreground(cx))
                            .child(crate::tr!("主机")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("sidebar-add")
                                    .ghost()
                                    .compact()
                                    .icon(icons::ic(icons::ADD))
                                    .on_click(move |_, _window, cx| {
                                        super::update_root(&weak_add, cx, |view, _window, cx| {
                                            view.model.editor = super::EditorFields::new();
                                            view.model.dialog = super::Dialog::Editor;
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                Button::new("sidebar-refresh")
                                    .ghost()
                                    .compact()
                                    .icon(icons::ic(icons::REFRESH))
                                    .on_click(move |_, _window, cx| {
                                        super::update_root(&weak_probe, cx, |view, _window, cx| {
                                            view.model.latency.probe_all(&view.model.config.hosts);
                                            view.model.last_probe = std::time::Instant::now();
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                Button::new("collapse-sidebar")
                                    .ghost()
                                    .compact()
                                    .icon(icons::ic(gpui_kit::assets::IconName::PanelLeftClose))
                                    .on_click(move |_, _window, cx| {
                                        super::update_root(&weak, cx, |view, _window, cx| {
                                            view.model.sidebar_collapsed = true;
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
            });

        if collapsed {
            let weak_expand = self.weak.clone();
            let weak_add = self.weak.clone();
            return sidebar_motion(
                col.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .child(
                            Button::new("expand-add")
                                .ghost()
                                .compact()
                                .icon(icons::ic(icons::ADD))
                                .on_click(move |_, _window, cx| {
                                    super::update_root(&weak_add, cx, |view, _window, cx| {
                                        view.model.editor = super::EditorFields::new();
                                        view.model.dialog = super::Dialog::Editor;
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("expand-sidebar")
                                .ghost()
                                .compact()
                                .icon(icons::ic(gpui_kit::assets::IconName::PanelLeftOpen))
                                .on_click(move |_, _window, cx| {
                                    super::update_root(&weak_expand, cx, |view, _window, cx| {
                                        view.model.sidebar_collapsed = false;
                                        cx.notify();
                                    });
                                }),
                        ),
                ),
                collapsed,
                self.model.sidebar_width,
            );
        }

        let weak_search = self.weak.clone();
        let search = self.search_input.clone();
        col = col.child(
            div()
                .px(px(12.0))
                .pb(px(10.0))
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

        let weak_tree = self.weak.clone();
        let mut tree = div()
            .id("gpu-tree")
            .flex_1()
            .overflow_hidden()
            .px_2()
            .track_focus(&self.focus_handle)
            .on_key_down(move |event, _window, cx| {
                let key = event.keystroke.key.clone();
                let nav = match key.as_str() {
                    "up" => Some(TreeNav::Up),
                    "down" => Some(TreeNav::Down),
                    "left" => Some(TreeNav::Left),
                    "right" => Some(TreeNav::Right),
                    _ => None,
                };
                if let Some(nav) = nav {
                    super::update_root(&weak_tree, cx, move |view, _, cx| {
                        if view.model.navigate_tree(nav) {
                            cx.notify();
                        }
                    });
                }
            });
        for (index, (key, label, depth)) in self.tree_rows().into_iter().enumerate() {
            tree = tree.child(self.tree_row(key, label, depth, window, cx, index));
        }
        sidebar_motion(col.child(tree), collapsed, self.model.sidebar_width)
    }

    fn tree_rows(&self) -> Vec<(TreeKey, String, usize)> {
        self.model.tree_rows()
    }

    fn tree_row(
        &self,
        key: TreeKey,
        label: String,
        depth: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
        index: usize,
    ) -> impl IntoElement {
        let motion_id = format!("tree-motion-{key:?}");
        let weak = self.weak.clone();
        let weak_clip = self.weak.clone();
        let weak_ctx = self.weak.clone();
        let selected = self.model.tree_selected.as_ref() == Some(&key);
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
        let latency_color = match latency {
            Some(ms) if ms == u128::MAX || ms >= 250 => Some(super::danger(cx)),
            _ => None,
        };

        let click_key = key.clone();
        let is_section = matches!(
            key,
            TreeKey::All | TreeKey::Favorites | TreeKey::Recent | TreeKey::Groups
        );
        let icon = tree_icon(&key);
        let mut row = div()
            .id(gpui::ElementId::Name(format!("tree-{:?}", key).into()))
            .flex()
            .items_center()
            .justify_between()
            .pl(px(6.0 + depth as f32 * 14.0))
            .pr(px(8.0))
            .py(px(if is_section { 7.0 } else { 5.0 }))
            .mt(px(if is_section { 8.0 } else { 2.0 }))
            .rounded_md()
            .border_l_2()
            .border_color(if selected {
                accent(cx)
            } else {
                gpui::hsla(0.0, 0.0, 0.0, 0.0)
            })
            .text_sm()
            .cursor_pointer()
            .on_click(move |event, _window, cx| {
                let key = click_key.clone();
                let native = event.click_count();
                super::update_root(&weak, cx, move |view, window, cx| {
                    window.focus(&view.focus_handle, cx);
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
                    .gap(px(5.0))
                    .min_w_0()
                    .child(if expandable {
                        gpui::div()
                            .text_xs()
                            .text_color(muted(cx))
                            .child(if expanded { "▾" } else { "▸" })
                    } else {
                        gpui::div()
                    })
                    .child(icons::icon(icon, cx))
                    .child(
                        gpui::div()
                            .truncate()
                            .text_color(if is_section && !selected {
                                muted(cx)
                            } else {
                                foreground(cx)
                            })
                            .child(label.clone()),
                    ),
            );

        if !latency_label.is_empty() {
            row = row.child(
                gpui::div()
                    .text_xs()
                    .text_color(latency_color.unwrap_or_else(|| muted(cx)))
                    .child(latency_label),
            );
        }

        let row = if selected {
            row.bg(cx.theme().colors.sidebar_accent)
                .text_color(cx.theme().colors.sidebar_accent_foreground)
        } else {
            row.text_color(cx.theme().colors.sidebar_foreground)
                .hover(|d| d.bg(surface_hover(cx)))
        };

        let ctx_key = key.clone();
        let ctx_host = match &key {
            TreeKey::Host(id) => self
                .model
                .config
                .hosts
                .iter()
                .find(|h| &h.id == id)
                .cloned(),
            _ => None,
        };
        let group_name = match &key {
            TreeKey::Group(g) => Some(g.clone()),
            _ => None,
        };
        let timeout_secs = self.model.settings.connect_timeout;
        let row = row.context_menu(move |menu, _window, _cx| {
            let key = ctx_key.clone();
            let host = ctx_host.clone();
            let group = group_name.clone();
            let w_connect = weak_ctx.clone();
            let w_copy = weak_clip.clone();
            let w_fav = weak_ctx.clone();
            let w_edit = weak_ctx.clone();
            let w_del = weak_ctx.clone();
            let w_add = weak_ctx.clone();
            let w_probe = weak_ctx.clone();
            let mut menu = menu;
            match &key {
                TreeKey::Host(id) => {
                    if let Some(host) = host.clone() {
                        let connect_host = host.clone();
                        menu = menu.item(
                            PopupMenuItem::new(crate::tr!("连接"))
                                .icon(icons::ic(icons::CONNECT))
                                .on_click(move |_, _window, cx| {
                                    let w = w_connect.clone();
                                    let host = connect_host.clone();
                                    super::update_root(&w, cx, move |view, _, cx| {
                                        view.model.begin_connect(host);
                                        cx.notify();
                                    });
                                }),
                        );
                        let cmd = host.display_command(timeout_secs);
                        let weak_cmd = w_copy.clone();
                        menu = menu.item(
                            PopupMenuItem::new(crate::tr!("复制 ssh 命令"))
                                .icon(icons::ic(icons::COPY))
                                .on_click(move |_, _window, cx| {
                                    let cmd = cmd.clone();
                                    let w = weak_cmd.clone();
                                    super::update_root(&w, cx, move |view, _, cx| {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(cmd));
                                        view.model.toast(super::Notice::ok(crate::tr!(
                                            "已复制 ssh 命令到剪贴板"
                                        )));
                                        cx.notify();
                                    });
                                }),
                        );
                        menu = menu.separator();
                        let fav_label = if host.favorite {
                            crate::tr!("取消收藏")
                        } else {
                            crate::tr!("收藏主机")
                        };
                        let fav_id = id.clone();
                        menu = menu.item(
                            PopupMenuItem::new(fav_label)
                                .icon(icons::ic(icons::FAVORITES))
                                .on_click(move |_, _window, cx| {
                                    let id = fav_id.clone();
                                    let w = w_fav.clone();
                                    super::update_root(&w, cx, move |view, _, cx| {
                                        view.model.toggle_favorite(id);
                                        cx.notify();
                                    });
                                }),
                        );
                        let edit_host = host.clone();
                        menu = menu.item(
                            PopupMenuItem::new(crate::tr!("编辑…"))
                                .icon(icons::ic(icons::EDIT))
                                .on_click(move |_, _window, cx| {
                                    let host = edit_host.clone();
                                    let w = w_edit.clone();
                                    super::update_root(&w, cx, move |view, _, cx| {
                                        view.model.editor = super::EditorFields::from_host(&host);
                                        view.model.dialog = super::Dialog::Editor;
                                        cx.notify();
                                    });
                                }),
                        );
                        let del_id = id.clone();
                        menu = menu.item(
                            PopupMenuItem::new(crate::tr!("删除"))
                                .icon(icons::ic(icons::DELETE))
                                .danger()
                                .on_click(move |_, _window, cx| {
                                    let id = del_id.clone();
                                    let w = w_del.clone();
                                    super::update_root(&w, cx, move |view, _, cx| {
                                        view.model.dialog = super::Dialog::Delete(id);
                                        cx.notify();
                                    });
                                }),
                        );
                    }
                }
                TreeKey::Group(_) | TreeKey::Ungrouped => {
                    let group = group.unwrap_or_default();
                    menu = menu.item(
                        PopupMenuItem::new(crate::tr!("新增主机到此分组…"))
                            .icon(icons::ic(icons::ADD))
                            .on_click(move |_, _window, cx| {
                                let group = group.clone();
                                let w = w_add.clone();
                                super::update_root(&w, cx, move |view, _, cx| {
                                    view.model.editor = super::EditorFields {
                                        group,
                                        ..super::EditorFields::new()
                                    };
                                    view.model.dialog = super::Dialog::Editor;
                                    cx.notify();
                                });
                            }),
                    );
                }
                _ => {
                    menu = menu.item(
                        PopupMenuItem::new(crate::tr!("新增主机…"))
                            .icon(icons::ic(icons::ADD))
                            .on_click(move |_, _window, cx| {
                                let w = w_add.clone();
                                super::update_root(&w, cx, move |view, _, cx| {
                                    view.model.editor = super::EditorFields::new();
                                    view.model.dialog = super::Dialog::Editor;
                                    cx.notify();
                                });
                            }),
                    );
                }
            }
            menu.item(
                PopupMenuItem::new(crate::tr!("刷新延迟"))
                    .icon(icons::ic(icons::REFRESH))
                    .on_click(move |_, _window, cx| {
                        let w = w_probe.clone();
                        super::update_root(&w, cx, move |view, _, cx| {
                            view.model.latency.probe_all(&view.model.config.hosts);
                            view.model.last_probe = std::time::Instant::now();
                            cx.notify();
                        });
                    }),
            )
        });
        motion::slide_in_left(row, motion_id, (index as u64 * 30).min(240), 16.0, 380)
    }
}

impl super::Model {
    /// 当前展开状态下的树行顺序（与侧栏渲染完全共用）。
    pub fn tree_rows(&self) -> Vec<(TreeKey, String, usize)> {
        let mut rows = vec![
            (
                TreeKey::All,
                format!("{} · {}", crate::tr!("全部主机"), self.config.hosts.len()),
                0,
            ),
            (
                TreeKey::Favorites,
                format!("{} · {}", crate::tr!("收藏主机"), self.favorite_count()),
                0,
            ),
            (
                TreeKey::Recent,
                format!("{} · {}", crate::tr!("最近连接"), self.recent_count()),
                0,
            ),
        ];
        let expanded = &self.tree_expanded;
        let groups = self.groups();
        if expanded.contains(&TreeKey::Groups) {
            rows.push((TreeKey::Groups, crate::tr!("分组").to_string(), 0));
            for g in &groups {
                let key = TreeKey::Group(g.clone());
                let count = self.config.hosts.iter().filter(|h| h.group == *g).count();
                let label = format!("{g} · {count}");
                if expanded.contains(&key) {
                    rows.push((key.clone(), label, 1));
                    for host in self.config.hosts.iter().filter(|h| h.group == *g) {
                        rows.push((TreeKey::Host(host.id.clone()), host.name.clone(), 2));
                    }
                } else {
                    rows.push((key, label, 1));
                }
            }
            let ungrouped = self
                .config
                .hosts
                .iter()
                .filter(|h| h.group.trim().is_empty())
                .count();
            let label = format!("{} · {ungrouped}", crate::tr!("未分组"));
            rows.push((TreeKey::Ungrouped, label, 1));
            if expanded.contains(&TreeKey::Ungrouped) {
                for host in self
                    .config
                    .hosts
                    .iter()
                    .filter(|h| h.group.trim().is_empty())
                {
                    rows.push((TreeKey::Host(host.id.clone()), host.name.clone(), 2));
                }
            }
        } else {
            rows.push((TreeKey::Groups, crate::tr!("分组").to_string(), 0));
        }
        rows
    }

    /// 方向键在主机树中移动、展开与折叠；返回是否需要重绘。
    pub fn navigate_tree(&mut self, dir: TreeNav) -> bool {
        let rows = self.tree_rows();
        if rows.is_empty() {
            return false;
        }
        let current = self
            .tree_selected
            .as_ref()
            .and_then(|sel| rows.iter().position(|(key, _, _)| key == sel));
        let Some(idx) = current else {
            if matches!(dir, TreeNav::Down | TreeNav::Right) {
                self.tree_selected = Some(rows[0].0.clone());
                return true;
            }
            return false;
        };
        let (key, _, depth) = &rows[idx];
        let expandable = matches!(
            key,
            TreeKey::Groups | TreeKey::Group(_) | TreeKey::Ungrouped
        );
        match dir {
            TreeNav::Up => {
                if idx > 0 {
                    self.tree_selected = Some(rows[idx - 1].0.clone());
                    return true;
                }
            }
            TreeNav::Down => {
                if idx + 1 < rows.len() {
                    self.tree_selected = Some(rows[idx + 1].0.clone());
                    return true;
                }
            }
            TreeNav::Right => {
                if expandable {
                    if self.tree_expanded.insert(key.clone()) {
                        return true;
                    }
                    if idx + 1 < rows.len() && rows[idx + 1].2 > *depth {
                        self.tree_selected = Some(rows[idx + 1].0.clone());
                        return true;
                    }
                }
            }
            TreeNav::Left => {
                if expandable && self.tree_expanded.remove(key) {
                    return true;
                }
                if *depth > 0 {
                    for back in (0..idx).rev() {
                        if rows[back].2 < *depth {
                            self.tree_selected = Some(rows[back].0.clone());
                            return true;
                        }
                    }
                } else if *key != TreeKey::All {
                    self.tree_selected = Some(TreeKey::All);
                    return true;
                }
            }
        }
        false
    }
}

/// 每个树节点对应的单色线性图标。
fn tree_icon(key: &TreeKey) -> gpui_kit::assets::IconName {
    match key {
        TreeKey::All => icons::ALL_HOSTS,
        TreeKey::Favorites => icons::FAVORITES,
        TreeKey::Recent => icons::RECENT,
        TreeKey::Groups => icons::GROUPS,
        TreeKey::Group(_) => icons::GROUP,
        TreeKey::Ungrouped => icons::UNGROUPED,
        TreeKey::Host(_) => icons::HOST,
    }
}
