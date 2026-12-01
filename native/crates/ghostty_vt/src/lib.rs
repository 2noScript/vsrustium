//! libghostty-vt behind safe types: the terminal screen the integrated terminal draws, in the shape the port
//! used from alacritty_terminal (lines relative to the active area's top, negative into the scrollback).
//! Every `unsafe` of the crate is in this file, each one a call into the C API with the pointers it documents.

mod selection;
#[allow(clippy::all)]
mod sys;

use std::ffi::c_void;
use std::ops::{Add, AddAssign, Index, Sub, SubAssign};
use std::ptr;

pub use selection::{SelectionRange, SelectionType};

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Line(pub i32);

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Column(pub usize);

/// A cell: `line` 0 is the active area's first line, negative lines are in the scrollback.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Point {
    pub line: Line,
    pub column: Column,
}

impl Point {
    pub fn new(line: Line, column: Column) -> Point {
        Point { line, column }
    }
}

impl Add<i32> for Line {
    type Output = Line;
    fn add(self, rhs: i32) -> Line {
        Line(self.0 + rhs)
    }
}

impl Sub<i32> for Line {
    type Output = Line;
    fn sub(self, rhs: i32) -> Line {
        Line(self.0 - rhs)
    }
}

impl AddAssign<i32> for Line {
    fn add_assign(&mut self, rhs: i32) {
        self.0 += rhs;
    }
}

impl SubAssign<i32> for Line {
    fn sub_assign(&mut self, rhs: i32) {
        self.0 -= rhs;
    }
}

impl Add<usize> for Column {
    type Output = Column;
    fn add(self, rhs: usize) -> Column {
        Column(self.0 + rhs)
    }
}

impl Sub<usize> for Column {
    type Output = Column;
    fn sub(self, rhs: usize) -> Column {
        Column(self.0 - rhs)
    }
}

impl AddAssign<usize> for Column {
    fn add_assign(&mut self, rhs: usize) {
        self.0 += rhs;
    }
}

impl SubAssign<usize> for Column {
    fn sub_assign(&mut self, rhs: usize) {
        self.0 -= rhs;
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// A cell's color as SGR set it: the default foreground or background, a palette index or a true color.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Color {
    Foreground,
    Background,
    Indexed(u8),
    Spec(Rgb),
}

/// A cell's attributes and its place in a wide character or a wrapped line.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Flags(u16);

impl Flags {
    pub const BOLD: Flags = Flags(1);
    pub const ITALIC: Flags = Flags(1 << 1);
    pub const DIM: Flags = Flags(1 << 2);
    pub const INVERSE: Flags = Flags(1 << 3);
    pub const HIDDEN: Flags = Flags(1 << 4);
    pub const STRIKEOUT: Flags = Flags(1 << 5);
    pub const UNDERLINE: Flags = Flags(1 << 6);
    pub const DOUBLE_UNDERLINE: Flags = Flags(1 << 7);
    pub const UNDERCURL: Flags = Flags(1 << 8);
    pub const DOTTED_UNDERLINE: Flags = Flags(1 << 9);
    pub const DASHED_UNDERLINE: Flags = Flags(1 << 10);
    pub const ALL_UNDERLINES: Flags = Flags(Self::UNDERLINE.0 | Self::DOUBLE_UNDERLINE.0 | Self::UNDERCURL.0 | Self::DOTTED_UNDERLINE.0 | Self::DASHED_UNDERLINE.0);
    /// The first cell of a double width character.
    pub const WIDE_CHAR: Flags = Flags(1 << 11);
    /// The second cell of a double width character.
    pub const WIDE_CHAR_SPACER: Flags = Flags(1 << 12);
    /// The last cell of a line whose double width character went to the next line.
    pub const LEADING_WIDE_CHAR_SPACER: Flags = Flags(1 << 13);
    /// The last cell of a line that continues on the next (a soft wrap).
    pub const WRAPLINE: Flags = Flags(1 << 14);

    pub fn empty() -> Flags {
        Flags(0)
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn contains(self, other: Flags) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn intersects(self, other: Flags) -> bool {
        self.0 & other.0 != 0
    }

    pub fn insert(&mut self, other: Flags) {
        self.0 |= other.0;
    }
}

impl std::ops::BitOr for Flags {
    type Output = Flags;
    fn bitor(self, rhs: Flags) -> Flags {
        Flags(self.0 | rhs.0)
    }
}

impl std::ops::BitAnd for Flags {
    type Output = Flags;
    fn bitand(self, rhs: Flags) -> Flags {
        Flags(self.0 & rhs.0)
    }
}

impl std::ops::BitXor for Flags {
    type Output = Flags;
    fn bitxor(self, rhs: Flags) -> Flags {
        Flags(self.0 ^ rhs.0)
    }
}

impl std::ops::Not for Flags {
    type Output = Flags;
    fn not(self) -> Flags {
        Flags(!self.0)
    }
}

/// One cell's content and style. An empty cell reads as a space.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cell {
    pub c: char,
    /// The combining characters after `c`.
    pub zerowidth: Vec<char>,
    pub fg: Color,
    pub bg: Color,
    pub underline_color: Option<Color>,
    pub flags: Flags,
}

impl Default for Cell {
    fn default() -> Cell {
        Cell { c: ' ', zerowidth: Vec::new(), fg: Color::Foreground, bg: Color::Background, underline_color: None, flags: Flags::empty() }
    }
}

impl Cell {
    pub fn zerowidth(&self) -> Option<&[char]> {
        (!self.zerowidth.is_empty()).then_some(self.zerowidth.as_slice())
    }

