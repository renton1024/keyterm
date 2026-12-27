//! GPUI 前端内嵌终端：原生 gpui 元素绘制 TerminalScreen，处理键鼠、选区、
//! 历史候选、OSC 8 链接、OSC 52 剪贴板与鼠标上报。

use gpui::prelude::*;
use gpui::{
    Context, Div, FontStyle, HighlightStyle, KeyDownEvent, Keystroke, Modifiers, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ScrollDelta, ScrollEvent, StrikethroughStyle,
    StyledText, UnderlineStyle, Window, div, px,
};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants};
use termwiz::cell::Intensity;
use termwiz::color::ColorAttribute;

use crate::embedded::session::Control;
use crate::embedded::termwiz_screen::{MouseEventKind, MouseMode, MouseMods, line_height};

use super::{
    RootView, accent, border_color, foreground, icons, motion, muted, selected_surface, surface,
};

/// ANSI 16 色（暗色主题）：高对比高饱和，保证 ls / git / vim / 提示符的彩色清晰可见。
const PALETTE_DARK: [u32; 16] = [
    0x2b_32_40, 0xff_6b_6b, 0x51_cf_66, 0xff_c4_19, 0x5c_9c_f7, 0xda_77_f2, 0x22_d3_ee, 0xe5_e7_eb,
    0x5c_66_78, 0xff_87_87, 0x69_db_7e, 0xff_d4_3f, 0x74_b0_fa, 0xe5_99_f7, 0x66_e3_f5, 0xf8_f9_fa,
];

/// ANSI 16 色（亮色主题）：加深饱和度以在浅色背景上保持可读。
const PALETTE_LIGHT: [u32; 16] = [
    0x1f_29_37, 0xc0_26_26, 0x15_80_3d, 0xa1_62_07, 0x1d_4e_d8, 0x7e_22_ce, 0x0e_74_90, 0x33_41_55,
    0x64_74_8b, 0xdc_26_26, 0x16_a3_4a, 0xb4_53_09, 0x25_63_eb, 0x93_33_ea, 0x08_91_b2, 0x0f_17_2a,
];

/// 解析 256 色索引：0..15 走 ANSI 调色板（粗体升级为亮色），
/// 16..231 为 6×6×6 RGB 色立方，232..255 为灰阶。
fn palette_color(idx: u8, bold: bool, dark: bool) -> gpui::Hsla {
    let idx = if bold && idx < 8 { idx + 8 } else { idx };
    let hex = match idx {
        0..=15 => {
            let palette = if dark { &PALETTE_DARK } else { &PALETTE_LIGHT };
            palette[usize::from(idx)]
        }
        16..=231 => {
            const LEVELS: [u32; 6] = [0, 95, 135, 175, 215, 255];
            let cube = idx - 16;
            let r = LEVELS[usize::from(cube / 36) % 6];
            let g = LEVELS[usize::from(cube / 6) % 6];
            let b = LEVELS[usize::from(cube % 6)];
            (r << 16) | (g << 8) | b
        }
        232..=255 => {
            let gray = 8 + (idx - 232) * 10;
            (u32::from(gray) << 16) | (u32::from(gray) << 8) | u32::from(gray)
        }
    };
    gpui::rgb(hex).into()
}

fn color_of(attr: ColorAttribute, bold: bool, dark: bool) -> gpui::Hsla {
    match attr {
        ColorAttribute::Default => {
            let default_fg = if dark {
                if bold { 0xf3_f6_fc } else { 0xd7_de_ed }
            } else if bold {
                0x0f_17_2a
            } else {
                0x1e_29_3b
            };
            gpui::rgb(default_fg).into()
        }
        ColorAttribute::PaletteIndex(idx) => palette_color(idx, bold, dark),
        ColorAttribute::TrueColorWithPaletteFallback(color, _)
        | ColorAttribute::TrueColorWithDefaultFallback(color) => {
            let (r, g, b, _) = color.as_rgba_u8();
            gpui::rgb(((r as u32) << 16) | ((g as u32) << 8) | (b as u32)).into()
        }
    }
}

fn mods_of(m: &Modifiers) -> MouseMods {
    MouseMods {
        ctrl: m.control,
        alt: m.alt,
        shift: m.shift,
    }
}

