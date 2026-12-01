//! markdownRenderer.ts and editorMarkdownCodeBlockRenderer.ts from the parsed blocks: paragraphs, headings and
//! lists in the UI font, code blocks tokenized in the editor font, links that open or run their command.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{AnyElement, BorderStyle, Bounds, Context, Div, FontStyle, FontWeight, InteractiveElement, InteractiveText, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, Point, Rgba, StrikethroughStyle, Styled, StyledText, TextLayout, TextRun, Window, canvas, div, point, px};
use serde_json::Value;

use super::Workbench;
use crate::markdown::{Block, Inline};

const UI_FONT: &str = ".SystemUIFont";
const EDITOR_FONT: &str = "Menlo";
const EDITOR_FONT_SIZE: f32 = 12.;

/// The fonts and colors one rendering of markdown uses: the hover's contents, or another widget's.
#[derive(Clone, Copy)]
pub(super) struct MarkdownStyle {
    pub font_size: f32,
    pub line_height: f32,
    pub foreground: Rgba,
    /// `MarkdownRenderOptions.actionHandler`: what a link click does in place of `open_markdown_link`.
    pub action_handler: Option<fn(&mut Workbench, &str, &mut Window, &mut Context<Workbench>)>,
    /// A `code` span's color, the text's when none.
    pub code_foreground: Option<Rgba>,
    /// A `code` span's background: `textCodeBlock.background` only in hovers, suggest details and parameter hints
    /// (hover.css, suggest.css, parameterHints.css).
    pub code_background: Option<Rgba>,
    /// `userSelect: text`: the text takes the window's one `MarkdownSelection`.
    pub selectable: bool,
}

/// The text selection of the selectable markdown, one per window as the browser's: its texts in document order as
/// last drawn, and the selection's anchor and head as (text, byte offset).
#[derive(Default)]
pub(super) struct MarkdownSelection {
    texts: RefCell<Vec<SelectableText>>,
    anchor: (usize, usize),
    head: (usize, usize),
    selecting: bool,
}

struct SelectableText {
    layout: TextLayout,
    text: String,
    /// Its bounds as last drawn; none for a text not drawn yet.
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// What a copy puts between it and the text before it, as Chrome's selection `toString`: nothing inside a
    /// paragraph drawn word by word, `\n` between a code block's lines, `\n\n` between blocks.
    /// shortcut: list items take `\n\n` where Chrome's tight `li` gives `\n`, refine when a list message needs it.
    separator: &'static str,
}
impl Workbench {
    /// The blocks stacked with `p, .code, ul` 8px apart (hoverWidget.css `margin: 8px 0`, none at the ends); a code
    /// block without a language takes `model_language` (`editor.getModel().getLanguageId()`).
    pub(super) fn markdown_blocks(&self, id: &str, blocks: &[Block], style: MarkdownStyle, model_language: &str, cx: &mut Context<Self>) -> Div {
        let mut column = div().flex().flex_col().gap(px(8.));
        for (index, block) in blocks.iter().enumerate() {
            column = column.child(self.markdown_block(&format!("{id}-{index}"), block, style, model_language, cx));
        }
        column
    }

    fn markdown_block(&self, id: &str, block: &Block, style: MarkdownStyle, model_language: &str, cx: &mut Context<Self>) -> Div {
        match block {
            Block::Paragraph(inline) => div().line_height(px(style.line_height)).child(self.markdown_inline(id, inline, style, cx)),
            // hoverWidget.css: headings at line-height 1.1, the browser's h1-h6 sizes.
            Block::Heading(level, inline) => {
                let scale = [2., 1.5, 1.17, 1., 0.83, 0.67][(*level as usize).clamp(1, 6) - 1];
                let size = style.font_size * scale;
                div().text_size(px(size)).line_height(px(size * 1.1)).font_weight(FontWeight::BOLD).child(self.markdown_inline(id, inline, MarkdownStyle { font_size: size, line_height: size * 1.1, ..style }, cx))
            }
            Block::Code { language, text } => self.markdown_code(language, text, model_language, style.selectable),
            Block::List { start, items } => {
                let mut list = div().flex().flex_col().pl(px(20.));
                for (index, item) in items.iter().enumerate() {
                    let marker = match start {
                        Some(first) => format!("{}.", first + index as u64),
                        None => "\u{2022}".to_owned(),
                    };
                    let item = self.markdown_blocks(&format!("{id}-{index}"), item, style, model_language, cx).flex_1().gap(px(0.));
                    list = list.child(div().flex().child(div().absolute().ml(px(-20.)).w(px(16.)).flex().justify_end().child(marker)).child(item));
                }
                list
            }
            Block::Quote(blocks) => self.markdown_blocks(id, blocks, style, model_language, cx).pl(px(10.)).border_l(px(5.)),
            // hoverWidget.css `hr`: 1px at half the hover border's alpha across the padding; its 4px top margin
            // collapses into the block margin above, its -4px bottom one leaves 4px below.
            Block::Rule => {
                let mut color = self.color("editorHoverWidget.border");
                color.a *= 0.5;
                div().mb(px(-4.)).mx(px(-8.)).h(px(1.)).bg(color)
            }
        }
    }

