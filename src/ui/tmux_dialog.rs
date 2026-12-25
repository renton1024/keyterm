//! tmux 会话切换、新建/改名与快捷键速查对话框。

use cpui::{IconName, Key, Ui};

use crate::embedded::tmux::{self, TmuxSession};

use super::{TMUX_CREATE_DIALOG, TMUX_KEYS_DIALOG, TMUX_RENAME_DIALOG, TMUX_SESSIONS_DIALOG};

#[derive(Default)]
pub struct TmuxState {
    pub session_id: Option<String>,
    pub host_label: String,
    pub create_name: String,
    pub rename_old: String,
    pub rename_new: String,
}

impl TmuxState {
    pub fn begin(&mut self, session_id: String, host_label: String) {
        self.session_id = Some(session_id);
        self.host_label = host_label;
    }

    pub fn clear(&mut self) {
        self.session_id = None;
        self.host_label.clear();
        self.create_name.clear();
        self.rename_old.clear();
        self.rename_new.clear();
    }

    pub fn begin_create(&mut self) {
        self.create_name.clear();
    }

    pub fn begin_rename(&mut self, old: String) {
        self.rename_old = old;
        self.rename_new.clear();
    }
}

pub enum TmuxAction {
    None,
    Switch(String),
    BeginCreate,
    BeginRename(String),
    Refresh,
    Close,
}

pub enum TmuxFormAction {
    None,
    Submit { old: Option<String>, new: String },
    Cancel,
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
        .title(tr!("tmux 会话"))
        .children(|ui| {
            ui.column().w_fill().gap(12).children(|ui| {
                ui.column().w_fill().gap(3).children(|ui| {
                    ui.text(tr!("切换远端 tmux 会话")).font_semibold();
                    ui.text(&state.host_label).text_sm().mono().muted();
                });

                ui.scroll()
                    .w_fill()
                    .max_h(300)
                    .children(|ui| match sessions {
                        None => {
                            ui.text(tr!("正在读取远端 tmux 会话…")).text_sm().muted();
                        }
                        Some(list) => {
                            if let Some(err) = error {
                                let danger = ui.theme().danger;
                                ui.text(tfn!("读取会话失败：{err}", err => err))
                                    .text_sm()
                                    .text_color(danger);
                            }
                            if list.is_empty() {
                                ui.text(tr!("远端暂无 tmux 会话，可点击下方「新建会话」启动"))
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
                                                ui.badge(tr!("已连接")).success();
                                            }
                                            ui.text(tf!("{} 窗口", session.windows))
                                                .text_sm()
                                                .muted();
                                            if ui
                                                .button("")
                                                .icon(IconName::Edit)
                                                .icon_only()
                                                .ghost()
                                                .tooltip(tr!("重命名会话"))
                                                .clicked()
                                            {
                                                action =
                                                    TmuxAction::BeginRename(session.name.clone());
                                            }
                                        });
                                    }
                                });
                            }
                        }
                    });

                ui.text(tmux::prefix_hint()).text_sm().muted();

                ui.row().w_fill().justify_end().gap(8).children(|ui| {
                    if ui.button(tr!("刷新")).icon(IconName::Refresh).clicked() {
                        action = TmuxAction::Refresh;
                    }
                    if ui
                        .button(tr!("新建会话"))
                        .icon(IconName::PlusCircle)
                        .clicked()
                    {
                        action = TmuxAction::BeginCreate;
                    }
                    close = ui.button(tr!("关闭")).clicked();
                });
            })
        });

    if ui.take_key(Key::Escape) {
        close = true;
    }
    if close { TmuxAction::Close } else { action }
}

/// 新建会话表单：询问会话名称。
pub fn show_create(ui: &mut Ui<'_>, state: &mut TmuxState) -> TmuxFormAction {
    if !ui.is_dialog_open(TMUX_CREATE_DIALOG) {
        return TmuxFormAction::None;
    }
    let mut submit = false;
    let mut cancel = false;

    ui.dialog(TMUX_CREATE_DIALOG)
        .title(tr!("新建 tmux 会话"))
        .children(|ui| {
            ui.column().w_fill().gap(14).children(|ui| {
                ui.text(tr!("会话名称")).font_semibold();
                ui.text(&state.host_label).text_sm().mono().muted();
                ui.column().w_fill().gap(5).children(|ui| {
                    ui.text(tr!("会话名称")).text_sm().font_medium();
                    ui.text_input(&mut state.create_name)
                        .placeholder(tr!("例如：dev、logs、work"))
                        .mono()
                        .w_fill()
                        .autofocus();
                });
                if let Err(err) = tmux::validate_session_name(&state.create_name)
                    && !state.create_name.trim().is_empty()
                {
                    let danger = ui.theme().danger;
                    ui.text(err).text_sm().text_color(danger);
                } else {
                    ui.text(tr!("名称不能包含 . 或 :；若同名会话已存在将直接接入"))
                        .text_sm()
                        .muted();
                }
                ui.row().w_fill().justify_end().gap(8).children(|ui| {
                    cancel = ui.button(tr!("取消")).clicked();
                    submit = ui
                        .button(tr!("创建并进入"))
                        .icon(IconName::PlusCircle)
                        .clicked();
                });
            })
        });

    if ui.take_key(Key::Enter) {
        submit = true;
    }
    if ui.take_key(Key::Escape) {
        cancel = true;
    }
    if cancel {
        state.create_name.clear();
        return TmuxFormAction::Cancel;
    }
    if submit {
        if tmux::validate_session_name(&state.create_name).is_err() {
            return TmuxFormAction::None;
        }
        let new = state.create_name.trim().to_string();
        state.create_name.clear();
        return TmuxFormAction::Submit { old: None, new };
    }
    TmuxFormAction::None
}