    pub fn underline_color(&self) -> Option<Color> {
        self.underline_color
    }
}

/// A line's cells, read from the terminal at one moment.
pub struct Row(Vec<Cell>);

impl Row {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Cell> {
        self.0.iter()
    }

    /// The columns up to the last one with text; the whole row when it wraps.
    pub fn line_length(&self) -> Column {
        if self.0.last().is_some_and(|cell| cell.flags.contains(Flags::WRAPLINE)) {
            return Column(self.0.len());
        }
        Column(self.0.iter().rposition(|cell| cell.c != ' ' || !cell.zerowidth.is_empty()).map_or(0, |index| index + 1))
    }
}

impl Index<Column> for Row {
    type Output = Cell;
    fn index(&self, column: Column) -> &Cell {
        &self.0[column.0]
    }
}

/// The terminal modes the port reads, as xterm.js names them in `modes` and `buffer.active.type`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TermMode(u16);

impl TermMode {
    /// DECCKM (`?1`): cursor keys send application sequences.
    pub const APP_CURSOR: TermMode = TermMode(1);
    pub const BRACKETED_PASTE: TermMode = TermMode(1 << 1);
    /// The alternate screen is active.
    pub const ALT_SCREEN: TermMode = TermMode(1 << 2);
    /// `?1007`: the wheel sends arrow keys on the alternate screen.
    pub const ALTERNATE_SCROLL: TermMode = TermMode(1 << 3);
    /// `?1000`
    pub const MOUSE_REPORT_CLICK: TermMode = TermMode(1 << 4);
    /// `?1002`
    pub const MOUSE_DRAG: TermMode = TermMode(1 << 5);
    /// `?1003`
    pub const MOUSE_MOTION: TermMode = TermMode(1 << 6);
    pub const MOUSE_MODE: TermMode = TermMode(Self::MOUSE_REPORT_CLICK.0 | Self::MOUSE_DRAG.0 | Self::MOUSE_MOTION.0);
    /// `?1006`
    pub const SGR_MOUSE: TermMode = TermMode(1 << 7);
    /// `?1005`
    pub const UTF8_MOUSE: TermMode = TermMode(1 << 8);
    /// `?1004`
    pub const FOCUS_IN_OUT: TermMode = TermMode(1 << 9);
    /// DECTCEM (`?25`)
    pub const SHOW_CURSOR: TermMode = TermMode(1 << 10);

