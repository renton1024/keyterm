//! 完全独立的 GPUI 渲染前端：原生 GPUI 窗口 + gpui-kit 成熟组件，
//! 不承载、不转换、不绘制任何 cpui 界面。

use gpui::prelude::*;
mod dialogs;
mod footer;
mod hosts;
mod icons;
mod menu;
mod model;
mod motion;
mod select;
mod sftp;
mod sidebar;
mod terminal;
mod theme;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::{
    AnyWindowHandle, App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable, Modifiers,
    Render, SharedString, WeakEntity, Window, WindowOptions, div, px, size,
};
use gpui_kit::component::{ActiveTheme as _, Root, Theme};

use crate::config::{self, AppearanceMode};
use crate::ipc::IpcServer;

pub use self::model::{Dialog, EditorFields, Model, Notice, SettingsTab, SftpInputKind};

/// 主窗口句柄，供只有 `&mut App` 的事件回调（`Button::on_click` 等）安全更新 RootView。
static MAIN_WINDOW: Mutex<Option<AnyWindowHandle>> = Mutex::new(None);

/// 拖拽调整侧栏宽度时使用的内部拖拽标记。
struct SidebarResize;
/// 拖拽调整 SFTP 面板宽度时使用的内部拖拽标记。
struct SftpResize;

/// 可拖拽分隔条宽度（逻辑像素）。
const RESIZER_WIDTH: f32 = 6.0;

/// 在事件回调中更新 RootView，同时提供 `&mut Window` 与 `Context<RootView>`。
///
/// GPUI 分发输入事件时会把当前窗口从 `App` 中取出并压入 `window_update_stack`，
/// 因此在 `on_click` / `on_key_down` 等回调里同步调用 `MAIN_WINDOW.update(cx, ...)`
/// 会失败（"window not found"），导致所有按钮静默失效。
/// 用 `cx.defer` 推迟到当前 effect 周期结束、窗口归还 `App` 后再执行。
pub(crate) fn update_root<T: 'static>(
    weak: &WeakEntity<T>,
    cx: &mut App,
    f: impl FnOnce(&mut T, &mut Window, &mut Context<T>) + 'static,
) {
    let weak = weak.clone();
    cx.defer(move |cx| {
        let Some(handle) = MAIN_WINDOW.lock().ok().and_then(|slot| *slot) else {
            eprintln!("[keyterm] update_root: main window handle missing");
            return;
        };
        if let Err(err) = handle.update(cx, |_, window, cx| {
            let _ = weak.update(cx, |view, cx| f(view, window, cx));
        }) {
            eprintln!("[keyterm] update_root: {err:#}");
        }
    });
}

/// 启动独立的 GPUI 前端。
pub fn run(ipc: Option<IpcServer>, initial_connect: Option<String>) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::install(cx);
            menu::install(cx);
            let settings = config::load_settings();
            apply_appearance(&settings.appearance, cx);
            theme::apply_fonts(&settings, cx);
            let wake_flag = Arc::new(AtomicBool::new(false));
            let weak_wake = Arc::clone(&wake_flag);
            if let Some(ipc) = &ipc {
                ipc.set_waker(Arc::new(move || {
                    weak_wake.store(true, std::sync::atomic::Ordering::Release)
                }));
            }
            let model = Model::new(ipc, initial_connect, wake_flag);
            let options = WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1040.0), px(640.0)),
                    cx,
                ))),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some(SharedString::new("Keyterm")),
                    ..Default::default()
                }),
                is_resizable: true,
                is_minimizable: true,
                focus: true,
                show: true,
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
                if let Ok(mut slot) = MAIN_WINDOW.lock() {
                    *slot = Some(window.window_handle());
                }
                let view = cx.new(|cx| RootView::new(model, window, cx));
                start_ticker(view.downgrade(), cx);
                cx.new(|cx| Root::new(view, window, cx))
            })
            .detach();
            cx.activate(true);
        });
}

pub(crate) fn apply_appearance(mode: &AppearanceMode, cx: &mut App) {
    match mode {
        AppearanceMode::System => Theme::sync_system_appearance(None, cx),
        AppearanceMode::Light => Theme::change(gpui_kit::component::ThemeMode::Light, None, cx),
        AppearanceMode::Dark => Theme::change(gpui_kit::component::ThemeMode::Dark, None, cx),
    }
}

