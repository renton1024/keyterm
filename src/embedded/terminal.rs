//! 基于 `termwiz` 的终端屏幕绘制：cpui 渲染、选区、历史候选框与按键映射。

use cpui::{Color, Font, Painter, Rect};
use termwiz::cell::{CellAttributes, Intensity, Underline};
use termwiz::color::ColorAttribute;

pub use super::termwiz_screen::{MouseEventKind, MouseMode, MouseMods, TerminalScreen};

pub const DEFAULT_FONT_SIZE: f32 = 12.0;
pub const MIN_FONT_SIZE: f32 = 9.0;
pub const MAX_FONT_SIZE: f32 = 24.0;
pub const SCROLLBACK_CAPACITY: usize = 2000;
pub const TERMINAL_PADDING: f32 = 8.0;
/// 历史命令候选框最多显示的条数。
pub const MAX_SUGGESTIONS: usize = 6;

/// 滚轮/捏合缩放的缓动指数。cpui 每个滚轮档位给出约 1.105x 的因子，
/// 直接应用每档会跳 1.3px；取 0.08 次幂后约 0.1px/档，需要连续滚多档才有明显变化。
const ZOOM_DAMPING: f32 = 0.08;

/// 行高随字号连续缩放（不取整，避免缩放时出现行高阶梯）；12px 时约 17px。
pub fn line_height(font_size: f32) -> f32 {
    (font_size * 1.42).max(font_size + 2.0)
}

/// 将字号限制到合法区间，仅按 0.01px 抑制浮点噪声，视觉上无级。
pub fn clamp_font_size(size: f32) -> f32 {
    if !size.is_finite() {
        return DEFAULT_FONT_SIZE;
    }
    (size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE) * 100.0).round() / 100.0
}

/// 对缩放因子做缓动后计算连续字号（不取整），供多帧微小滚动增量累加。
pub fn zoom_font_size_exact(font_size: f32, factor: f32) -> f32 {
    if !factor.is_finite() || factor <= 0.0 {
        return font_size;
    }
    (font_size * factor.powf(ZOOM_DAMPING)).clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
}

/// 帧间指数缓动：让目标字号的变化以平滑动画逼近，而不是逐档跳变。
pub fn smooth_font_size(current: f32, target: f32, dt_secs: f32) -> f32 {
    const TAU: f32 = 0.065;
    let dt = dt_secs.clamp(0.0, 0.2);
    let factor = 1.0 - (-dt / TAU).exp();
    let next = current + (target - current) * factor;
    if (target - next).abs() < 0.004 {
        target
    } else {
        next
    }
}

/// 终端画布上的字符坐标：跨滚动历史与当前屏幕统一编号。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CellPos {
    pub row: usize,
    pub col: usize,
}

/// 选中区间：起点为起始字符，终点为结束位置之后的列（拖选方向已归一化）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub start: CellPos,
    pub end: CellPos,
}

impl Selection {
    pub fn normalized(self) -> (CellPos, CellPos) {
        if (self.start.row, self.start.col) <= (self.end.row, self.end.col) {
            (self.start, self.end)
        } else {
            (self.end, self.start)
        }
    }

    pub fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// 返回该行被选中的列区间 `[from, to)`，未选中该行则为 `None`。
    pub fn columns_for_row(self, row: usize, limit: usize) -> Option<(usize, usize)> {
        let (lo, hi) = self.normalized();
        if row < lo.row || row > hi.row {
            return None;
        }
        let from = if row == lo.row { lo.col } else { 0 }.min(limit);
        let to = if row == hi.row { hi.col } else { limit }.min(limit);
        (from < to).then_some((from, to))
    }
}

const PALETTE: [u32; 16] = [
    0x2b_3240,  // 0 black
    0xff_6b_6b, // 1 red
    0x51_cf_66, // 2 green
    0xfcc_419,  // 3 yellow
    0x5c_9c_f7, // 4 blue
    0xda_77_f2, // 5 magenta
    0x22_d3_ee, // 6 cyan
    0xe5_e7_eb, // 7 white
    0x5c_6678,  // 8 bright black
    0xff_8787,  // 9 bright red
    0x69_db_7e, // 10 bright green
    0xff_d4_3f, // 11 bright yellow
    0x74_b0_fa, // 12 bright blue
    0xe5_99_f7, // 13 bright magenta
    0x66_e3_f5, // 14 bright cyan
    0xf8_f9_fa, // 15 bright white
];