/// 将 GPUI 按键映射为终端字节序列。
pub fn key_bytes(k: &Keystroke) -> Option<Vec<u8>> {
    let m = k.modifiers;
    let key = k.key.as_str();
    if let Some(ch) = k.key_char.as_deref() {
        let c = ch.chars().next()?;
        if m.control && !m.platform {
            let upper = c.to_ascii_uppercase();
            if upper.is_ascii_uppercase() {
                return Some(vec![upper as u8 - b'A' + 1]);
            }
            if c == '[' {
                return Some(vec![0x1b]);
            }
        }
        if m.alt && !m.control && !m.platform {
            let mut out = vec![0x1b];
            out.extend_from_slice(ch.as_bytes());
            return Some(out);
        }
        if !m.control && !m.platform {
            return Some(ch.as_bytes().to_vec());
        }
    }
    let seq = match key {
        "enter" => "\r",
        "tab" => "\t",
        "backspace" => "\x7f",
        "escape" => "\x1b",
        "up" => "\x1b[A",
        "down" => "\x1b[B",
        "right" => "\x1b[C",
        "left" => "\x1b[D",
        "home" => "\x1b[H",
        "end" => "\x1b[F",
        "delete" => "\x1b[3~",
        "pageup" => "\x1b[5~",
        "pagedown" => "\x1b[6~",
        "f1" => "\x1bOP",
        "f2" => "\x1bOQ",
        "f3" => "\x1bOR",
        "f4" => "\x1bOS",
        "f5" => "\x1b[15~",
        "f6" => "\x1b[17~",
        "f7" => "\x1b[18~",
        "f8" => "\x1b[19~",
        "f9" => "\x1b[20~",
        "f10" => "\x1b[21~",
        "f11" => "\x1b[23~",
        "f12" => "\x1b[24~",
        _ => return None,
    };
    let prefix = if m.alt { "\x1b" } else { "" };
    Some(format!("{prefix}{seq}").into_bytes())
}