fn start_ticker(weak: WeakEntity<RootView>, cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
            let _ = weak.update(cx, |view, cx| {
                view.tick(cx);
            });
        }
    })
    .detach();
}

pub struct RootView {
    pub model: Model,
    pub weak: WeakEntity<RootView>,
    pub focus_handle: FocusHandle,
    pub search_input: Entity<gpui_kit::component::input::InputState>,
    pub sftp_path_input: Entity<gpui_kit::component::input::InputState>,
    pub sftp_inline_input: Entity<gpui_kit::component::input::InputState>,
    pub editor_inputs: EditorInputs,
    pub editor_forward_inputs: Vec<ForwardInputs>,
    pub credential_inputs: CredentialInputs,
    /// 会话认证提示（密码 / keyboard-interactive）的动态输入控件。
    pub prompt_inputs: Vec<Entity<gpui_kit::component::input::InputState>>,
    pub prompt_remember: bool,
    pub tmux_input: Entity<gpui_kit::component::input::InputState>,
    pub choice_selects: [select::ChoiceState; 9],
    /// 记录上一次点击的主机行，用于点击计数因重绘丢失时兜底识别双击。
    pub last_host_click: Option<(String, Instant)>,
}

pub struct EditorInputs {
    pub name: Entity<gpui_kit::component::input::InputState>,
    pub host: Entity<gpui_kit::component::input::InputState>,
    pub port: Entity<gpui_kit::component::input::InputState>,
    pub user: Entity<gpui_kit::component::input::InputState>,
    pub identity: Entity<gpui_kit::component::input::InputState>,
    pub group: Entity<gpui_kit::component::input::InputState>,
    pub jump: Entity<gpui_kit::component::input::InputState>,
    pub extra_args: Entity<gpui_kit::component::input::InputState>,
    pub note: Entity<gpui_kit::component::input::InputState>,
    pub password: Entity<gpui_kit::component::input::InputState>,
    pub passphrase: Entity<gpui_kit::component::input::InputState>,
}

/// 端口转发规则行的输入控件，按 `model.editor.forwards` 顺序一一对应。
pub struct ForwardInputs {
    pub bind: Entity<gpui_kit::component::input::InputState>,
    pub listen_port: Entity<gpui_kit::component::input::InputState>,
    pub target_host: Entity<gpui_kit::component::input::InputState>,
    pub target_port: Entity<gpui_kit::component::input::InputState>,
}

pub struct CredentialInputs {
    pub password: Entity<gpui_kit::component::input::InputState>,
    pub passphrase: Entity<gpui_kit::component::input::InputState>,
}

