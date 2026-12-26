//! 基于 `termwiz` 的终端仿真：escape 解析 + Surface 网格 + 滚动历史与选区，
//! 以及 xterm 鼠标上报、OSC 52 剪贴板与 OSC 8 超链接。

use std::sync::Arc;

use termwiz::cell::{Cell, CellAttributes, Intensity, Underline};
use termwiz::color::ColorAttribute;
use termwiz::escape::csi::{
    CSI, Cursor, DecPrivateMode, DecPrivateModeCode, Edit, EraseInDisplay, EraseInLine, Mode, Sgr,
};
use termwiz::escape::esc::{Esc, EscCode};
use termwiz::escape::parser::Parser;
use termwiz::escape::{Action, ControlCode};
use termwiz::hyperlink::Hyperlink;
use termwiz::surface::line::Line;
use termwiz::surface::{Change, CursorVisibility, Position, Surface};

/// 默认终端字号（pt）。
pub const DEFAULT_FONT_SIZE: f32 = 12.0;
pub const MIN_FONT_SIZE: f32 = 9.0;
pub const MAX_FONT_SIZE: f32 = 24.0;
/// 终端滚动历史容量（行）。
pub const SCROLLBACK_CAPACITY: usize = 2000;
/// 终端画布内边距（逻辑像素）。
pub const TERMINAL_PADDING: f32 = 8.0;
/// 历史命令候选框最多显示的条数。
pub const MAX_SUGGESTIONS: usize = 6;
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

/// 终端向应用请求的鼠标上报级别（DECSET 1000 / 1002 / 1003）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseMode {
    #[default]
    None,
    Press,
    Drag,
    Any,
}

/// 鼠标坐标编码（DESET 1005 / 1006 / 1016）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum MouseEncoding {
    #[default]
    X10,
    Utf8,
    Sgr,
}

/// 鼠标事件类型，映射到 xterm 协议按钮码。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseEventKind {
    PressLeft,
    PressMiddle,
    PressRight,
    Release,
    DragLeft,
    DragMiddle,
    DragRight,
    Move,
    WheelUp,
    WheelDown,
    WheelLeft,
    WheelRight,
}

/// 鼠标事件修饰键位（xterm 协议 Shift=4 / Alt=2 / Ctrl=1）。
#[derive(Debug, Clone, Copy, Default)]
pub struct MouseMods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl MouseMods {
    fn bits(self) -> u8 {
        u8::from(self.shift) * 4 + u8::from(self.alt) * 2 + u8::from(self.ctrl)
    }
}

/// OSC 52 剪贴板动作。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardAction {
    Set(String),
    Query,
}

/// 终端屏幕状态：当前屏幕由 `termwiz::surface::Surface` 维护，滚出的行进入 `scrollback`。
pub struct TerminalScreen {
    surface: Surface,
    parser: Parser,
    pub(crate) scrollback: Vec<Line>,
    attributes: CellAttributes,
    scroll_region: Option<(usize, usize)>,
    saved_cursor: (usize, usize),
    mouse_mode: MouseMode,
    mouse_encoding: MouseEncoding,
    focus_tracking: bool,
    hyperlink: Option<Arc<Hyperlink>>,
    clipboard_actions: Vec<ClipboardAction>,
    pub(crate) revision: u64,
}

impl TerminalScreen {
    pub fn new(rows: u16, cols: u16) -> Self {
        let rows = usize::from(rows.max(1));
        let cols = usize::from(cols.max(1));
        Self {
            surface: Surface::new(cols, rows),
            parser: Parser::new(),
            scrollback: Vec::new(),
            attributes: CellAttributes::blank(),
            scroll_region: None,
            saved_cursor: (0, 0),
            mouse_mode: MouseMode::None,
            mouse_encoding: MouseEncoding::X10,
            focus_tracking: false,
            hyperlink: None,
            clipboard_actions: Vec::new(),
            revision: 0,
        }
    }

    /// 当前远端应用是否启用了鼠标上报。
    pub fn mouse_mode(&self) -> MouseMode {
        self.mouse_mode
    }

    /// 焦点进入/离开时上报 `\x1b[I` / `\x1b[O`。
    pub fn focus_report(&self, gained: bool) -> Option<Vec<u8>> {
        self.focus_tracking.then(|| {
            if gained {
                b"\x1b[I".to_vec()
            } else {
                b"\x1b[O".to_vec()
            }
        })
    }

    /// 消费本帧累积的 OSC 52 剪贴板动作。
    pub fn take_clipboard_actions(&mut self) -> Vec<ClipboardAction> {
        std::mem::take(&mut self.clipboard_actions)
    }