    /// `tokenizeToString` of the code in the language its alias names, else the model's, in the editor's font
    /// (`applyFontInfo`).
    fn markdown_code(&self, language: &str, text: &str, model_language: &str, selectable: bool) -> Div {
        let language = match language {
            "" => model_language.to_owned(),
            alias => self.language_by_name(alias).unwrap_or_else(|| "plaintext".to_owned()),
        };
        let tokens = crate::syntax::Tokenization::new(self.languages.grammars.grammar(&language));
        let lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
        let line_height = crate::editor::LINE_HEIGHT;
        let mut code = div().flex().flex_col().font_family(EDITOR_FONT).text_size(px(EDITOR_FONT_SIZE)).line_height(px(line_height));
        for index in 0..lines.len() {
            let separator = if index == 0 { "\n\n" } else { "\n" };
            let runs = tokens.token_styles(&self.theme, &lines, index, 4);
            let content = crate::editor::expand_tabs(&lines[index], 4);
            let line = StyledText::new(content.clone()).with_highlights(runs);
            let selection = selectable.then(|| self.selectable_text(line.layout(), &content, separator));
            code = code.child(div().relative().min_h(px(line_height)).children(selection).child(line));
        }
        div().child(code)
    }

    /// `getLanguageIdByLanguageName`: an id or a language name, ignoring case.
    fn language_by_name(&self, alias: &str) -> Option<String> {
        let alias = alias.to_lowercase();
        if self.languages.is_registered(&alias) {
            return Some(alias);
        }
        self.languages.sorted_names().into_iter().find(|(name, _)| name.to_lowercase() == alias).map(|(_, id)| id.to_owned())
    }

    /// A paragraph's text with its `$(icon)`s (`supportThemeIcons`) drawn as 16px codicons; the text goes word by word
    /// so the row wraps between words as the browser's inline flow does.
    pub(super) fn markdown_inline(&self, id: &str, inline: &Inline, style: MarkdownStyle, cx: &mut Context<Self>) -> gpui::AnyElement {
        if inline.icons.is_empty() {
            return self.markdown_text(id, inline, style, false, cx).into_any_element();
        }
        let mut row = div().flex().flex_wrap().items_center();
        let mut icons = inline.icons.iter().peekable();
        let mut start = 0;
        for (index, char) in inline.text.char_indices() {
            let icon_here = icons.peek().is_some_and(|(at, _)| *at == index);
            if icon_here && index > start {
                row = row.child(self.markdown_text(&format!("{id}-{start}"), &inline_slice(inline, start..index), style, start > 0, cx));
                start = index;
            }
            while let Some((_, icon)) = icons.next_if(|(at, _)| *at == index) {
                row = row.child(self.icon(icon, 16., 16., style.foreground));
            }
            if char == ' ' {
                row = row.child(self.markdown_text(&format!("{id}-{start}"), &inline_slice(inline, start..index + 1), style, start > 0, cx));
                start = index + 1;
            }
        }
        if inline.text.len() > start {
            row = row.child(self.markdown_text(&format!("{id}-{start}"), &inline_slice(inline, start..inline.text.len()), style, start > 0, cx));
        }
        for (_, icon) in icons {
            row = row.child(self.icon(icon, 16., 16., style.foreground));
        }
        row.into_any_element()
    }

