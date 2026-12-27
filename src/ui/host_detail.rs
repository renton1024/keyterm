//! 右侧主机详情 / 欢迎页：选中树节点时展示完整连接信息，未选中时展示概览。

use cpui::{IconName, Ui};

use crate::latency::{Latency, LatencyMap};
use crate::model::{Host, IdentityStatus, format_last_used};

use super::Action;

pub fn show(
    ui: &mut Ui<'_>,
    host: Option<&Host>,
    latencies: &LatencyMap,
    total_count: usize,
    favorite_count: usize,
    group_count: usize,
    timeout_secs: u64,
) -> Action {
    let mut action = Action::None;

    ui.column().fill().px(28).py(20).gap(14).children(|ui| {
        let Some(host) = host else {
            ui.empty(tr!("选择一台主机开始连接"))
                .icon(IconName::Terminal)
                .description(tr!(
                    "双击左侧主机树中的任意主机，即可打开内嵌终端并自动登录"
                ))
                .children(|ui| {
                    if ui
                        .button(tr!("新增主机"))
                        .icon(IconName::Plus)
                        .primary()
                        .clicked()
                    {
                        action = Action::BeginAdd;
                    }
                });
            ui.spacer();
            ui.row().w_fill().gap(10).children(|ui| {
                stat_card(ui, tr!("全部主机"), total_count);
                stat_card(ui, tr!("收藏主机"), favorite_count);
                stat_card(ui, tr!("分组"), group_count);
            });
            return;
        };

        ui.scroll().w_fill().h_fill().children(|ui| {
            ui.column().w_fill().gap(14).children(|ui| {
                // 标题与主要操作
                let accent = ui.theme().accent;
                ui.row().w_fill().items_center().gap(10).children(|ui| {
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.icon(if host.favorite {
                            IconName::Star
                        } else {
                            IconName::Server
                        })
                        .size(18)
                        .text_color(accent);
                        ui.column().gap(2).children(|ui| {
                            ui.text(&host.name)
                                .font_semibold()
                                .text_size(18)
                                .tooltip(host.summary());
                            ui.text(format_args!("{}@{}:{}", host.user, host.host, host.port))
                                .mono()
                                .text_sm()
                                .muted();
                        });
                    });
                    ui.spacer();
                    if ui
                        .button(tr!("复制命令"))
                        .icon(IconName::Copy)
                        .ghost()
                        .tooltip(tr!("复制完整 ssh 命令（⌘C）"))
                        .clicked()
                    {
                        action = Action::CopyCommand(host.clone());
                    }
                    if ui
                        .button(tr!("连接"))
                        .icon(IconName::Terminal)
                        .primary()
                        .tooltip(tr!("立即连接到该主机"))
                        .clicked()
                    {
                        action = Action::Connect(host.clone());
                    }
                });

                ui.separator();

                // 连接信息卡片
                let t = ui.theme();
                ui.column()
                    .w_fill()
                    .px(16)
                    .py(14)
                    .gap(10)
                    .rounded(12)
                    .bg(t.surface)
                    .bordered()
                    .children(|ui| {
                        field(ui, tr!("主机地址"), &host.host, true);
                        field(ui, tr!("端口"), &host.port.to_string(), true);
                        field(ui, tr!("用户名"), &host.user, true);
                        field(
                            ui,
                            tr!("分组"),
                            if host.group.trim().is_empty() {
                                tr!("未分组")
                            } else {
                                host.group.trim()
                            },
                            false,
                        );
                        field(ui, tr!("延迟"), &latency_label(host, latencies), false);
                        field(
                            ui,
                            tr!("最近连接"),
                            &format_last_used(host.last_used),
                            false,
                        );
                        field(ui, tr!("连接次数"), &host.connect_count.to_string(), false);
                        if !host.jump.trim().is_empty() {
                            field(ui, tr!("跳板机"), host.jump.trim(), true);
                        }
                        if !host.forwards.is_empty() {
                            field(ui, tr!("端口转发"), &host.describe_forwards(), true);
                        }
                        if !host.extra_args.trim().is_empty() {
                            field(ui, tr!("附加参数"), host.extra_args.trim(), true);
                        }
                        let identity = host.identity.trim();
                        let key_label = match host.identity_status() {
                            IdentityStatus::Default => tr!("默认密钥").to_string(),
                            IdentityStatus::Ok => identity.to_string(),
                            IdentityStatus::Missing => {
                                tfn!("{identity}（文件不存在）", identity => identity)
                            }
                            IdentityStatus::Insecure => {
                                tfn!("{identity}（权限过宽）", identity => identity)
                            }
                            IdentityStatus::Invalid => {
                                tfn!("{identity}（路径无效）", identity => identity)
                            }
                        };
                        field(ui, tr!("证书 / 密钥"), &key_label, true);
                        let mut saved = Vec::new();
                        if host.password.as_deref().is_some_and(|s| !s.is_empty()) {
                            saved.push(tr!("登录密码"));
                        }
                        if host.passphrase.as_deref().is_some_and(|s| !s.is_empty()) {
                            saved.push(tr!("私钥口令"));
                        }
                        let saved_label = if saved.is_empty() {
                            tr!("未保存").to_string()
                        } else {
                            saved.join("、")
                        };
                        field(ui, tr!("已记住凭证"), &saved_label, false);
                        if !host.note.trim().is_empty() {
                            ui.separator();
                            ui.text(tr!("备注")).text_sm().font_medium().muted();
                            ui.text(host.note.trim()).text_sm();
                        }
                    });

                // 命令预览
                ui.column().w_fill().gap(6).children(|ui| {
                    ui.text(tr!("登录命令")).text_sm().font_medium().muted();
                    ui.column()
                        .w_fill()
                        .px(12)
                        .py(10)
                        .rounded(10)
                        .bg(t.background)
                        .bordered()
                        .children(|ui| {
                            ui.text(host.display_command(timeout_secs))
                                .mono()
                                .text_sm()
                                .truncate();
                        });
                });

                ui.row().w_fill().gap(8).children(|ui| {
                    if ui
                        .button(if host.favorite {
                            tr!("取消收藏")
                        } else {
                            tr!("收藏主机")
                        })
                        .icon(IconName::Star)
                        .ghost()
                        .clicked()
                    {
                        action = Action::ToggleFavorite(host.id.clone());
                    }
                    if ui.button(tr!("编辑…")).icon(IconName::Edit).clicked() {
                        action = Action::BeginEdit(host.clone());
                    }
                    ui.spacer();
                    if ui
                        .button(tr!("删除"))
                        .icon(IconName::Trash)
                        .danger()
                        .ghost()
                        .clicked()
                    {
                        action = Action::Delete(host.id.clone());
                    }
                });
            });
        });
    });

    action
}

fn stat_card(ui: &mut Ui<'_>, label: &str, value: usize) {
    let t = ui.theme();
    ui.column()
        .w_fill()
        .gap(4)
        .px(14)
        .py(12)
        .rounded(12)
        .bg(t.surface)
        .bordered()
        .children(|ui| {
            ui.text(value).text_size(20).font_semibold();
            ui.text(label).text_sm().muted();
        });
}

fn field(ui: &mut Ui<'_>, label: &str, value: &str, mono: bool) {
    ui.row().w_fill().items_center().gap(10).children(|ui| {
        ui.text(label).text_sm().muted().w(86);
        let mut text = ui.text(value).text_sm();
        if mono {
            text = text.mono();
        }
        text.truncate();
    });
}

fn latency_label(host: &Host, latencies: &LatencyMap) -> String {
    match latencies.get(&host.id) {
        Some(Latency::Ok(ms)) => format!("{ms} ms"),
        Some(Latency::Unreachable) => tr!("不可达").to_string(),
        _ => tr!("探测中…").to_string(),
    }
}