impl RootView {
    fn new(model: Model, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input = cx.new(|cx| {
            gpui_kit::component::input::InputState::new(window, cx)
                .placeholder(crate::tr!("搜索主机…（⌘F）"))
        });
        let sftp_path_input = cx.new(|cx| {
            gpui_kit::component::input::InputState::new(window, cx)
                .placeholder(crate::tr!("远端目标目录"))
        });
        let sftp_inline_input =
            cx.new(|cx| gpui_kit::component::input::InputState::new(window, cx));
        let tmux_input = cx.new(|cx| {
            gpui_kit::component::input::InputState::new(window, cx)
                .placeholder(crate::tr!("会话名称"))
        });
        let mk = |window: &mut Window, cx: &mut Context<Self>, placeholder: &'static str| {
            cx.new(|cx| {
                gpui_kit::component::input::InputState::new(window, cx).placeholder(placeholder)
            })
        };
        let editor_inputs = EditorInputs {
            name: mk(window, cx, crate::tr!("别名")),
            host: mk(window, cx, crate::tr!("主机地址")),
            port: mk(window, cx, "22"),
            user: mk(window, cx, crate::tr!("用户名")),
            identity: mk(window, cx, crate::tr!("证书 / 私钥路径")),
            group: mk(window, cx, crate::tr!("分组")),
            jump: mk(window, cx, crate::tr!("跳板机（可选）")),
            extra_args: mk(window, cx, crate::tr!("额外 SSH 参数（可选）")),
            note: mk(window, cx, crate::tr!("备注")),
            password: cx.new(|cx| {
                gpui_kit::component::input::InputState::new(window, cx)
                    .placeholder(crate::tr!("登录密码"))
                    .masked(true)
            }),
            passphrase: cx.new(|cx| {
                gpui_kit::component::input::InputState::new(window, cx)
                    .placeholder(crate::tr!("私钥口令"))
                    .masked(true)
            }),
        };
        let credential_inputs = CredentialInputs {
            password: cx.new(|cx| {
                gpui_kit::component::input::InputState::new(window, cx)
                    .placeholder(crate::tr!("登录密码"))
                    .masked(true)
            }),
            passphrase: cx.new(|cx| {
                gpui_kit::component::input::InputState::new(window, cx)
                    .placeholder(crate::tr!("私钥口令"))
                    .masked(true)
            }),
        };
        let choice_selects = select::ChoiceKind::ALL
            .map(|kind| select::new_state(kind, kind.current_value(&model.settings), window, cx));
        for (kind, state) in select::ChoiceKind::ALL.iter().zip(choice_selects.iter()) {
            let kind = *kind;
            cx.subscribe(state, move |view, _state, event, cx| {
                if let select::ChoiceConfirm::Confirm(Some(value)) = event {
                    view.apply_choice(kind, value, cx);
                }
            })
            .detach();
        }
        let weak = cx.weak_entity();
        let mut view = Self {
            model,
            weak: weak.clone(),
            focus_handle: cx.focus_handle(),
            search_input,
            sftp_path_input,
            sftp_inline_input,
            editor_inputs,
            editor_forward_inputs: Vec::new(),
            credential_inputs,
            prompt_inputs: Vec::new(),
            prompt_remember: false,
            tmux_input,
            choice_selects,
            last_host_click: None,
        };
        view.sync_terminal_viewport(window);
        menu::register_actions(cx, &weak);
        view
    }

    /// 终端正文之外的固定 UI 占用（逻辑像素）：
    /// 底部状态栏 33（含 1px 上边框）+ 终端标签栏 39 + 正文上下内边距 16 = 88，
    /// 额外预留 4px 安全余量，确保最底部的命令行输入行不会被状态栏遮挡。
    /// 连接状态与字号恢复操作已统一放在底部状态栏，终端内不再附加状态行。
    const TERMINAL_CHROME_HEIGHT: f32 = 92.0;
    /// 终端正文水平内边距与边框。
    const TERMINAL_CHROME_WIDTH: f32 = 18.0;
    /// 终端标签栏高度 + 正文上内边距，用于窗口鼠标坐标换算。
    pub(crate) const TERMINAL_BODY_TOP: f32 = 46.0;

    /// 侧栏右缘拖拽分隔条。
    fn sidebar_resizer(&self, cx: &App) -> impl IntoElement {
        let weak = self.weak.clone();
        if self.model.sidebar_collapsed {
            return div().id("gpu-sidebar-resizer-empty").hidden();
        }
        div()
            .id("gpu-sidebar-resizer")
            .w(px(6.0))
            .h_full()
            .flex_shrink_0()
            .cursor_col_resize()
            .bg(border_color(cx))
            .on_drag(SidebarResize, |_, _, _, cx| cx.new(|_| gpui::Empty))
            .on_drag_move::<SidebarResize>(move |event, _window, cx| {
                let width = event.event.position.x;
                update_root(&weak, cx, move |view, _, cx| {
                    view.model.sidebar_width = (width.to_f64() as f32).clamp(180.0, 440.0);
                    cx.notify();
                });
            })
    }

    /// SFTP 面板左缘拖拽分隔条。
    fn sftp_resizer(&self, window: &Window, cx: &App) -> impl IntoElement {
        let weak = self.weak.clone();
        if !self.model.sftp.open {
            return div().id("gpu-sftp-resizer-empty").hidden();
        }
        let inner_width = window.inner_window_bounds().get_bounds().size.width;
        div()
            .id("gpu-sftp-resizer")
            .w(px(6.0))
            .h_full()
            .flex_shrink_0()
            .cursor_col_resize()
            .bg(border_color(cx))
            .on_drag(SftpResize, |_, _, _, cx| cx.new(|_| gpui::Empty))
            .on_drag_move::<SftpResize>(move |event, _window, cx| {
                let width = inner_width - event.event.position.x;
                update_root(&weak, cx, move |view, _, cx| {
                    view.model.sftp_width = (width.to_f64() as f32).clamp(300.0, 640.0);
                    cx.notify();
                });
            })
    }

    /// 按窗口实际可用区域同步终端行列，保证初次连接与缩放窗口时终端填满主区域。
    fn sync_terminal_viewport(&mut self, window: &Window) {
        let inner = window.inner_window_bounds().get_bounds().size;
        let sidebar = if self.model.sidebar_collapsed {
            0.0
        } else {
            self.model.sidebar_width + RESIZER_WIDTH
        };
        let sftp = if self.model.sftp.open {
            self.model.sftp_width + RESIZER_WIDTH
        } else {
            0.0
        };
        let height = (inner.height.to_f64() as f32 - Self::TERMINAL_CHROME_HEIGHT).max(0.0);
        let width =
            (inner.width.to_f64() as f32 - sidebar - sftp - Self::TERMINAL_CHROME_WIDTH).max(0.0);
        self.model.set_terminal_viewport((height, width));
    }

    pub fn tick(&mut self, cx: &mut Context<Self>) {
        let clipboard_read = || cx.read_from_clipboard().and_then(|item| item.text());
        let outcome = self.model.tick(clipboard_read, |text| {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_string()));
        });
        if outcome.focus_window {
            cx.activate(true);
        }
        if outcome.redraw {
            cx.notify();
        }
    }

    /// 同步编辑器输入控件到当前 EditorFields。
    pub fn sync_editor_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let f = &self.model.editor;
        let values: Vec<(Entity<gpui_kit::component::input::InputState>, String)> = vec![
            (self.editor_inputs.name.clone(), f.name.clone()),
            (self.editor_inputs.host.clone(), f.host.clone()),
            (self.editor_inputs.port.clone(), f.port.clone()),
            (self.editor_inputs.user.clone(), f.user.clone()),
            (self.editor_inputs.identity.clone(), f.identity.clone()),
            (self.editor_inputs.group.clone(), f.group.clone()),
            (self.editor_inputs.jump.clone(), f.jump.clone()),
            (self.editor_inputs.extra_args.clone(), f.extra_args.clone()),
            (self.editor_inputs.note.clone(), f.note.clone()),
            (self.editor_inputs.password.clone(), f.password.clone()),
            (self.editor_inputs.passphrase.clone(), f.passphrase.clone()),
        ];
        for (state, value) in values {
            if state.read(cx).value().as_ref() != value.as_str() {
                state.update(cx, |input, cx| input.set_value(value, window, cx));
            }
        }
    }

    /// 同步端口转发规则行的输入控件与 `model.editor.forwards`。
    pub fn sync_forward_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let forwards = self.model.editor.forwards.clone();
        while self.editor_forward_inputs.len() > forwards.len() {
            self.editor_forward_inputs.pop();
        }
        while self.editor_forward_inputs.len() < forwards.len() {
            let row = ForwardInputs {
                bind: cx.new(|cx| {
                    gpui_kit::component::input::InputState::new(window, cx).placeholder("127.0.0.1")
                }),
                listen_port: cx.new(|cx| {
                    gpui_kit::component::input::InputState::new(window, cx)
                        .placeholder(crate::tr!("监听端口"))
                }),
                target_host: cx.new(|cx| {
                    gpui_kit::component::input::InputState::new(window, cx)
                        .placeholder(crate::tr!("目标主机"))
                }),
                target_port: cx.new(|cx| {
                    gpui_kit::component::input::InputState::new(window, cx)
                        .placeholder(crate::tr!("目标端口"))
                }),
            };
            self.editor_forward_inputs.push(row);
        }
        for (i, forward) in forwards.iter().enumerate() {
            let row = &self.editor_forward_inputs[i];
            let values = [
                (row.bind.clone(), forward.bind.clone()),
                (
                    row.listen_port.clone(),
                    if forward.listen_port > 0 {
                        forward.listen_port.to_string()
                    } else {
                        String::new()
                    },
                ),
                (row.target_host.clone(), forward.target_host.clone()),
                (
                    row.target_port.clone(),
                    if forward.target_port > 0 {
                        forward.target_port.to_string()
                    } else {
                        String::new()
                    },
                ),
            ];
            for (state, value) in values {
                if state.read(cx).value().as_ref() != value.as_str() {
                    state.update(cx, |input, cx| input.set_value(value, window, cx));
                }
            }
        }
    }

    /// 从端口转发输入控件回读到 `model.editor.forwards`。
    pub fn read_forward_inputs(&mut self, cx: &Context<Self>) {
        for (forward, row) in self
            .model
            .editor
            .forwards
            .iter_mut()
            .zip(self.editor_forward_inputs.iter())
        {
            forward.bind = row.bind.read(cx).value().to_string();
            forward.listen_port = row.listen_port.read(cx).value().trim().parse().unwrap_or(0);
            forward.target_host = row.target_host.read(cx).value().to_string();
            forward.target_port = row.target_port.read(cx).value().trim().parse().unwrap_or(0);
        }
    }

    /// 从编辑器输入控件回读到 EditorFields。
    pub fn read_editor_inputs(&mut self, cx: &Context<Self>) {
        self.read_forward_inputs(cx);
        let f = &mut self.model.editor;
        f.name = self.editor_inputs.name.read(cx).value().to_string();
        f.host = self.editor_inputs.host.read(cx).value().to_string();
        f.port = self.editor_inputs.port.read(cx).value().to_string();
        f.user = self.editor_inputs.user.read(cx).value().to_string();
        f.identity = self.editor_inputs.identity.read(cx).value().to_string();
        f.group = self.editor_inputs.group.read(cx).value().to_string();
        f.jump = self.editor_inputs.jump.read(cx).value().to_string();
        f.extra_args = self.editor_inputs.extra_args.read(cx).value().to_string();
        f.note = self.editor_inputs.note.read(cx).value().to_string();
        f.password = self.editor_inputs.password.read(cx).value().to_string();
        f.passphrase = self.editor_inputs.passphrase.read(cx).value().to_string();
    }

    pub fn sync_credential_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let password = self.model.credential.password.clone();
        let passphrase = self.model.credential.passphrase.clone();
        if self.credential_inputs.password.read(cx).value().as_ref() != password.as_str() {
            self.credential_inputs
                .password
                .update(cx, |i, cx| i.set_value(password, window, cx));
        }
        if self.credential_inputs.passphrase.read(cx).value().as_ref() != passphrase.as_str() {
            self.credential_inputs
                .passphrase
                .update(cx, |i, cx| i.set_value(passphrase, window, cx));
        }
    }

    pub fn read_credential_inputs(&mut self, cx: &Context<Self>) {
        self.model.credential.password =
            self.credential_inputs.password.read(cx).value().to_string();
        self.model.credential.passphrase = self
            .credential_inputs
            .passphrase
            .read(cx)
            .value()
            .to_string();
    }

    /// 按认证提示的字段数准备输入控件；已存在的控件保持内容，避免重绘丢失输入。
    pub fn sync_prompt_inputs(
        &mut self,
        count: usize,
        masked: impl Fn(usize) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        while self.prompt_inputs.len() > count {
            self.prompt_inputs.pop();
        }
        while self.prompt_inputs.len() < count {
            let is_masked = masked(self.prompt_inputs.len());
            self.prompt_inputs.push(cx.new(|cx| {
                let mut input = gpui_kit::component::input::InputState::new(window, cx);
                if is_masked {
                    input = input.masked(true);
                }
                input
            }));
        }
    }

    pub fn read_prompt_inputs(&self, cx: &Context<Self>) -> Vec<String> {
        self.prompt_inputs
            .iter()
            .map(|input| input.read(cx).value().to_string())
            .collect()
    }

    pub fn clear_prompt_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for input in &self.prompt_inputs {
            input.update(cx, |state, cx| state.set_value(String::new(), window, cx));
        }
        self.prompt_remember = false;
    }

    fn handle_shortcuts(
        &mut self,
        k: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let m = k.modifiers;
        if self.model.dialog != Dialog::None {
            if k.key == "escape" {
                if let Dialog::Prompt(id) = &self.model.dialog {
                    let id = id.clone();
                    self.model.cancel_prompt(&id);
                    self.clear_prompt_inputs(window, cx);
                } else {
                    self.model.dialog = Dialog::None;
                }
                cx.notify();
                return true;
            }
            return false;
        }
        if cmd(&m) {
            match k.key.as_str() {
                "n" => {
                    self.model.editor = EditorFields::new();
                    self.model.dialog = Dialog::Editor;
                }
                "f" => {
                    let input = self.search_input.clone();
                    input.update(cx, |i, cx| i.focus(window, cx));
                }
                "," => self.model.dialog = Dialog::Settings,
                "0" => {
                    self.model.terminal.target_font_size =
                        crate::embedded::termwiz_screen::DEFAULT_FONT_SIZE;
                    self.model.terminal.font_dirty = true;
                    self.model.terminal.last_font_change = Some(std::time::Instant::now());
                }
                "r" => {
                    self.model.latency.probe_all(&self.model.config.hosts);
                    self.model.last_probe = std::time::Instant::now();
                }
                "w" if self.model.terminal_open => self.model.close_active_session(),
                "s" if self.model.terminal_open && m.shift => {
                    if self.model.sftp.open {
                        self.model.sftp.open = false;
                    } else {
                        self.model.open_sftp_for_active();
                    }
                }
                "t" if self.model.terminal_open => {
                    if m.shift {
                        self.model.tmux_name.clear();
                        self.model.dialog = Dialog::TmuxNew;
                    } else {
                        self.model.tmux_list();
                        self.model.dialog = Dialog::TmuxSessions;
                    }
                }
                "e" => {
                    if let Some(host) = self.model.selected_host() {
                        self.model.editor = EditorFields::from_host(&host);
                        self.model.dialog = Dialog::Editor;
                    }
                }
                "backspace" | "delete" => {
                    if let Some(host) = self.model.selected_host() {
                        self.model.dialog = Dialog::Delete(host.id);
                    }
                }
                "c" => {
                    if let Some(host) = self.model.selected_host() {
                        let cmd = self.model.copy_command(host);
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(cmd.clone()));
                        self.model
                            .toast(Notice::ok(crate::tr!("已复制 ssh 命令到剪贴板")));
                    }
                }
                _ => return false,
            }
            cx.notify();
            return true;
        }
        if k.key == "enter" && !self.model.terminal_open {
            if let Some(host) = self.model.selected_host() {
                self.model.begin_connect(host);
            }
            cx.notify();
            return true;
        }
        false
    }
}