    /// A paragraph's runs: bold, italic, strikethrough, `code` in the editor font with the style's code colors,
    /// links in `textLink.foreground` that open on click, a focused one in a 1px `focusBorder` outline.
    /// `joined`: the text goes on in the row of the one before it.
    fn markdown_text(&self, id: &str, inline: &Inline, style: MarkdownStyle, joined: bool, cx: &mut Context<Self>) -> AnyElement {
        let link_color = self.color("textLink.foreground");
        let mut runs = Vec::new();
        let mut links = Vec::new();
        let mut offset = 0;
        let run = |len: usize, span: Option<&crate::markdown::Span>| {
            let mut font = gpui::font(UI_FONT);
            let mut run = TextRun { len, font: font.clone(), color: style.foreground.into(), background_color: None, underline: None, strikethrough: None };
            let Some(span) = span else { return run };
            if span.code {
                font = gpui::font(EDITOR_FONT);
                if let Some(color) = style.code_foreground {
                    run.color = color.into();
                }
                run.background_color = style.code_background.map(Into::into);
            }
            if span.bold {
                font.weight = FontWeight::BOLD;
            }
            if span.italic {
                font.style = FontStyle::Italic;
            }
            if span.strike {
                run.strikethrough = Some(StrikethroughStyle { thickness: px(1.), color: None });
            }
            if span.link.is_some() {
                run.color = link_color.into();
            }
            run.font = font;
            run
        };
        for span in &inline.spans {
            if span.range.start > offset {
                runs.push(run(span.range.start - offset, None));
            }
            runs.push(run(span.range.len(), Some(span)));
            if let Some(link) = &span.link {
                links.push((span.range.clone(), link.clone()));
            }
            offset = span.range.end;
        }
        if inline.text.len() > offset {
            runs.push(run(inline.text.len() - offset, None));
        }
        let ranges: Vec<_> = links.iter().map(|(range, _)| range.clone()).collect();
        let targets: Vec<String> = links.into_iter().map(|(_, target)| target).collect();
        let text = StyledText::new(inline.text.clone()).with_runs(runs);
        let layout = text.layout().clone();
        let selection = style.selectable.then(|| self.selectable_text(&layout, &inline.text, if joined { "" } else { "\n\n" }));
        let workbench = cx.entity().downgrade();
        let open = style.action_handler.unwrap_or(Workbench::open_markdown_link);
        let text = InteractiveText::new(id.to_owned(), text).on_click(ranges, move |index, window, cx| {
            let target = targets[index].clone();
            let _ = workbench.update(cx, |workbench, cx| open(workbench, &target, window, cx));
        });
        let focused: Vec<_> = inline.spans.iter().filter(|span| span.focused).map(|span| span.range.clone()).collect();
        if focused.is_empty() && selection.is_none() {
            return text.into_any_element();
        }
        // `.monaco-hover a:focus`: the outline goes around each row the link wraps to, inside its box.
        let focus_border = self.color("focusBorder");
        let outline = (!focused.is_empty()).then(|| canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                for range in &focused {
                    for bounds in text_rows(&layout, range.clone()) {
                        window.paint_quad(gpui::outline(bounds, focus_border, BorderStyle::Solid));
                    }
                }
            },
        )
        .absolute()
        .inset_0());
        div().relative().children(selection).child(text).children(outline).into_any_element()
    }

    /// `blocks` with `userSelect: text` (testResultsOutput.ts `MarkdownTestMessagePeek`): a press places the selection,
    /// two select the word and three the text, a drag or a shift press moves its head, a press elsewhere clears it.
    pub(super) fn selectable_markdown_blocks(&mut self, id: &str, blocks: &[Block], style: MarkdownStyle, cx: &mut Context<Self>) -> Div {
        self.markdown_selection.texts.get_mut().clear();
        let root = self.markdown_blocks(id, blocks, MarkdownStyle { selectable: true, ..style }, "", cx);
        let workbench = cx.entity();
        let selecting = self.markdown_selection.selecting;
        // The drag goes on outside the text, as the browser's.
        let drag = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                if !selecting {
                    return;
                }
                let moved = workbench.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == gpui::DispatchPhase::Capture && event.pressed_button == Some(MouseButton::Left) {
                        moved.update(cx, |workbench, cx| workbench.move_markdown_selection(event.position, cx));
                    }
                });
                let released = workbench.clone();
                window.on_mouse_event(move |_: &gpui::MouseUpEvent, phase, _, cx| {
                    if phase == gpui::DispatchPhase::Capture {
                        released.update(cx, |workbench, _| workbench.markdown_selection.selecting = false);
                    }
                });
            },
        )
        .absolute()
        .size_0();
        let selector = id.to_owned();
        root.child(drag)
            .debug_selector(move || selector.clone())
            .on_mouse_down(MouseButton::Left, cx.listener(|workbench, event: &MouseDownEvent, window, cx| {
                // A press on text that cannot be focused takes the focus from the editor, so Copy copies the text.
                window.blur(cx);
                workbench.press_markdown_selection(event.position, event.click_count, event.modifiers.shift, cx);
            }))
            .on_mouse_down_out(cx.listener(|workbench, _: &MouseDownEvent, _, cx| {
                let selection = &mut workbench.markdown_selection;
                if selection.anchor != selection.head {
                    selection.anchor = selection.head;
                    cx.notify();
                }
            }))
    }

    fn press_markdown_selection(&mut self, position: Point<Pixels>, click_count: usize, shift: bool, cx: &mut Context<Self>) {
        let Some(at) = self.markdown_selection_at(position) else { return };
        let texts = self.markdown_selection.texts.borrow();
        let text = &texts[at.0].text;
        let (anchor, head) = match click_count {
            1 if shift => (self.markdown_selection.anchor, at),
            1 => (at, at),
            2 => {
                let word = word_at(text, at.1);
                ((at.0, word.start), (at.0, word.end))
            }
            _ => ((at.0, 0), (at.0, text.len())),
        };
        drop(texts);
        let selection = &mut self.markdown_selection;
        (selection.anchor, selection.head, selection.selecting) = (anchor, head, true);
        cx.notify();
    }

    fn move_markdown_selection(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(at) = self.markdown_selection_at(position).filter(|at| *at != self.markdown_selection.head) else { return };
        self.markdown_selection.head = at;
        cx.notify();
    }

    /// The text and the character boundary at `position`: the drawn text nearest to it, vertically first.
    fn markdown_selection_at(&self, position: Point<Pixels>) -> Option<(usize, usize)> {
        let texts = self.markdown_selection.texts.borrow();
        let distance = |bounds: Bounds<Pixels>| {
            let away = |low: Pixels, high: Pixels, at: Pixels| (low - at).max(at - high).max(px(0.));
            (away(bounds.top(), bounds.bottom(), position.y), away(bounds.left(), bounds.right(), position.x))
        };
        let mut nearest: Option<(usize, (Pixels, Pixels))> = None;
        for (index, text) in texts.iter().enumerate() {
            let Some(bounds) = text.bounds.get() else { continue };
            if nearest.is_none_or(|(_, best)| distance(bounds) < best) {
                nearest = Some((index, distance(bounds)));
            }
        }
        let (index, _) = nearest?;
        Some((index, closest_index(&texts[index].layout, position)))
    }

    /// The selected text: the texts of a paragraph drawn word by word run on, blocks go on a new line.
    pub(super) fn markdown_selected_text(&self) -> String {
        let (start, end) = self.markdown_selection.ordered();
        let mut selected = String::new();
        for (index, text) in self.markdown_selection.texts.borrow().iter().enumerate().take(end.0 + 1).skip(start.0) {
            let from = if index == start.0 { start.1 } else { 0 };
            let to = if index == end.0 { end.1 } else { text.text.len() };
            if index > start.0 {
                selected.push_str(text.separator);
            }
            selected.push_str(&text.text[from..to]);
        }
        selected
    }

    /// Takes `layout` into the selection as its next text, and paints the selection's part of it behind it in
    /// `selection.background`, else Chrome's `::selection` default as measured with the blue accent: #B0D4FB light, #567BA1 dark.
    fn selectable_text(&self, layout: &TextLayout, text: &str, separator: &'static str) -> gpui::Canvas<()> {
        let bounds = Rc::new(Cell::new(None));
        let mut texts = self.markdown_selection.texts.borrow_mut();
        let index = texts.len();
        texts.push(SelectableText { layout: layout.clone(), text: text.to_owned(), bounds: bounds.clone(), separator });
        let (start, end) = self.markdown_selection.ordered();
        let color = match self.theme.color("selection.background") {
            Some(_) => self.color("selection.background"),
            None if self.theme.kind.is_light() => gpui::rgb(0xb0d4fb).into(),
            None => gpui::rgb(0x567ba1).into(),
        };
        let layout = layout.clone();
        canvas(
            move |drawn, _, _| bounds.set(Some(drawn)),
            move |_, _, window, _| {
                if index < start.0 || index > end.0 {
                    return;
                }
                let from = if index == start.0 { start.1 } else { 0 };
                let to = if index == end.0 { end.1 } else { layout.len() };
                for row in text_rows(&layout, from..to) {
                    window.paint_quad(gpui::fill(row, color));
                }
            },
        )
        .absolute()
        .inset_0()
    }

    /// `openerService.open` of a rendered link: `command:` runs the command with the JSON arguments of its query,
    /// `file:` opens the file, anything else goes to the system.
    pub(super) fn open_markdown_link(&mut self, target: &str, window: &mut gpui::Window, cx: &mut Context<Self>) {
        if let Some(command) = target.strip_prefix("command:") {
            let (id, query) = command.split_once('?').unwrap_or((command, ""));
            let args = match crate::editor_history::percent_decode(query).and_then(|json| serde_json::from_str::<Value>(&json).ok()) {
                Some(Value::Array(args)) => args,
                Some(arg) => vec![arg],
                None => Vec::new(),
            };
            self.execute_command(id, args, window, cx);
            return;
        }
        if target.starts_with("file:")
            && let Some(path) = crate::editor_history::file_path(target)
        {
            self.open_file(path, true, window, cx);
            return;
        }
        cx.open_url(target);
    }
}

