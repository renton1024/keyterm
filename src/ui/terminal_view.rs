//! 内嵌终端视图：多会话标签、VT100 画布、认证提示与滚动。

use std::time::Instant;

use cpui::{CursorIcon, Font, IconName, Key, Rect, Sizing, Ui};

use crate::embedded::SessionManager;
use crate::embedded::session::{AuthPrompt, SessionStatus};
use crate::embedded::terminal::{self};

pub const DEFAULT_ROWS: u16 = 28;
pub const DEFAULT_COLS: u16 = 96;

#[derive(Clone)]
pub struct TerminalSelection {
    pub session_id: String,
    pub range: terminal::Selection,
}

#[derive(Default)]
pub struct TerminalViewState {
    pub viewport: (f32, f32),
    pub cell_width: f32,
    pub prompt_input: String,
    pub prompt_inputs: Vec<String>,
    pub prompt_tag: String,
    pub last_revision: u64,
    pub scroll_offset: f32,
    pub selection: Option<TerminalSelection>,
    pub dragging: bool,
    pub term_rect: Rect,
    /// 未取整的连续目标字号，用于累加缓动后的微小滚轮增量。
    pub zoom_size: f32,
    /// 当前实际绘制的字号，逐帧指数逼近目标字号，实现平滑无极缩放。
    pub render_font_size: f32,
    pub last_frame: Option<Instant>,
    pub zoom_animating: bool,
    /// 已自动聚焦终端画布的会话，避免每帧重复抢焦点。
    pub focused_session_id: Option<String>,
    /// 内联认证提示中是否勾选「记住密码」。
    pub remember_inline_password: bool,
}

impl TerminalViewState {
    pub fn clear_selection(&mut self) {
        self.selection = None;
        self.dragging = false;
    }

    pub fn selected_text(&self, manager: &SessionManager) -> Option<String> {
        let sel = self.selection.as_ref()?;
        let session = manager.active()?;
        if sel.session_id != session.id || sel.range.is_empty() {
            return None;
        }
        let text = session.screen.selection_text(sel.range);
        (!text.is_empty()).then_some(text)
    }
}

pub enum TerminalAction {
    None,
    Switch(usize),
    Close(String),
    CopyOutput(String),
    CopySelection { text: String, notify: bool },
    SetFontSize(f32),
    RememberPassword { host_id: String, password: String },
    OpenSftp,
}

/// 将窗口坐标换算为终端逻辑行列；拖动超出画布时钳制到边界。
fn cell_at(
    rect: Rect,
    pointer: (f32, f32),
    cell_width: f32,
    font_size: f32,
    total_lines: usize,
    cols: usize,
) -> Option<terminal::CellPos> {
    let x = pointer.0 - rect.x;
    let y = pointer.1 - rect.y;
    if x < 0.0 || y < 0.0 || x > rect.w || y > rect.h || cell_width <= 0.0 {
        return None;
    }
    let row = ((y - 2.0) / terminal::line_height(font_size))
        .floor()
        .max(0.0) as usize;
    let col = ((x - terminal::TERMINAL_PADDING) / cell_width)
        .floor()
        .max(0.0) as usize;
    Some(terminal::CellPos {
        row: row.min(total_lines.saturating_sub(1)),
        col: col.min(cols),
    })
}

enum PromptResult {
    None,
    Cancel,
    Answer {
        answers: Vec<String>,
        remember_password: bool,
    },
}

impl TerminalViewState {
    pub fn dimensions(&self, font_size: f32) -> (u16, u16) {
        let cell_w = if self.cell_width > 0.0 {
            self.cell_width
        } else {
            font_size * 0.6
        };
        let cols = ((self.viewport.0 - 16.0) / cell_w)
            .floor()
            .clamp(24.0, 240.0) as u16;
        let rows = (self.viewport.1 / terminal::line_height(font_size))
            .floor()
            .clamp(8.0, 80.0) as u16;
        (rows, cols)
    }
}