    pub fn contains(self, other: TermMode) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn intersects(self, other: TermMode) -> bool {
        self.0 & other.0 != 0
    }
}

impl std::ops::BitOr for TermMode {
    type Output = TermMode;
    fn bitor(self, rhs: TermMode) -> TermMode {
        TermMode(self.0 | rhs.0)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CursorShape {
    #[default]
    Block,
    Underline,
    Beam,
    HollowBlock,
    Hidden,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CursorStyle {
    pub shape: CursorShape,
    pub blinking: bool,
}

pub struct Cursor {
    pub point: Point,
    /// The cursor sits past the last column, so the next character wraps first.
    pub input_needs_wrap: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Scroll {
    /// Lines up into the scrollback (positive) or down (negative).
    Delta(i32),
    PageUp,
    PageDown,
    Top,
    Bottom,
}

/// What xterm.js reads from its options: `scrollback`, `wordSeparators`, `cursorStyle` and `cursorBlink`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Config {
    pub scrolling_history: usize,
    pub semantic_escape_chars: String,
    pub default_cursor_style: CursorStyle,
}

impl Default for Config {
    fn default() -> Config {
        Config { scrolling_history: 10_000, semantic_escape_chars: ",│`|:\"' ()[]{}<>\t".into(), default_cursor_style: CursorStyle::default() }
    }
}

/// The colors a program set with OSC 4, 10, 11 and 12 over the defaults the terminal was given; index 256 is the
/// foreground, 257 the background, 258 the cursor.
pub struct ColorOverrides(Vec<Option<Rgb>>);

impl Index<usize> for ColorOverrides {
    type Output = Option<Rgb>;
    fn index(&self, index: usize) -> &Option<Rgb> {
        &self.0[index]
    }
}

/// The colors the terminal answers OSC 4, 10, 11 and 12 queries with: the theme's.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DefaultColors {
    pub palette: [Rgb; 256],
    pub foreground: Rgb,
    pub background: Rgb,
    pub cursor: Rgb,
}

/// What the terminal reported while it parsed, taken with `Term::take_effects`.
#[derive(Default)]
pub struct Effects {
    /// Replies for the program: device attributes, cursor and mode reports, color and size queries.
    pub pty_write: Vec<u8>,
    pub bell: bool,
    /// The title changed: `Some(title)`, `Some("")` after a reset.
    pub title: Option<String>,
}

/// The callbacks' state, boxed so its address stays the userdata the terminal holds.
struct Callbacks {
    effects: Effects,
    size: sys::GhosttySizeReportSize,
}

/// xterm.js 6.1's replies (`CSI c`, `CSI > c`, `CSI > q`), the ones VS Code's terminal gives.
const XTVERSION: &str = "xterm.js(6.1.0-beta.337)";

pub struct Term {
    raw: sys::GhosttyTerminal,
    render: sys::GhosttyRenderState,
    callbacks: Box<Callbacks>,
    config: Config,
    default_colors: Option<DefaultColors>,
    selection: Option<selection::Selection>,
}

impl Drop for Term {
    fn drop(&mut self) {
        self.selection = None;
        // SAFETY: both were created in `new` and are freed once, the terminal last as the selection's refs need it.
        unsafe {
            sys::ghostty_render_state_free(self.render);
            sys::ghostty_terminal_free(self.raw);
        }
    }
}

fn check(result: sys::GhosttyResult, call: &str) {
    assert!(result == sys::GHOSTTY_SUCCESS, "{call} failed: {result}");
}

impl Term {
    pub fn new(cols: u16, rows: u16, config: Config) -> Term {
        let mut raw = ptr::null_mut();
        let mut render = ptr::null_mut();
        // SAFETY: a null allocator is the library's default; the out pointers are valid locals.
        unsafe {
            check(sys::ghostty_terminal_new(ptr::null(), &mut raw, cols.max(1), rows.max(1)), "ghostty_terminal_new");
            check(sys::ghostty_render_state_new(ptr::null(), &mut render), "ghostty_render_state_new");
        }
        let size = sys::GhosttySizeReportSize { rows, columns: cols, cell_width: 0, cell_height: 0 };
        let mut term = Term { raw, render, callbacks: Box::new(Callbacks { effects: Effects::default(), size }), config: Config::default(), default_colors: None, selection: None };
        term.install_callbacks();
        let unlimited = usize::MAX;
        term.set(sys::GHOSTTY_TERMINAL_OPT_SCROLLBACK_MAX_BYTES, &unlimited as *const usize as *const c_void);
        term.apply_config(&config);
        term.config = config;
        term
    }

    fn set(&mut self, option: sys::GhosttyTerminalOption, value: *const c_void) {
        // SAFETY: each caller passes the input type `terminal.h` documents for `option`, valid for the call.
        check(unsafe { sys::ghostty_terminal_set(self.raw, option, value) }, "ghostty_terminal_set");
    }

    fn install_callbacks(&mut self) {
        let userdata: *mut Callbacks = &mut *self.callbacks;
        self.set(sys::GHOSTTY_TERMINAL_OPT_USERDATA, userdata as *const c_void);
        let write_pty: unsafe extern "C" fn(sys::GhosttyTerminal, *mut c_void, *const u8, usize) = write_pty;
        let bell: unsafe extern "C" fn(sys::GhosttyTerminal, *mut c_void) = bell;
        let title: unsafe extern "C" fn(sys::GhosttyTerminal, *mut c_void) = title_changed;
        let size: unsafe extern "C" fn(sys::GhosttyTerminal, *mut c_void, *mut sys::GhosttySizeReportSize) -> bool = size;
        let attributes: unsafe extern "C" fn(sys::GhosttyTerminal, *mut c_void, *mut sys::GhosttyDeviceAttributes) -> bool = device_attributes;
        let xtversion: unsafe extern "C" fn(sys::GhosttyTerminal, *mut c_void) -> sys::GhosttyString = xtversion;
        self.set(sys::GHOSTTY_TERMINAL_OPT_WRITE_PTY, write_pty as *const c_void);
        self.set(sys::GHOSTTY_TERMINAL_OPT_BELL, bell as *const c_void);
        self.set(sys::GHOSTTY_TERMINAL_OPT_TITLE_CHANGED, title as *const c_void);
        self.set(sys::GHOSTTY_TERMINAL_OPT_SIZE, size as *const c_void);
        self.set(sys::GHOSTTY_TERMINAL_OPT_DEVICE_ATTRIBUTES, attributes as *const c_void);
        self.set(sys::GHOSTTY_TERMINAL_OPT_XTVERSION, xtversion as *const c_void);
    }

    /// Applies changed options: the scrollback limit, the word separators and the default cursor.
    pub fn set_options(&mut self, config: Config) {
        if config != self.config {
            self.apply_config(&config);
            self.config = config;
        }
    }

    fn apply_config(&mut self, config: &Config) {
        // Ghostty prunes whole pages, so it keeps more lines than this; `history_size` hides the rest.
        let lines = config.scrolling_history;
        self.set(sys::GHOSTTY_TERMINAL_OPT_SCROLLBACK_MAX_LINES, &lines as *const usize as *const c_void);
        let style = match config.default_cursor_style.shape {
            CursorShape::Beam => sys::GHOSTTY_CURSOR_STYLE_BAR,
            CursorShape::Underline => sys::GHOSTTY_CURSOR_STYLE_UNDERLINE,
            CursorShape::HollowBlock => sys::GHOSTTY_CURSOR_STYLE_BLOCK_HOLLOW,
            CursorShape::Block | CursorShape::Hidden => sys::GHOSTTY_CURSOR_STYLE_BLOCK,
        };
        let blink = config.default_cursor_style.blinking;
        self.set(sys::GHOSTTY_TERMINAL_OPT_DEFAULT_CURSOR_STYLE, &style as *const _ as *const c_void);
        self.set(sys::GHOSTTY_TERMINAL_OPT_DEFAULT_CURSOR_BLINK, &blink as *const bool as *const c_void);
    }

    pub fn semantic_escape_chars(&self) -> &str {
        &self.config.semantic_escape_chars
    }

    /// The theme's colors, as the terminal's defaults: OSC queries answer with them and OSC sets override them.
    pub fn set_default_colors(&mut self, colors: DefaultColors) {
        if self.default_colors.as_ref() == Some(&colors) {
            return;
        }
        let rgb = |color: Rgb| sys::GhosttyColorRgb { r: color.r, g: color.g, b: color.b };
        let palette: Vec<sys::GhosttyColorRgb> = colors.palette.iter().map(|&color| rgb(color)).collect();
        let (foreground, background, cursor) = (rgb(colors.foreground), rgb(colors.background), rgb(colors.cursor));
        self.set(sys::GHOSTTY_TERMINAL_OPT_COLOR_PALETTE, palette.as_ptr() as *const c_void);
        self.set(sys::GHOSTTY_TERMINAL_OPT_COLOR_FOREGROUND, &foreground as *const _ as *const c_void);
        self.set(sys::GHOSTTY_TERMINAL_OPT_COLOR_BACKGROUND, &background as *const _ as *const c_void);
        self.set(sys::GHOSTTY_TERMINAL_OPT_COLOR_CURSOR, &cursor as *const _ as *const c_void);
        self.default_colors = Some(colors);
    }

    /// The colors OSC 4, 10, 11 and 12 changed from the defaults `set_default_colors` gave.
    pub fn color_overrides(&self) -> ColorOverrides {
        let mut overrides = vec![None; 259];
        let mut palette = [sys::GhosttyColorRgb::default(); 256];
        let mut defaults = [sys::GhosttyColorRgb::default(); 256];
        self.get(sys::GHOSTTY_TERMINAL_DATA_COLOR_PALETTE, &mut palette);
        self.get(sys::GHOSTTY_TERMINAL_DATA_COLOR_PALETTE_DEFAULT, &mut defaults);
        let rgb = |color: sys::GhosttyColorRgb| Rgb { r: color.r, g: color.g, b: color.b };
        let same = |a: sys::GhosttyColorRgb, b: sys::GhosttyColorRgb| (a.r, a.g, a.b) == (b.r, b.g, b.b);
        for index in 0..256 {
            if !same(palette[index], defaults[index]) {
                overrides[index] = Some(rgb(palette[index]));
            }
        }
        let pairs = [
            (sys::GHOSTTY_TERMINAL_DATA_COLOR_FOREGROUND, sys::GHOSTTY_TERMINAL_DATA_COLOR_FOREGROUND_DEFAULT),
            (sys::GHOSTTY_TERMINAL_DATA_COLOR_BACKGROUND, sys::GHOSTTY_TERMINAL_DATA_COLOR_BACKGROUND_DEFAULT),
            (sys::GHOSTTY_TERMINAL_DATA_COLOR_CURSOR, sys::GHOSTTY_TERMINAL_DATA_COLOR_CURSOR_DEFAULT),
        ];
        for (offset, (current, default)) in pairs.into_iter().enumerate() {
            let (mut value, mut fallback) = (sys::GhosttyColorRgb::default(), sys::GhosttyColorRgb::default());
            if self.try_get(current, &mut value) && (!self.try_get(default, &mut fallback) || !same(value, fallback)) {
                overrides[256 + offset] = Some(rgb(value));
            }
        }
        ColorOverrides(overrides)
    }

    /// Parses the program's output.
    pub fn advance(&mut self, bytes: &[u8]) {
        let screen = self.active_screen();
        // SAFETY: `bytes` is valid for its length; the callbacks write into `self.callbacks`, which outlives the call.
        unsafe { sys::ghostty_terminal_vt_write(self.raw, bytes.as_ptr(), bytes.len()) };
        // xterm.js clears the selection when the other buffer activates.
        if self.active_screen() != screen {
            self.selection = None;
        }
    }

    fn active_screen(&self) -> sys::GhosttyTerminalScreen {
        let mut screen: sys::GhosttyTerminalScreen = 0;
        self.get(sys::GHOSTTY_TERMINAL_DATA_ACTIVE_SCREEN, &mut screen);
        screen
    }

    pub fn take_effects(&mut self) -> Effects {
        std::mem::take(&mut self.callbacks.effects)
    }

    /// RIS: the screens, modes and colors back to their defaults.
    pub fn reset(&mut self) {
        // SAFETY: `raw` is a live terminal.
        unsafe { sys::ghostty_terminal_reset(self.raw) };
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.selection = None;
        let size = &self.callbacks.size;
        let (width, height) = (size.cell_width, size.cell_height);
        // SAFETY: `raw` is a live terminal.
        check(unsafe { sys::ghostty_terminal_resize(self.raw, cols.max(1), rows.max(1), width, height) }, "ghostty_terminal_resize");
        self.callbacks.size.rows = rows;
        self.callbacks.size.columns = cols;
    }

    /// The cell size in pixels, for `CSI 14 t` and `CSI 16 t`.
    pub fn set_cell_size(&mut self, width: u32, height: u32) {
        self.callbacks.size.cell_width = width;
        self.callbacks.size.cell_height = height;
    }

    fn get<T>(&self, data: sys::GhosttyTerminalData, out: &mut T) {
        assert!(self.try_get(data, out), "ghostty_terminal_get({data}) failed");
    }

    fn try_get<T>(&self, data: sys::GhosttyTerminalData, out: &mut T) -> bool {
        // SAFETY: each caller passes the output type `terminal.h` documents for `data`.
        unsafe { sys::ghostty_terminal_get(self.raw, data, out as *mut T as *mut c_void) == sys::GHOSTTY_SUCCESS }
    }

    pub fn columns(&self) -> usize {
        let mut cols = 0u16;
        self.get(sys::GHOSTTY_TERMINAL_DATA_COLS, &mut cols);
        cols as usize
    }

    pub fn screen_lines(&self) -> usize {
        let mut rows = 0u16;
        self.get(sys::GHOSTTY_TERMINAL_DATA_ROWS, &mut rows);
        rows as usize
    }

    fn scrollback_rows(&self) -> usize {
        let mut rows = 0usize;
        self.get(sys::GHOSTTY_TERMINAL_DATA_SCROLLBACK_ROWS, &mut rows);
        rows
    }

    /// The scrollback's lines, at most `scrolling_history` as xterm.js's `scrollback`.
    pub fn history_size(&self) -> usize {
        self.scrollback_rows().min(self.config.scrolling_history)
    }

    /// The rows Ghostty keeps above the scrollback xterm.js would keep.
    fn hidden_rows(&self) -> usize {
        self.scrollback_rows().saturating_sub(self.config.scrolling_history)
    }

    pub fn topmost_line(&self) -> Line {
        Line(-(self.history_size() as i32))
    }

    pub fn bottommost_line(&self) -> Line {
        Line(self.screen_lines() as i32 - 1)
    }

    pub fn last_column(&self) -> Column {
        Column(self.columns() - 1)
    }

    pub fn mode(&self) -> TermMode {
        let modes = [
            (1, TermMode::APP_CURSOR),
            (2004, TermMode::BRACKETED_PASTE),
            (1007, TermMode::ALTERNATE_SCROLL),
            (1000, TermMode::MOUSE_REPORT_CLICK),
            (1002, TermMode::MOUSE_DRAG),
            (1003, TermMode::MOUSE_MOTION),
            (1006, TermMode::SGR_MOUSE),
            (1005, TermMode::UTF8_MOUSE),
            (1004, TermMode::FOCUS_IN_OUT),
            (25, TermMode::SHOW_CURSOR),
        ];
        let mut mode = TermMode::default();
        for (number, flag) in modes {
            let mut config = sys::GhosttyTerminalModeConfig { mode: number, value: false };
            self.get(sys::GHOSTTY_TERMINAL_DATA_MODE, &mut config);
            if config.value {
                mode = mode | flag;
            }
        }
        if self.active_screen() == sys::GHOSTTY_TERMINAL_SCREEN_ALTERNATE {
            mode = mode | TermMode::ALT_SCREEN;
        }
        mode
    }

    pub fn cursor(&self) -> Cursor {
        let (mut x, mut y, mut pending_wrap) = (0u16, 0u16, false);
        self.get(sys::GHOSTTY_TERMINAL_DATA_CURSOR_X, &mut x);
        self.get(sys::GHOSTTY_TERMINAL_DATA_CURSOR_Y, &mut y);
        self.get(sys::GHOSTTY_TERMINAL_DATA_CURSOR_PENDING_WRAP, &mut pending_wrap);
        Cursor { point: Point::new(Line(y as i32), Column(x as usize)), input_needs_wrap: pending_wrap }
    }

    /// The pen the next printed character takes (SGR state), as a blank cell.
    pub fn cursor_template(&self) -> Cell {
        let mut style = sys::GhosttyStyle::default();
        self.get(sys::GHOSTTY_TERMINAL_DATA_CURSOR_SGR_STYLE, &mut style);
        let mut cell = Cell::default();
        apply_style(&mut cell, &style);
        cell
    }

    /// The cursor's shape and blinking as DECSCUSR and the defaults set it; `Hidden` while DECTCEM hides it.
    pub fn cursor_style(&self) -> CursorStyle {
        let (mut style, mut visible, mut blinking): (sys::GhosttyCursorStyle, bool, bool) = (0, false, false);
        // SAFETY: the render state and terminal are live; the outputs have the types `render.h` documents.
        unsafe {
            check(sys::ghostty_render_state_update(self.render, self.raw), "ghostty_render_state_update");
            check(sys::ghostty_render_state_get(self.render, sys::GHOSTTY_RENDER_STATE_DATA_CURSOR_VISUAL_STYLE, &mut style as *mut _ as *mut c_void), "cursor style");
            check(sys::ghostty_render_state_get(self.render, sys::GHOSTTY_RENDER_STATE_DATA_CURSOR_VISIBLE, &mut visible as *mut bool as *mut c_void), "cursor visible");
            check(sys::ghostty_render_state_get(self.render, sys::GHOSTTY_RENDER_STATE_DATA_CURSOR_BLINKING, &mut blinking as *mut bool as *mut c_void), "cursor blinking");
        }
        let shape = match style {
            _ if !visible => CursorShape::Hidden,
            sys::GHOSTTY_CURSOR_STYLE_BAR => CursorShape::Beam,
            sys::GHOSTTY_CURSOR_STYLE_UNDERLINE => CursorShape::Underline,
            sys::GHOSTTY_CURSOR_STYLE_BLOCK_HOLLOW => CursorShape::HollowBlock,
            _ => CursorShape::Block,
        };
        CursorStyle { shape, blinking }
    }

    /// The viewport's distance from the bottom, in lines.
    pub fn display_offset(&self) -> usize {
        let mut scrollbar = sys::GhosttyTerminalScrollbar::default();
        self.get(sys::GHOSTTY_TERMINAL_DATA_SCROLLBAR, &mut scrollbar);
        (scrollbar.total - scrollbar.offset - scrollbar.len) as usize
    }

    pub fn scroll_display(&mut self, scroll: Scroll) {
        let page = self.screen_lines() as isize;
        let (tag, value) = match scroll {
            Scroll::Delta(lines) => (sys::GHOSTTY_TERMINAL_SCROLL_VIEWPORT_DELTA, sys::GhosttyTerminalScrollViewportValue { delta: -(lines as isize) }),
            Scroll::PageUp => (sys::GHOSTTY_TERMINAL_SCROLL_VIEWPORT_DELTA, sys::GhosttyTerminalScrollViewportValue { delta: -page }),
            Scroll::PageDown => (sys::GHOSTTY_TERMINAL_SCROLL_VIEWPORT_DELTA, sys::GhosttyTerminalScrollViewportValue { delta: page }),
            Scroll::Top => (sys::GHOSTTY_TERMINAL_SCROLL_VIEWPORT_ROW, sys::GhosttyTerminalScrollViewportValue { row: self.hidden_rows() }),
            Scroll::Bottom => (sys::GHOSTTY_TERMINAL_SCROLL_VIEWPORT_BOTTOM, sys::GhosttyTerminalScrollViewportValue::default()),
        };
        self.scroll_viewport(tag, value);
        let hidden = self.hidden_rows();
        if hidden > 0 && self.display_offset() > self.history_size() {
            self.scroll_viewport(sys::GHOSTTY_TERMINAL_SCROLL_VIEWPORT_ROW, sys::GhosttyTerminalScrollViewportValue { row: hidden });
        }
    }

    fn scroll_viewport(&mut self, tag: sys::GhosttyTerminalScrollViewportTag, value: sys::GhosttyTerminalScrollViewportValue) {
        // SAFETY: `raw` is a live terminal and `value` holds the field `tag` names.
        check(unsafe { sys::ghostty_terminal_scroll_viewport(self.raw, sys::GhosttyTerminalScrollViewport { tag, value }) }, "ghostty_terminal_scroll_viewport");
    }

    /// Scrolls so `point` is in the viewport, as little as needed.
    pub fn scroll_to_point(&mut self, point: Point) {
        let offset = self.display_offset() as i32;
        let rows = self.screen_lines() as i32;
        if point.line.0 < -offset {
            self.scroll_display(Scroll::Delta(-offset - point.line.0));
        } else if point.line.0 >= rows - offset {
            self.scroll_display(Scroll::Delta(rows - offset - 1 - point.line.0));
        }
    }

    /// The point as Ghostty addresses it. Active lines use the active tag, which Ghostty resolves from the bottom;
    /// scrollback lines count from the oldest row it keeps.
    fn screen_point(&self, point: Point) -> sys::GhosttyPoint {
        assert!(point.line >= self.topmost_line() && point.line <= self.bottommost_line(), "line {} is outside the terminal", point.line.0);
        let (tag, y) = match point.line.0 {
            line if line >= 0 => (sys::GHOSTTY_POINT_TAG_ACTIVE, line as usize),
            line => (sys::GHOSTTY_POINT_TAG_SCREEN, (self.scrollback_rows() as i64 + line as i64) as usize),
        };
        sys::GhosttyPoint { tag, value: sys::GhosttyPointValue { coordinate: sys::GhosttyPointCoordinate { x: point.column.0 as u16, y: y as u32 } } }
    }

    fn grid_ref(&self, point: Point) -> sys::GhosttyGridRef {
        let mut grid_ref = sys::GhosttyGridRef { node: ptr::null_mut(), x: 0, y: 0 };
        // SAFETY: `raw` is a live terminal; the ref is used before the terminal changes, as `&self` holds it still.
        check(unsafe { sys::ghostty_terminal_grid_ref(self.raw, self.screen_point(point), &mut grid_ref) }, "ghostty_terminal_grid_ref");
        grid_ref
    }

    /// Whether `line` continues on the next one.
    pub fn wraps(&self, line: Line) -> bool {
        let grid_ref = self.grid_ref(Point::new(line, Column(0)));
        let (mut row, mut wrap): (sys::GhosttyRow, bool) = (0, false);
        // SAFETY: `grid_ref` is fresh; the outputs have the documented types.
        unsafe {
            check(sys::ghostty_grid_ref_row(&grid_ref, &mut row), "ghostty_grid_ref_row");
            check(sys::ghostty_row_get(row, sys::GHOSTTY_ROW_DATA_WRAP, &mut wrap as *mut bool as *mut c_void), "ghostty_row_get");
        }
        wrap
    }

    pub fn cell(&self, point: Point) -> Cell {
        let grid_ref = self.grid_ref(point);
        let mut cell = self.read_cell(&grid_ref);
        if point.column.0 + 1 == self.columns() && self.wraps(point.line) {
            cell.flags.insert(Flags::WRAPLINE);
        }
        cell
    }

    pub fn row(&self, line: Line) -> Row {
        let columns = self.columns();
        let mut cells: Vec<Cell> = (0..columns).map(|column| self.read_cell(&self.grid_ref(Point::new(line, Column(column))))).collect();
        if self.wraps(line) {
            cells[columns - 1].flags.insert(Flags::WRAPLINE);
        }
        Row(cells)
    }

    fn read_cell(&self, grid_ref: &sys::GhosttyGridRef) -> Cell {
        let mut raw: sys::GhosttyCell = 0;
        let (mut codepoint, mut tag, mut wide): (u32, sys::GhosttyCellContentTag, sys::GhosttyCellWide) = (0, 0, 0);
        let mut style = sys::GhosttyStyle::default();
        // SAFETY: `grid_ref` came from this terminal with no change since; the outputs have the documented types.
        unsafe {
            check(sys::ghostty_grid_ref_cell(grid_ref, &mut raw), "ghostty_grid_ref_cell");
            check(sys::ghostty_cell_get(raw, sys::GHOSTTY_CELL_DATA_CODEPOINT, &mut codepoint as *mut u32 as *mut c_void), "codepoint");
            check(sys::ghostty_cell_get(raw, sys::GHOSTTY_CELL_DATA_CONTENT_TAG, &mut tag as *mut _ as *mut c_void), "content tag");
            check(sys::ghostty_cell_get(raw, sys::GHOSTTY_CELL_DATA_WIDE, &mut wide as *mut _ as *mut c_void), "wide");
            check(sys::ghostty_grid_ref_style(grid_ref, &mut style), "ghostty_grid_ref_style");
        }
        let mut cell = Cell { c: char::from_u32(codepoint).filter(|&c| c != '\0').unwrap_or(' '), ..Cell::default() };
        apply_style(&mut cell, &style);
        match tag {
            sys::GHOSTTY_CELL_CONTENT_CODEPOINT_GRAPHEME => cell.zerowidth = self.graphemes(grid_ref).into_iter().skip(1).collect(),
            sys::GHOSTTY_CELL_CONTENT_BG_COLOR_PALETTE => {
                let mut index: u8 = 0;
                // SAFETY: the tag says the cell holds a palette background.
                check(unsafe { sys::ghostty_cell_get(raw, sys::GHOSTTY_CELL_DATA_COLOR_PALETTE, &mut index as *mut u8 as *mut c_void) }, "palette");
                cell.bg = Color::Indexed(index);
            }
            sys::GHOSTTY_CELL_CONTENT_BG_COLOR_RGB => {
                let mut rgb = sys::GhosttyColorRgb::default();
                // SAFETY: the tag says the cell holds an RGB background.
                check(unsafe { sys::ghostty_cell_get(raw, sys::GHOSTTY_CELL_DATA_COLOR_RGB, &mut rgb as *mut _ as *mut c_void) }, "rgb");
                cell.bg = Color::Spec(Rgb { r: rgb.r, g: rgb.g, b: rgb.b });
            }
            _ => {}
        }
        match wide {
            sys::GHOSTTY_CELL_WIDE_WIDE => cell.flags.insert(Flags::WIDE_CHAR),
            sys::GHOSTTY_CELL_WIDE_SPACER_TAIL => cell.flags.insert(Flags::WIDE_CHAR_SPACER),
            sys::GHOSTTY_CELL_WIDE_SPACER_HEAD => cell.flags.insert(Flags::LEADING_WIDE_CHAR_SPACER),
            _ => {}
        }
        cell
    }

    fn graphemes(&self, grid_ref: &sys::GhosttyGridRef) -> Vec<char> {
        let mut buffer = [0u32; 16];
        let mut written = 0usize;
        // SAFETY: `buffer` holds `buffer.len()` codepoints; on OUT_OF_SPACE the heap buffer is sized to `written`.
        let mut result = unsafe { sys::ghostty_grid_ref_graphemes(grid_ref, buffer.as_mut_ptr(), buffer.len(), &mut written) };
        let mut heap = Vec::new();
        if result == sys::GHOSTTY_OUT_OF_SPACE {
            heap = vec![0u32; written];
            // SAFETY: as above, with the heap buffer of `written` codepoints.
            result = unsafe { sys::ghostty_grid_ref_graphemes(grid_ref, heap.as_mut_ptr(), heap.len(), &mut written) };
        }
        check(result, "ghostty_grid_ref_graphemes");
        let codepoints = if heap.is_empty() { &buffer[..written] } else { &heap[..written] };
        codepoints.iter().filter_map(|&codepoint| char::from_u32(codepoint)).collect()
    }

    /// A ref that follows `point`'s cell as output scrolls it up; `None` once the scrollback drops the cell.
    fn track(&self, point: Point) -> TrackedPoint {
        let mut tracked = ptr::null_mut();
        // SAFETY: `raw` is a live terminal; the ref is freed by `TrackedPoint`'s drop before the terminal's.
        check(unsafe { sys::ghostty_terminal_grid_ref_track(self.raw, self.screen_point(point), &mut tracked) }, "ghostty_terminal_grid_ref_track");
        TrackedPoint(tracked)
    }

    fn tracked_point(&self, tracked: &TrackedPoint) -> Option<Point> {
        let mut coordinate = sys::GhosttyPointCoordinate::default();
        // SAFETY: the ref belongs to this terminal, which is live.
        let found = unsafe { sys::ghostty_tracked_grid_ref_has_value(tracked.0) && sys::ghostty_tracked_grid_ref_point(tracked.0, sys::GHOSTTY_POINT_TAG_SCREEN, &mut coordinate) == sys::GHOSTTY_SUCCESS };
        let line = coordinate.y as i64 - self.scrollback_rows() as i64;
        (found && line >= -(self.history_size() as i64)).then(|| Point::new(Line(line as i32), Column(coordinate.x as usize)))
    }

    pub fn title(&self) -> String {
        let mut title = sys::GhosttyString { ptr: ptr::null(), len: 0 };
        self.get(sys::GHOSTTY_TERMINAL_DATA_TITLE, &mut title);
        borrowed_string(title)
    }
}

struct TrackedPoint(sys::GhosttyTrackedGridRef);

impl Drop for TrackedPoint {
    fn drop(&mut self) {
        // SAFETY: created by `ghostty_terminal_grid_ref_track` and freed once; `Term` drops its selection first.
        unsafe { sys::ghostty_tracked_grid_ref_free(self.0) };
    }
}

fn borrowed_string(string: sys::GhosttyString) -> String {
    if string.ptr.is_null() || string.len == 0 {
        return String::new();
    }
    // SAFETY: the library returned `len` bytes at `ptr`, valid until the terminal changes; they are copied now.
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(string.ptr, string.len) }).into_owned()
}

fn style_color(color: &sys::GhosttyStyleColor) -> Option<Color> {
    // SAFETY: the tag names the union field the library wrote.
    match color.tag as sys::GhosttyStyleColorTag {
        sys::GHOSTTY_STYLE_COLOR_PALETTE => Some(Color::Indexed(unsafe { color.value.palette })),
        sys::GHOSTTY_STYLE_COLOR_RGB => {
            let rgb = unsafe { color.value.rgb };
            Some(Color::Spec(Rgb { r: rgb.r, g: rgb.g, b: rgb.b }))
        }
        _ => None,
    }
}

fn apply_style(cell: &mut Cell, style: &sys::GhosttyStyle) {
    cell.fg = style_color(&style.fg_color).unwrap_or(Color::Foreground);
    cell.bg = style_color(&style.bg_color).unwrap_or(Color::Background);
    cell.underline_color = style_color(&style.underline_color);
    let attributes = [(0, Flags::BOLD), (1, Flags::ITALIC), (2, Flags::DIM), (4, Flags::INVERSE), (5, Flags::HIDDEN), (6, Flags::STRIKEOUT)];
    for (bit, flag) in attributes {
        if style.flags & (1 << bit) != 0 {
            cell.flags.insert(flag);
        }
    }
    let underline = match (style.flags >> 8) & 0x7 {
        1 => Flags::UNDERLINE,
        2 => Flags::DOUBLE_UNDERLINE,
        3 => Flags::UNDERCURL,
        4 => Flags::DOTTED_UNDERLINE,
        5 => Flags::DASHED_UNDERLINE,
        _ => Flags::empty(),
    };
    cell.flags.insert(underline);
}

/// # Safety
/// Ghostty calls it with the userdata `install_callbacks` set, a live `Callbacks`, and `len` bytes at `data`.
unsafe extern "C" fn write_pty(_: sys::GhosttyTerminal, userdata: *mut c_void, data: *const u8, len: usize) {
    let callbacks = unsafe { &mut *(userdata as *mut Callbacks) };
    callbacks.effects.pty_write.extend_from_slice(unsafe { std::slice::from_raw_parts(data, len) });
}

/// # Safety
/// As `write_pty`.
unsafe extern "C" fn bell(_: sys::GhosttyTerminal, userdata: *mut c_void) {
    unsafe { &mut *(userdata as *mut Callbacks) }.effects.bell = true;
}

/// # Safety
/// As `write_pty`; the terminal is live and not being written to from Rust.
unsafe extern "C" fn title_changed(terminal: sys::GhosttyTerminal, userdata: *mut c_void) {
    let mut title = sys::GhosttyString { ptr: ptr::null(), len: 0 };
    if unsafe { sys::ghostty_terminal_get(terminal, sys::GHOSTTY_TERMINAL_DATA_TITLE, &mut title as *mut _ as *mut c_void) } == sys::GHOSTTY_SUCCESS {
        unsafe { &mut *(userdata as *mut Callbacks) }.effects.title = Some(borrowed_string(title));
    }
}

/// # Safety
/// As `write_pty`, with `out` valid for one write.
unsafe extern "C" fn size(_: sys::GhosttyTerminal, userdata: *mut c_void, out: *mut sys::GhosttySizeReportSize) -> bool {
    unsafe { *out = (*(userdata as *mut Callbacks)).size };
    true
}

/// xterm.js `CSI c` (`?1;2c`) and `CSI > c` (`>0;276;0c`).
///
/// # Safety
/// `out` is valid for one write.
unsafe extern "C" fn device_attributes(_: sys::GhosttyTerminal, _: *mut c_void, out: *mut sys::GhosttyDeviceAttributes) -> bool {
    let mut attributes = sys::GhosttyDeviceAttributes::default();
    attributes.primary.conformance_level = 1;
    attributes.primary.features[0] = 2;
    attributes.primary.num_features = 1;
    attributes.secondary = sys::GhosttyDeviceAttributesSecondary { device_type: 0, firmware_version: 276, rom_cartridge: 0 };
    unsafe { *out = attributes };
    true
}

/// # Safety
/// Returns a pointer to a static string, which Ghostty copies.
unsafe extern "C" fn xtversion(_: sys::GhosttyTerminal, _: *mut c_void) -> sys::GhosttyString {
    sys::GhosttyString { ptr: XTVERSION.as_ptr(), len: XTVERSION.len() }
}

#[cfg(test)]
mod tests;