/// The box of `range` on each row of the laid out text. `position_for_index` puts a wrap boundary at the end of the
/// row before it, so a row ends where the next index moves down.
fn text_rows(layout: &TextLayout, range: std::ops::Range<usize>) -> Vec<Bounds<Pixels>> {
    let line_height = layout.line_height();
    let left = layout.bounds().origin.x;
    let text = layout.text();
    let indices = text[range.clone()].char_indices().map(|(index, _)| range.start + index).chain([range.end]);
    let mut rows = Vec::new();
    let mut row: Option<(gpui::Point<Pixels>, Pixels)> = None;
    for index in indices {
        let Some(position) = layout.position_for_index(index) else { continue };
        row = match row {
            Some((start, _)) if start.y == position.y => Some((start, position.x)),
            Some((start, right)) => {
                rows.push(Bounds::from_corners(start, point(right, start.y + line_height)));
                Some((point(left, position.y), position.x))
            }
            None => Some((position, position.x)),
        };
    }
    rows.extend(row.map(|(start, right)| Bounds::from_corners(start, point(right, start.y + line_height))));
    rows.retain(|bounds| bounds.size.width > px(0.));
    rows
}

impl MarkdownSelection {
    /// The selection's start and end, the anchor or the head first.
    fn ordered(&self) -> ((usize, usize), (usize, usize)) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }
}