/// 会话改名表单：预填当前名称，输入新名称。
pub fn show_rename(ui: &mut Ui<'_>, state: &mut TmuxState) -> TmuxFormAction {
    if !ui.is_dialog_open(TMUX_RENAME_DIALOG) {
        return TmuxFormAction::None;
    }
    let mut submit = false;
    let mut cancel = false;

    ui.dialog(TMUX_RENAME_DIALOG)
        .title(tr!("重命名 tmux 会话"))
        .children(|ui| {
            ui.column().w_fill().gap(14).children(|ui| {
                ui.column().w_fill().gap(5).children(|ui| {
                    ui.text(tr!("原名称")).text_sm().font_medium();
                    ui.text(&state.rename_old).text_sm().mono().muted();
                });
                ui.column().w_fill().gap(5).children(|ui| {
                    ui.text(tr!("新名称")).text_sm().font_medium();
                    ui.text_input(&mut state.rename_new)
                        .placeholder(tr!("输入新的会话名称"))
                        .mono()
                        .w_fill()
                        .autofocus();
                });
                if let Err(err) = tmux::validate_session_name(&state.rename_new)
                    && !state.rename_new.trim().is_empty()
                {
                    let danger = ui.theme().danger;
                    ui.text(err).text_sm().text_color(danger);
                } else {
                    ui.text(tr!("名称不能包含 . 或 :")).text_sm().muted();
                }
                ui.row().w_fill().justify_end().gap(8).children(|ui| {
                    cancel = ui.button(tr!("取消")).clicked();
                    submit = ui.button(tr!("保存")).icon(IconName::Edit).clicked();
                });
            })
        });

    if ui.take_key(Key::Enter) {
        submit = true;
    }
    if ui.take_key(Key::Escape) {
        cancel = true;
    }
    if cancel {
        state.rename_old.clear();
        state.rename_new.clear();
        return TmuxFormAction::Cancel;
    }
    if submit {
        if tmux::validate_session_name(&state.rename_new).is_err() {
            return TmuxFormAction::None;
        }
        let old = state.rename_old.clone();
        let new = state.rename_new.trim().to_string();
        state.rename_old.clear();
        state.rename_new.clear();
        return TmuxFormAction::Submit {
            old: Some(old),
            new,
        };
    }
    TmuxFormAction::None
}

/// 显示 tmux 快捷键速查；返回是否应关闭对话框。
pub fn show_keys(ui: &mut Ui<'_>) -> bool {
    if !ui.is_dialog_open(TMUX_KEYS_DIALOG) {
        return false;
    }
    let mut close = false;
    ui.dialog(TMUX_KEYS_DIALOG)
        .title(tr!("tmux 快捷键速查"))
        .children(|ui| {
            ui.column().w_fill().gap(12).children(|ui| {
                ui.text(tmux::prefix_hint()).text_sm().muted();
                ui.scroll().w_fill().max_h(440).children(|ui| {
                    ui.column().w_fill().gap(12).children(|ui| {
                        for (group, items) in tmux::cheat_sheet() {
                            ui.column().w_fill().gap(5).children(|ui| {
                                ui.text(group).font_semibold();
                                for (keys, description) in items {
                                    ui.row().w_fill().items_center().gap(10).children(|ui| {
                                        ui.text(keys).text_sm().mono().w(180).font_medium();
                                        ui.text(description).text_sm().muted().w_fill();
                                    });
                                }
                            });
                        }
                    })
                });
                ui.row().w_fill().justify_end().children(|ui| {
                    close = ui.button(tr!("关闭")).clicked();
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
        state.begin_create();
        state.create_name = "dev".into();
        state.begin_rename("old".into());
        state.rename_new = "new".into();
        state.clear();
        assert!(state.session_id.is_none());
        assert!(state.host_label.is_empty());
        assert!(state.create_name.is_empty());
        assert!(state.rename_old.is_empty());
        assert!(state.rename_new.is_empty());
    }
}
