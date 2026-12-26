//! 内嵌终端视图：多会话标签、画布、交互与滚动。

use std::time::Instant;

use cpui::{CursorIcon, Font, IconName, Key, Rect, Sizing, Ui};

#[path = "terminal_view_prompt.rs"]
mod terminal_view_prompt;
#[cfg(target_os = "macos")]
use terminal_view_prompt::macos_control_held;
use terminal_view_prompt::{PromptResult, render_prompt};

use crate::embedded::SessionManager;
use crate::embedded::session::SessionStatus;
use crate::ui::cpui_terminal as terminal;
use crate::ui::cpui_terminal::{MouseEventKind, MouseMode, MouseMods};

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
    /// 鼠标上报模式下上一次发送的单元格，避免同格重复上报。
    pub last_mouse_cell: Option<(usize, usize)>,
    /// 已向远端上报的焦点状态，避免每帧重复发送。
    pub focus_reported: Option<(String, bool)>,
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
    OpenLink(String),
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

/// 将包含滚动历史的逻辑行换算为终端可见屏幕坐标（1-based 由鼠标编码负责）。
fn screen_cell(cell: terminal::CellPos, scrollback: usize, rows: u16, cols: u16) -> (usize, usize) {
    let row = cell
        .row
        .saturating_sub(scrollback)
        .min(usize::from(rows.saturating_sub(1)));
    let col = cell.col.min(usize::from(cols.saturating_sub(1)));
    (col, row)
}