impl Focusable for RootView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text_scale = self.model.settings.text_scale.factor().unwrap_or(1.0);
        let zoom = self.model.settings.ui_zoom;
        window.set_rem_size(px(16.0 * zoom * text_scale));
        self.sync_terminal_viewport(window);
        let weak = self.weak.clone();
        let view = div()
            .id("keyterm-root")
            .w_full()
            .flex_1()
            .min_h_0()
            .flex()
            .bg(cx.theme().colors.background)
            .text_color(cx.theme().colors.foreground)
            .track_focus(&self.focus_handle)
            .on_key_down(move |event, _window, cx| {
                let keystroke = event.keystroke.clone();
                update_root(&weak, cx, move |view, window, cx| {
                    view.handle_shortcuts(&keystroke, window, cx);
                });
            })
            .child(self.sidebar(window, cx))
            .child(self.sidebar_resizer(cx))
            .child(motion::rise_in(
                div()
                    .id("keyterm-main")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .child(self.hosts(window, cx))
                    .child(self.terminal(window, cx))
                    .child(self.sftp_resizer(window, cx))
                    .child(self.sftp(window, cx)),
                "gpu-main-enter",
                80,
                22.0,
                460,
                false,
            ));

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(view)
            .child(motion::rise_in(
                self.footer(window, cx),
                "gpu-footer-enter",
                150,
                26.0,
                440,
                false,
            ))
            .child(self.dialogs(window, cx))
    }
}

