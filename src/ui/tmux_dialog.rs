//! tmux 会话切换与快捷键速查对话框。

use cpui::{IconName, Key, Ui};

use crate::embedded::tmux::{self, TmuxSession};

use super::{TMUX_KEYS_DIALOG, TMUX_SESSIONS_DIALOG};

#[derive(Default)]
pub struct TmuxState {
    pub session_id: Option<String>,
    pub host_label: String,
}

impl TmuxState {
    pub fn begin(&mut self, session_id: String, host_label: String) {
        self.session_id = Some(session_id);
        self.host_label = host_label;
    }

    pub fn clear(&mut self) {
        self.session_id = None;
        self.host_label.clear();
    }
}

pub enum TmuxAction {
    None,
    Switch(String),
    New,
    Refresh,
    Close,
}

pub fn show_sessions(
    ui: &mut Ui<'_>,
    state: &mut TmuxState,
    sessions: Option<&[TmuxSession]>,
    error: Option<&str>,
) -> TmuxAction {
    if state.session_id.is_none() {
        return TmuxAction::None;
    }
    let mut action = TmuxAction::None;
    let mut close = false;

    ui.dialog(TMUX_SESSIONS_DIALOG)
        .title("tmux 会话")
        .children(|ui| {
            ui.column().w_fill().gap(12).children(|ui| {
                ui.column().w_fill().gap(3).children(|ui| {
                    ui.text("切换远端 tmux 会话").font_semibold();
                    ui.text(&state.host_label).text_sm().mono().muted();
                });

                ui.scroll()
                    .w_fill()
                    .max_h(300)
                    .children(|ui| match sessions {
                        None => {
                            ui.text("正在读取远端 tmux 会话…").text_sm().muted();
                        }
                        Some(list) => {
                            if let Some(err) = error {
                                let danger = ui.theme().danger;
                                ui.text(format!("读取会话失败：{err}"))
                                    .text_sm()
                                    .text_color(danger);
                            }
                            if list.is_empty() {
                                ui.text("远端暂无 tmux 会话，可点击下方「新建会话」启动")
                                    .text_sm()
                                    .muted();
                            } else {
                                ui.column().w_fill().gap(6).children(|ui| {
                                    for session in list {
                                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                                            if ui
                                                .button(&session.name)
                                                .icon(IconName::Terminal)
                                                .w_fill()
                                                .clicked()
                                            {
                                                action = TmuxAction::Switch(session.name.clone());
                                            }
                                            if session.attached {
                                                ui.badge("已连接").success();
                                            }
                                            ui.text(format!("{} 窗口", session.windows))
                                                .text_sm()
                                                .muted();
                                        });
                                    }
                                });
                            }
                        }
                    });

                ui.text(tmux::PREFIX_HINT).text_sm().muted();

                ui.row().w_fill().justify_end().gap(8).children(|ui| {
                    if ui.button("刷新").icon(IconName::Refresh).clicked() {
                        action = TmuxAction::Refresh;
                    }
                    if ui.button("新建会话").icon(IconName::PlusCircle).clicked() {
                        action = TmuxAction::New;
                    }
                    close = ui.button("关闭").clicked();
                });
            })
        });

    if ui.take_key(Key::Escape) {
        close = true;
    }
    if close { TmuxAction::Close } else { action }
}

/// 显示 tmux 快捷键速查；返回是否应关闭对话框。
pub fn show_keys(ui: &mut Ui<'_>) -> bool {
    if !ui.is_dialog_open(TMUX_KEYS_DIALOG) {
        return false;
    }
    let mut close = false;
    ui.dialog(TMUX_KEYS_DIALOG)
        .title("tmux 快捷键速查")
        .children(|ui| {
            ui.column().w_fill().gap(12).children(|ui| {
                ui.text(tmux::PREFIX_HINT).text_sm().muted();
                ui.scroll().w_fill().max_h(440).children(|ui| {
                    ui.column().w_fill().gap(12).children(|ui| {
                        for (group, items) in tmux::CHEAT_SHEET {
                            ui.column().w_fill().gap(5).children(|ui| {
                                ui.text(*group).font_semibold();
                                for (keys, description) in *items {
                                    ui.row().w_fill().items_center().gap(10).children(|ui| {
                                        ui.text(*keys).text_sm().mono().w(180).font_medium();
                                        ui.text(*description).text_sm().muted().w_fill();
                                    });
                                }
                            });
                        }
                    })
                });
                ui.row().w_fill().justify_end().children(|ui| {
                    close = ui.button("关闭").clicked();
                });
            })
        });
    if ui.take_key(Key::Escape) {
        close = true;
    }
    close
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tmux_state_begin_and_clear() {
        let mut state = TmuxState::default();
        state.begin("s1".into(), "root@host:22".into());
        assert_eq!(state.session_id.as_deref(), Some("s1"));
        assert_eq!(state.host_label, "root@host:22");
        state.clear();
        assert!(state.session_id.is_none());
        assert!(state.host_label.is_empty());
    }
}