pub const TERMINAL_BG: Color = Color::hex(0x0b_0f_17);
const DEFAULT_FG: Color = Color::hex(0xd7_dc_e5);
const SCROLLBACK_FG: Color = Color::hex(0x8b_95_a7);
const CURSOR_COLOR: Color = Color::hex(0x60_a5_fa);
const SELECTION_BG: Color = Color::hex(0x2f_6f_d6).alpha(0.55);
const GHOST_FG: Color = Color::hex(0x5c_66_78);
const POPUP_BG: Color = Color::hex(0x14_1b_28).alpha(0.97);
const POPUP_BORDER: Color = Color::hex(0x2d_3a_50).alpha(0.95);
const POPUP_FG: Color = Color::hex(0x9a_a5_b8);
const POPUP_ACTIVE_FG: Color = Color::hex(0xf8_f9_fa);

/// 终端历史命令候选框的数据；`typed` 为当前已输入前缀，`selected` 为高亮项索引。
#[derive(Clone, Copy)]
pub struct SuggestionPopup<'a> {
    pub items: &'a [String],
    pub selected: usize,
    pub typed: &'a str,
}

impl<'a> SuggestionPopup<'a> {
    /// 当前高亮候选相对已输入前缀的待补全后缀。
    pub fn suffix(&self) -> Option<&'a str> {
        self.items.get(self.selected)?.strip_prefix(self.typed)
    }
}

impl TerminalScreen {
    /// 绘制完整历史（滚动行 + 当前可见屏幕）。`height` 为画布总高。
    /// `popup` 为历史命令多选候选框，同时决定光标后的灰色幽灵补全文本。
    pub fn paint(
        &self,
        p: &mut Painter<'_>,
        height: f32,
        focused: bool,
        font_size: f32,
        selection: Option<Selection>,
        popup: Option<SuggestionPopup<'_>>,
    ) {
        let font = Font::mono(font_size);
        let line_height = line_height(font_size);
        let cell_w = p.measure(font, "M").max(6.0);
        let (w, _) = p.size();
        p.rect(Rect::new(0.0, 0.0, w, height), TERMINAL_BG);
        p.opaque();

        let padding = TERMINAL_PADDING;
        let scrollback = self.scrollback.len();
        let (rows, cols) = self.size();
        let rows = usize::from(rows);
        let cols = usize::from(cols);

        for row in 0..scrollback + rows {
            let y = row as f32 * line_height + 2.0;
            let is_scrollback = row < scrollback;
            let Some(cells) = self.row_cells(row) else {
                continue;
            };
            let mut col = 0;
            while col < cells.len().min(cols) {
                let attrs = cells[col].attrs();
                let (fg, bg, bold, underline) = resolve_attrs(attrs, is_scrollback);
                if bg != TERMINAL_BG {
                    p.rect(
                        Rect::new(padding + col as f32 * cell_w, y - 2.0, cell_w, line_height),
                        bg,
                    );
                }
                let mut run = cells[col].str().to_string();
                let mut end = col + 1;
                while end < cells.len().min(cols)
                    && resolve_attrs(cells[end].attrs(), is_scrollback) == (fg, bg, bold, underline)
                {
                    run.push_str(cells[end].str());
                    end += 1;
                }
                if underline {
                    p.rect(
                        Rect::new(
                            padding + col as f32 * cell_w,
                            y + line_height - 4.0,
                            (end - col) as f32 * cell_w,
                            1.0,
                        ),
                        fg,
                    );
                }
                paint_selection(
                    p,
                    selection,
                    row,
                    cols,
                    (col, end),
                    padding,
                    cell_w,
                    y,
                    line_height,
                );
                p.text(font, (padding + col as f32 * cell_w, y), run, fg);
                col = end;
            }
        }

        let offset = scrollback as f32 * line_height;
        let (cursor_row, cursor_col) = self.cursor_position();
        let cx = padding + cursor_col as f32 * cell_w;
        let cy = offset + cursor_row as f32 * line_height;
        let popup = if focused && !self.hide_cursor() {
            popup
        } else {
            None
        };
        if let Some(text) = popup.and_then(|popup| popup.suffix()) {
            let mut ghost = String::new();
            for (used, c) in text.chars().enumerate() {
                if cursor_col + used >= cols {
                    break;
                }
                ghost.push(c);
            }
            p.text(font, (cx, cy + 2.0), ghost, GHOST_FG);
        }
        if focused && !self.hide_cursor() {
            paint_suggestion_popup(
                p,
                font,
                cell_w,
                line_height,
                cx,
                cy,
                padding,
                w,
                height,
                popup,
            );
            p.rect(
                Rect::new(cx, cy, cell_w.max(4.0), line_height),
                CURSOR_COLOR.alpha(0.85),
            );
        }
        p.ime_caret(Rect::new(cx, cy, cell_w.max(4.0), line_height));
    }
}