impl RootView {
    pub fn terminal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        if !self.model.terminal_open {
            return div().id("gpu-terminal-empty").hidden().into_any_element();
        }
        let weak = self.weak.clone();
        let tab_bar = div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(border_color(cx))
            .bg(cx.theme().colors.tab_bar)
            .child(
                div()
                    .id("gpu-term-tabs")
                    .flex_1()
                    .flex()
                    .gap_2()
                    .overflow_x_scroll()
                    .children(self.model.sessions.sessions.iter().map(|s| {
                        let id = s.id.clone();
                        let label = format!("{}@{}", s.host.name, s.host.host);
                        let active = self.model.sessions.active.as_ref()
                            == Some(
                                &self
                                    .model
                                    .sessions
                                    .sessions
                                    .iter()
                                    .position(|x| x.id == id)
                                    .unwrap_or(0),
                            );
                        let weak_tab = self.weak.clone();
                        let tab_id = id.clone();
                        div()
                            .id(gpui::ElementId::Name(format!("term-tab-{id}").into()))
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .text_xs()
                            .bg(if active {
                                selected_surface(cx)
                            } else {
                                surface(cx)
                            })
                            .text_color(if active { foreground(cx) } else { muted(cx) })
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_, _window, cx| {
                                let id = tab_id.clone();
                                super::update_root(&weak_tab, cx, move |view, _window, cx| {
                                    if let Some(pos) =
                                        view.model.sessions.sessions.iter().position(|s| s.id == id)
                                    {
                                        view.model.sessions.active = Some(pos);
                                        cx.notify();
                                    }
                                });
                            })
                            .child(icons::icon(icons::TERMINAL, cx))
                            .child(label)
                    })),
            )
            .child(
                Button::new("term-close")
                    .ghost()
                    .compact()
                    .label("×")
                    .tooltip(crate::tr!("关闭当前终端会话"))
                    .on_click(move |_, _window, cx| {
                        super::update_root(&weak, cx, |view, _window, cx| {
                            view.model.close_active_session();
                            cx.notify();
                        });
                    }),
            );

        let weak_zoom = self.weak.clone();
        let body = self.terminal_body(window, cx);
        motion::slide_in_right(
            div()
                .id("gpu-terminal")
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .bg(cx.theme().colors.background)
                .child(tab_bar)
                .child(body)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_1()
                        .text_xs()
                        .text_color(muted(cx))
                        .border_t_1()
                        .border_color(border_color(cx))
                        .child(
                            self.model
                                .sessions
                                .active()
                                .map(|s| s.status.label())
                                .unwrap_or_default(),
                        )
                        .child(
                            Button::new("term-zoom-reset")
                                .ghost()
                                .compact()
                                .icon(icons::ic(icons::RENAME))
                                .label(crate::tr!("恢复终端默认字号"))
                                .on_click(move |_, _window, cx| {
                                    super::update_root(&weak_zoom, cx, |view, _window, cx| {
                                        view.model.terminal.target_font_size =
                                            crate::embedded::termwiz_screen::DEFAULT_FONT_SIZE;
                                        view.model.terminal.font_dirty = true;
                                        view.model.terminal.last_font_change =
                                            Some(std::time::Instant::now());
                                        cx.notify();
                                    });
                                }),
                        ),
                ),
            "gpu-terminal-enter",
            0,
            52.0,
            440,
        )
        .into_any_element()
    }

    fn terminal_body(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let font_size = self.model.terminal.render_font_size;
        let lh = line_height(font_size);
        let padding = crate::embedded::termwiz_screen::TERMINAL_PADDING;
        let dark = cx.theme().mode.is_dark();
        let term_bg = cx.theme().colors.background;
        let selection_bg = cx.theme().colors.selection;
        let cursor_bg = accent(cx);
        let cursor_fg: gpui::Hsla = if dark {
            gpui::rgb(0x0e_12_1a).into()
        } else {
            gpui::rgb(0xff_ff_ff).into()
        };
        let mono = cx.theme().mono_font_family.clone();
        let rows: Vec<Div> = if let Some(session) = self.model.sessions.active() {
            let (rows, cols) = session.screen.size();
            let rows = rows as usize;
            let cols = cols as usize;
            let total = session.screen.total_lines();
            let scroll_offset = self
                .model
                .terminal
                .scroll_offset
                .min(total.saturating_sub(rows));
            let start = total.saturating_sub(rows + scroll_offset);
            let end = (start + rows).min(total);
            let selection = self.model.terminal.selection;
            let (cursor_row, cursor_col) = session.screen.cursor_position();
            let cursor_visible =
                self.model.sessions.active().is_some_and(|_| true) && !session.screen.hide_cursor();
            let mut out = Vec::new();
            for logical_row in start..end {
                let line = div()
                    .flex()
                    .items_center()
                    .h(px(lh))
                    .whitespace_nowrap()
                    .font_family(mono.clone())
                    .text_size(px(font_size));
                let Some(cells) = session.screen.row_cells(logical_row) else {
                    out.push(line);
                    continue;
                };
                let sel_range = selection.and_then(|s| s.columns_for_row(logical_row, cols));
                let mut col = 0usize;
                let mut line_text = String::new();
                let mut highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
                while col < cells.len().min(cols) {
                    let cell = &cells[col];
                    let attrs = cell.attrs();
                    let bold = attrs.intensity() == Intensity::Bold;
                    let base_fg = color_of(attrs.foreground(), bold, dark);
                    let base_bg = match attrs.background() {
                        ColorAttribute::Default => term_bg,
                        other => color_of(other, false, dark),
                    };
                    let (fg, bg) = if attrs.reverse() {
                        (base_bg, base_fg)
                    } else {
                        (base_fg, base_bg)
                    };
                    let link = attrs.hyperlink().is_some();
                    let selected = sel_range.is_some_and(|(a, b)| col >= a && col < b);
                    let is_cursor = cursor_visible
                        && logical_row == start.saturating_add(cursor_row)
                        && col == cursor_col;
                    let text = cell.str();
                    let byte_start = line_text.len();
                    if text.is_empty() {
                        line_text.push(' ');
                    } else {
                        line_text.push_str(text);
                    }
                    let byte_end = line_text.len();
                    let mut style = HighlightStyle {
                        color: Some(fg),
                        background_color: if selected {
                            Some(selection_bg)
                        } else if is_cursor {
                            Some(cursor_bg)
                        } else if attrs.reverse() || attrs.background() != ColorAttribute::Default {
                            Some(bg)
                        } else {
                            None
                        },
                        ..Default::default()
                    };
                    if is_cursor {
                        style.color = Some(cursor_fg);
                    }
                    if bold {
                        style.font_weight = Some(gpui::FontWeight::SEMIBOLD);
                    }
                    if attrs.italic() {
                        style.font_style = Some(FontStyle::Italic);
                    }
                    if attrs.strikethrough() {
                        style.strikethrough = Some(StrikethroughStyle {
                            thickness: px(1.0),
                            ..Default::default()
                        });
                    }
                    if link || attrs.underline() != termwiz::cell::Underline::None {
                        style.underline = Some(UnderlineStyle {
                            thickness: px(1.0),
                            ..Default::default()
                        });
                        if link {
                            style.color = Some(accent(cx));
                        }
                    }
                    if style.color.is_some()
                        || style.background_color.is_some()
                        || bold
                        || style.underline.is_some()
                        || style.strikethrough.is_some()
                        || style.font_style.is_some()
                    {
                        highlights.push((byte_start..byte_end, style));
                    }
                    col += text.chars().count().max(1);
                }
                out.push(line.child(StyledText::new(line_text).with_highlights(highlights)));
            }
            out
        } else {
            Vec::new()
        };

        let weak_key = self.weak.clone();
        let weak_down = self.weak.clone();
        let weak_up = self.weak.clone();
        let weak_move = self.weak.clone();
        let weak_scroll = self.weak.clone();
        div()
            .id("gpu-terminal-body")
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .p(px(padding))
            .font_family(mono)
            .text_size(px(font_size))
            .track_focus(&self.focus_handle)
            .cursor_pointer()
            .on_key_down(move |event: &KeyDownEvent, _window, cx| {
                let keystroke = event.keystroke.clone();
                super::update_root(&weak_key, cx, move |view, window, cx| {
                    view.handle_terminal_key(&keystroke, window, cx);
                });
            })
            .on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, _window, cx| {
                    let position = event.position;
                    let click_count = event.click_count;
                    let modifiers = event.modifiers;
                    super::update_root(&weak_down, cx, move |view, window, cx| {
                        view.handle_terminal_mouse(
                            position,
                            click_count,
                            modifiers,
                            true,
                            window,
                            cx,
                        );
                    });
                },
            )
            .on_mouse_up(
                MouseButton::Left,
                move |event: &MouseUpEvent, _window, cx| {
                    let position = event.position;
                    let modifiers = event.modifiers;
                    super::update_root(&weak_up, cx, move |view, window, cx| {
                        view.handle_terminal_mouse(position, 1, modifiers, false, window, cx);
                    });
                },
            )
            .on_mouse_move(move |event: &MouseMoveEvent, _window, cx| {
                if event.pressed_button == Some(MouseButton::Left) || event.modifiers.shift {
                    let position = event.position;
                    let modifiers = event.modifiers;
                    let pressed = event.pressed_button == Some(MouseButton::Left);
                    super::update_root(&weak_move, cx, move |view, window, cx| {
                        view.handle_terminal_move(position, modifiers, pressed, window, cx);
                    });
                }
            })
            .on_scroll(move |event: &ScrollEvent, _window, cx| {
                let delta = event.delta;
                let modifiers = event.modifiers;
                super::update_root(&weak_scroll, cx, move |view, window, cx| {
                    view.handle_terminal_scroll(delta, modifiers, window, cx);
                });
            })
            .children(rows)
    }

    fn terminal_cell(&self, position: gpui::Point<gpui::Pixels>) -> Option<(usize, usize)> {
        let session = self.model.sessions.active()?;
        let (rows, cols) = session.screen.size();
        let font_size = self.model.terminal.render_font_size;
        let lh = line_height(font_size);
        let cw = font_size * 0.6;
        let padding = crate::embedded::termwiz_screen::TERMINAL_PADDING;
        let sidebar = if self.model.sidebar_collapsed {
            0.0
        } else {
            self.model.sidebar_width
        };
        let x = position.x - px(sidebar + padding);
        let y = position.y - px(RootView::TERMINAL_BODY_TOP);
        if x < px(0.0) || y < px(0.0) {
            return None;
        }
        let col = ((x / px(cw)).floor() as usize).min(cols as usize - 1);
        let row = ((y / px(lh)).floor() as usize).min(rows as usize - 1);
        let total = session.screen.total_lines();
        let scroll_offset = self
            .model
            .terminal
            .scroll_offset
            .min(total.saturating_sub(rows as usize));
        let start = total.saturating_sub(rows as usize + scroll_offset);
        Some((start + row, col))
    }

    fn send_mouse_kind(&mut self, kind: MouseEventKind, col: usize, row: usize, mods: MouseMods) {
        let Some(session) = self.model.sessions.active_mut() else {
            return;
        };
        if session.screen.mouse_mode() == MouseMode::None {
            return;
        }
        if let Some(bytes) = session.screen.mouse_report(kind, col + 1, row + 1, mods) {
            let _ = session.control.send(Control::Stdin(bytes));
        }
    }

    fn handle_terminal_key(&mut self, k: &Keystroke, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.model.sessions.active() else {
            return;
        };
        let popup_visible = session.suggestion_popup().is_some();
        let key = k.key.as_str();
        let m = &k.modifiers;

        // 候选框交互：Tab / → 接受，↑↓ 选择，Esc 收起。
        if popup_visible && !m.control && !m.platform && !m.alt {
            let handled = match key {
                "tab" | "right" => self.accept_terminal_suggestion(),
                "up" => {
                    if let Some(s) = self.model.sessions.active_mut() {
                        s.move_suggestion(-1);
                    }
                    true
                }
                "down" => {
                    if let Some(s) = self.model.sessions.active_mut() {
                        s.move_suggestion(1);
                    }
                    true
                }
                "escape" => {
                    if let Some(s) = self.model.sessions.active_mut() {
                        s.dismiss_suggestions();
                    }
                    true
                }
                _ => false,
            };
            if handled {
                self.model.terminal.selection = None;
                cx.notify();
                return;
            }
        }

        if let Some(bytes) = key_bytes(k) {
            self.model.terminal.selection = None;
            if let Some(session) = self.model.sessions.active_mut() {
                let _ = session.control.send(Control::Stdin(bytes));
            }
            cx.notify();
        }
    }

    fn accept_terminal_suggestion(&mut self) -> bool {
        let Some(session) = self.model.sessions.active_mut() else {
            return false;
        };
        let popup = session.suggestion_popup();
        let typed = session.input_line.clone();
        let Some((items, selected)) = popup else {
            return false;
        };
        let Some(suffix) = items
            .get(selected)
            .and_then(|s| s.strip_prefix(&typed))
            .map(str::to_string)
        else {
            return false;
        };
        let _ = session.control.send(Control::Stdin(suffix.into_bytes()));
        session.reset_suggestions();
        true
    }

    fn handle_terminal_mouse(
        &mut self,
        position: gpui::Point<gpui::Pixels>,
        click_count: usize,
        modifiers: Modifiers,
        pressed: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((logical_row, col)) = self.terminal_cell(position) else {
            return;
        };
        let Some(session) = self.model.sessions.active() else {
            return;
        };
        let (rows, _) = session.screen.size();
        let screen_row =
            logical_row.saturating_sub(session.screen.total_lines().saturating_sub(rows as usize));
        let mouse_active = session.screen.mouse_mode() != MouseMode::None;
        if pressed
            && click_count == 1
            && (!mouse_active || modifiers.platform)
            && let Some(uri) = session.screen.hyperlink_at(logical_row, col)
        {
            if let Err(err) = crate::model::open_uri(&uri) {
                self.model.toast(super::Notice::err(err));
            }
            cx.notify();
            return;
        }
        if mouse_active && !modifiers.shift {
            let kind = match pressed {
                true => match modifiers {
                    m if m.control => MouseEventKind::PressRight,
                    m if m.alt => MouseEventKind::PressMiddle,
                    _ => MouseEventKind::PressLeft,
                },
                false => MouseEventKind::Release,
            };
            self.send_mouse_kind(kind, col, screen_row, mods_of(&modifiers));
            return;
        }
        if click_count >= 2 {
            if let Some(range) = session.screen.word_range(logical_row, col) {
                self.model.terminal.selection = Some(crate::embedded::termwiz_screen::Selection {
                    start: crate::embedded::termwiz_screen::CellPos {
                        row: logical_row,
                        col: range.0,
                    },
                    end: crate::embedded::termwiz_screen::CellPos {
                        row: logical_row,
                        col: range.1,
                    },
                });
            }
        } else if pressed {
            self.model.terminal.selection = None;
            self.model.terminal.select_anchor = Some(crate::embedded::termwiz_screen::CellPos {
                row: logical_row,
                col,
            });
        }
        self.model.terminal.last_mouse_cell = Some((logical_row, col));
        cx.notify();
    }

    fn handle_terminal_move(
        &mut self,
        position: gpui::Point<gpui::Pixels>,
        modifiers: Modifiers,
        pressed: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((logical_row, col)) = self.terminal_cell(position) else {
            return;
        };
        let mouse_active = self
            .model
            .sessions
            .active()
            .is_some_and(|s| s.screen.mouse_mode() != MouseMode::None);
        if mouse_active && !modifiers.shift {
            if let Some(session) = self.model.sessions.active() {
                let (rows, _) = session.screen.size();
                let screen_row = logical_row
                    .saturating_sub(session.screen.total_lines().saturating_sub(rows as usize));
                let kind = if pressed {
                    MouseEventKind::DragLeft
                } else if session.screen.mouse_mode() == MouseMode::Any {
                    MouseEventKind::Move
                } else {
                    return;
                };
                self.send_mouse_kind(kind, col, screen_row, mods_of(&modifiers));
            }
            return;
        }
        if pressed && let Some(anchor) = self.model.terminal.select_anchor {
            let pos = crate::embedded::termwiz_screen::CellPos {
                row: logical_row,
                col: col + 1,
            };
            self.model.terminal.selection = Some(crate::embedded::termwiz_screen::Selection {
                start: anchor,
                end: pos,
            });
            cx.notify();
        }
    }

    fn handle_terminal_scroll(
        &mut self,
        delta: ScrollDelta,
        modifiers: Modifiers,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dy = match delta {
            ScrollDelta::Pixels(p) => p.y.to_f64() as f32,
            ScrollDelta::Lines(p) => p.y * line_height(self.model.terminal.render_font_size),
        };
        let mouse_active = self
            .model
            .sessions
            .active()
            .is_some_and(|s| s.screen.mouse_mode() != MouseMode::None);
        if mouse_active && !modifiers.shift {
            let kind = if dy > 0.0 {
                MouseEventKind::WheelDown
            } else {
                MouseEventKind::WheelUp
            };
            self.send_mouse_kind(
                kind,
                self.model
                    .terminal
                    .last_mouse_cell
                    .map(|(_, c)| c)
                    .unwrap_or(0),
                self.model
                    .terminal
                    .last_mouse_cell
                    .map(|(r, _)| r)
                    .unwrap_or(0),
                mods_of(&modifiers),
            );
        } else if (cfg!(target_os = "macos") && modifiers.platform)
            || (!cfg!(target_os = "macos") && modifiers.control)
        {
            let factor = (-dy / 200.0_f32).exp();
            let next = crate::embedded::termwiz_screen::zoom_font_size_exact(
                self.model.terminal.target_font_size,
                factor,
            );
            self.model.terminal.target_font_size = next;
            self.model.terminal.font_dirty = true;
            self.model.terminal.last_font_change = Some(std::time::Instant::now());
        } else {
            let total = self
                .model
                .sessions
                .active()
                .map(|s| s.screen.total_lines())
                .unwrap_or(0);
            let rows = self
                .model
                .sessions
                .active()
                .map(|s| s.screen.size().0 as usize)
                .unwrap_or(24);
            let max = total.saturating_sub(rows);
            let step = (dy / line_height(self.model.terminal.render_font_size)).round() as isize;
            let offset = self.model.terminal.scroll_offset as isize - step;
            self.model.terminal.scroll_offset = offset.clamp(0, max as isize) as usize;
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use termwiz::color::SrgbaTuple;

    #[test]
    fn ansi_colors_are_saturated_and_bold_upgrades_to_bright() {
        let red = gpui::Rgba::from(color_of(ColorAttribute::PaletteIndex(1), false, true));
        let bright_red = color_of(ColorAttribute::PaletteIndex(1), true, true);
        assert!(
            red.r > red.g + 0.2 && red.r > red.b + 0.2,
            "ANSI red lost: {red:?}"
        );
        assert!(bright_red.l > 0.6, "bold should brighten ANSI color");
    }

    #[test]
    fn xterm_256_palette_is_not_folded_into_16_colors() {
        // 196 是 256 色中的亮红，若按 16 取模会错误折叠成蓝色 (4)。
        let red_256 = gpui::Rgba::from(color_of(ColorAttribute::PaletteIndex(196), false, true));
        let blue_16 = gpui::Rgba::from(color_of(ColorAttribute::PaletteIndex(4), false, true));
        assert!(
            red_256.r > red_256.b + 0.2,
            "256-color red lost: {red_256:?}"
        );
        assert!(blue_16.b > blue_16.r + 0.2, "ANSI blue lost: {blue_16:?}");

        let gray = gpui::Rgba::from(color_of(ColorAttribute::PaletteIndex(240), false, true));
        assert!((gray.r - gray.g).abs() < 0.01 && (gray.g - gray.b).abs() < 0.01);
    }

    #[test]
    fn truecolor_is_preserved() {
        let green = gpui::Rgba::from(color_of(
            ColorAttribute::TrueColorWithDefaultFallback(SrgbaTuple(0.1, 0.9, 0.2, 1.0)),
            false,
            true,
        ));
        assert!(
            green.g > green.r + 0.3 && green.g > green.b + 0.3,
            "truecolor lost: {green:?}"
        );
    }
}
