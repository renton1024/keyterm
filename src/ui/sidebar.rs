//! 左侧可伸缩树形主机面板：全部主机 / 收藏主机 / 分组 / 最近连接主机。

use std::collections::BTreeSet;

use cpui::{IconName, Key, Shortcut, TreeUi, Ui};

use crate::latency::{Latency, LatencyMap};
use crate::model::Host;

use super::{Action, TreeKey};

/// 树形面板的交互状态，由应用层持有。
pub struct SidebarState<'a> {
    pub query: &'a mut String,
    pub selected: &'a mut Option<TreeKey>,
    pub expanded: &'a mut BTreeSet<TreeKey>,
}

/// 渲染左侧树形主机列表；双击主机或回车提交连接，右键提供快捷操作。
pub fn show(
    ui: &mut Ui<'_>,
    hosts: &[Host],
    state: &mut SidebarState<'_>,
    latencies: &LatencyMap,
    timeout_secs: u64,
    probing: bool,
) -> Action {
    let mut action = Action::None;
    let q = state.query.trim().to_lowercase();
    let searching = !q.is_empty();

    let filtered: Vec<&Host> = hosts
        .iter()
        .filter(|h| {
            q.is_empty()
                || h.name.to_lowercase().contains(&q)
                || h.host.to_lowercase().contains(&q)
                || h.user.to_lowercase().contains(&q)
                || h.identity.to_lowercase().contains(&q)
                || h.group.to_lowercase().contains(&q)
                || h.jump.to_lowercase().contains(&q)
                || h.note.to_lowercase().contains(&q)
        })
        .collect();

    let mut groups: Vec<&str> = Vec::new();
    for host in &filtered {
        let group = host.group.trim();
        if !group.is_empty() && !groups.contains(&group) {
            groups.push(group);
        }
    }
    groups.sort_unstable();

    let mut effective_expanded = BTreeSet::new();
    if searching {
        effective_expanded.insert(TreeKey::All);
        effective_expanded.insert(TreeKey::Favorites);
        effective_expanded.insert(TreeKey::Groups);
        effective_expanded.insert(TreeKey::Recent);
        effective_expanded.insert(TreeKey::Ungrouped);
        for group in &groups {
            effective_expanded.insert(TreeKey::Group((*group).to_string()));
        }
    }
    let expanded = if searching {
        &mut effective_expanded
    } else {
        &mut *state.expanded
    };

    ui.column()
        .w_fill()
        .h_fill()
        .px(10)
        .py(12)
        .gap(8)
        .children(|ui| {
            ui.row()
                .w_fill()
                .items_center()
                .gap(2)
                .px(4)
                .children(|ui| {
                    ui.text(tr!("主机列表")).font_semibold().text_size(12);
                    ui.spacer();
                    if ui
                        .button("")
                        .icon(IconName::Plus)
                        .icon_only()
                        .ghost()
                        .tooltip(tr!("新增主机（⌘N）"))
                        .clicked()
                    {
                        action = Action::BeginAdd;
                    }
                    if ui
                        .button("")
                        .icon(IconName::Refresh)
                        .icon_only()
                        .ghost()
                        .tooltip(if probing {
                            tr!("正在探测延迟…")
                        } else {
                            tr!("重新探测连接延迟（⌘R）")
                        })
                        .clicked()
                    {
                        action = Action::RefreshLatency;
                    }
                    if ui
                        .button("")
                        .icon(IconName::SidebarCollapsed)
                        .icon_only()
                        .ghost()
                        .tooltip(tr!("收起主机面板"))
                        .clicked()
                    {
                        action = Action::ToggleSidebar;
                    }
                });

            let search = ui
                .text_input(state.query)
                .icon(IconName::Search)
                .placeholder(tr!("搜索主机…（⌘F）"))
                .clearable()
                .w_fill()
                .response();
            if ui.shortcut_pressed(Shortcut::command('f')) {
                ui.focus(&search);
            }

            ui.separator();

            ui.scroll().w_fill().h_fill().children(|ui| {
                ui.tree(state.selected).expanded(expanded).children(|tree| {
                    let all = sorted_by_favorite(&filtered);
                    let all_count = all.len();
                    let resp = tree
                        .item(TreeKey::All, tfn!("全部主机   {all_count}", all_count => all_count))
                        .icon(IconName::Server)
                        .children(|tree| {
                            for host in all {
                                host_item(tree, host, latencies, timeout_secs, &mut action);
                            }
                        });
                    tree.ui().context_menu(&resp).children(|ui| {
                        if ui.menu_item(tr!("新增主机…")).icon(IconName::Plus).clicked() {
                            action = Action::BeginAdd;
                        }
                        if ui.menu_item(tr!("刷新延迟")).icon(IconName::Refresh).clicked() {
                            action = Action::RefreshLatency;
                        }
                    });

                    let favorites: Vec<&Host> =
                        filtered.iter().copied().filter(|h| h.favorite).collect();
                    let favorites_count = favorites.len();
                    let resp = tree
                        .item(TreeKey::Favorites, tfn!("收藏主机   {favorites_count}", favorites_count => favorites_count))
                        .icon(IconName::Star)
                        .children(|tree| {
                            for host in favorites {
                                host_item(tree, host, latencies, timeout_secs, &mut action);
                            }
                        });
                    tree.ui().context_menu(&resp).children(|ui| {
                        if ui.menu_item(tr!("刷新延迟")).icon(IconName::Refresh).clicked() {
                            action = Action::RefreshLatency;
                        }
                    });

                    let ungrouped_count = filtered
                        .iter()
                        .filter(|h| h.group.trim().is_empty())
                        .count();
                    let group_children = groups.len() + usize::from(ungrouped_count > 0);
                    let resp = tree
                        .item(TreeKey::Groups, tfn!("分组   {group_children}", group_children => group_children))
                        .icon(IconName::Folders)
                        .children(|tree| {
                            for group in &groups {
                                let members: Vec<&Host> = filtered
                                    .iter()
                                    .copied()
                                    .filter(|h| h.group.trim() == *group)
                                    .collect();
                                let label = format!("{group}   {}", members.len());
                                let resp = tree
                                    .item(TreeKey::Group((*group).to_string()), label)
                                    .icon(IconName::Tag)
                                    .children(|tree| {
                                        for host in members {
                                            host_item(
                                                tree,
                                                host,
                                                latencies,
                                                timeout_secs,
                                                &mut action,
                                            );
                                        }
                                    });
                                tree.ui().context_menu(&resp).children(|ui| {
                                    if ui
                                        .menu_item(tr!("新增主机到此分组…"))
                                        .icon(IconName::Plus)
                                        .clicked()
                                    {
                                        action = Action::BeginAddInGroup((*group).to_string());
                                    }
                                });
                            }
                            let ungrouped: Vec<&Host> = filtered
                                .iter()
                                .copied()
                                .filter(|h| h.group.trim().is_empty())
                                .collect();
                            if ungrouped_count > 0 {
                                tree.item(
                                    TreeKey::Ungrouped,
                                    tf!("未分组   {}", ungrouped.len()),
                                )
                                .icon(IconName::Layers)
                                .children(|tree| {
                                    for host in ungrouped {
                                        host_item(tree, host, latencies, timeout_secs, &mut action);
                                    }
                                });
                            }
                        });
                    tree.ui().context_menu(&resp).children(|ui| {
                        if ui.menu_item(tr!("新增主机…")).icon(IconName::Plus).clicked() {
                            action = Action::BeginAdd;
                        }
                    });

                    let mut recent: Vec<&Host> = filtered
                        .iter()
                        .copied()
                        .filter(|h| h.last_used > 0)
                        .collect();
                    recent.sort_by_key(|h| std::cmp::Reverse(h.last_used));
                    let resp = tree
                        .item(TreeKey::Recent, tf!("最近连接主机   {}", recent.len()))
                        .icon(IconName::History)
                        .children(|tree| {
                            for host in recent {
                                host_item(tree, host, latencies, timeout_secs, &mut action);
                            }
                        });
                    tree.ui().context_menu(&resp).children(|ui| {
                        if ui.menu_item(tr!("刷新延迟")).icon(IconName::Refresh).clicked() {
                            action = Action::RefreshLatency;
                        }
                    });
                });
            });
        });

    action
}