/// 结合平台点击计数与短时间内的重复点击判定双击，避免界面重绘导致 clickCount 丢失。
pub(crate) fn is_double_click(
    last: &mut Option<(String, Instant)>,
    key: String,
    native_click_count: usize,
) -> bool {
    let now = Instant::now();
    let double = native_click_count >= 2
        || last.as_ref().is_some_and(|(prev, at)| {
            prev == &key && now.duration_since(*at) <= Duration::from_millis(450)
        });
    if double {
        *last = None;
    } else {
        *last = Some((key, now));
    }
    double
}

fn cmd(m: &Modifiers) -> bool {
    if cfg!(target_os = "macos") {
        m.platform
    } else {
        m.control
    }
}

fn border_color(cx: &App) -> gpui::Hsla {
    cx.theme().colors.border
}

fn accent(cx: &App) -> gpui::Hsla {
    cx.theme().colors.accent
}

fn muted(cx: &App) -> gpui::Hsla {
    cx.theme().colors.muted_foreground
}

fn danger(cx: &App) -> gpui::Hsla {
    cx.theme().colors.danger
}

fn success(cx: &App) -> gpui::Hsla {
    cx.theme().colors.success
}

fn warning(cx: &App) -> gpui::Hsla {
    cx.theme().colors.warning
}

