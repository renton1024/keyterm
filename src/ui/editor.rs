use cpui::{FileDialog, IconName, Ui};

use crate::model::{ForwardKind, Host, IdentityStatus, PortForward, extract_forwards, new_id};

use super::{Action, EDITOR_DIALOG, IDENTITY_FILE_DIALOG};

/// 端口转发规则在表单中的字符串草稿，允许输入过程中出现空值或非法数字。
pub(crate) struct ForwardDraft {
    kind: ForwardKind,
    bind: String,
    listen_port: String,
    target_host: String,
    target_port: String,
}

impl ForwardDraft {
    fn new(kind: ForwardKind) -> Self {
        let forward = PortForward::new(kind);
        Self {
            kind,
            bind: forward.bind,
            listen_port: String::new(),
            target_host: String::new(),
            target_port: String::new(),
        }
    }

    fn from_forward(forward: &PortForward) -> Self {
        Self {
            kind: forward.kind,
            bind: forward.bind.clone(),
            listen_port: if forward.listen_port > 0 {
                forward.listen_port.to_string()
            } else {
                String::new()
            },
            target_host: forward.target_host.clone(),
            target_port: if forward.target_port > 0 {
                forward.target_port.to_string()
            } else {
                String::new()
            },
        }
    }

    fn to_forward(&self) -> Result<PortForward, String> {
        let listen_port = self
            .listen_port
            .trim()
            .parse::<u16>()
            .map_err(|_| tr!("端口转发监听端口需为 1–65535 的数字"))?;
        let target_port = if self.kind == ForwardKind::Dynamic {
            0
        } else {
            self.target_port
                .trim()
                .parse::<u16>()
                .map_err(|_| tr!("端口转发目标端口需为 1–65535 的数字"))?
        };
        let forward = PortForward {
            kind: self.kind,
            bind: self.bind.trim().to_string(),
            listen_port,
            target_host: self.target_host.trim().to_string(),
            target_port,
        };
        forward.validate()?;
        Ok(forward)
    }
}

/// 新增 / 编辑表单的草稿状态，与视图一起内聚管理。
#[derive(Default)]
pub struct EditorState {
    pub id: Option<String>,
    pub name: String,
    pub host: String,
    pub port: String,
    pub user: String,
    pub identity: String,
    pub password: Option<String>,
    pub passphrase: Option<String>,
    pub note: String,
    pub group: String,
    pub favorite: bool,
    pub jump: String,
    pub extra_args: String,
    pub forwards: Vec<ForwardDraft>,
    pub last_used: u64,
    pub connect_count: u64,
    pub error: String,
}

impl EditorState {
    pub fn new() -> Self {
        Self {
            port: "22".into(),
            ..Default::default()
        }
    }

    pub fn new_in_group(group: impl Into<String>) -> Self {
        Self {
            group: group.into(),
            ..Self::new()
        }
    }

    pub fn from_host(host: &Host) -> Self {
        // 兼容旧配置：若主机没有结构化规则，将 extra_args 中的 -L / -R / -D 提取出来可视化编辑。
        let mut extra_args = host.extra_args.clone();
        let mut forwards = host.forwards.clone();
        if forwards.is_empty() {
            forwards = extract_forwards(&mut extra_args);
        }
        Self {
            id: Some(host.id.clone()),
            name: host.name.clone(),
            host: host.host.clone(),
            port: host.port.to_string(),
            user: host.user.clone(),
            identity: host.identity.clone(),
            password: host.password.clone(),
            passphrase: host.passphrase.clone(),
            note: host.note.clone(),
            group: host.group.clone(),
            favorite: host.favorite,
            jump: host.jump.clone(),
            extra_args,
            forwards: forwards.iter().map(ForwardDraft::from_forward).collect(),
            last_used: host.last_used,
            connect_count: host.connect_count,
            error: String::new(),
        }
    }

    pub fn is_edit(&self) -> bool {
        self.id.is_some()
    }

    pub fn has_saved_credentials(&self) -> bool {
        self.password
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
            || self
                .passphrase
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
    }

    /// 校验草稿并生成可保存的主机记录；失败时返回展示给用户的错误。
    pub fn validated_host(&self) -> Result<Host, String> {
        let port = match self.port.trim().parse::<u16>() {
            Ok(p) if p > 0 => p,
            _ => return Err(tr!("端口需为 1–65535 的数字").into()),
        };
        let forwards = self
            .forwards
            .iter()
            .map(ForwardDraft::to_forward)
            .collect::<Result<Vec<_>, _>>()?;
        let host = Host {
            id: self.id.clone().unwrap_or_else(new_id),
            name: self.name.trim().to_string(),
            host: self.host.trim().to_string(),
            port,
            user: self.user.trim().to_string(),
            identity: self.identity.trim().to_string(),
            password: self
                .password
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            passphrase: self
                .passphrase
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            note: self.note.trim().to_string(),
            group: self.group.trim().to_string(),
            favorite: self.favorite,
            jump: self.jump.trim().to_string(),
            extra_args: self.extra_args.trim().to_string(),
            forwards,
            last_used: self.last_used,
            connect_count: self.connect_count,
        };
        host.validate()?;
        Ok(host)
    }
}

