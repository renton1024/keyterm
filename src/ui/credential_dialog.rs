//! 双击主机后的凭证弹窗：可仅用于本次连接，或勾选后明文保存到当前配置文件。

use cpui::{Key, Ui};

use crate::model::Host;

use super::{Action, CREDENTIAL_DIALOG};

#[derive(Default)]
pub struct CredentialState {
    pub host: Option<Host>,
    pub password: String,
    pub passphrase: String,
    pub remember: bool,
}

impl CredentialState {
    pub fn begin(&mut self, host: Host) {
        self.remember = host.has_saved_credentials();
        self.password = host.password.clone().unwrap_or_default();
        self.passphrase = host.passphrase.clone().unwrap_or_default();
        self.host = Some(host);
    }

    pub fn clear(&mut self) {
        self.host = None;
        self.password.clear();
        self.passphrase.clear();
        self.remember = false;
    }
}

/// 凭证输入框；打开时输入焦点直接落在密码框上，回车或点「连接」即发起连接。
pub fn show(ui: &mut Ui<'_>, state: &mut CredentialState) -> Action {
    let Some(host) = state.host.clone() else {
        return Action::None;
    };
    let mut submit = false;
    let mut cancel = false;

    ui.dialog(CREDENTIAL_DIALOG)
        .title(tr!("连接凭证"))
        .children(|ui| {
            ui.column().w_fill().gap(12).children(|ui| {
                ui.column().w_fill().gap(3).children(|ui| {
                    ui.text(&host.name).font_semibold();
                    ui.text(format_args!("{}@{}:{}", host.user, host.host, host.port))
                        .text_sm()
                        .mono()
                        .muted();
                });

                ui.column().w_fill().gap(5).children(|ui| {
                    ui.text(tr!("登录密码")).text_sm().font_medium();
                    ui.text_input(&mut state.password)
                        .password()
                        .revealable()
                        .autofocus()
                        .w_fill()
                        .placeholder(tr!("留空则使用私钥 / ssh-agent 认证"));
                });

                if !host.identity.trim().is_empty() {
                    ui.column().w_fill().gap(5).children(|ui| {
                        ui.text(tr!("私钥口令（可选）")).text_sm().font_medium();
                        ui.text_input(&mut state.passphrase)
                            .password()
                            .revealable()
                            .w_fill()
                            .placeholder(tr!("仅当私钥已加密时填写"));
                    });
                }

                ui.checkbox(
                    &mut state.remember,
                    tr!("记住密码与私钥口令（明文保存到当前配置文件，下次自动登录）"),
                );
                ui.text(if state.remember {
                    tr!("勾选内容将明文写入当前主机配置文件；可在主机编辑中随时清除。")
                } else {
                    tr!("密码与口令仅用于本次连接，不会保存到配置文件。")
                })
                .text_sm()
                .muted();

                ui.row().w_fill().justify_end().gap(8).children(|ui| {
                    cancel = ui.button(tr!("取消")).clicked();
                    submit = ui.button(tr!("连接")).primary().clicked();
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
        state.clear();
        return Action::CancelCredential;
    }
    if submit {
        let password = std::mem::take(&mut state.password);
        let passphrase = std::mem::take(&mut state.passphrase);
        let remember = state.remember;
        state.clear();
        return Action::SubmitCredential {
            host,
            password: (!password.is_empty()).then_some(password),
            passphrase: (!passphrase.is_empty()).then_some(passphrase),
            remember,
        };
    }
    Action::None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clears_credentials_on_begin_and_cancel() {
        let mut state = CredentialState::default();
        let mut host: Host = serde_json::from_str("{}").unwrap();
        host.name = "prod".into();
        state.begin(host);
        state.password = "secret".into();
        state.passphrase = "key-pass".into();
        state.remember = true;
        state.clear();
        assert!(state.host.is_none());
        assert!(state.password.is_empty());
        assert!(state.passphrase.is_empty());
        assert!(!state.remember);
    }

    #[test]
    fn begin_prefills_saved_credentials() {
        let mut host: Host = serde_json::from_str("{}").unwrap();
        host.name = "prod".into();
        host.password = Some("secret".into());
        host.passphrase = Some("key-pass".into());
        let mut state = CredentialState::default();
        state.begin(host);
        assert!(state.remember);
        assert_eq!(state.password, "secret");
        assert_eq!(state.passphrase, "key-pass");
    }
}