    /// 返回某个逻辑行、列上的 OSC 8 超链接 URI。
    pub fn hyperlink_at(&self, row: usize, col: usize) -> Option<String> {
        let cells = self.row_cells(row)?;
        cells
            .get(col)
            .and_then(|cell| cell.attrs().hyperlink())
            .map(|link| link.uri().to_string())
    }

    /// 按当前鼠标模式与编码生成 xterm 鼠标上报序列。
    pub fn mouse_report(
        &self,
        kind: MouseEventKind,
        col: usize,
        row: usize,
        mods: MouseMods,
    ) -> Option<Vec<u8>> {
        if self.mouse_mode == MouseMode::None {
            return None;
        }
        let (button, pressed, moves) = match kind {
            MouseEventKind::PressLeft => (0, true, false),
            MouseEventKind::PressMiddle => (1, true, false),
            MouseEventKind::PressRight => (2, true, false),
            MouseEventKind::Release => (3, false, false),
            MouseEventKind::DragLeft => (32, true, true),
            MouseEventKind::DragMiddle => (33, true, true),
            MouseEventKind::DragRight => (34, true, true),
            MouseEventKind::Move => (35, true, true),
            MouseEventKind::WheelUp => (64, true, false),
            MouseEventKind::WheelDown => (65, true, false),
            MouseEventKind::WheelLeft => (66, true, false),
            MouseEventKind::WheelRight => (67, true, false),
        };
        let allowed = match self.mouse_mode {
            MouseMode::None => false,
            MouseMode::Press => !moves,
            MouseMode::Drag => !matches!(kind, MouseEventKind::Move),
            MouseMode::Any => true,
        };
        if !allowed {
            return None;
        }
        let bits = mods.bits();
        let cx = col.saturating_add(1).clamp(1, 223);
        let cy = row.saturating_add(1).clamp(1, 223);
        match self.mouse_encoding {
            MouseEncoding::Sgr => {
                let code = button + bits;
                let suffix = if pressed { 'M' } else { 'm' };
                Some(format!("\x1b[<{code};{cx};{cy}{suffix}").into_bytes())
            }
            MouseEncoding::X10 | MouseEncoding::Utf8 => {
                // X10 编码仅支持按钮释放（button=3），拖放与滚轮在 X10 模式下统一用 button 编码。
                let cb = if pressed { button + bits } else { 3 };
                let mut out = vec![b'\x1b', b'[', b'M', 32 + cb];
                if self.mouse_encoding == MouseEncoding::Utf8 {
                    for coord in [cx + 32, cy + 32] {
                        if let Some(ch) = char::from_u32(coord as u32) {
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                    }
                } else {
                    out.push((32 + cx) as u8);
                    out.push((32 + cy) as u8);
                }
                Some(out)
            }
        }
    }

    pub fn process(&mut self, bytes: &[u8]) {
        let actions = self.parser.parse_as_vec(bytes);
        for action in actions {
            self.apply(action);
        }
        // 我们直接读取 Surface 网格，不使用变更流，及时释放累积的变更记录。
        let seqno = self.surface.current_seqno();
        self.surface.flush_changes_older_than(seqno);
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn resize(&mut self, rows: u16, cols: u16) -> bool {
        let rows = usize::from(rows.max(1));
        let cols = usize::from(cols.max(1));
        let (current_cols, current_rows) = self.surface.dimensions();
        if current_cols == cols && current_rows == rows {
            return false;
        }
        self.surface.resize(cols, rows);
        self.scroll_region = None;
        let seqno = self.surface.current_seqno();
        for line in &mut self.scrollback {
            line.resize(cols, seqno);
        }
        self.revision = self.revision.wrapping_add(1);
        true
    }

    pub fn size(&self) -> (u16, u16) {
        let (cols, rows) = self.surface.dimensions();
        (rows as u16, cols as u16)
    }

    pub fn scrollback_len(&self) -> usize {
        self.scrollback.len()
    }

    pub fn total_lines(&self) -> usize {
        let (rows, _) = self.size();
        self.scrollback.len() + usize::from(rows)
    }

    pub fn hide_cursor(&self) -> bool {
        self.surface.cursor_visibility() == CursorVisibility::Hidden
    }

    /// 返回 `(row, col)`，与 vt100 的 `cursor_position()` 语义一致。
    pub fn cursor_position(&self) -> (usize, usize) {
        let (x, y) = self.surface.cursor_position();
        let (cols, rows) = self.surface.dimensions();
        (y.min(rows.saturating_sub(1)), x.min(cols.saturating_sub(1)))
    }

    /// 返回某一逻辑行（滚动历史或当前屏幕）的可见单元格。
    pub(crate) fn row_cells(&self, row: usize) -> Option<Vec<Cell>> {
        let back = self.scrollback.len();
        if row < back {
            Some(
                self.scrollback[row]
                    .visible_cells()
                    .map(|cell| cell.as_cell())
                    .collect(),
            )
        } else {
            let lines = self.surface.screen_lines();
            lines
                .get(row - back)
                .map(|line| line.visible_cells().map(|cell| cell.as_cell()).collect())
        }
    }

    pub(crate) fn row_text(&self, row: usize) -> Option<String> {
        let cells = self.row_cells(row)?;
        let text: String = cells.iter().map(|c| c.str()).collect();
        Some(text.trim_end().to_string())
    }

    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for row in 0..self.total_lines() {
            if let Some(text) = self.row_text(row) {
                out.push_str(text.trim_end());
                out.push('\n');
            }
        }
        out
    }

    /// 提取选中区域的文本，去掉每行末尾用于补宽的空白。
    pub fn selection_text(&self, selection: Selection) -> String {
        let (lo, hi) = selection.normalized();
        let last = self.total_lines().saturating_sub(1);
        let mut lines = Vec::new();
        for row in lo.row..=hi.row.min(last) {
            let Some(cells) = self.row_cells(row) else {
                continue;
            };
            let chars: Vec<&str> = cells.iter().map(|c| c.str()).collect();
            let from = if row == lo.row { lo.col } else { 0 }.min(chars.len());
            let to = if row == hi.row { hi.col } else { chars.len() }.min(chars.len());
            lines.push(chars[from..to].concat().trim_end().to_string());
        }
        lines.join("\n")
    }

    /// 返回选中区间内某个单词的列范围；用于双击选词。
    pub fn word_range(&self, row: usize, col: usize) -> Option<(usize, usize)> {
        let cells = self.row_cells(row)?;
        let chars: Vec<&str> = cells.iter().map(|c| c.str()).collect();
        if chars.is_empty() {
            return None;
        }
        let col = col.min(chars.len().saturating_sub(1));
        let is_word = |s: &str| {
            s.chars().next().is_some_and(|c| {
                c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':' | '/' | '@' | '~' | '+')
            })
        };
        let mut start = col;
        while start > 0 && is_word(chars[start - 1]) {
            start -= 1;
        }
        let mut end = col + 1;
        while end < chars.len() && is_word(chars[end]) {
            end += 1;
        }
        if !is_word(chars[col]) {
            start = col;
            end = col + 1;
        }
        Some((start, end))
    }