#[allow(clippy::too_many_arguments)]
fn report_mouse(
    manager: &SessionManager,
    state: &mut TerminalViewState,
    kind: MouseEventKind,
    cell: terminal::CellPos,
    scrollback: usize,
    rows: u16,
    cols: u16,
    mods: MouseMods,
) {
    let (col, row) = screen_cell(cell, scrollback, rows, cols);
    let repeats = matches!(
        kind,
        MouseEventKind::DragLeft
            | MouseEventKind::DragMiddle
            | MouseEventKind::DragRight
            | MouseEventKind::Move
    );
    if repeats && state.last_mouse_cell == Some((col, row)) {
        return;
    }
    state.last_mouse_cell = Some((col, row));
    if let Some(session) = manager.active() {
        session.send_mouse(kind, col, row, mods);
    }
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
    // 远端应用（vim / tmux 等）启用鼠标上报时，把鼠标交给 PTY；按住 Shift 可临时恢复选区。
    let mouse_active = manager
        .active()
        .is_some_and(|s| s.screen.mouse_mode() != MouseMode::None);
    let allow_selection = !mouse_active || ui.input().shift;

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
                        .icon(IconName::FolderOpen)
                        .icon_only()
                        .ghost()
                        .tooltip(tr!("SFTP 文件管理（⌘⇧S）"))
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
            let content_height = if let Some(session) = manager.active_mut() {
                let (current_rows, current_cols) = session.screen.size();
                if current_rows != rows || current_cols != cols {
                    session.screen.resize(rows, cols);
                    session.send_resize(rows, cols);
                }
                (session.screen.total_lines() as f32 * line_height).max(state.viewport.1.max(120.0))
            } else {
                state.viewport.1.max(120.0)
            };

            // 拖选时用上一帧的画布矩形即时更新终点，避免高亮延迟一帧。
            if allow_selection
                && state.dragging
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
            let mut mouse_wheel_consumed = false;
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
                // 远端启用鼠标上报且未按住 Shift 时，滚轮作为 xterm 按钮 64/65 上报给应用。
                if mouse_active
                    && !ui.input().shift
                    && term.hovered()
                    && (ui.input().scroll != 0.0 || ui.input().scroll_x != 0.0)
                    && let Some(session) = manager.active()
                {
                    let (col, row) = ui
                        .pointer()
                        .and_then(|p| {
                            cell_at(
                                rect,
                                p,
                                state.cell_width,
                                font_size,
                                total_lines,
                                usize::from(cols),
                            )
                        })
                        .map(|c| screen_cell(c, session.screen.scrollback_len(), rows, cols))
                        .unwrap_or((0, 0));
                    let mods = MouseMods {
                        ctrl: false,
                        alt: false,
                        shift: ui.input().shift,
                    };
                    let mut sent = false;
                    if ui.input().scroll < 0.0 {
                        sent |= session.send_mouse(MouseEventKind::WheelUp, col, row, mods);
                    } else if ui.input().scroll > 0.0 {
                        sent |= session.send_mouse(MouseEventKind::WheelDown, col, row, mods);
                    }
                    if ui.input().scroll_x < 0.0 {
                        sent |= session.send_mouse(MouseEventKind::WheelLeft, col, row, mods);
                    } else if ui.input().scroll_x > 0.0 {
                        sent |= session.send_mouse(MouseEventKind::WheelRight, col, row, mods);
                    }
                    mouse_wheel_consumed = sent;
                }

                // DECSET 1004 焦点事件：只在状态变化时上报一次。
                if let Some(session) = manager.active() {
                    let focused = term.focused();
                    let key = (session.id.clone(), focused);
                    if state.focus_reported.as_ref() != Some(&key) {
                        state.focus_reported = Some(key);
                        session.send_focus(focused);
                    }
                }

                state.term_rect = rect;
                let scrollback = manager.active().map_or(0, |s| s.screen.scrollback_len());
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
                let hover_link = if allow_selection {
                    pointer_cell.and_then(|cell| {
                        manager
                            .active()
                            .and_then(|s| s.screen.hyperlink_at(cell.row, cell.col))
                    })
                } else {
                    None
                };
                if hover_link.is_some() {
                    ui.set_cursor(CursorIcon::Pointer);
                    ui.tooltip(&term, hover_link.as_deref().unwrap_or_default());
                } else if term.hovered() || state.dragging {
                    ui.set_cursor(CursorIcon::Text);
                }

                if term.pressed() {
                    if !allow_selection {
                        state.dragging = true;
                        state.last_mouse_cell = None;
                        if let Some(cell) = pointer_cell {
                            let kind = if ui.input().middle_pressed {
                                MouseEventKind::PressMiddle
                            } else if ui.input().secondary {
                                MouseEventKind::PressRight
                            } else {
                                MouseEventKind::PressLeft
                            };
                            report_mouse(
                                manager,
                                state,
                                kind,
                                cell,
                                scrollback,
                                rows,
                                cols,
                                MouseMods {
                                    ctrl: false,
                                    alt: false,
                                    shift: ui.input().shift,
                                },
                            );
                        }
                    } else if !state.dragging {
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
                    if !allow_selection {
                        if let Some(cell) = pointer_cell {
                            report_mouse(
                                manager,
                                state,
                                MouseEventKind::Release,
                                cell,
                                scrollback,
                                rows,
                                cols,
                                MouseMods {
                                    ctrl: false,
                                    alt: false,
                                    shift: ui.input().shift,
                                },
                            );
                        }
                        state.last_mouse_cell = None;
                    } else if let Some(text) = state.selected_text(manager) {
                        action = TerminalAction::CopySelection {
                            text,
                            notify: false,
                        };
                    }
                }

                if !allow_selection
                    && !state.dragging
                    && term.hovered()
                    && let Some(cell) = pointer_cell
                {
                    report_mouse(
                        manager,
                        state,
                        MouseEventKind::Move,
                        cell,
                        scrollback,
                        rows,
                        cols,
                        MouseMods {
                            ctrl: false,
                            alt: false,
                            shift: ui.input().shift,
                        },
                    );
                }

                if !allow_selection
                    && state.dragging
                    && let Some(cell) = pointer_cell
                {
                    let kind = if ui.input().middle_down {
                        MouseEventKind::DragMiddle
                    } else if ui.input().secondary {
                        MouseEventKind::DragRight
                    } else {
                        MouseEventKind::DragLeft
                    };
                    report_mouse(
                        manager,
                        state,
                        kind,
                        cell,
                        scrollback,
                        rows,
                        cols,
                        MouseMods {
                            ctrl: false,
                            alt: false,
                            shift: ui.input().shift,
                        },
                    );
                }

                if term.clicked() {
                    if let Some(uri) = hover_link {
                        action = TerminalAction::OpenLink(uri);
                    } else if allow_selection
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
                }

                if let Some(session) = manager.active_mut() {
                    // cpui 在帧末只要焦点控件的按键里还留着 Tab 就会切换焦点。
                    // 终端持有焦点时先取走 Tab：有候选框则接受补全，否则透传 \t 给远端 shell，
                    // 两种情况都不能让焦点离开终端。
                    let terminal_tab = term.focused() && ui.take_key(Key::Tab);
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
                            accept_tab = terminal_tab;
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
                        if key == Key::Tab {
                            // 已被 take_key 消费，未用于候选补全时透传给远端 shell 做路径/命令补全。
                            if terminal_tab && !accept_tab {
                                state.clear_selection();
                                session.send_input(b"\t".to_vec());
                                user_input = true;
                            }
                            continue;
                        }
                        if (key == Key::Right && accept_right)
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
            if zoom_factor.is_some() || mouse_wheel_consumed {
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

#[cfg(test)]
mod tests {
    use cpui::{App, Context, FocusVia, Offscreen, Theme};

    use crate::embedded::session::{Control, ControlReceiver, EmbeddedSession};
    use crate::model::Host;

    use super::*;

    struct TabApp {
        manager: SessionManager,
        view: TerminalViewState,
    }

    impl App for TabApp {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.column().fill().children(|ui| {
                show(ui, &mut self.manager, &mut self.view, 12.0, true);
                // 终端画布之后放一个可聚焦控件，若 Tab 未被消费焦点就会跳到它。
                ui.button("next stop");
            });
        }
    }

    fn frame(ctx: &mut Context, target: &mut Offscreen, app: &mut TabApp) -> bool {
        ctx.frame(target, app).ime
    }

    fn setup(history: &[&str], typed: &str) -> (Context, Offscreen, TabApp, ControlReceiver) {
        let mut target = Offscreen::new(800.0, 600.0, 1.0).unwrap();
        let mut theme = Theme::light();
        theme.motion = 0.0;
        let ctx = Context::new(theme);
        let host = Host {
            host: "example".into(),
            user: "me".into(),
            ..Host::default()
        };
        let (session, control) = EmbeddedSession::for_ui_test(host, history, typed);
        let mut manager = SessionManager::new();
        manager.insert_test_session(session);
        let mut app = TabApp {
            manager,
            view: TerminalViewState::default(),
        };
        let mut ctx = ctx;
        ctx.inspect_focus(true);
        for _ in 0..3 {
            frame(&mut ctx, &mut target, &mut app);
        }
        (ctx, target, app, control)
    }

    fn press_tab(ctx: &mut Context, target: &mut Offscreen, app: &mut TabApp) -> bool {
        ctx.input.keys.push(Key::Tab);
        let mut ime = false;
        for _ in 0..3 {
            ime = frame(ctx, target, app);
        }
        ime
    }

    fn next_stdin(control: &mut ControlReceiver) -> Vec<u8> {
        while let Ok(msg) = control.try_recv() {
            if let Control::Stdin(bytes) = msg {
                return bytes;
            }
        }
        panic!("expected stdin control");
    }

    #[test]
    fn tab_accepts_suggestion_without_moving_focus() {
        let (mut ctx, mut target, mut app, mut control) = setup(&["git status"], "git sta");
        assert!(
            ctx.focus_history().iter().any(|c| c.via == FocusVia::Other),
            "terminal canvas was not focused"
        );

        assert!(
            press_tab(&mut ctx, &mut target, &mut app),
            "focus left terminal"
        );
        assert!(
            !ctx.focus_history().iter().any(|c| c.via == FocusVia::Tab),
            "Tab moved focus out of terminal"
        );
        assert_eq!(next_stdin(&mut control), b"tus");
    }

    #[test]
    fn tab_passes_through_to_shell_without_moving_focus() {
        let (mut ctx, mut target, mut app, mut control) = setup(&[], "ls ");

        assert!(
            press_tab(&mut ctx, &mut target, &mut app),
            "focus left terminal"
        );
        assert!(
            !ctx.focus_history().iter().any(|c| c.via == FocusVia::Tab),
            "Tab moved focus out of terminal"
        );
        assert_eq!(next_stdin(&mut control), b"\t");
    }
}
