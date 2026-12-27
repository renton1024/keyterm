//! GPUI 前端全部模态对话框：主机编辑、凭证、删除确认、设置、关于、tmux 与 SFTP 确认。
use gpui_kit::component::ActiveTheme as _;

use gpui::prelude::*;
use std::path::PathBuf;

use gpui::{AnyElement, App, Context, Entity, Window, div, px};
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    input::Input,
    tab::{Tab, TabBar},
};

use super::{Dialog, RootView, SftpInputKind, border_color, foreground, icons, muted};

impl RootView {
    pub fn dialogs(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.model.dialog == Dialog::None {
            return div().hidden().into_any_element();
        }
        let weak_close = self.weak.clone();
        let overlay = div()
            .id("gpu-dialog-overlay")
            .absolute()
            .inset_0()
            .bg(cx.theme().colors.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(gpui::MouseButton::Left, move |_, _window, cx| {
                super::update_root(&weak_close, cx, |view, _window, cx| {
                    view.model.dialog = Dialog::None;
                    cx.notify();
                });
            });
        let panel = div()
            .id("gpu-dialog-panel")
            .w(px(560.0))
            .max_h(px(620.0))
            .overflow_y_scroll()
            .p_6()
            .rounded_xl()
            .border_1()
            .border_color(border_color(cx))
            .bg(cx.theme().colors.popover)
            .flex()
            .flex_col()
            .gap_3()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, _| {});
        overlay
            .child(panel.child(self.dialog_content(window, cx)))
            .into_any_element()
    }