    pub fn line_len(&self, row: usize) -> Option<usize> {
        self.row_cells(row).map(|cells| cells.len())
    }

    /// 读取光标所在行、光标之前的文本；用于自动学习提示符并同步当前输入行。
    pub fn cursor_line_prefix(&self) -> String {
        let (row, col) = self.cursor_position();
        let Some(cells) = self.row_cells(self.scrollback.len() + row) else {
            return String::new();
        };
        cells[..col.min(cells.len())]
            .iter()
            .map(|c| c.str())
            .collect()
    }

    /// 光标是否位于当前行末尾（右侧没有可见字符）；避免在行中移动光标时误触发补全。
    pub fn cursor_at_line_end(&self) -> bool {
        let (row, col) = self.cursor_position();
        let Some(cells) = self.row_cells(self.scrollback.len() + row) else {
            return true;
        };
        cells[col.min(cells.len())..]
            .iter()
            .all(|c| c.str().trim().is_empty())
    }

    // ---- ANSI 解释器：termwiz 负责解析与网格，这里把 Action 应用到 Surface ----

    fn apply(&mut self, action: Action) {
        match action {
            Action::Print(c) => self.print_text(&c.to_string()),
            Action::PrintString(s) => self.print_text(&s),
            Action::Control(code) => self.control(code),
            Action::CSI(csi) => self.csi(csi),
            Action::Esc(esc) => self.esc(esc),
            Action::OperatingSystemCommand(osc) => match *osc {
                termwiz::escape::osc::OperatingSystemCommand::SetIconNameAndWindowTitle(title)
                | termwiz::escape::osc::OperatingSystemCommand::SetWindowTitle(title)
                | termwiz::escape::osc::OperatingSystemCommand::SetWindowTitleSun(title) => {
                    self.surface.add_change(Change::Title(title));
                }
                termwiz::escape::osc::OperatingSystemCommand::SetHyperlink(link) => {
                    let link = link.map(Arc::new);
                    self.hyperlink = link.clone();
                    self.attributes.set_hyperlink(link);
                }
                termwiz::escape::osc::OperatingSystemCommand::SetSelection(_, text) => {
                    self.clipboard_actions.push(ClipboardAction::Set(text));
                }
                termwiz::escape::osc::OperatingSystemCommand::QuerySelection(_) => {
                    self.clipboard_actions.push(ClipboardAction::Query);
                }
                termwiz::escape::osc::OperatingSystemCommand::ClearSelection(_) => {
                    self.clipboard_actions
                        .push(ClipboardAction::Set(String::new()));
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn print_text(&mut self, text: &str) {
        let (cols, _) = self.surface.dimensions();
        self.surface
            .add_change(Change::AllAttributes(self.attributes.clone()));
        for c in text.chars() {
            if c.is_control() {
                continue;
            }
            let (x, _) = self.surface.cursor_position();
            if x >= cols {
                self.set_cursor(Some(0), None);
                self.newline(false);
            }
            let (x, _) = self.surface.cursor_position();
            let width = Cell::new_grapheme(&c.to_string(), self.attributes.clone(), None)
                .width()
                .max(1);
            if width > 1 && x + width > cols {
                self.set_cursor(Some(0), None);
                self.newline(false);
            }
            // Surface::print_text 负责写入单元格、处理宽字符续格并推进光标。
            self.surface.add_change(Change::Text(c.to_string()));
        }
    }

    fn control(&mut self, code: ControlCode) {
        match code {
            ControlCode::CarriageReturn => self.set_cursor(Some(0), None),
            ControlCode::LineFeed | ControlCode::VerticalTab | ControlCode::FormFeed => {
                self.newline(false)
            }
            ControlCode::Backspace => {
                let (x, _) = self.surface.cursor_position();
                self.set_cursor(Some(x.saturating_sub(1)), None);
            }
            ControlCode::HorizontalTab => {
                let (x, _) = self.surface.cursor_position();
                let next = ((x / 8) + 1) * 8;
                self.set_cursor(Some(next), None);
            }
            ControlCode::IND => self.newline(false),
            ControlCode::NEL => self.newline(true),
            ControlCode::RI => self.reverse_index(),
            _ => {}
        }
    }

    fn esc(&mut self, esc: Esc) {
        match esc {
            Esc::Code(code) => match code {
                EscCode::FullReset => self.reset(),
                EscCode::Index => self.newline(false),
                EscCode::NextLine => self.newline(true),
                EscCode::ReverseIndex => self.reverse_index(),
                EscCode::DecSaveCursorPosition => {
                    self.saved_cursor = self.cursor_position();
                }
                EscCode::DecRestoreCursorPosition => {
                    let (row, col) = self.saved_cursor;
                    self.set_cursor(Some(col), Some(row));
                }
                _ => {}
            },
            Esc::Unspecified { .. } => {}
        }
    }

    fn csi(&mut self, csi: CSI) {
        match csi {
            CSI::Sgr(sgr) => self.sgr(sgr),
            CSI::Cursor(cursor) => self.cursor(cursor),
            CSI::Edit(edit) => self.edit(edit),
            CSI::Mode(mode) => self.mode(mode),
            _ => {}
        }
    }

    fn sgr(&mut self, sgr: Sgr) {
        match sgr {
            Sgr::Reset => self.attributes = CellAttributes::blank(),
            Sgr::Intensity(v) => {
                self.attributes.set_intensity(match v {
                    termwiz::cell::Intensity::Bold => Intensity::Bold,
                    termwiz::cell::Intensity::Half => Intensity::Half,
                    termwiz::cell::Intensity::Normal => Intensity::Normal,
                });
            }
            Sgr::Underline(v) => {
                self.attributes.set_underline(match v {
                    termwiz::cell::Underline::None => Underline::None,
                    _ => Underline::Single,
                });
            }
            Sgr::Inverse(v) => {
                self.attributes.set_reverse(v);
            }
            Sgr::Italic(v) => {
                self.attributes.set_italic(v);
            }
            Sgr::Invisible(v) => {
                self.attributes.set_invisible(v);
            }
            Sgr::StrikeThrough(v) => {
                self.attributes.set_strikethrough(v);
            }
            Sgr::Blink(v) => {
                self.attributes.set_blink(v);
            }
            Sgr::Overline(v) => {
                self.attributes.set_overline(v);
            }
            Sgr::Foreground(spec) => {
                self.attributes.set_foreground(ColorAttribute::from(spec));
            }
            Sgr::Background(spec) => {
                self.attributes.set_background(ColorAttribute::from(spec));
            }
            _ => {}
        }
    }

    fn cursor(&mut self, cursor: Cursor) {
        match cursor {
            Cursor::Up(n) => {
                let (y, _) = self.cursor_position();
                self.set_cursor(None, Some(y.saturating_sub(n as usize)));
            }
            Cursor::Down(n) => {
                let (y, _) = self.cursor_position();
                self.set_cursor(None, Some(y + n as usize));
            }
            Cursor::Right(n) | Cursor::CharacterPositionForward(n) => {
                let (_, x) = self.cursor_position();
                self.set_cursor(Some(x + n as usize), None);
            }
            Cursor::Left(n) | Cursor::CharacterPositionBackward(n) => {
                let (_, x) = self.cursor_position();
                self.set_cursor(Some(x.saturating_sub(n as usize)), None);
            }
            Cursor::Position { line, col } | Cursor::CharacterAndLinePosition { line, col } => {
                self.set_cursor(
                    Some(col.as_zero_based() as usize),
                    Some(line.as_zero_based() as usize),
                );
            }
            Cursor::CharacterAbsolute(col) | Cursor::CharacterPositionAbsolute(col) => {
                self.set_cursor(Some(col.as_zero_based() as usize), None);
            }
            Cursor::LinePositionAbsolute(line) => {
                self.set_cursor(None, Some(line.saturating_sub(1) as usize));
            }
            Cursor::LinePositionBackward(n) => {
                let (y, _) = self.cursor_position();
                self.set_cursor(None, Some(y.saturating_sub(n as usize)));
            }
            Cursor::LinePositionForward(n) => {
                let (y, _) = self.cursor_position();
                self.set_cursor(None, Some(y + n as usize));
            }
            Cursor::NextLine(n) => {
                let (y, _) = self.cursor_position();
                self.set_cursor(Some(0), Some(y + n as usize));
            }
            Cursor::PrecedingLine(n) => {
                let (y, _) = self.cursor_position();
                self.set_cursor(Some(0), Some(y.saturating_sub(n as usize)));
            }
            Cursor::SaveCursor => self.saved_cursor = self.cursor_position(),
            Cursor::RestoreCursor => {
                let (row, col) = self.saved_cursor;
                self.set_cursor(Some(col), Some(row));
            }
            Cursor::SetTopAndBottomMargins { top, bottom } => {
                let (_, rows) = self.surface.dimensions();
                let t = top.as_zero_based() as usize;
                let b = (bottom.as_zero_based() as usize).min(rows.saturating_sub(1));
                self.scroll_region = (t <= b).then_some((t, b));
                self.set_cursor(Some(0), Some(0));
            }
            _ => {}
        }
    }

    fn edit(&mut self, edit: Edit) {
        match edit {
            Edit::EraseInDisplay(mode) => self.erase_in_display(mode),
            Edit::EraseInLine(mode) => self.erase_in_line(mode),
            Edit::EraseCharacter(n) => self.erase_character(n as usize),
            Edit::DeleteCharacter(n) => self.delete_character(n as usize),
            Edit::InsertCharacter(n) => self.insert_character(n as usize),
            Edit::DeleteLine(n) => self.delete_line(n as usize),
            Edit::InsertLine(n) => self.insert_line(n as usize),
            Edit::ScrollUp(n) => self.scroll_up_region(n as usize),
            Edit::ScrollDown(n) => self.scroll_down_region(n as usize),
            _ => {}
        }
    }

    fn mode(&mut self, mode: Mode) {
        let (show, mode_code) = match mode {
            Mode::SetDecPrivateMode(DecPrivateMode::Code(code)) => (true, Some(code)),
            Mode::ResetDecPrivateMode(DecPrivateMode::Code(code)) => (false, Some(code)),
            _ => return,
        };
        match mode_code {
            Some(DecPrivateModeCode::ShowCursor) => {
                self.surface.add_change(Change::CursorVisibility(if show {
                    CursorVisibility::Visible
                } else {
                    CursorVisibility::Hidden
                }));
            }
            Some(DecPrivateModeCode::ClearAndEnableAlternateScreen)
            | Some(DecPrivateModeCode::EnableAlternateScreen)
            | Some(DecPrivateModeCode::OptEnableAlternateScreen) => {
                // 全屏应用切换时清空当前屏幕；滚动历史保留。
                self.surface
                    .add_change(Change::ClearScreen(ColorAttribute::Default));
                self.surface
                    .add_change(Change::AllAttributes(self.attributes.clone()));
            }
            _ => {}
        }
        // xterm 鼠标上报与焦点事件：1000/1002/1003/1005/1006/1016/1004。
        match mode_code.map(|code| code as u16) {
            Some(1000) => {
                self.mouse_mode = if show {
                    MouseMode::Press
                } else {
                    MouseMode::None
                }
            }
            Some(1002) => {
                self.mouse_mode = if show {
                    MouseMode::Drag
                } else {
                    MouseMode::None
                }
            }
            Some(1003) => {
                self.mouse_mode = if show {
                    MouseMode::Any
                } else {
                    MouseMode::None
                }
            }
            Some(1005) => {
                self.mouse_encoding = if show {
                    MouseEncoding::Utf8
                } else {
                    MouseEncoding::X10
                };
            }
            Some(1006) | Some(1016) => {
                self.mouse_encoding = if show {
                    MouseEncoding::Sgr
                } else {
                    MouseEncoding::X10
                };
            }
            Some(1004) => self.focus_tracking = show,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.scrollback.clear();
        self.attributes = CellAttributes::blank();
        self.scroll_region = None;
        self.saved_cursor = (0, 0);
        self.mouse_mode = MouseMode::None;
        self.mouse_encoding = MouseEncoding::X10;
        self.focus_tracking = false;
        self.hyperlink = None;
        self.surface
            .add_change(Change::ClearScreen(ColorAttribute::Default));
        self.surface
            .add_change(Change::CursorVisibility(CursorVisibility::Visible));
        self.surface.add_change(Change::CursorPosition {
            x: Position::Absolute(0),
            y: Position::Absolute(0),
        });
    }

    fn set_cursor(&mut self, x: Option<usize>, y: Option<usize>) {
        let (cols, rows) = self.surface.dimensions();
        let (cur_x, cur_y) = self.surface.cursor_position();
        let (top, bottom) = self.scroll_region.unwrap_or((0, rows.saturating_sub(1)));
        let nx = x.unwrap_or(cur_x).min(cols.saturating_sub(1));
        let ny = y.unwrap_or(cur_y).clamp(top, bottom.max(top));
        self.surface.add_change(Change::CursorPosition {
            x: Position::Absolute(nx),
            y: Position::Absolute(ny),
        });
    }

    fn newline(&mut self, carriage_return: bool) {
        let (_, rows) = self.surface.dimensions();
        let (top, bottom) = self.scroll_region.unwrap_or((0, rows.saturating_sub(1)));
        let (y, _) = self.cursor_position();
        if carriage_return {
            self.set_cursor(Some(0), None);
        }
        if y >= bottom {
            self.scroll_up_region_inner(top, bottom, 1);
            self.set_cursor(None, Some(bottom));
        } else {
            self.set_cursor(None, Some(y + 1));
        }
    }

    fn reverse_index(&mut self) {
        let (_, rows) = self.surface.dimensions();
        let (top, bottom) = self.scroll_region.unwrap_or((0, rows.saturating_sub(1)));
        let (y, _) = self.cursor_position();
        if y <= top {
            self.scroll_down_region_inner(top, bottom, 1);
            self.set_cursor(None, Some(top));
        } else {
            self.set_cursor(None, Some(y - 1));
        }
    }

    fn scroll_up_region(&mut self, count: usize) {
        let (_, rows) = self.surface.dimensions();
        let (top, bottom) = self.scroll_region.unwrap_or((0, rows.saturating_sub(1)));
        self.scroll_up_region_inner(top, bottom, count);
    }

    fn scroll_down_region(&mut self, count: usize) {
        let (_, rows) = self.surface.dimensions();
        let (top, bottom) = self.scroll_region.unwrap_or((0, rows.saturating_sub(1)));
        self.scroll_down_region_inner(top, bottom, count);
    }

    fn scroll_up_region_inner(&mut self, top: usize, bottom: usize, count: usize) {
        let size = bottom.saturating_sub(top) + 1;
        let count = count.min(size);
        if count == 0 {
            return;
        }
        // 在 Surface 滚出这些行之前，先把它们保存到滚动历史。
        let seqno = self.surface.current_seqno();
        let cols = self.surface.dimensions().0;
        let copies: Vec<Line> = self
            .surface
            .screen_lines()
            .iter()
            .take(top + count)
            .skip(top)
            .map(|line| {
                let mut copy = line.clone().into_owned();
                copy.resize(cols, seqno);
                copy
            })
            .collect();
        for copy in copies {
            self.push_scrollback(copy);
        }
        self.surface.add_change(Change::ScrollRegionUp {
            first_row: top,
            region_size: size,
            scroll_count: count,
        });
    }

    fn scroll_down_region_inner(&mut self, top: usize, bottom: usize, count: usize) {
        let size = bottom.saturating_sub(top) + 1;
        let count = count.min(size);
        if count == 0 {
            return;
        }
        self.surface.add_change(Change::ScrollRegionDown {
            first_row: top,
            region_size: size,
            scroll_count: count,
        });
    }

    fn push_scrollback(&mut self, line: Line) {
        self.scrollback.push(line);
        if self.scrollback.len() > SCROLLBACK_CAPACITY {
            let excess = self.scrollback.len() - SCROLLBACK_CAPACITY;
            self.scrollback.drain(..excess);
        }
    }

    /// 在 Surface 的行单元格切片上执行修改，避免借用逃逸。
    fn with_screen_cells(&mut self, f: impl FnOnce(&mut [&mut [Cell]], usize, usize)) {
        let (cols, rows) = self.surface.dimensions();
        let mut lines = self.surface.screen_cells();
        f(&mut lines, cols, rows);
    }

    fn erase_in_display(&mut self, mode: EraseInDisplay) {
        let (x, y) = self.surface.cursor_position();
        let blank = Cell::new(' ', self.attributes.clone());
        if matches!(mode, EraseInDisplay::EraseScrollback) {
            self.scrollback.clear();
            return;
        }
        self.with_screen_cells(|lines, cols, rows| match mode {
            EraseInDisplay::EraseToEndOfDisplay => {
                fill_range(lines, y, x..cols, &blank);
                for row in y + 1..rows.min(lines.len()) {
                    fill_range(lines, row, 0..cols, &blank);
                }
            }
            EraseInDisplay::EraseToStartOfDisplay => {
                for row in 0..y.min(lines.len()) {
                    fill_range(lines, row, 0..cols, &blank);
                }
                fill_range(lines, y, 0..x + 1, &blank);
            }
            EraseInDisplay::EraseDisplay => {
                for row in 0..rows.min(lines.len()) {
                    fill_range(lines, row, 0..cols, &blank);
                }
            }
            EraseInDisplay::EraseScrollback => {}
        });
    }

    fn erase_in_line(&mut self, mode: EraseInLine) {
        let (x, y) = self.surface.cursor_position();
        let blank = Cell::new(' ', self.attributes.clone());
        let range = match mode {
            EraseInLine::EraseToEndOfLine => x..usize::MAX,
            EraseInLine::EraseToStartOfLine => 0..x + 1,
            EraseInLine::EraseLine => 0..usize::MAX,
        };
        self.with_screen_cells(|lines, _, _| fill_range(lines, y, range, &blank));
    }

    fn erase_character(&mut self, count: usize) {
        let (x, y) = self.surface.cursor_position();
        let blank = Cell::new(' ', self.attributes.clone());
        self.with_screen_cells(|lines, _, _| {
            fill_range(lines, y, x..x.saturating_add(count), &blank)
        });
    }

    fn delete_character(&mut self, count: usize) {
        let (x, y) = self.surface.cursor_position();
        let blank = Cell::new(' ', self.attributes.clone());
        self.with_screen_cells(|lines, _, _| {
            if let Some(line) = lines.get_mut(y) {
                let cols = line.len();
                if x < cols {
                    let shift = count.min(cols - x);
                    let tail = line[x + shift..cols].to_vec();
                    line[x..cols - shift].clone_from_slice(&tail);
                    line[cols - shift..cols].fill(blank);
                }
            }
        });
    }

    fn insert_character(&mut self, count: usize) {
        let (x, y) = self.surface.cursor_position();
        let blank = Cell::new(' ', self.attributes.clone());
        self.with_screen_cells(|lines, _, _| {
            if let Some(line) = lines.get_mut(y) {
                let cols = line.len();
                if x < cols {
                    let shift = count.min(cols - x);
                    let tail = line[x..cols - shift].to_vec();
                    line[x + shift..cols].clone_from_slice(&tail);
                    line[x..x + shift].fill(blank);
                }
            }
        });
    }

    fn delete_line(&mut self, count: usize) {
        self.scroll_up_region(count);
        let (_, x) = self.cursor_position();
        self.set_cursor(Some(x), None);
    }

    fn insert_line(&mut self, count: usize) {
        self.scroll_down_region(count);
        let (_, x) = self.cursor_position();
        self.set_cursor(Some(x), None);
    }
}

fn fill_range(lines: &mut [&mut [Cell]], y: usize, range: std::ops::Range<usize>, blank: &Cell) {
    let Some(line) = lines.get_mut(y) else {
        return;
    };
    let cols = line.len();
    let start = range.start.min(cols);
    let end = range.end.min(cols);
    if start < end {
        line[start..end].fill(blank.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_osc_title_and_truecolor_sgr() {
        let mut term = TerminalScreen::new(3, 20);
        term.process(b"\x1b]0;server-title\x07\x1b[38;2;255;10;20mHi");
        assert_eq!(term.surface.title(), "server-title");
        let cells = term.row_cells(0).unwrap();
        assert_eq!(cells[0].str(), "H");
        assert_eq!(
            cells[0].attrs().foreground(),
            ColorAttribute::TrueColorWithDefaultFallback(termwiz::color::SrgbaTuple(
                1.0,
                10.0 / 255.0,
                20.0 / 255.0,
                1.0,
            ))
        );
    }

    #[test]
    fn handles_erase_and_character_editing() {
        let mut term = TerminalScreen::new(2, 10);
        term.process(b"abcdefghij\r\x1b[2C\x1b[3P");
        assert_eq!(term.row_text(0).as_deref(), Some("abfghij"));
        term.process(b"\r\x1b[2@");
        assert_eq!(term.row_text(0).as_deref(), Some("  abfghij"));
        term.process(b"\r\x1b[4C\x1b[K");
        assert_eq!(term.row_text(0).as_deref(), Some("  ab"));
    }

    #[test]
    fn reports_mouse_events_for_vim_and_tmux() {
        let mut term = TerminalScreen::new(10, 40);
        assert_eq!(term.mouse_mode(), MouseMode::None);
        assert_eq!(
            term.mouse_report(MouseEventKind::PressLeft, 2, 3, MouseMods::default()),
            None
        );
        term.process(b"\x1b[?1000h\x1b[?1002h\x1b[?1006h");
        assert_eq!(term.mouse_mode(), MouseMode::Drag);
        assert_eq!(
            term.mouse_report(MouseEventKind::PressLeft, 2, 3, MouseMods::default()),
            Some(b"\x1b[<0;3;4M".to_vec())
        );
        assert_eq!(
            term.mouse_report(MouseEventKind::Release, 2, 3, MouseMods::default()),
            Some(b"\x1b[<3;3;4m".to_vec())
        );
        assert_eq!(
            term.mouse_report(
                MouseEventKind::DragLeft,
                2,
                3,
                MouseMods {
                    shift: true,
                    ..Default::default()
                }
            ),
            Some(b"\x1b[<36;3;4M".to_vec())
        );
        assert_eq!(
            term.mouse_report(MouseEventKind::Move, 2, 3, MouseMods::default()),
            None
        );
        term.process(b"\x1b[?1003h");
        assert_eq!(term.mouse_mode(), MouseMode::Any);
        assert_eq!(
            term.mouse_report(MouseEventKind::Move, 1, 1, MouseMods::default()),
            Some(b"\x1b[<35;2;2M".to_vec())
        );
        assert_eq!(
            term.mouse_report(MouseEventKind::WheelUp, 1, 1, MouseMods::default()),
            Some(b"\x1b[<64;2;2M".to_vec())
        );
        term.process(b"\x1b[?1003l\x1b[?1006l");
        assert_eq!(term.mouse_mode(), MouseMode::None);
        assert_eq!(
            term.mouse_report(MouseEventKind::PressLeft, 1, 1, MouseMods::default()),
            None
        );
    }

    #[test]
    fn handles_osc8_hyperlinks_and_osc52_clipboard() {
        let mut term = TerminalScreen::new(3, 40);
        term.process(b"\x1b]8;;https://example.com\x07link\x1b]8;;\x07");
        assert_eq!(
            term.hyperlink_at(0, 0).as_deref(),
            Some("https://example.com")
        );
        assert_eq!(term.hyperlink_at(0, 4), None);
        // base64("hello") = aGVsbG8=
        term.process(b"\x1b]52;c;aGVsbG8=\x07\x1b]52;c;?\x07");
        assert_eq!(
            term.take_clipboard_actions(),
            vec![ClipboardAction::Set("hello".into()), ClipboardAction::Query]
        );
        assert!(term.take_clipboard_actions().is_empty());
    }

    #[test]
    fn respects_scroll_region_and_resize() {
        let mut term = TerminalScreen::new(3, 10);
        term.process(b"one\r\ntwo\r\nthree");
        assert_eq!(term.scrollback_len(), 0);
        term.process(b"\x1b[2;3r\x1b[2;1H\x1b[1M");
        assert_eq!(term.scrollback_len(), 1);
        assert_eq!(term.row_text(0).as_deref(), Some("two"));
        assert_eq!(term.row_text(1).as_deref(), Some("one"));
        assert_eq!(term.row_text(2).as_deref(), Some("three"));
        assert!(term.resize(4, 12));
        assert_eq!(term.size(), (4, 12));
        assert_eq!(term.row_text(0).as_deref(), Some("two"));
        assert_eq!(term.row_text(1).as_deref(), Some("one"));
    }
}