/// 渲染内嵌终端页；返回需要由应用层处理的动作。
pub fn show(
    ui: &mut Ui<'_>,
    manager: &mut SessionManager,
    state: &mut TerminalViewState,
    target_font_size: f32,
    history_suggest: bool,
) -> TerminalAction {
    let mut action = TerminalAction::None;
    let mut user_input = false;

    // 逐帧向目标字号缓动；动画期间主动请求重绘，直到收敛。
    let now = Instant::now();
    let dt = state
        .last_frame
        .map_or(0.0, |prev| now.duration_since(prev).as_secs_f32());
    state.last_frame = Some(now);
    let mut font_size = if state.render_font_size <= 0.0 {
        target_font_size
    } else {
        terminal::smooth_font_size(state.render_font_size, target_font_size, dt)
    };
    state.zoom_animating = (font_size - target_font_size).abs() > 0.004;
    if !state.zoom_animating {
        font_size = target_font_size;
    }
    state.render_font_size = font_size;
    if state.zoom_animating {
        ui.request_repaint();
    }

    ui.column().fill().children(|ui| {
        // 会话标签栏
        ui.row()
            .w_fill()
            .px(14)
            .py(8)
            .items_center()
            .gap(6)
            .children(|ui| {
                let tabs: Vec<(usize, String, String, bool)> = manager
                    .sessions
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let dot = match s.status {
                            SessionStatus::Connected => "●",
                            SessionStatus::Disconnected(_) => "○",
                            _ => "◐",
                        };
                        (
                            i,
                            format!("{dot} {}", s.host.name),
                            s.id.clone(),
                            manager.active == Some(i),
                        )
                    })
                    .collect();
                for (index, label, id, active) in tabs {
                    let mut btn = ui.button(label).tooltip(tr!("切换到该会话"));
                    if active {
                        btn = btn.primary();
                    }
                    if btn.clicked() {
                        action = TerminalAction::Switch(index);
                    }
                    if ui
                        .button("")
                        .icon(IconName::Close)
                        .icon_only()
                        .ghost()
                        .tooltip(tr!("断开并关闭该会话"))
                        .clicked()
                    {
                        action = TerminalAction::Close(id);
                    }
                }
                ui.spacer();
                if let Some(session) = manager.active() {
                    if ui
                        .button("")
                        .icon(IconName::Upload)
                        .icon_only()
                        .ghost()
                        .tooltip(tr!("SFTP 上传文件 / 文件夹到远端"))
                        .clicked()
                    {
                        action = TerminalAction::OpenSftp;
                    }
                    if ui
                        .button("")
                        .icon(IconName::Copy)
                        .icon_only()
                        .ghost()
                        .tooltip(tr!("复制终端当前内容"))
                        .clicked()
                    {
                        action = TerminalAction::CopyOutput(session.screen.plain_text());
                    }
                }
            });
        ui.separator();

        // 认证 / 主机密钥提示
        let prompt_result = render_prompt(ui, manager, state);
        match &prompt_result {
            PromptResult::Cancel => {
                if let Some(session) = manager.active_mut() {
                    drop(session.prompt.take());
                }
                state.prompt_tag.clear();
            }
            PromptResult::Answer {
                answers,
                remember_password,
            } => {
                if let Some(session) = manager.active_mut()
                    && let Some(prompt) = session.prompt.take()
                {
                    if *remember_password
                        && let Some(password) = answers.first().filter(|s| !s.is_empty())
                    {
                        action = TerminalAction::RememberPassword {
                            host_id: session.host.id.clone(),
                            password: password.clone(),
                        };
                    }
                    state.prompt_input.clear();
                    state.prompt_inputs.clear();
                    state.prompt_tag.clear();
                    state.remember_inline_password = false;
                    prompt.answer(answers.clone());
                }
            }
            PromptResult::None => {}
        }

        // 终端画布（可滚动历史 + 拖选复制 + Ctrl/⌘ + 滚轮缓动缩放字号）
        if manager.active().is_some() {
            let line_height = terminal::line_height(font_size);
            let (rows, cols) = state.dimensions(font_size);
            let active_id = manager.active().map(|s| s.id.clone());
            let total_lines = manager.active().map_or(0, |s| s.screen.total_lines());
            let popup_data = if history_suggest {
                manager.active().and_then(|s| s.suggestion_popup())
            } else {
                None
            };
            let typed = manager
                .active()
                .map(|s| s.input_line.clone())
                .unwrap_or_default();
            let popup = popup_data
                .as_ref()
                .map(|(items, selected)| terminal::SuggestionPopup {
                    items,
                    selected: *selected,
                    typed: &typed,
                });
            let accept_suffix = popup.and_then(|popup| popup.suffix()).map(str::to_string);
            let popup_visible = accept_suffix.is_some();
            let active_selection = state
                .selection
                .as_ref()
                .filter(|s| active_id.as_deref() == Some(s.session_id.as_str()))
                .map(|s| s.range);
            let content_height = {
                let session = manager.active_mut().unwrap();
                let (current_rows, current_cols) = session.screen.size();
                if current_rows != rows || current_cols != cols {
                    session.screen.resize(rows, cols);
                    session.send_resize(rows, cols);
                }
                (session.screen.total_lines() as f32 * line_height).max(state.viewport.1.max(120.0))
            };

            // 拖选时用上一帧的画布矩形即时更新终点，避免高亮延迟一帧。
            if state.dragging
                && ui.input().down
                && let Some(pointer) = ui.pointer()
                && let Some(cell) = cell_at(
                    state.term_rect,
                    pointer,
                    state.cell_width,
                    font_size,
                    total_lines,
                    usize::from(cols),
                )
                && let Some(sel) = &mut state.selection
            {
                sel.range.end = terminal::CellPos {
                    row: cell.row,
                    col: cell.col + 1,
                };
            }

            let mut zoom_factor = None;
            let previous_offset = state.scroll_offset;
            let (_, scroll_area) = ui.scroll().w_fill().fill().children_with_response(|ui| {
                let term = ui
                    .canvas(Sizing::FILL, content_height)
                    .ime()
                    .keys(terminal::TERMINAL_KEYS)
                    .track_pointer()
                    .paint(|p| {
                        state.cell_width = p.measure(Font::mono(font_size), "M").max(6.0);
                        if let Some(session) = manager.active() {
                            let popup = p.response().focused().then_some(popup).flatten();
                            session.screen.paint(
                                p,
                                content_height,
                                p.response().focused(),
                                font_size,
                                active_selection,
                                popup,
                            );
                        }
                    });

                // 登录成功后自动把键盘焦点交给终端画布，无需再点一下即可直接输入命令。
                if let Some(session) = manager.active()
                    && session.status == SessionStatus::Connected
                    && state.focused_session_id.as_deref() != Some(session.id.as_str())
                {
                    ui.focus(&term);
                    state.focused_session_id = Some(session.id.clone());
                }

                // cpui 将 ⌘+滚轮（macOS）与 Ctrl+滚轮（其他平台）以及触控板捏合作为 pinch 上报。
                zoom_factor = ui.pinch_on(&term).map(|pinch| pinch.factor);
                // macOS 上 Ctrl+滚轮不走 pinch，单独读取修饰键状态。
                #[cfg(target_os = "macos")]
                if zoom_factor.is_none()
                    && term.hovered()
                    && macos_control_held()
                    && ui.input().scroll != 0.0
                {
                    zoom_factor = Some((-ui.input().scroll / 200.0).exp());
                }
                if let Some(factor) = zoom_factor {
                    // 设置界面或 ⌘0 改过字号时由应用层把 zoom_size 置 0，重新以目标字号为起点。
                    if state.zoom_size <= 0.0 {
                        state.zoom_size = target_font_size;
                    }
                    let next = terminal::zoom_font_size_exact(state.zoom_size, factor);
                    if (terminal::clamp_font_size(next) - target_font_size).abs() > 0.0005 {
                        state.zoom_size = next;
                        action = TerminalAction::SetFontSize(next);
                    }
                }

                let rect = term.rect();
                state.term_rect = rect;
                if term.hovered() || state.dragging {
                    ui.set_cursor(CursorIcon::Text);
                }
                let pointer_cell = ui.pointer().and_then(|p| {
                    cell_at(
                        rect,
                        p,
                        state.cell_width,
                        font_size,
                        total_lines,
                        usize::from(cols),
                    )
                });

                if term.pressed() {
                    if !state.dragging {
                        state.dragging = true;
                        if let Some(id) = &active_id {
                            state.selection = pointer_cell.map(|cell| TerminalSelection {
                                session_id: id.clone(),
                                range: terminal::Selection {
                                    start: cell,
                                    end: cell,
                                },
                            });
                        }
                    } else if let Some(cell) = pointer_cell
                        && let Some(sel) = &mut state.selection
                    {
                        sel.range.end = terminal::CellPos {
                            row: cell.row,
                            col: cell.col + 1,
                        };
                    }
                } else if state.dragging && !ui.input().down {
                    state.dragging = false;
                    if let Some(text) = state.selected_text(manager) {
                        action = TerminalAction::CopySelection {
                            text,
                            notify: false,
                        };
                    }
                }

                if term.clicked()
                    && let Some(cell) = pointer_cell
                    && let Some(id) = &active_id
                {
                    let range = match term.clicks() {
                        2 => manager
                            .active()
                            .and_then(|s| s.screen.word_range(cell.row, cell.col)),
                        3.. => Some((
                            0,
                            manager
                                .active()
                                .and_then(|s| s.screen.line_len(cell.row))
                                .unwrap_or(0),
                        )),
                        _ => None,
                    };
                    state.selection = range.map(|(from, to)| TerminalSelection {
                        session_id: id.clone(),
                        range: terminal::Selection {
                            start: terminal::CellPos {
                                row: cell.row,
                                col: from,
                            },
                            end: terminal::CellPos {
                                row: cell.row,
                                col: to,
                            },
                        },
                    });
                    if let Some(text) = state.selected_text(manager) {
                        action = TerminalAction::CopySelection {
                            text,
                            notify: false,
                        };
                    }
                }

                if let Some(session) = manager.active_mut() {
                    // 候选框可见时：↑↓ 选择、Tab / → 接受当前高亮、Esc 暂时收起。
                    let mut accept_tab = false;
                    let mut accept_right = false;
                    let mut skip_up = false;
                    let mut skip_down = false;
                    let mut skip_escape = false;
                    if popup_visible {
                        if ui.key_pressed_on(&term, Key::Up) {
                            session.move_suggestion(-1);
                            skip_up = true;
                        } else if ui.key_pressed_on(&term, Key::Down) {
                            session.move_suggestion(1);
                            skip_down = true;
                        } else if ui.key_pressed_on(&term, Key::Escape) {
                            session.dismiss_suggestions();
                            skip_escape = true;
                        } else if let Some(suffix) = accept_suffix.as_deref() {
                            accept_tab = ui.key_pressed_on(&term, Key::Tab);
                            accept_right = ui.key_pressed_on(&term, Key::Right);
                            if accept_tab || accept_right {
                                state.clear_selection();
                                session.send_input(suffix.as_bytes().to_vec());
                                user_input = true;
                            }
                        }
                    }
                    // cpui 不会把 Control/Option 组合键写入 Input::text，只留在 shortcuts；
                    // 终端在这里还原成控制字节（Ctrl+R 反向搜历史、Ctrl+A/E/L/D 等）。
                    let mut passthrough = Vec::new();
                    let mut consumed_alt_text = false;
                    for &shortcut in &ui.input().shortcuts {
                        if let Some(bytes) = terminal::shortcut_sequence(shortcut) {
                            // 非 macOS 上 Ctrl+C 已由 Key::Copy 处理，避免重复发送中断。
                            if cfg!(target_os = "macos")
                                || !shortcut.mods.ctrl
                                || shortcut.key != cpui::KeyCode::Char('c')
                            {
                                passthrough.extend(bytes);
                            }
                            consumed_alt_text |= shortcut.mods.alt;
                        }
                    }
                    if !passthrough.is_empty() {
                        state.clear_selection();
                        session.send_input(passthrough);
                        user_input = true;
                    }

                    if let Some(ime) = ui.ime_on(&term) {
                        let text = ime.text();
                        if !text.is_empty() && !consumed_alt_text {
                            state.clear_selection();
                            session.send_input(text.as_bytes().to_vec());
                            user_input = true;
                        }
                    }
                    for &key in terminal::TERMINAL_KEYS {
                        if (key == Key::Tab && accept_tab)
                            || (key == Key::Right && accept_right)
                            || (key == Key::Up && skip_up)
                            || (key == Key::Down && skip_down)
                            || (key == Key::Escape && skip_escape)
                        {
                            continue;
                        }
                        if ui.key_pressed_on(&term, key) {
                            if key == Key::Copy
                                && let Some(sel) = state.selection.as_ref()
                                && sel.session_id == session.id
                                && !sel.range.is_empty()
                            {
                                let text = session.screen.selection_text(sel.range);
                                if !text.is_empty() {
                                    action = TerminalAction::CopySelection { text, notify: true };
                                    continue;
                                }
                            }
                            if let Some(seq) = terminal::key_sequence(key) {
                                state.clear_selection();
                                session.send_input(seq.as_bytes().to_vec());
                                user_input = true;
                            }
                        }
                    }
                }
            });

            // macOS 的 Ctrl+滚轮仍会滚动区域，缩放帧内恢复原滚动位置避免跳动。
            state.scroll_offset = ui.scroll_offset(&scroll_area);
            if zoom_factor.is_some() {
                ui.set_scroll_offset(&scroll_area, previous_offset);
                state.scroll_offset = previous_offset;
            } else if let Some(viewport) = ui.scroll_viewport(&scroll_area) {
                state.viewport = (viewport.w, viewport.h);
            }
            let revision = manager.active().map_or(0, |s| s.revision);
            if revision != state.last_revision {
                state.last_revision = revision;
                let at_bottom = ui
                    .scroll_metrics(&scroll_area)
                    .is_none_or(|m| m.max_offset() - m.offset <= 40.0);
                if at_bottom {
                    ui.scroll_to_end(&scroll_area);
                }
            }
            // 用户开始输入时，即使此前向上翻阅了历史，也自动回到底部显示当前输入。
            if user_input && zoom_factor.is_none() {
                ui.scroll_to_end(&scroll_area);
                if let Some(metrics) = ui.scroll_metrics(&scroll_area) {
                    state.scroll_offset = metrics.max_offset();
                }
            }
        }
    });

    match action {
        TerminalAction::Close(id) => {
            manager.close(&id);
            TerminalAction::None
        }
        other => other,
    }
}

fn render_prompt(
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
fn macos_control_held() -> bool {
    const HID_SYSTEM_STATE: i32 = 1;
    const CONTROL_MASK: u64 = 0x0004_0000;
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceFlagsState(source_type: i32) -> u64;
    }
    // SAFETY: CoreGraphics 已链接，参数为有效的事件源状态枚举值。
    unsafe { CGEventSourceFlagsState(HID_SYSTEM_STATE) & CONTROL_MASK != 0 }
}
