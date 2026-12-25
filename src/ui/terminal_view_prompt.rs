//! 终端内联认证提示与 macOS Control 修饰键检测。

use cpui::{Key, Ui};

use crate::embedded::SessionManager;
use crate::embedded::session::AuthPrompt;

use super::TerminalViewState;

pub(super) enum PromptResult {
    None,
    Cancel,
    Answer {
        answers: Vec<String>,
        remember_password: bool,
    },
}

pub(super) fn render_prompt(
    ui: &mut Ui<'_>,
    manager: &SessionManager,
    state: &mut TerminalViewState,
) -> PromptResult {
    let Some(session) = manager.active() else {
        state.prompt_tag.clear();
        return PromptResult::None;
    };
    let Some(active) = session.prompt.as_ref() else {
        state.prompt_tag.clear();
        return PromptResult::None;
    };
    let tag = format!("{:?}", active.prompt);
    if state.prompt_tag != tag {
        state.prompt_tag = tag;
        state.prompt_input.clear();
        state.prompt_inputs.clear();
        state.remember_inline_password = false;
    }
    let prompt = active.prompt.clone();
    let mut result = PromptResult::None;
    let t = ui.theme();

    ui.row().w_fill().px(16).py(10).children(|ui| {
        ui.column()
            .w_fill()
            .gap(8)
            .rounded(10)
            .px(14)
            .py(12)
            .bg(t.surface)
            .children(|ui| match &prompt {
                AuthPrompt::HostKey { info, changed_from } => {
                    if let Some(old) = changed_from {
                        ui.text(tr!("⚠ 服务器主机密钥已变更"))
                            .font_semibold()
                            .text_color(t.danger);
                        ui.text(tfn!("上次指纹：{old}", old => old))
                            .text_sm()
                            .muted();
                    } else {
                        ui.text(tr!("首次连接该主机，请确认主机密钥指纹"))
                            .font_semibold();
                    }
                    ui.text(format_args!(
                        "{} · {}\n{}",
                        info.key_type, info.fingerprint, info.entry_line
                    ))
                    .text_sm();
                    ui.text(tr!("确认后将写入 ~/.ssh/known_hosts，与 OpenSSH 共用。"))
                        .text_sm()
                        .muted();
                    ui.row().w_fill().gap(8).children(|ui| {
                        if ui.button(tr!("信任并继续")).primary().clicked() {
                            result = PromptResult::Answer {
                                answers: vec!["trust".into()],
                                remember_password: false,
                            };
                        }
                        if ui.button(tr!("拒绝连接")).ghost().clicked() {
                            result = PromptResult::Cancel;
                        }
                    });
                }
                AuthPrompt::Password { instruction } => {
                    ui.text(instruction).font_semibold();
                    if ui.take_key(Key::Enter) {
                        result = PromptResult::Answer {
                            answers: vec![state.prompt_input.clone()],
                            remember_password: state.remember_inline_password,
                        };
                    }
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.text_input(&mut state.prompt_input)
                            .password()
                            .autofocus()
                            .w_fill()
                            .tooltip(tr!("输入密码后按回车登录"));
                        if ui.button(tr!("登录")).primary().clicked() {
                            result = PromptResult::Answer {
                                answers: vec![state.prompt_input.clone()],
                                remember_password: state.remember_inline_password,
                            };
                        }
                        if ui.button(tr!("取消")).ghost().clicked() {
                            result = PromptResult::Cancel;
                        }
                    });
                    ui.checkbox(
                        &mut state.remember_inline_password,
                        tr!("记住此密码（明文保存到当前主机配置，下次自动登录）"),
                    );
                }
                AuthPrompt::KeyboardInteractive {
                    name,
                    instruction,
                    prompts,
                } => {
                    ui.text(if name.is_empty() {
                        tr!("服务器要求交互式认证")
                    } else {
                        name
                    })
                    .font_semibold();
                    if !instruction.is_empty() {
                        ui.text(instruction).text_sm().muted();
                    }
                    if state.prompt_inputs.len() != prompts.len() {
                        state.prompt_inputs = vec![String::new(); prompts.len()];
                    }
                    for (i, (label, echo)) in prompts.iter().enumerate() {
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            ui.text(label).text_sm().w(160);
                            let mut input = ui.text_input(&mut state.prompt_inputs[i]);
                            if !echo {
                                input = input.password();
                            }
                            if i == 0 {
                                input = input.autofocus();
                            }
                            input.w_fill();
                        });
                    }
                    ui.row().w_fill().gap(8).children(|ui| {
                        if ui.button(tr!("确认")).primary().clicked() {
                            result = PromptResult::Answer {
                                answers: state.prompt_inputs.clone(),
                                remember_password: state.remember_inline_password,
                            };
                        }
                        if ui.button(tr!("取消")).ghost().clicked() {
                            result = PromptResult::Cancel;
                        }
                    });
                    ui.checkbox(
                        &mut state.remember_inline_password,
                        tr!("记住首项输入（明文保存到当前主机配置）"),
                    );
                }
            });
    });

    result
}

/// 读取 macOS 当前是否按住 Control。cpui 的 `Input` 只公开 Command 修饰键，
/// 但 CoreGraphics 的 HID 系统状态可直接查询，无需辅助功能权限。
#[cfg(target_os = "macos")]
pub(super) fn macos_control_held() -> bool {
    const HID_SYSTEM_STATE: i32 = 1;
    const CONTROL_MASK: u64 = 0x0004_0000;
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceFlagsState(source_type: i32) -> u64;
    }
    // SAFETY: CoreGraphics 已链接，参数为有效的事件源状态枚举值。
    unsafe { CGEventSourceFlagsState(HID_SYSTEM_STATE) & CONTROL_MASK != 0 }
}