/// 新增 / 编辑主机对话框；校验通过后返回 `Action::Save`。
pub fn show(ui: &mut Ui<'_>, state: &mut EditorState) -> Action {
    let t = ui.theme();
    let danger = t.danger;
    let saved = ui
        .dialog(EDITOR_DIALOG)
        .title(if state.is_edit() {
            tr!("编辑主机")
        } else {
            tr!("新增主机")
        })
        .children(|ui| {
            ui.column().w_fill().gap(10).children(|ui| {
                field(ui, tr!("名称"), |ui| {
                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        ui.text_input(&mut state.name)
                            .placeholder(tr!("例如：生产服务器"))
                            .w_fill()
                            .autofocus();
                        if ui
                            .button(if state.favorite {
                                tr!("★ 已收藏")
                            } else {
                                tr!("☆ 收藏")
                            })
                            .small()
                            .ghost()
                            .tooltip(tr!("收藏后置顶显示"))
                            .clicked()
                        {
                            state.favorite = !state.favorite;
                        }
                    });
                });

                field(ui, tr!("分组"), |ui| {
                    ui.text_input(&mut state.group)
                        .placeholder(tr!("例如：生产 / 开发 / 测试，留空为未分组"))
                        .w_fill();
                });

                ui.row().w_fill().gap(12).children(|ui| {
                    ui.column().w_fill().gap(5).children(|ui| {
                        ui.text(tr!("主机地址")).text_sm().font_medium();
                        ui.text_input(&mut state.host)
                            .placeholder(tr!("example.com 或 192.168.1.10"))
                            .mono()
                            .w_fill();
                    });
                    ui.column().w(96).gap(5).children(|ui| {
                        ui.text(tr!("端口")).text_sm().font_medium();
                        ui.text_input(&mut state.port)
                            .placeholder("22")
                            .mono()
                            .w_fill();
                    });
                });

                field(ui, tr!("用户名"), |ui| {
                    ui.text_input(&mut state.user)
                        .placeholder(tr!("留空则使用当前系统用户"))
                        .mono()
                        .w_fill();
                });

                field(ui, tr!("跳板机（可选）"), |ui| {
                    ui.text_input(&mut state.jump)
                        .placeholder(tr!(
                            "本启动器中的主机别名，或 user@host:port（多跳用逗号分隔）"
                        ))
                        .mono()
                        .w_fill();
                });

                field(ui, tr!("证书 / 私钥路径"), |ui| {
                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        ui.text_input(&mut state.identity)
                            .placeholder(tr!("留空则使用 ssh 默认密钥，例如 ~/.ssh/id_ed25519"))
                            .mono()
                            .w_fill();
                        if ui
                            .button("")
                            .icon(IconName::FolderOpen)
                            .icon_only()
                            .ghost()
                            .tooltip(tr!("选择私钥文件"))
                            .clicked()
                        {
                            ui.show_file_dialog(
                                IDENTITY_FILE_DIALOG,
                                FileDialog::open_file().title(tr!("选择私钥文件")),
                            );
                        }
                    });
                });
                if let Some([path]) = ui.file_dialog_result(IDENTITY_FILE_DIALOG) {
                    state.identity = path.to_string_lossy().into_owned();
                    state.error.clear();
                }
                match state.validated_host().map(|h| h.identity_status()) {
                    Ok(IdentityStatus::Missing) => {
                        ui.text(tr!("私钥文件不存在，请检查路径"))
                            .text_sm()
                            .text_color(danger);
                    }
                    Ok(IdentityStatus::Insecure) => {
                        ui.text(tr!("私钥权限过宽，建议执行 chmod 600"))
                            .text_sm()
                            .text_color(t.warning);
                    }
                    Ok(IdentityStatus::Invalid) => {
                        ui.text(tr!("私钥路径不是有效文件"))
                            .text_sm()
                            .text_color(danger);
                    }
                    _ => {}
                }

                ui.separator();
                ui.row()
                    .w_fill()
                    .items_center()
                    .justify_between()
                    .children(|ui| {
                        ui.text(tr!("端口转发（可选）")).text_sm().font_medium();
                        ui.row().gap(6).children(|ui| {
                            if ui.button(tr!("+ 本地 -L")).small().ghost().clicked() {
                                state.forwards.push(ForwardDraft::new(ForwardKind::Local));
                            }
                            if ui.button(tr!("+ 远程 -R")).small().ghost().clicked() {
                                state.forwards.push(ForwardDraft::new(ForwardKind::Remote));
                            }
                            if ui.button(tr!("+ SOCKS -D")).small().ghost().clicked() {
                                state.forwards.push(ForwardDraft::new(ForwardKind::Dynamic));
                            }
                        });
                    });
                let kind_options = [
                    (ForwardKind::Local, tr!("本地 -L")),
                    (ForwardKind::Remote, tr!("远程 -R")),
                    (ForwardKind::Dynamic, tr!("动态 -D")),
                ];
                let mut remove_forwards = Vec::new();
                for idx in 0..state.forwards.len() {
                    let forward = &mut state.forwards[idx];
                    ui.column().w_fill().gap(4).children(|ui| {
                        ui.row().w_fill().gap(6).items_center().children(|ui| {
                            ui.select(&mut forward.kind, &kind_options).w(112);
                            ui.text_input(&mut forward.bind)
                                .placeholder("127.0.0.1")
                                .mono()
                                .w_fill();
                            ui.text_input(&mut forward.listen_port)
                                .placeholder(tr!("监听端口"))
                                .mono()
                                .w(76);
                            if ui
                                .button("")
                                .icon(IconName::Trash)
                                .icon_only()
                                .small()
                                .ghost()
                                .tooltip(tr!("删除转发"))
                                .clicked()
                            {
                                remove_forwards.push(idx);
                            }
                        });
                        if forward.kind != ForwardKind::Dynamic {
                            ui.row().w_fill().gap(6).items_center().children(|ui| {
                                ui.text_input(&mut forward.target_host)
                                    .placeholder(tr!("目标主机"))
                                    .mono()
                                    .w_fill();
                                ui.text_input(&mut forward.target_port)
                                    .placeholder(tr!("目标端口"))
                                    .mono()
                                    .w(76);
                                ui.text("").w(76);
                            });
                        }
                    });
                }
                for idx in remove_forwards.into_iter().rev() {
                    state.forwards.remove(idx);
                }
                ui.text(tr!(
                    "本地 / 远程 / SOCKS5 转发在内置 SSH 与系统终端模式下均生效"
                ))
                .text_sm()
                .muted();

                field(ui, tr!("额外 SSH 参数（可选）"), |ui| {
                    ui.text_input(&mut state.extra_args)
                        .placeholder("-o ServerAliveInterval=60")
                        .mono()
                        .w_fill();
                });
                ui.text(tr!(
                    "内置 SSH 支持 -J / -L / -R / -D、SOCKS5 与常用 -o 选项；不支持的选项会明确提示"
                ))
                .text_sm()
                .muted();

                ui.separator();
                ui.text(tr!("登录凭证（可选）"))
                    .text_sm()
                    .font_medium()
                    .muted();
                optional_secret_field(
                    ui,
                    tr!("登录密码"),
                    &mut state.password,
                    tr!("留空则连接时输入；填写后自动登录"),
                );
                optional_secret_field(
                    ui,
                    tr!("私钥口令"),
                    &mut state.passphrase,
                    tr!("仅当私钥已加密时填写"),
                );
                if state.has_saved_credentials() {
                    ui.row().w_fill().justify_end().children(|ui| {
                        if ui
                            .button(tr!("清除已保存凭证"))
                            .small()
                            .ghost()
                            .tooltip(tr!("清空已保存的密码与私钥口令"))
                            .clicked()
                        {
                            state.password = None;
                            state.passphrase = None;
                        }
                    });
                }

                field(ui, tr!("备注"), |ui| {
                    ui.text_input(&mut state.note)
                        .placeholder(tr!("可选，便于区分用途"))
                        .w_fill();
                });

                if !state.error.is_empty() {
                    ui.text(&state.error).text_sm().text_color(danger);
                }
                ui.text(tr!(
                    "勾选或填写的密码与私钥口令会明文保存在当前主机配置文件中；\
                     留空则每次连接时由弹窗输入，系统终端模式始终由 ssh 交互提示。"
                ))
                .text_sm()
                .muted();
                ui.row().w_fill().justify_end().gap(8).children(|ui| {
                    if ui.button(tr!("取消")).clicked() {
                        ui.close_dialog(EDITOR_DIALOG);
                    }
                    ui.button(tr!("保存")).primary().clicked()
                })
            })
        });

    if saved != Some(true) {
        return Action::None;
    }
    match state.validated_host() {
        Ok(host) => Action::Save {
            host,
            is_edit: state.is_edit(),
        },
        Err(err) => {
            state.error = err;
            Action::None
        }
    }
}

/// 可选的密码类字段：与 `Option<String>` 双向同步，空输入视为不保存。
fn optional_secret_field(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut Option<String>,
    placeholder: &str,
) {
    field(ui, label, |ui| {
        let mut text = value.clone().unwrap_or_default();
        ui.text_input(&mut text)
            .password()
            .revealable()
            .w_fill()
            .placeholder(placeholder);
        *value = (!text.is_empty()).then_some(text);
    });
}

/// 统一的表单字段：标签在上、控件在下，整行占满对话框宽度。
fn field(ui: &mut Ui<'_>, label: &str, content: impl FnOnce(&mut Ui<'_>)) {
    ui.column().w_fill().gap(5).children(|ui| {
        ui.text(label).text_sm().font_medium();
        content(ui);
    });
}