fn sorted_by_favorite<'a>(hosts: &[&'a Host]) -> Vec<&'a Host> {
    let mut out = hosts.to_vec();
    out.sort_by_key(|h| std::cmp::Reverse(h.favorite));
    out
}

fn host_item<'t, 'a>(
    tree: &mut TreeUi<'t, 'a, TreeKey>,
    host: &Host,
    latencies: &LatencyMap,
    timeout_secs: u64,
    action: &mut Action,
) {
    let label = host_label(host, latencies);
    let icon = if host.favorite {
        IconName::Star
    } else {
        IconName::Server
    };
    let resp = tree
        .item(TreeKey::Host(host.id.clone()), label)
        .icon(icon)
        .show();
    if resp.submitted() {
        *action = Action::Connect(host.clone());
    }
    tree.ui().context_menu(&resp).children(|ui| {
        host_context_menu(ui, host, timeout_secs, action);
    });
}

fn host_label(host: &Host, latencies: &LatencyMap) -> String {
    let latency = match latencies.get(&host.id) {
        Some(Latency::Ok(ms)) => format!("{ms}ms"),
        Some(Latency::Unreachable) => tr!("不可达").to_string(),
        _ => "…".to_string(),
    };
    format!("{}  ·  {}", host.name, latency)
}

fn host_context_menu(ui: &mut Ui<'_>, host: &Host, timeout_secs: u64, action: &mut Action) {
    if ui
        .menu_item(tr!("连接"))
        .icon(IconName::Terminal)
        .description(host.display_command(timeout_secs))
        .clicked()
    {
        *action = Action::Connect(host.clone());
    }
    if ui
        .menu_item(tr!("复制 ssh 命令"))
        .icon(IconName::Copy)
        .shortcut(Shortcut::command('c'))
        .clicked()
    {
        *action = Action::CopyCommand(host.clone());
    }
    ui.menu_separator();
    if ui
        .menu_item(if host.favorite {
            tr!("取消收藏")
        } else {
            tr!("收藏主机")
        })
        .icon(IconName::Star)
        .clicked()
    {
        *action = Action::ToggleFavorite(host.id.clone());
    }
    if ui
        .menu_item(tr!("编辑…"))
        .icon(IconName::Edit)
        .shortcut(Shortcut::command('e'))
        .clicked()
    {
        *action = Action::BeginEdit(host.clone());
    }
    ui.menu_separator();
    if ui
        .menu_item(tr!("删除"))
        .icon(IconName::Trash)
        .shortcut(Shortcut::command(Key::Delete))
        .danger()
        .clicked()
    {
        *action = Action::Delete(host.id.clone());
    }
}