fn foreground(cx: &App) -> gpui::Hsla {
    cx.theme().colors.foreground
}

fn surface(cx: &App) -> gpui::Hsla {
    cx.theme().colors.list
}

fn surface_hover(cx: &App) -> gpui::Hsla {
    cx.theme().colors.list_hover
}

fn selected_surface(cx: &App) -> gpui::Hsla {
    cx.theme().colors.list_active
}

fn selected_border(cx: &App) -> gpui::Hsla {
    cx.theme().colors.list_active_border
}

#[cfg(test)]
mod tests {
    extern crate gpui as gpui_real;
    use super::{MAIN_WINDOW, RootView, is_double_click, update_root};
    use gpui_real::{
        Context, InteractiveElement as _, IntoElement, Render, StatefulInteractiveElement as _,
        Styled as _, TestAppContext, Window, div, point, px, size,
    };

    struct ClickTarget {
        updated: bool,
    }

    impl Render for ClickTarget {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let weak = cx.weak_entity();
            div()
                .id("click-target")
                .w(px(100.0))
                .h(px(100.0))
                .on_click(move |_, _, cx| {
                    update_root(&weak, cx, |view, _, _| view.updated = true);
                })
        }
    }

    /// 回归测试：GPUI 事件分发期间窗口在 `window_update_stack` 上，
    /// 同步 `AnyWindowHandle::update` 会失败；`update_root` 必须延迟到
    /// 窗口归还 App 后才能生效，否则界面上所有按钮都会静默无反应。
    #[test]
    fn update_root_applies_changes_from_event_callback() {
        let mut cx = TestAppContext::single();
        let (view, cx) = cx.add_window_view(|_, _| ClickTarget { updated: false });
        let handle = cx.update(|window, _| window.window_handle());
        *MAIN_WINDOW.lock().unwrap() = Some(handle);
        cx.simulate_resize(size(px(200.0), px(200.0)));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_click(point(px(10.0), px(10.0)), gpui_real::Modifiers::none());
        assert!(
            cx.read(|app| view.read(app).updated),
            "click callback did not update view"
        );
        *MAIN_WINDOW.lock().unwrap() = None;
    }

    #[test]
    fn terminal_grid_fills_available_viewport() {
        use super::model::terminal_grid;
        use crate::embedded::termwiz_screen::{DEFAULT_FONT_SIZE, line_height};

        let height = 640.0 - RootView::TERMINAL_CHROME_HEIGHT;
        let width = 1040.0 - 264.0 - RootView::TERMINAL_CHROME_WIDTH;
        let (rows, cols) = terminal_grid((height, width), DEFAULT_FONT_SIZE);
        assert_eq!(
            rows,
            (height / line_height(DEFAULT_FONT_SIZE)).floor() as u16
        );
        assert_eq!(cols, (width / (DEFAULT_FONT_SIZE * 0.6)).floor() as u16);
        assert!(
            rows >= 28,
            "default window should show ~30 rows, got {rows}"
        );
        assert!(
            cols >= 90,
            "default window should show ~100 cols, got {cols}"
        );

        let (min_rows, min_cols) = terminal_grid((0.0, 0.0), DEFAULT_FONT_SIZE);
        assert_eq!((min_rows, min_cols), (8, 24));
    }

    #[test]
    fn double_click_by_native_count_or_repeat_within_window() {
        let mut last = None;
        assert!(!is_double_click(&mut last, "host:a".into(), 1));
        assert!(is_double_click(&mut last, "host:a".into(), 1));
        assert!(last.is_none());

        assert!(!is_double_click(&mut last, "tree:Host(\"a\")".into(), 1));
        assert!(is_double_click(&mut last, "tree:Host(\"a\")".into(), 2));

        assert!(!is_double_click(&mut last, "host:b".into(), 1));
        assert!(!is_double_click(&mut last, "host:a".into(), 1));
        assert!(is_double_click(&mut last, "host:b".into(), 2));
    }
}