/// The character boundary of the drawn text nearest to `position`: on its row, or the row it is level with.
fn closest_index(layout: &TextLayout, position: Point<Pixels>) -> usize {
    let line_height = layout.line_height();
    let mut origin = layout.bounds().origin;
    let mut start = 0;
    for line in layout.line_layouts() {
        let bottom = origin.y + line.size(line_height).height;
        if position.y < bottom {
            let within = point(position.x - origin.x, (position.y - origin.y).max(px(0.)));
            return start + line.closest_index_for_position(within, line_height).unwrap_or_else(|index| index);
        }
        origin.y = bottom;
        start += line.len() + 1;
    }
    layout.len()
}

/// The word around the boundary `at` for a double click: a run of letters, digits and `_`, else the character there.
fn word_at(text: &str, at: usize) -> std::ops::Range<usize> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let Some(here) = text[at..].chars().next().or_else(|| text[..at].chars().next_back()) else { return at..at };
    if !is_word(here) {
        let start = if at == text.len() { at - here.len_utf8() } else { at };
        return start..start + here.len_utf8();
    }
    let start = text[..at].char_indices().rev().take_while(|(_, c)| is_word(*c)).last().map_or(at, |(index, _)| index);
    let end = text[at..].char_indices().find(|(_, c)| !is_word(*c)).map_or(text.len(), |(index, _)| at + index);
    start..end
}

/// The text and spans of `inline` within `range`, shifted to start at 0.
fn inline_slice(inline: &Inline, range: std::ops::Range<usize>) -> Inline {
    let mut spans = Vec::new();
    for span in &inline.spans {
        let start = span.range.start.max(range.start);
        let end = span.range.end.min(range.end);
        if start < end {
            spans.push(crate::markdown::Span { range: start - range.start..end - range.start, ..span.clone() });
        }
    }
    Inline { text: inline.text[range].to_owned(), spans, icons: Vec::new() }
}