    fn dialog_content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.model.dialog.clone() {
            Dialog::None => div().hidden().into_any_element(),
            Dialog::Editor => self.editor_dialog(window, cx).into_any_element(),
            Dialog::Credential => self.credential_dialog(window, cx).into_any_element(),
            Dialog::Delete(id) => self.delete_dialog(id, window, cx).into_any_element(),
            Dialog::Settings => self.settings_dialog(window, cx).into_any_element(),
            Dialog::About => self.about_dialog(window, cx).into_any_element(),
            Dialog::TmuxSessions => self.tmux_sessions_dialog(window, cx).into_any_element(),
            Dialog::TmuxNew => self.tmux_new_dialog(window, cx).into_any_element(),
            Dialog::TmuxRename(from) => {
                self.tmux_rename_dialog(from, window, cx).into_any_element()
            }
            Dialog::TmuxKeys => self.tmux_keys_dialog(window, cx).into_any_element(),
            Dialog::SftpDelete => self.sftp_delete_dialog(window, cx).into_any_element(),
            Dialog::SftpDownload => self.sftp_download_dialog(window, cx).into_any_element(),
            Dialog::SftpInput(kind) => self.sftp_input_dialog(kind, window, cx).into_any_element(),
            Dialog::SftpFilePicker(folders) => self
                .sftp_file_picker_dialog(folders, window, cx)
                .into_any_element(),
            Dialog::SftpDownloadDir => self.sftp_download_dir_dialog(window, cx).into_any_element(),
        }
    }

    fn dialog_header(
        &self,
        cx: &App,
        title: impl IntoElement,
        subtitle: Option<String>,
    ) -> impl IntoElement {
        let mut col = div().flex().flex_col().gap_1().child(
            div()
                .text_base()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(foreground(cx))
                .child(title),
        );
        if let Some(sub) = subtitle {
            col = col.child(div().text_xs().text_color(muted(cx)).child(sub));
        }
        col
    }

    fn field(
        &self,
        cx: &App,
        label: &'static str,
        input: Entity<gpui_kit::component::input::InputState>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_xs().text_color(muted(cx)).child(label))
            .child(Input::new(&input))
    }

    fn editor_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_editor_inputs(window, cx);
        self.sync_forward_inputs(window, cx);
        let weak = self.weak.clone();
        let weak_identity = self.weak.clone();
        let weak_cancel = self.weak.clone();
        let title = format!(
            "{} {}",
            if self.model.editor.is_edit {
                icons::EDIT
            } else {
                icons::ADD
            },
            if self.model.editor.is_edit {
                crate::tr!("编辑主机")
            } else {
                crate::tr!("新增主机")
            }
        );
        let error = self
            .model
            .notice
            .as_ref()
            .filter(|n| n.error)
            .map(|n| n.message.clone());
        let key_status = crate::model::Host {
            identity: self.model.editor.identity.clone(),
            ..Default::default()
        }
        .identity_status();
        let key_hint = match key_status {
            crate::model::IdentityStatus::Default | crate::model::IdentityStatus::Ok => None,
            crate::model::IdentityStatus::Missing => Some(crate::tr!("私钥文件不存在，请检查路径")),
            crate::model::IdentityStatus::Insecure => {
                Some(crate::tr!("私钥权限过宽，建议执行 chmod 600"))
            }
            crate::model::IdentityStatus::Invalid => Some(crate::tr!("私钥路径不是有效文件")),
        };
        let mut body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.dialog_header(cx, title, None))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(div().flex_1().child(self.field(
                        cx,
                        crate::tr!("别名"),
                        self.editor_inputs.name.clone(),
                    )))
                    .child(div().w(px(90.0)).child(self.field(
                        cx,
                        crate::tr!("端口"),
                        self.editor_inputs.port.clone(),
                    ))),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(div().flex_1().child(self.field(
                        cx,
                        crate::tr!("主机地址"),
                        self.editor_inputs.host.clone(),
                    )))
                    .child(div().w(px(160.0)).child(self.field(
                        cx,
                        crate::tr!("用户名"),
                        self.editor_inputs.user.clone(),
                    ))),
            )
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap_2()
                    .child(div().flex_1().child(self.field(
                        cx,
                        crate::tr!("证书 / 私钥路径"),
                        self.editor_inputs.identity.clone(),
                    )))
                    .child(
                        Button::new("editor-pick-identity")
                            .compact()
                            .label("…")
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_identity, cx, |view, window, cx| {
                                    let picked = rfd::FileDialog::new()
                                        .pick_file()
                                        .map(|p| p.to_string_lossy().into_owned());
                                    if let Some(path) = picked {
                                        view.model.editor.identity = path.clone();
                                        view.editor_inputs
                                            .identity
                                            .update(cx, |i, cx| i.set_value(path, window, cx));
                                        cx.notify();
                                    }
                                });
                            }),
                    ),
            )
            .when_some(key_hint, |this, hint| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(super::warning(cx))
                        .child(format!("{} {}", icons::WARN, hint)),
                )
            })
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(div().flex_1().child(self.field(
                        cx,
                        crate::tr!("分组"),
                        self.editor_inputs.group.clone(),
                    )))
                    .child(div().flex_1().child(self.field(
                        cx,
                        crate::tr!("跳板机"),
                        self.editor_inputs.jump.clone(),
                    ))),
            )
            .child(self.forward_rows(cx))
            .child(self.field(
                cx,
                crate::tr!("额外 SSH 参数（可选）"),
                self.editor_inputs.extra_args.clone(),
            ))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(div().flex_1().child(self.field(
                        cx,
                        crate::tr!("登录密码"),
                        self.editor_inputs.password.clone(),
                    )))
                    .child(div().flex_1().child(self.field(
                        cx,
                        crate::tr!("私钥口令（可选）"),
                        self.editor_inputs.passphrase.clone(),
                    ))),
            )
            .child(self.field(cx, crate::tr!("备注"), self.editor_inputs.note.clone()));
        let favorite = self.model.editor.favorite;
        let remember = self.model.editor.remember_password;
        let weak_fav = self.weak.clone();
        let weak_rem = self.weak.clone();
        let weak_clear = self.weak.clone();
        let has_credentials = remember
            || !self.model.editor.password.is_empty()
            || !self.model.editor.passphrase.is_empty();
        let mut options_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_4()
            .child(
                Checkbox::new("editor-favorite")
                    .label(format!("{} {}", icons::FAVORITES, crate::tr!("收藏主机")))
                    .checked(favorite)
                    .on_click(move |checked, _window, cx| {
                        let checked = *checked;
                        super::update_root(&weak_fav, cx, move |view, _window, cx| {
                            view.model.editor.favorite = checked;
                            cx.notify();
                        });
                    }),
            )
            .child(
                Checkbox::new("editor-remember")
                    .label(crate::tr!(
                        "记住密码与私钥口令（明文保存到当前配置文件，下次自动登录）"
                    ))
                    .checked(remember)
                    .on_click(move |checked, _window, cx| {
                        let checked = *checked;
                        super::update_root(&weak_rem, cx, move |view, _window, cx| {
                            view.model.editor.remember_password = checked;
                            cx.notify();
                        });
                    }),
            );
        if has_credentials {
            options_row = options_row.child(
                Button::new("editor-clear-credentials")
                    .ghost()
                    .compact()
                    .label(format!(
                        "{} {}",
                        icons::DELETE,
                        crate::tr!("清除已保存凭证")
                    ))
                    .on_click(move |_, _window, cx| {
                        super::update_root(&weak_clear, cx, move |view, window, cx| {
                            view.model.editor.password.clear();
                            view.model.editor.passphrase.clear();
                            view.model.editor.remember_password = false;
                            view.editor_inputs
                                .password
                                .update(cx, |i, cx| i.set_value("", window, cx));
                            view.editor_inputs
                                .passphrase
                                .update(cx, |i, cx| i.set_value("", window, cx));
                            cx.notify();
                        });
                    }),
            );
        }
        body = body.child(options_row);
        if let Some(err) = error {
            body = body.child(div().text_xs().text_color(super::danger(cx)).child(err));
        }
        body.child(
            div()
                .flex()
                .justify_end()
                .gap_2()
                .pt_2()
                .child(
                    Button::new("editor-cancel")
                        .label(format!("{} {}", icons::ERR, crate::tr!("取消")))
                        .on_click(move |_, _window, cx| {
                            super::update_root(&weak_cancel, cx, |view, _window, cx| {
                                view.model.dialog = Dialog::None;
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::new("editor-save")
                        .primary()
                        .label(format!("{} {}", icons::EXPORT, crate::tr!("保存")))
                        .on_click(move |_, _window, cx| {
                            super::update_root(&weak, cx, |view, _window, cx| {
                                view.read_editor_inputs(cx);
                                view.model.save_editor();
                                cx.notify();
                            });
                        }),
                ),
        )
    }

    /// 端口转发可视化编辑区：增删规则、切换 -L / -R / -D 类型。
    fn forward_rows(&self, cx: &App) -> impl IntoElement {
        use crate::model::ForwardKind;

        let forwards = self.model.editor.forwards.clone();
        let mut section = div().flex().flex_col().gap_2().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(muted(cx))
                        .child(format!(
                            "{} {}",
                            icons::FORWARD,
                            crate::tr!("端口转发（可选）")
                        )),
                )
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .child(self.forward_add_button(
                            "fwd-add-local",
                            ForwardKind::Local,
                            crate::tr!("+ 本地 -L"),
                        ))
                        .child(self.forward_add_button(
                            "fwd-add-remote",
                            ForwardKind::Remote,
                            crate::tr!("+ 远程 -R"),
                        ))
                        .child(self.forward_add_button(
                            "fwd-add-dynamic",
                            ForwardKind::Dynamic,
                            crate::tr!("+ SOCKS -D"),
                        )),
                ),
        );
        for (idx, forward) in forwards.iter().enumerate() {
            let kind = forward.kind;
            let weak_kind = self.weak.clone();
            let weak_del = self.weak.clone();
            let rows = &self.editor_forward_inputs[idx];
            let kind_label = match kind {
                ForwardKind::Local => crate::tr!("本地 -L"),
                ForwardKind::Remote => crate::tr!("远程 -R"),
                ForwardKind::Dynamic => crate::tr!("动态 -D"),
            };
            let mut row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    Button::new(gpui::ElementId::Name(format!("fwd-kind-{idx}").into()))
                        .compact()
                        .label(kind_label)
                        .on_click(move |_, _, cx| {
                            super::update_root(&weak_kind, cx, move |view, _, cx| {
                                view.read_forward_inputs(cx);
                                if let Some(rule) = view.model.editor.forwards.get_mut(idx) {
                                    rule.kind = match rule.kind {
                                        ForwardKind::Local => ForwardKind::Remote,
                                        ForwardKind::Remote => ForwardKind::Dynamic,
                                        ForwardKind::Dynamic => ForwardKind::Local,
                                    };
                                }
                                cx.notify();
                            });
                        }),
                )
                .child(div().w(px(116.0)).child(Input::new(&rows.bind)))
                .child(div().w(px(76.0)).child(Input::new(&rows.listen_port)));
            if kind != ForwardKind::Dynamic {
                row = row
                    .child(div().flex_1().child(Input::new(&rows.target_host)))
                    .child(div().w(px(76.0)).child(Input::new(&rows.target_port)));
            }
            row = row.child(
                Button::new(gpui::ElementId::Name(format!("fwd-del-{idx}").into()))
                    .ghost()
                    .compact()
                    .label("×")
                    .tooltip(crate::tr!("删除转发"))
                    .on_click(move |_, _, cx| {
                        super::update_root(&weak_del, cx, move |view, _, cx| {
                            view.read_forward_inputs(cx);
                            if idx < view.model.editor.forwards.len() {
                                view.model.editor.forwards.remove(idx);
                            }
                            cx.notify();
                        });
                    }),
            );
            section = section.child(row);
        }
        section.child(div().text_xs().text_color(muted(cx)).child(crate::tr!(
            "本地 / 远程 / SOCKS5 转发在内置 SSH 与系统终端模式下均生效"
        )))
    }

    fn forward_add_button(
        &self,
        id: &'static str,
        kind: crate::model::ForwardKind,
        label: &'static str,
    ) -> impl IntoElement {
        let weak = self.weak.clone();
        Button::new(id)
            .compact()
            .ghost()
            .label(label)
            .on_click(move |_, _, cx| {
                super::update_root(&weak, cx, move |view, _, cx| {
                    view.read_forward_inputs(cx);
                    view.model
                        .editor
                        .forwards
                        .push(crate::model::PortForward::new(kind));
                    cx.notify();
                });
            })
    }

    fn credential_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.sync_credential_inputs(window, cx);
        let weak = self.weak.clone();
        let weak_cancel = self.weak.clone();
        let title = self
            .model
            .credential
            .host
            .as_ref()
            .map(|h| crate::tf!("登录「{}」", h.name))
            .unwrap_or_else(|| crate::tr!("连接凭证").to_string());
        let remember = self.model.credential.remember;
        let weak_rem = self.weak.clone();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.dialog_header(
                cx,
                format!("{} {}", icons::KEY, title),
                Some(crate::tr!("密码仅保存在本机配置文件，不会上传").to_string()),
            ))
            .child(self.field(
                cx,
                crate::tr!("登录密码"),
                self.credential_inputs.password.clone(),
            ))
            .child(self.field(
                cx,
                crate::tr!("私钥口令"),
                self.credential_inputs.passphrase.clone(),
            ))
            .child(
                Checkbox::new("cred-remember")
                    .label(crate::tr!(
                        "记住密码与私钥口令（明文保存到当前配置文件，下次自动登录）"
                    ))
                    .checked(remember)
                    .on_click(move |checked, _window, cx| {
                        let checked = *checked;
                        super::update_root(&weak_rem, cx, move |view, _window, cx| {
                            view.model.credential.remember = checked;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .pt_2()
                    .child(
                        Button::new("cred-cancel")
                            .label(format!("{} {}", icons::ERR, crate::tr!("取消")))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_cancel, cx, |view, _window, cx| {
                                    view.model.credential.clear();
                                    view.model.dialog = Dialog::None;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("cred-ok")
                            .primary()
                            .label(format!("{} {}", icons::CONNECT, crate::tr!("连接")))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak, cx, |view, _window, cx| {
                                    view.read_credential_inputs(cx);
                                    view.model.submit_credential();
                                    cx.notify();
                                });
                            }),
                    ),
            )
    }

    fn delete_dialog(
        &mut self,
        id: String,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak_cancel = self.weak.clone();
        let weak_ok = self.weak.clone();
        let name = self
            .model
            .config
            .hosts
            .iter()
            .find(|h| h.id == id)
            .map(|h| h.name.clone())
            .unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.dialog_header(
                cx,
                format!("{} {}", icons::DELETE, crate::tr!("删除这台主机？")),
                None,
            ))
            .child(div().child(crate::tf!("确定要删除「{}」吗？此操作不可撤销。", name)))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("delete-cancel")
                            .label(format!("{} {}", icons::ERR, crate::tr!("取消")))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_cancel, cx, |view, _window, cx| {
                                    view.model.dialog = Dialog::None;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("delete-ok")
                            .danger()
                            .label(format!("{} {}", icons::DELETE, crate::tr!("删除")))
                            .on_click(move |_, _window, cx| {
                                let id = id.clone();
                                super::update_root(&weak_ok, cx, move |view, _window, cx| {
                                    view.model.confirm_delete(id);
                                    cx.notify();
                                });
                            }),
                    ),
            )
    }

    fn settings_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_choice_selects(window, cx);
        let tab = self.model.settings_tab;
        let weak_tab = self.weak.clone();
        let tabs = TabBar::new("settings-tabs")
            .selected_index(tab.index())
            .on_click(move |index, _window, cx| {
                let target = match *index {
                    1 => super::SettingsTab::Connection,
                    2 => super::SettingsTab::Terminal,
                    _ => super::SettingsTab::Appearance,
                };
                super::update_root(&weak_tab, cx, move |view, _window, cx| {
                    view.model.settings_tab = target;
                    cx.notify();
                });
            })
            .child(Tab::new().label(super::SettingsTab::Appearance.label()))
            .child(Tab::new().label(super::SettingsTab::Connection.label()))
            .child(Tab::new().label(super::SettingsTab::Terminal.label()));
        let mut body = div().flex().flex_col().gap_3().child(tabs);
        match tab {
            super::SettingsTab::Appearance => {
                let weak_zoom = self.weak.clone();
                let zoom = self.model.settings.ui_zoom;
                body = body
                    .child(self.select_row(
                        cx,
                        super::select::ChoiceKind::Backend,
                        crate::tr!("绘制后端"),
                    ))
                    .child(self.select_row(
                        cx,
                        super::select::ChoiceKind::Appearance,
                        crate::tr!("主题外观"),
                    ))
                    .child(self.select_row(
                        cx,
                        super::select::ChoiceKind::Language,
                        crate::tr!("界面语言"),
                    ))
                    .child(self.select_row(
                        cx,
                        super::select::ChoiceKind::TextScale,
                        crate::tr!("界面文字大小"),
                    ))
                    .child(self.select_row(
                        cx,
                        super::select::ChoiceKind::UiFont,
                        crate::tr!("界面字体"),
                    ))
                    .child(self.select_row(
                        cx,
                        super::select::ChoiceKind::MonoFont,
                        crate::tr!("终端等宽字体"),
                    ))
                    .child(self.choice_row(
                        cx,
                        crate::tr!("界面缩放"),
                        format!("{:.0}%", zoom * 100.0),
                        "switch-zoom",
                        move |_, _window, cx| {
                            super::update_root(&weak_zoom, cx, |view, _window, cx| {
                                let next = (view.model.settings.ui_zoom + 0.05).min(1.25);
                                view.model.settings.ui_zoom = if next > 1.24 { 0.85 } else { next };
                                view.model.save_settings();
                                cx.notify();
                            });
                        },
                    ));
            }
            super::SettingsTab::Connection => {
                let weak_probe = self.weak.clone();
                let weak_reconnect = self.weak.clone();
                let weak_timeout = self.weak.clone();
                let probe = self.model.settings.auto_probe;
                let reconnect = self.model.settings.auto_reconnect;
                body = body
                    .child(self.select_row(
                        cx,
                        super::select::ChoiceKind::ConnectionMode,
                        crate::tr!("连接方式"),
                    ))
                    .child(self.select_row(
                        cx,
                        super::select::ChoiceKind::Terminal,
                        crate::tr!("终端程序"),
                    ))
                    .child(
                        Checkbox::new("settings-probe")
                            .label(crate::tr!("自动探测延迟（启动与每 30 秒刷新）"))
                            .checked(probe)
                            .on_click(move |checked, _window, cx| {
                                let checked = *checked;
                                super::update_root(&weak_probe, cx, move |view, _window, cx| {
                                    view.model.settings.auto_probe = checked;
                                    view.model.save_settings();
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Checkbox::new("settings-reconnect")
                            .label(crate::tr!(
                                "内嵌 SSH 意外断线时自动重连（最多 5 次，指数退避）"
                            ))
                            .checked(reconnect)
                            .on_click(move |checked, _window, cx| {
                                let checked = *checked;
                                super::update_root(
                                    &weak_reconnect,
                                    cx,
                                    move |view, _window, cx| {
                                        view.model.settings.auto_reconnect = checked;
                                        view.model.save_settings();
                                        cx.notify();
                                    },
                                );
                            }),
                    )
                    .child(self.choice_row(
                        cx,
                        crate::tr!("SSH 连接超时"),
                        format!("{}s", self.model.settings.connect_timeout),
                        "switch-timeout",
                        move |_, _window, cx| {
                            super::update_root(&weak_timeout, cx, |view, _window, cx| {
                                let next = view.model.settings.connect_timeout + 5;
                                view.model.settings.connect_timeout =
                                    if next > 30 { 5 } else { next };
                                view.model.save_settings();
                                cx.notify();
                            });
                        },
                    ));
            }
            super::SettingsTab::Terminal => {
                let weak_suggest = self.weak.clone();
                let weak_font = self.weak.clone();
                body = body
                    .child(
                        Checkbox::new("settings-suggest")
                            .label(crate::tr!("输入命令时自动提示历史命令（灰色预览）"))
                            .checked(self.model.settings.history_suggest)
                            .on_click(move |checked, _window, cx| {
                                let checked = *checked;
                                super::update_root(&weak_suggest, cx, move |view, _window, cx| {
                                    view.model.settings.history_suggest = checked;
                                    view.model.save_settings();
                                    cx.notify();
                                });
                            }),
                    )
                    .child(self.select_row(
                        cx,
                        super::select::ChoiceKind::HistorySource,
                        crate::tr!("历史来源"),
                    ))
                    .child(self.choice_row(
                        cx,
                        crate::tr!("终端字号"),
                        format!("{} px", self.model.terminal.target_font_size.round() as u32),
                        "reset-font",
                        move |_, _window, cx| {
                            super::update_root(&weak_font, cx, |view, _window, cx| {
                                view.model.terminal.target_font_size =
                                    crate::embedded::termwiz_screen::DEFAULT_FONT_SIZE;
                                view.model.terminal.font_dirty = true;
                                view.model.terminal.last_font_change =
                                    Some(std::time::Instant::now());
                                cx.notify();
                            });
                        },
                    ))
                    .child(div().text_xs().text_color(muted(cx)).child(crate::tr!(
                        "支持鼠标上报、OSC 52 剪贴板、OSC 8 链接、拖选复制与 ⌘/Ctrl+滚轮缩放"
                    )))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(crate::tr!("快捷键")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .text_xs()
                            .text_color(muted(cx))
                            .child(format!(
                                "⌘N / ⌘E / ⌘⌫  ·  {}",
                                crate::tr!("新增 / 编辑 / 删除主机")
                            ))
                            .child(format!("⌘F / ⌘R  ·  {}", crate::tr!("搜索主机 / 刷新延迟")))
                            .child(format!(
                                "⌘C / ⌘,  ·  {}",
                                crate::tr!("复制 ssh 命令 / 打开设置")
                            ))
                            .child(format!("⌘0  ·  {}", crate::tr!("恢复终端默认字号")))
                            .child(format!("⌘W  ·  {}", crate::tr!("关闭当前终端会话")))
                            .child(format!(
                                "⌘⇧S  ·  {}",
                                crate::tr!("打开 / 关闭 SFTP 文件管理器")
                            ))
                            .child(format!(
                                "⌘T / ⌘⇧T  ·  {}",
                                crate::tr!("切换 / 新建 tmux 会话")
                            ))
                            .child(format!(
                                "↑↓ / Tab / →  ·  {}",
                                crate::tr!("选择并接受历史命令提示")
                            ))
                            .child(format!(
                                "↑↓ / ←→ / Enter  ·  {}",
                                crate::tr!("在主机树中浏览、展开与连接")
                            )),
                    );
            }
        }
        let weak_close = self.weak.clone();
        let weak_import = self.weak.clone();
        let weak_export = self.weak.clone();
        let weak_load_config = self.weak.clone();
        let weak_reset_config = self.weak.clone();
        let weak_ssh_import = self.weak.clone();
        let weak_ssh_import_from = self.weak.clone();
        let config_path_str = crate::config::hosts_path(&self.model.settings)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| "hosts.json".into());
        body.child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(8.0))
                .pt_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(
                            Button::new("settings-import-json")
                                .compact()
                                .label(format!("{} {}", icons::IMPORT, crate::tr!("导入 JSON")))
                                .on_click(move |_, _window, cx| {
                                    let weak = weak_import.clone();
                                    cx.spawn(async move |cx| {
                                        let picked = rfd::FileDialog::new()
                                            .add_filter("JSON", &["json"])
                                            .pick_file();
                                        if let Some(path) = picked {
                                            let _ = weak.update(cx, |view, cx| {
                                                view.model.import_json(path);
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .detach();
                                }),
                        )
                        .child(
                            Button::new("settings-export-json")
                                .compact()
                                .label(format!("{} {}", icons::EXPORT, crate::tr!("导出 JSON")))
                                .on_click(move |_, _window, cx| {
                                    let weak = weak_export.clone();
                                    cx.spawn(async move |cx| {
                                        let picked = rfd::FileDialog::new()
                                            .set_file_name("hosts.json")
                                            .save_file();
                                        if let Some(path) = picked {
                                            let _ = weak.update(cx, |view, cx| {
                                                view.model.export_json(path);
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .detach();
                                }),
                        )
                        .child(
                            Button::new("settings-load-config")
                                .compact()
                                .label(format!("{} {}", icons::FOLDER, crate::tr!("加载其他配置…")))
                                .on_click(move |_, _window, cx| {
                                    let weak = weak_load_config.clone();
                                    cx.spawn(async move |cx| {
                                        let picked = rfd::FileDialog::new()
                                            .add_filter("JSON", &["json"])
                                            .pick_file();
                                        if let Some(path) = picked {
                                            let _ = weak.update(cx, |view, cx| {
                                                view.model.load_config(path);
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .detach();
                                }),
                        )
                        .child(
                            Button::new("settings-reset-config")
                                .compact()
                                .label(format!("{} {}", icons::REFRESH, crate::tr!("恢复默认配置")))
                                .on_click(move |_, _window, cx| {
                                    super::update_root(
                                        &weak_reset_config,
                                        cx,
                                        |view, _window, cx| {
                                            view.model.reset_default_config();
                                            cx.notify();
                                        },
                                    );
                                }),
                        )
                        .child(
                            Button::new("settings-import-ssh-config")
                                .compact()
                                .label(format!(
                                    "{} {}",
                                    icons::IMPORT,
                                    crate::tr!("导入 ~/.ssh/config")
                                ))
                                .on_click(move |_, _window, cx| {
                                    super::update_root(
                                        &weak_ssh_import,
                                        cx,
                                        |view, _window, cx| {
                                            view.model.import_ssh_config(None);
                                            cx.notify();
                                        },
                                    );
                                }),
                        )
                        .child(
                            Button::new("settings-import-ssh-config-from")
                                .compact()
                                .label(format!(
                                    "{} {}",
                                    icons::IMPORT,
                                    crate::tr!("导入其他 SSH 配置…")
                                ))
                                .on_click(move |_, _window, cx| {
                                    let weak = weak_ssh_import_from.clone();
                                    cx.spawn(async move |cx| {
                                        let picked = rfd::FileDialog::new().pick_file();
                                        if let Some(path) = picked {
                                            let _ = weak.update(cx, |view, cx| {
                                                view.model.import_ssh_config(Some(path));
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .detach();
                                }),
                        )
                        .child(
                            Button::new("settings-open-config-dir")
                                .compact()
                                .label(format!(
                                    "{} {}",
                                    icons::FOLDER,
                                    crate::tr!("打开配置所在目录")
                                ))
                                .on_click(move |_, _window, _cx| {
                                    crate::config::reveal_in_file_manager(&config_path_str);
                                }),
                        ),
                )
                .child(
                    Button::new("settings-close")
                        .primary()
                        .label(format!("{} {}", icons::ERR, crate::tr!("关闭")))
                        .on_click(move |_, _window, cx| {
                            super::update_root(&weak_close, cx, |view, _window, cx| {
                                view.model.dialog = Dialog::None;
                                cx.notify();
                            });
                        }),
                ),
        )
    }

    fn select_row(
        &self,
        cx: &App,
        kind: super::select::ChoiceKind,
        label: &'static str,
    ) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .py_1()
            .text_sm()
            .child(div().text_color(muted(cx)).child(label))
            .child(super::select::select(
                &self.choice_selects[kind.index()],
                label,
            ))
    }

    fn choice_row(
        &self,
        cx: &App,
        label: impl IntoElement,
        value: impl Into<String>,
        id: &'static str,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .py_1()
            .text_sm()
            .child(div().text_color(muted(cx)).child(label))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().child(value.into()))
                    .child(Button::new(id).compact().label("⋯").on_click(on_click)),
            )
    }

    fn about_dialog(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = self.weak.clone();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.dialog_header(cx, format!("{} {}", icons::ABOUT, "Keyterm"), None))
            .child(div().text_sm().child(crate::tf!("版本 {}", env!("CARGO_PKG_VERSION"))))
            .child(
                div()
                    .text_xs()
                    .text_color(muted(cx))
                    .child(crate::tr!("原生 Rust 桌面 SSH 客户端：内置 SSH 客户端、SFTP 文件管理器、tmux、多语言，支持 GPUI 与 cpui 两套独立渲染前端。")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).child(
                        crate::tr!("内置客户端"),
                    ))
                    .child(
                        div()
                            .text_xs()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_color(muted(cx))
                            .child("russh · termwiz · russh-sftp · ssh2-config"),
                    )
                    .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).child(
                        crate::tr!("开源许可"),
                    ))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted(cx))
                            .child("MIT License  © 2026 renton"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted(cx))
                            .child("GPUI Kit (github.com/longbridge/gpui-kit) · cpui (github.com/DEEIX-AI/cpui)"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .child(Button::new("about-close").primary().label(format!("{} {}", icons::ERR, crate::tr!("关闭"))).on_click(move |_, _window, cx| {
                        super::update_root(&weak, cx, |view, _window, cx| {
                            view.model.dialog = Dialog::None;
                            cx.notify();
                        });
                    })),
            )
    }

    fn tmux_sessions_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak_close = self.weak.clone();
        let weak_new = self.weak.clone();
        let weak_keys = self.weak.clone();
        let sessions = self
            .model
            .sessions
            .active()
            .and_then(|s| s.tmux_sessions.clone())
            .unwrap_or_default();
        let err = self
            .model
            .sessions
            .active()
            .and_then(|s| s.tmux_error.clone());
        let mut col = div().flex().flex_col().gap_3().child(self.dialog_header(
            cx,
            format!("{} {}", icons::TMUX, crate::tr!("tmux 会话")),
            None,
        ));
        if let Some(err) = err {
            col = col.child(div().text_xs().text_color(super::danger(cx)).child(err));
        }
        for session in sessions {
            let name = session.name;
            let weak_attach = self.weak.clone();
            let weak_rename = self.weak.clone();
            let weak_kill = self.weak.clone();
            let attach_name = name.clone();
            let rename_name = name.clone();
            let kill_name = name.clone();
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_2()
                    .py_2()
                    .rounded_md()
                    .bg(cx.theme().colors.list)
                    .child(div().text_sm().child(name))
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(
                                Button::new(gpui::ElementId::Name(
                                    format!("tmux-attach-{attach_name}").into(),
                                ))
                                .compact()
                                .label(format!("{} {}", icons::CONNECT, crate::tr!("连接")))
                                .on_click(
                                    move |_, _window, cx| {
                                        let name = attach_name.clone();
                                        super::update_root(
                                            &weak_attach,
                                            cx,
                                            move |view, _window, cx| {
                                                view.model.tmux_attach(name);
                                                cx.notify();
                                            },
                                        );
                                    },
                                ),
                            )
                            .child(
                                Button::new(gpui::ElementId::Name(
                                    format!("tmux-rename-{rename_name}").into(),
                                ))
                                .compact()
                                .label(format!("{} {}", icons::RENAME, crate::tr!("重命名")))
                                .on_click(
                                    move |_, _window, cx| {
                                        let name = rename_name.clone();
                                        super::update_root(
                                            &weak_rename,
                                            cx,
                                            move |view, _window, cx| {
                                                view.model.dialog = Dialog::TmuxRename(name);
                                                cx.notify();
                                            },
                                        );
                                    },
                                ),
                            )
                            .child(
                                Button::new(gpui::ElementId::Name(
                                    format!("tmux-kill-{kill_name}").into(),
                                ))
                                .compact()
                                .label("×")
                                .on_click(
                                    move |_, _window, cx| {
                                        let name = kill_name.clone();
                                        super::update_root(
                                            &weak_kill,
                                            cx,
                                            move |view, _window, cx| {
                                                view.model.tmux_kill(name);
                                                cx.notify();
                                            },
                                        );
                                    },
                                ),
                            ),
                    ),
            );
        }
        col.child(
            div()
                .flex()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("tmux-keys")
                        .label(crate::tr!("快捷键"))
                        .on_click(move |_, _window, cx| {
                            let weak = weak_keys.clone();
                            super::update_root(&weak, cx, |view, _window, cx| {
                                view.model.dialog = Dialog::TmuxKeys;
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::new("tmux-new")
                        .primary()
                        .label(format!("{} {}", icons::ADD, crate::tr!("新建会话")))
                        .on_click(move |_, _window, cx| {
                            let weak = weak_new.clone();
                            super::update_root(&weak, cx, |view, _window, cx| {
                                view.model.dialog = Dialog::TmuxNew;
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::new("tmux-close")
                        .label(format!("{} {}", icons::ERR, crate::tr!("关闭")))
                        .on_click(move |_, _window, cx| {
                            super::update_root(&weak_close, cx, |view, _window, cx| {
                                view.model.dialog = Dialog::None;
                                cx.notify();
                            });
                        }),
                ),
        )
    }

    fn tmux_new_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = self.weak.clone();
        let weak_cancel = self.weak.clone();
        let input = self.tmux_input.clone();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.dialog_header(
                cx,
                format!("{} {}", icons::ADD, crate::tr!("新建 tmux 会话")),
                None,
            ))
            .child(Input::new(&input))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("tmux-new-cancel")
                            .label(format!("{} {}", icons::ERR, crate::tr!("取消")))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_cancel, cx, |view, _window, cx| {
                                    view.model.dialog = Dialog::TmuxSessions;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("tmux-new-ok")
                            .primary()
                            .label(format!("{} {}", icons::JUMP, crate::tr!("创建并进入")))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak, cx, |view, _window, cx| {
                                    let name = view.tmux_input.read(cx).value().to_string();
                                    view.model.tmux_create(name);
                                    cx.notify();
                                });
                            }),
                    ),
            )
    }

    fn tmux_rename_dialog(
        &mut self,
        from: String,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = self.weak.clone();
        let weak_cancel = self.weak.clone();
        let input = self.tmux_input.clone();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.dialog_header(
                cx,
                format!("{} {}", icons::RENAME, crate::tr!("重命名 tmux 会话")),
                Some(from.clone()),
            ))
            .child(Input::new(&input))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("tmux-rename-cancel")
                            .label(format!("{} {}", icons::ERR, crate::tr!("取消")))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_cancel, cx, |view, _window, cx| {
                                    view.model.dialog = Dialog::TmuxSessions;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("tmux-rename-ok")
                            .primary()
                            .label(format!("{} {}", icons::EXPORT, crate::tr!("保存")))
                            .on_click(move |_, _window, cx| {
                                let from = from.clone();
                                super::update_root(&weak, cx, move |view, _window, cx| {
                                    let to = view.tmux_input.read(cx).value().to_string();
                                    view.model.tmux_rename(from, to);
                                    cx.notify();
                                });
                            }),
                    ),
            )
    }

    fn tmux_keys_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = self.weak.clone();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.dialog_header(
                cx,
                format!("{} {}", icons::TMUX, crate::tr!("tmux 快捷键速查")),
                None,
            ))
            .child(div().text_xs().child(crate::tr!(
                "⌘T 列出会话  ·  ⇧⌘T 新建会话  ·  ⌘W 关闭当前会话"
            )))
            .child(div().text_xs().child(crate::tr!(
                "Ctrl+B C 新建窗口  ·  Ctrl+B D 分离会话  ·  Ctrl+B % / \" 分屏"
            )))
            .child(
                div().flex().justify_end().child(
                    Button::new("tmux-keys-close")
                        .primary()
                        .label(format!("{} {}", icons::ERR, crate::tr!("关闭")))
                        .on_click(move |_, _window, cx| {
                            super::update_root(&weak, cx, |view, _window, cx| {
                                view.model.dialog = Dialog::None;
                                cx.notify();
                            });
                        }),
                ),
            )
    }

    fn sftp_delete_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak_cancel = self.weak.clone();
        let weak_ok = self.weak.clone();
        let count = self.model.sftp.pending_delete.len();
        let first = self
            .model
            .sftp
            .pending_delete
            .first()
            .map(|e| e.name.clone())
            .unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.dialog_header(
                cx,
                format!("{} {}", icons::DELETE, crate::tr!("删除远端文件")),
                None,
            ))
            .child(div().child(if count <= 1 {
                crate::tf!("删除「{}」？", first)
            } else {
                crate::tf!("删除选中的 {} 项？", count)
            }))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("sftp-del-cancel")
                            .label(format!("{} {}", icons::ERR, crate::tr!("取消")))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_cancel, cx, |view, _window, cx| {
                                    view.model.sftp.pending_delete.clear();
                                    view.model.dialog = Dialog::None;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sftp-del-ok")
                            .danger()
                            .label(format!("{} {}", icons::DELETE, crate::tr!("删除")))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_ok, cx, |view, _window, cx| {
                                    view.model.sftp_delete_selected();
                                    cx.notify();
                                });
                            }),
                    ),
            )
    }

    fn sftp_download_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak_cancel = self.weak.clone();
        let weak_ok = self.weak.clone();
        let count = self.model.sftp.pending_download.len();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.dialog_header(
                cx,
                format!(
                    "{} {}",
                    icons::DOWNLOAD,
                    crate::tr!("下载选中的文件或目录到本地")
                ),
                None,
            ))
            .child(div().child(crate::tf!(
                "选择本地目录，下载 {} 项（支持断点续传）",
                count
            )))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("sftp-dl-cancel")
                            .label(format!("{} {}", icons::ERR, crate::tr!("取消")))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_cancel, cx, |view, _window, cx| {
                                    view.model.sftp.pending_download.clear();
                                    view.model.dialog = Dialog::None;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sftp-dl-ok")
                            .primary()
                            .label(format!("{} {}", icons::FOLDER, crate::tr!("选择文件夹")))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_ok, cx, |view, _window, cx| {
                                    view.model.dialog = Dialog::SftpDownloadDir;
                                    cx.notify();
                                });
                            }),
                    ),
            )
    }

    fn sftp_download_dir_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak_cancel = self.weak.clone();
        let weak_ok = self.weak.clone();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.dialog_header(
                cx,
                format!("{} {}", icons::FOLDER, crate::tr!("选择下载保存目录")),
                None,
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(muted(cx))
                    .child(crate::tr!("即将打开系统目录选择器")),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("sftp-dir-cancel")
                            .label(format!("{} {}", icons::ERR, crate::tr!("取消")))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_cancel, cx, |view, _window, cx| {
                                    view.model.dialog = Dialog::None;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sftp-dir-ok")
                            .primary()
                            .label(format!("{} {}", icons::FILE, crate::tr!("选择文件")))
                            .on_click(move |_, _window, cx| {
                                let weak = weak_ok.clone();
                                cx.spawn(async move |cx| {
                                    let picked = rfd::FileDialog::new().pick_folder();
                                    if let Some(dir) = picked {
                                        let _ = weak.update(cx, |view, cx| {
                                            view.model.sftp_download(dir);
                                            cx.notify();
                                        });
                                    }
                                })
                                .detach();
                            }),
                    ),
            )
    }

    fn sftp_input_dialog(
        &mut self,
        kind: SftpInputKind,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = self.weak.clone();
        let weak_cancel = self.weak.clone();
        let input = self.sftp_inline_input.clone();
        let title = match &kind {
            SftpInputKind::Mkdir => crate::tr!("新建目录"),
            SftpInputKind::Rename(_) => crate::tr!("重命名"),
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.dialog_header(cx, format!("{} {}", icons::FOLDER, title), None))
            .child(Input::new(&input))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("sftp-input-cancel")
                            .label(format!("{} {}", icons::ERR, crate::tr!("取消")))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_cancel, cx, |view, _window, cx| {
                                    view.model.dialog = Dialog::None;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sftp-input-ok")
                            .primary()
                            .label(format!("{} {}", icons::OK, crate::tr!("确认")))
                            .on_click(move |_, _window, cx| {
                                let kind = kind.clone();
                                super::update_root(&weak, cx, move |view, _window, cx| {
                                    let text = view.sftp_inline_input.read(cx).value().to_string();
                                    match kind {
                                        SftpInputKind::Mkdir => view.model.sftp_mkdir(text),
                                        SftpInputKind::Rename(from) => {
                                            view.model.sftp_rename(from, text)
                                        }
                                    }
                                    cx.notify();
                                });
                            }),
                    ),
            )
    }

    fn sftp_file_picker_dialog(
        &mut self,
        folders: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak_cancel = self.weak.clone();
        let weak_ok = self.weak.clone();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.dialog_header(
                cx,
                format!("{} {}", icons::UPLOAD, crate::tr!("SFTP 上传")),
                None,
            ))
            .child(div().text_xs().text_color(muted(cx)).child(crate::tr!(
                "选择要上传到当前远端目录的文件或文件夹，支持断点续传"
            )))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("sftp-up-cancel")
                            .label(format!("{} {}", icons::ERR, crate::tr!("取消")))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_cancel, cx, |view, _window, cx| {
                                    view.model.dialog = Dialog::None;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sftp-up-ok")
                            .primary()
                            .label(format!("{} {}", icons::FILE, crate::tr!("选择文件")))
                            .on_click(move |_, _window, cx| {
                                let weak = weak_ok.clone();
                                cx.spawn(async move |cx| {
                                    let paths: Vec<PathBuf> = if folders {
                                        rfd::FileDialog::new().pick_folder().into_iter().collect()
                                    } else {
                                        rfd::FileDialog::new().pick_files().unwrap_or_default()
                                    };
                                    if !paths.is_empty() {
                                        let _ = weak.update(cx, |view, cx| {
                                            view.model.sftp_upload(paths, folders);
                                            view.model.dialog = Dialog::None;
                                            cx.notify();
                                        });
                                    }
                                })
                                .detach();
                            }),
                    ),
            )
    }
}