/// 在光标附近绘制轻量历史候选面板；空间不够时向上弹出。
#[allow(clippy::too_many_arguments)]
fn paint_suggestion_popup(
    p: &mut Painter<'_>,
    font: Font,
    cell_w: f32,
    line_height: f32,
    cx: f32,
    cy: f32,
    padding: f32,
    width: f32,
    height: f32,
    popup: Option<SuggestionPopup<'_>>,
) {
    let Some(popup) = popup.filter(|popup| !popup.items.is_empty()) else {
        return;
    };
    let max_width = (width - padding * 2.0).max(120.0);
    let content_width = popup
        .items
        .iter()
        .map(|item| p.measure(font, item))
        .fold(0.0_f32, f32::max);
    let panel_w = (content_width + 24.0).clamp(160.0, max_width);
    let panel_h = popup.items.len() as f32 * line_height + 8.0;
    let panel_x = cx.clamp(padding, (width - panel_w - padding).max(padding));
    let below_y = cy + line_height + 2.0;
    let above_y = cy - panel_h - 2.0;
    let panel_y = if below_y + panel_h <= height {
        below_y
    } else if above_y >= 0.0 {
        above_y
    } else {
        (height - panel_h).max(0.0)
    };

    p.rounded(
        Rect::new(panel_x, panel_y, panel_w, panel_h),
        7.0,
        POPUP_BORDER,
    );
    p.rounded(
        Rect::new(panel_x + 1.0, panel_y + 1.0, panel_w - 2.0, panel_h - 2.0),
        6.0,
        POPUP_BG,
    );

    let max_chars = ((panel_w - 20.0) / cell_w).floor().max(8.0) as usize;
    for (i, item) in popup.items.iter().enumerate() {
        let row_y = panel_y + 4.0 + i as f32 * line_height;
        if i == popup.selected {
            p.rounded(
                Rect::new(panel_x + 4.0, row_y - 2.0, panel_w - 8.0, line_height),
                4.0,
                SELECTION_BG.alpha(0.45),
            );
        }
        let chars: Vec<char> = item.chars().collect();
        let label = if chars.len() > max_chars {
            let mut label: String = chars[..max_chars.saturating_sub(1)].iter().collect();
            label.push('…');
            label
        } else {
            item.clone()
        };
        let color = if i == popup.selected {
            POPUP_ACTIVE_FG
        } else {
            POPUP_FG
        };
        p.text(font, (panel_x + 10.0, row_y), label, color);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_selection(
    p: &mut Painter<'_>,
    selection: Option<Selection>,
    row: usize,
    limit: usize,
    run: (usize, usize),
    padding: f32,
    cell_w: f32,
    y: f32,
    line_height: f32,
) {
    let Some((from, to)) = selection.and_then(|s| s.columns_for_row(row, limit)) else {
        return;
    };
    let start = from.max(run.0);
    let end = to.min(run.1);
    if start < end {
        p.rect(
            Rect::new(
                padding + start as f32 * cell_w,
                y - 2.0,
                (end - start) as f32 * cell_w,
                line_height,
            ),
            SELECTION_BG,
        );
    }
}

fn resolve_attrs(attrs: &CellAttributes, scrollback: bool) -> (Color, Color, bool, bool) {
    let bold = attrs.intensity() == Intensity::Bold;
    let fg = termwiz_color(attrs.foreground(), bold, !scrollback, DEFAULT_FG);
    let bg = termwiz_color(attrs.background(), false, !scrollback, TERMINAL_BG);
    let underline = attrs.underline() != Underline::None;
    if attrs.reverse() {
        (bg, fg, bold, underline)
    } else if scrollback {
        (SCROLLBACK_FG, TERMINAL_BG, false, false)
    } else {
        (fg, bg, bold, underline)
    }
}

fn termwiz_color(attr: ColorAttribute, bold: bool, active: bool, default: Color) -> Color {
    if !active {
        return default;
    }
    match attr {
        ColorAttribute::Default => default,
        ColorAttribute::PaletteIndex(idx) => palette_color(idx, bold),
        ColorAttribute::TrueColorWithPaletteFallback(rgba, _)
        | ColorAttribute::TrueColorWithDefaultFallback(rgba) => Color {
            r: rgba.0.clamp(0.0, 1.0),
            g: rgba.1.clamp(0.0, 1.0),
            b: rgba.2.clamp(0.0, 1.0),
            a: 1.0,
        },
    }
}

fn palette_color(idx: u8, bold: bool) -> Color {
    let idx = if bold && idx < 8 { idx + 8 } else { idx };
    let hex = match idx {
        0..=15 => PALETTE[usize::from(idx)],
        16..=231 => {
            let cube = idx - 16;
            let levels = [0u32, 95, 135, 175, 215, 255];
            let r = levels[usize::from(cube / 36) % 6];
            let g = levels[usize::from(cube / 6) % 6];
            let b = levels[usize::from(cube % 6)];
            (r << 16) | (g << 8) | b
        }
        232..=255 => {
            let gray = 8 + (idx - 232) * 10;
            (u32::from(gray) << 16) | (u32::from(gray) << 8) | u32::from(gray)
        }
    };
    Color::hex(hex)
}

/// 将 cpui 的快捷键（Control 控制字符、macOS Option+字母的 Meta 序列）转换为终端字节。
///
/// cpui 在 `key()` 中不会把 Control/Command 组合键写进 `Input::text`，
/// 只把它们记录在 `Input::shortcuts`；终端必须主动从这里还原，否则 Ctrl+R 等
/// shell 快捷键会完全丢失。
pub fn shortcut_sequence(shortcut: cpui::Shortcut) -> Option<Vec<u8>> {
    use cpui::{KeyCode, Mods};
    let Mods {
        cmd,
        ctrl,
        alt,
        shift: _,
    } = shortcut.mods;
    if cmd || (ctrl && alt) {
        return None;
    }
    let KeyCode::Char(c) = shortcut.key else {
        return None;
    };
    let c = c.to_ascii_lowercase();
    if alt && !ctrl {
        // macOS Option + 字母在 shell 中通常作为 Meta（ESC 前缀），如 Option+B / Option+F。
        return c.is_ascii_alphabetic().then(|| vec![0x1b, c as u8]);
    }
    if !ctrl {
        return None;
    }
    let byte = match c {
        'a'..='z' => (c as u8) - b'a' + 1,
        '@' | ' ' => 0x00,
        '[' | '2' => 0x1b,
        '\\' | '4' => 0x1c,
        ']' | '5' => 0x1d,
        '^' | '6' => 0x1e,
        '_' | '7' => 0x1f,
        _ => return None,
    };
    Some(vec![byte])
}

/// 将 cpui 的按键映射为终端转义序列。
pub fn key_sequence(key: cpui::Key) -> Option<&'static str> {
    match key {
        cpui::Key::Enter => Some("\r"),
        cpui::Key::Backspace => Some("\x7f"),
        cpui::Key::Tab => Some("\t"),
        cpui::Key::Escape => Some("\x1b"),
        cpui::Key::Up => Some("\x1b[A"),
        cpui::Key::Down => Some("\x1b[B"),
        cpui::Key::Right => Some("\x1b[C"),
        cpui::Key::Left => Some("\x1b[D"),
        cpui::Key::Home => Some("\x1b[H"),
        cpui::Key::End => Some("\x1b[F"),
        cpui::Key::Delete => Some("\x1b[3~"),
        cpui::Key::PageUp => Some("\x1b[5~"),
        cpui::Key::PageDown => Some("\x1b[6~"),
        cpui::Key::F1 => Some("\x1bOP"),
        cpui::Key::F2 => Some("\x1bOQ"),
        cpui::Key::F3 => Some("\x1bOR"),
        cpui::Key::F4 => Some("\x1bOS"),
        cpui::Key::F5 => Some("\x1b[15~"),
        cpui::Key::F6 => Some("\x1b[17~"),
        cpui::Key::F7 => Some("\x1b[18~"),
        cpui::Key::F8 => Some("\x1b[19~"),
        cpui::Key::F9 => Some("\x1b[20~"),
        cpui::Key::F10 => Some("\x1b[21~"),
        cpui::Key::F11 => Some("\x1b[23~"),
        cpui::Key::F12 => Some("\x1b[24~"),
        cpui::Key::Copy => Some("\x03"), // Ctrl+C / ⌘C 发送中断
        _ => None,
    }
}

pub const TERMINAL_KEYS: &[cpui::Key] = &[
    cpui::Key::Enter,
    cpui::Key::Backspace,
    cpui::Key::Tab,
    cpui::Key::Escape,
    cpui::Key::Up,
    cpui::Key::Down,
    cpui::Key::Left,
    cpui::Key::Right,
    cpui::Key::Home,
    cpui::Key::End,
    cpui::Key::Delete,
    cpui::Key::PageUp,
    cpui::Key::PageDown,
    cpui::Key::F1,
    cpui::Key::F2,
    cpui::Key::F3,
    cpui::Key::F4,
    cpui::Key::F5,
    cpui::Key::F6,
    cpui::Key::F7,
    cpui::Key::F8,
    cpui::Key::F9,
    cpui::Key::F10,
    cpui::Key::F11,
    cpui::Key::F12,
    cpui::Key::Copy,
];

#[cfg(test)]
mod tests {
    use super::*;
    use termwiz::color::ColorSpec;

    #[test]
    fn processes_ansi_and_tracks_cursor() {
        let mut term = TerminalScreen::new(4, 20);
        term.process(b"\x1b[31mRED\x1b[0m plain\r\nsecond");
        let row = term.row_cells(0).unwrap();
        assert_eq!(row[0].str(), "R");
        assert_eq!(
            row[0].attrs().foreground(),
            ColorAttribute::from(ColorSpec::PaletteIndex(1))
        );
        assert_eq!(row[4].str(), "p");
        assert_eq!(term.cursor_position(), (1, 6));
    }

    #[test]
    fn captures_scrollback_lines() {
        let mut term = TerminalScreen::new(2, 20);
        term.process(b"one\r\ntwo\r\nthree\r\nfour");
        assert_eq!(term.scrollback_len(), 2);
        assert_eq!(term.row_text(0).as_deref(), Some("one"));
        assert_eq!(term.row_text(1).as_deref(), Some("two"));
    }

    #[test]
    fn maps_navigation_keys() {
        assert_eq!(key_sequence(cpui::Key::Enter), Some("\r"));
        assert_eq!(key_sequence(cpui::Key::Up), Some("\x1b[A"));
        assert_eq!(key_sequence(cpui::Key::Copy), Some("\x03"));
    }

    #[test]
    fn maps_control_and_option_shortcuts() {
        use cpui::{KeyCode, Mods, Shortcut};
        let ctrl = Mods {
            ctrl: true,
            ..Mods::default()
        };
        let cmd = Mods {
            cmd: true,
            ..Mods::default()
        };
        let alt = Mods {
            alt: true,
            ..Mods::default()
        };
        assert_eq!(
            shortcut_sequence(Shortcut {
                mods: ctrl,
                key: KeyCode::Char('r')
            }),
            Some(vec![0x12])
        );
        assert_eq!(
            shortcut_sequence(Shortcut {
                mods: ctrl,
                key: KeyCode::Char('l')
            }),
            Some(vec![0x0c])
        );
        assert_eq!(
            shortcut_sequence(Shortcut {
                mods: ctrl,
                key: KeyCode::Char('[')
            }),
            Some(vec![0x1b])
        );
        assert_eq!(
            shortcut_sequence(Shortcut {
                mods: cmd,
                key: KeyCode::Char('r')
            }),
            None
        );
        assert_eq!(
            shortcut_sequence(Shortcut {
                mods: alt,
                key: KeyCode::Char('b')
            }),
            Some(vec![0x1b, b'b'])
        );
        assert_eq!(
            shortcut_sequence(Shortcut {
                mods: alt,
                key: KeyCode::Char('2')
            }),
            None
        );
        assert_eq!(
            shortcut_sequence(Shortcut {
                mods: Mods {
                    ctrl: true,
                    alt: true,
                    ..Mods::default()
                },
                key: KeyCode::Char('r')
            }),
            None
        );
    }

    #[test]
    fn scales_line_height_with_font_size() {
        assert!((line_height(12.0) - 17.04).abs() < 0.001);
        assert!(line_height(20.0) > line_height(12.0));
        // 行高连续变化，不出现整数像素阶梯。
        assert!(line_height(12.05) > line_height(12.0));
        assert_eq!(clamp_font_size(4.0), MIN_FONT_SIZE);
        assert_eq!(clamp_font_size(100.0), MAX_FONT_SIZE);
        assert_eq!(clamp_font_size(14.267), 14.27);
        assert_eq!(clamp_font_size(f32::NAN), DEFAULT_FONT_SIZE);
    }

    #[test]
    fn eases_font_size_smoothly() {
        let mut current = 12.0;
        for _ in 0..10 {
            current = smooth_font_size(current, 13.0, 1.0 / 60.0);
        }
        assert!(current > 12.0 && current < 13.0);
        for _ in 0..60 {
            current = smooth_font_size(current, 13.0, 1.0 / 60.0);
        }
        assert_eq!(current, 13.0);
        assert_eq!(smooth_font_size(12.0, 12.0, 0.016), 12.0);
    }

    #[test]
    fn damps_zoom_step() {
        // cpui 一个滚轮档位约 1.105x，缓动后每档约 +0.1px。
        assert_eq!(clamp_font_size(zoom_font_size_exact(12.0, 1.105)), 12.1);
        assert_eq!(clamp_font_size(zoom_font_size_exact(12.0, 1.0)), 12.0);
        assert_eq!(clamp_font_size(zoom_font_size_exact(12.0, f32::NAN)), 12.0);
        assert_eq!(zoom_font_size_exact(24.0, 2.0), MAX_FONT_SIZE);
        // 细小的触控板增量在连续字号上可累加，不会被 0.1px 取整吞掉。
        let mut exact = 12.0;
        for _ in 0..20 {
            exact = zoom_font_size_exact(exact, 1.02);
        }
        assert!(exact > 12.3 && exact < 12.5);
    }

    #[test]
    fn extracts_selection_across_scrollback_and_screen() {
        let mut term = TerminalScreen::new(2, 20);
        term.process(b"alpha beta\r\ngamma delta\r\nsecond line\r\nlast line");
        assert_eq!(term.scrollback_len(), 2);
        let sel = Selection {
            start: CellPos { row: 0, col: 6 },
            end: CellPos { row: 3, col: 4 },
        };
        assert_eq!(sel.columns_for_row(0, 20), Some((6, 20)));
        assert_eq!(sel.columns_for_row(1, 20), Some((0, 20)));
        assert_eq!(sel.columns_for_row(3, 20), Some((0, 4)));
        assert_eq!(sel.columns_for_row(4, 20), None);
        assert_eq!(
            term.selection_text(sel),
            "beta\ngamma delta\nsecond line\nlast"
        );
        // 反向拖选归一化为同一区间。
        let reversed = Selection {
            start: sel.end,
            end: sel.start,
        };
        assert_eq!(term.selection_text(reversed), term.selection_text(sel));
        assert_eq!(term.word_range(0, 7), Some((6, 10)));
    }

    #[test]
    fn tracks_cursor_line_and_end_of_line() {
        let mut term = TerminalScreen::new(3, 20);
        term.process(b"user@host:~$ git ");
        assert_eq!(term.cursor_line_prefix(), "user@host:~$ git ");
        assert!(term.cursor_at_line_end());
        term.process(b"\x1b[5D");
        assert_eq!(term.cursor_line_prefix(), "user@host:~$");
        assert!(!term.cursor_at_line_end());
    }

    #[test]
    fn popup_tracks_highlighted_completion() {
        let items = vec!["git status".to_string(), "git push".to_string()];
        let popup = SuggestionPopup {
            items: &items,
            selected: 0,
            typed: "git ",
        };
        assert_eq!(popup.suffix(), Some("status"));
        let popup = SuggestionPopup {
            selected: 1,
            ..popup
        };
        assert_eq!(popup.suffix(), Some("push"));
        let popup = SuggestionPopup {
            selected: 9,
            ..popup
        };
        assert_eq!(popup.suffix(), None);
    }
}
