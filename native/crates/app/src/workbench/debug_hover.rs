//! debugHover.ts and the hover handling of debugEditorContribution.ts: while a session is stopped, the value of the
//! expression under the mouse in the focused frame's file takes the place of the editor hover; Alt switches back.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::LazyLock;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, AsyncWindowContext, Bounds, BoxShadow, ClickEvent, Context, Div, Modifiers, MouseDownEvent, MouseMoveEvent, Point, Size, Task, WeakEntity, Window,
    canvas, deferred, div, point, prelude::*, px, rgba,
};
use regex::Regex;
use serde_json::json;

use super::Workbench;
use super::content_hover::{Anchor, HoverSource, MouseTarget, anchor_at};
use super::debug_service::{answer, on_workbench};
use crate::debug::session::{State, Variable};
use crate::editor::{LINE_HEIGHT, OpenEditor, Position, utf16_column};
use crate::language_features::Candidate;

#[cfg(test)]
mod tests;

const REGISTER: &str = "$registerEvaluatableExpressionProvider";
const EDITOR_FONT: &str = "Menlo";
const EDITOR_FONT_SIZE: f32 = 12.;
/// debugHover.ts `DebugHoverDelegate.getHeight`.
const ROW_HEIGHT: f32 = 18.;
const INDENT: f32 = 8.;
/// contentWidgets.ts: a widget keeps 22px from the page's top and bottom.
const PAGE_PADDING: f32 = 22.;

#[derive(Default)]
pub(super) struct DebugHover {
    /// `hoverPosition`: the empty anchor under the mouse and the mouse there.
    position: Option<(Anchor, Point<f32>)>,
    /// `showHoverScheduler`.
    scheduled: Option<Task<()>>,
    /// `showCancellationSource`: the show in flight; dropping it cancels it.
    showing: Option<Task<()>>,
    /// DebugHoverComputer `_current`: the expression's range last computed.
    current: Option<Anchor>,
    pub(super) shown: Option<ShownValue>,
    /// `defaultHoverLockout`: the editor hover is off while set.
    pub(super) lockout: bool,
    alt_pressed: bool,
    pub(super) widget_bounds: Rc<Cell<Option<Bounds<f32>>>>,
    /// The tree's expanded rows by their path; `setInput` starts each value collapsed.
    expanded: HashSet<String>,
    focus_on_show: bool,
    /// Restarts the fade-in of each new value.
    shows: usize,
}

pub(super) struct ShownValue {
    pub range: Anchor,
    pub session_id: String,
    pub value: Variable,
    /// `safeTriangle`'s origin: the mouse that showed it.
    origin: Option<Point<f32>>,
    /// `positionPreference` after `afterRender`: where the editor placed the widget, kept while it shows (#109226).
    above: Cell<Option<bool>>,
    /// The editor's scroll when shown: `onDidScrollChange` hides it.
    scroll: (f32, f32),
}

#[derive(Debug, PartialEq)]
enum ShowResult {
    Shown,
    NotChanged,
    NotAvailable,
}

impl Workbench {
    /// `onEditorMouseMove`: over the text the hover shows for the position after `hoverDelay`, the editor hover off
    /// meanwhile; over the widget (or on the way to it) a sticky or complex hover stays; elsewhere it hides.
    pub(super) fn debug_hover_mouse_moved(&mut self, target: MouseTarget, mouse: Point<gpui::Pixels>, modifiers: Modifiers, pressed: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.debug.state() != State::Stopped {
            return;
        }
        let mouse = mouse.map(f32::from);
        let in_triangle = self.in_debug_hover_safe_triangle(mouse);
        if matches!(target, MouseTarget::Widget) || in_triangle {
            let sticky = self.editors.active().is_none_or(|editor| self.hover_settings(editor).sticky);
            let complex = self.debug_hover.shown.as_ref().is_some_and(|shown| shown.value.has_children());
            if sticky || complex || modifiers.platform {
                return;
            }
        }
        let text_position = match target {
            MouseTarget::Text { line, visible } => self.editors.active().and_then(|editor| hover_position(editor, line, visible)),
            MouseTarget::Widget | MouseTarget::Other => None,
        };
        let Some(position) = text_position else {
            // #64620: a press usually means a selection, which should not close the hover.
            if !pressed {
                self.hide_debug_hover_widget(window, cx);
            }
            return;
        };
        if self.debug_hover.position.is_some_and(|(shown, _)| shown == position) || in_triangle {
            return;
        }
        self.debug_hover.position = Some((position, mouse));
        self.prevent_default_editor_hover(cx);
        let delay = self.debug_hover_delay();
        self.debug_hover.scheduled = Some(cx.spawn_in(window, async move |workbench, cx| {
            cx.background_executor().timer(delay).await;
            let _ = workbench.update_in(cx, |workbench, window, cx| {
                workbench.debug_hover.scheduled = None;
                if let Some((position, mouse)) = workbench.debug_hover.position
                    && !workbench.debug_hover.alt_pressed
                {
                    workbench.show_debug_hover(position, false, Some(mouse), window, cx);
                }
            });
        }));
    }

    /// `onMouseLeave`: leaving the editor for anywhere but the widget hides it.
    pub(super) fn debug_hover_mouse_left(&mut self, mouse: Point<gpui::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let mouse = mouse.map(f32::from);
        if self.debug_hover.shown.is_some() && self.debug_hover.widget_bounds.get().is_some_and(|bounds| bounds.contains(&mouse)) {
            return;
        }
        self.hide_debug_hover_widget(window, cx);
    }

    /// `onEditorMouseDown`: a press anywhere but on the widget hides it.
    pub(super) fn debug_hover_mouse_down(&mut self, mouse: Point<gpui::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.debug_hover_mouse_left(mouse, window, cx);
    }

    /// `onKeyDown`: any key of the editor hides it; Ctrl/Cmd and Alt alone send no key down.
    pub(super) fn debug_hover_key_down(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hide_debug_hover_widget(window, cx);
    }

    /// `applyDocumentListeners`' Alt listener, with the focused frame in the active editor's file: Alt swaps a shown
    /// debug hover for the editor hover, and its release turns the editor hover off again.
    pub(super) fn debug_hover_modifiers_changed(&mut self, modifiers: Modifiers, window: &mut Window, cx: &mut Context<Self>) {
        if modifiers.alt == self.debug_hover.alt_pressed {
            return;
        }
        if !modifiers.alt {
            self.debug_hover.alt_pressed = false;
            self.prevent_default_editor_hover(cx);
            return;
        }
        if !self.editors.active().is_some_and(|editor| self.focused_frame_in(editor.model_id)) {
            return;
        }
        self.debug_hover.alt_pressed = true;
        let was_visible = self.debug_hover.shown.is_some();
        self.hide_debug_hover(window, cx);
        self.debug_hover.lockout = false;
        if was_visible && let Some((position, _)) = self.debug_hover.position {
            self.show_editor_hover(position, false, cx);
        }
    }

    /// `ShowDebugHoverAction` (`editor.debug.action.showDebugHover`): the hover at the cursor, focused.
    pub(super) fn register_debug_hover_commands(&mut self) {
        self.commands.register("editor.debug.action.showDebugHover", |workbench, _, window, cx| {
            if workbench.debug.state() != State::Inactive
                && let Some(editor) = workbench.editors.active()
            {
                let head = editor.selection().head;
                let position = Anchor { model_id: editor.model_id, line: head.line, start: head.column, end: head.column };
                workbench.show_debug_hover(position, true, None, window, cx);
            }
            crate::commands::Outcome::done()
        });
    }

    /// The scroll of the hover's editor moved, it switched models, or the focused frame changed: `hideHoverWidget`.
    pub(super) fn follow_debug_hover_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = &self.debug_hover.shown else { return };
        let scroll = self.editors.active().filter(|editor| editor.model_id == shown.range.model_id).map(|editor| (editor.scroll.top, editor.scroll.left));
        // `onFocusStackFrame`: a frame in another file, or none, hides it.
        if scroll != Some(shown.scroll) || !self.focused_frame_in(shown.range.model_id) {
            self.hide_debug_hover_widget(window, cx);
        }
        if self.debug_hover.focus_on_show && self.debug_hover.shown.is_some() {
            self.debug_hover.focus_on_show = false;
            window.focus(&self.debug_hover_focus, cx);
        }
    }

    /// `hideHoverWidget`.
    pub(super) fn hide_debug_hover_widget(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hide_debug_hover(window, cx);
        self.debug_hover.scheduled = None;
        self.debug_hover.lockout = false;
    }

    /// `DebugHoverWidget.hide`: a focused widget gives the focus back to the editor.
    pub(super) fn hide_debug_hover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.debug_hover.showing = None;
        if self.debug_hover.shown.take().is_none() {
            return;
        }
        if self.debug_hover_focus.contains_focused(window, cx) {
            window.focus(&self.editor_focus, cx);
        }
        self.debug_hover.widget_bounds.set(None);
        self.debug_hover.expanded.clear();
        cx.notify();
    }

    /// `preventDefaultEditorHover`: the editor hover hides and stays off until the lockout clears.
    fn prevent_default_editor_hover(&mut self, cx: &mut Context<Self>) {
        let off = self.editors.active().is_some_and(|editor| self.hover_settings(editor).enabled == "off");
        if self.debug_hover.lockout || off {
            return;
        }
        self.hide_content_hover(cx);
        self.debug_hover.lockout = true;
    }

    /// `showEditorHover`: the lockout clears, else the editor hover would hide at the next mouse move (#193149).
    fn show_editor_hover(&mut self, position: Anchor, focus: bool, cx: &mut Context<Self>) {
        self.debug_hover.lockout = false;
        self.show_content_hover_at(Position::new(position.line, position.start), HoverSource::Mouse, focus, cx);
    }

    /// `hoverDelay`: `editor.hover.delay` times 2 at 300ms and less, down to times 1 at 900ms and more (#180621).
    fn debug_hover_delay(&self) -> Duration {
        let base = self.editors.active().map_or(300, |editor| self.hover_settings(editor).delay) as f64;
        let factor = (2. - (base - 300.) / 600.).clamp(1., 2.);
        Duration::from_millis((base * factor) as u64)
    }

    /// The focused frame's file is the editor's.
    fn focused_frame_in(&self, model_id: u32) -> bool {
        let (Some(frame), Some(editor)) = (self.debug.focused_frame(), self.editors.editor_by_id(model_id)) else { return false };
        let document = editor.document();
        document.scheme == "file" && frame.path() == Some(&*document.path.to_string_lossy())
    }

    /// `isInSafeTriangle`: the mouse is between where it showed the hover and the widget.
    fn in_debug_hover_safe_triangle(&self, mouse: Point<f32>) -> bool {
        let Some(origin) = self.debug_hover.shown.as_ref().and_then(|shown| shown.origin) else { return false };
        let Some(bounds) = self.debug_hover.widget_bounds.get() else { return false };
        in_safe_triangle(origin, bounds, mouse)
    }

    /// debugEditorContribution.ts `showHover`: the debug hover with the focused frame in the editor's file, else (or
    /// with nothing to show there) the editor hover.
    fn show_debug_hover(&mut self, position: Anchor, focus: bool, mouse: Option<Point<f32>>, window: &mut Window, cx: &mut Context<Self>) {
        self.prevent_default_editor_hover(cx);
        if !self.focused_frame_in(position.model_id) {
            self.show_editor_hover(position, focus, cx);
            return;
        }
        self.debug_hover.showing = Some(cx.spawn_in(window, async move |workbench, cx| {
            let result = show_at(&workbench, cx, position, focus, mouse).await;
            let _ = on_workbench(&workbench, cx, |workbench, window, cx| {
                if result == ShowResult::NotAvailable {
                    workbench.hide_debug_hover(window, cx);
                    workbench.show_editor_hover(position, focus, cx);
                }
            });
        }));
    }

    /// `doShow`: the value, and the children of a complex one, with the range highlighted.
    fn set_debug_hover_value(&mut self, range: Anchor, session_id: String, value: Variable, focus: bool, mouse: Option<Point<f32>>, window: &mut Window, cx: &mut Context<Self>) {
        let scroll = self.editors.editor_by_id(range.model_id).map_or((0., 0.), |editor| (editor.scroll.top, editor.scroll.left));
        if value.has_children() {
            self.fetch_children(&session_id, value.variables_reference, window, cx);
        }
        self.debug_hover.expanded.clear();
        self.debug_hover.widget_bounds.set(None);
        self.debug_hover.shows += 1;
        self.debug_hover.shown = Some(ShownValue { range, session_id, value, origin: mouse, above: Cell::new(None), scroll });
        self.debug_hover.focus_on_show = focus;
        cx.notify();
    }

    /// The `hoverHighlight` decoration of the shown expression's range on model line `index`.
    pub(super) fn debug_hover_highlight(&self, editor: &OpenEditor, index: usize, char_width: f32) -> Option<Div> {
        let range = self.debug_hover.shown.as_ref().map(|shown| shown.range).filter(|range| range.model_id == editor.model_id && range.line == index)?;
        let (left, right) = editor.line_layout(index).range(range.start, range.end);
        Some(div().absolute().top_0().h_full().left(px(left * char_width)).w(px((right - left) * char_width)).bg(self.color("editor.hoverHighlightBackground")))
    }

    /// `DebugHoverWidget` as a content widget at the range's start, above the line when it fits, else below.
    pub(super) fn debug_hover_widget(&self, editor: &OpenEditor, content_left: f32, char_width: f32, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let shown = self.debug_hover.shown.as_ref().filter(|shown| shown.range.model_id == editor.model_id)?;
        let range = shown.range;
        if range.line >= editor.document().lines.len() || editor.folding.is_hidden(range.line) {
            return None;
        }
        let view_line = editor.position_view_line(Position::new(range.line, range.start), false);
        let segment = editor.segment(view_line);
        // The measuring canvas fills the padding box: add the 1px border on each side.
        let measured = self.debug_hover.widget_bounds.get().map(|bounds| Size { width: bounds.size.width + 2., height: bounds.size.height + 2. });
        let size = measured.unwrap_or(Size { width: 0., height: 0. });
        let editor_bounds = self.text_area_bounds.get();
        let window_size = window.viewport_size().map(f32::from);
        let left = editor.segment_pixel_left(segment, range.start, char_width) - editor.scroll.left + content_left;
        let left = super::editor_message::horizontal_in_page(left, size.width, editor_bounds, window_size);
        let anchor_top = editor.line_top(view_line, self.editors.viewport) - editor.scroll.top;
        let fits_above = editor_bounds.origin.y + anchor_top - size.height >= PAGE_PADDING;
        let fits_below = editor_bounds.origin.y + anchor_top + LINE_HEIGHT + size.height <= window_size.height - PAGE_PADDING;
        let above = match shown.above.get() {
            Some(above) => above,
            None => fits_above || !fits_below,
        };
        if measured.is_some() {
            shown.above.set(Some(above));
        }
        // contentWidgets.ts `_layoutBoxInPage` with `fixedOverflowWidgets`: above stays 22px under the page's top.
        let top = match above {
            true => (anchor_top - size.height).max(PAGE_PADDING - editor_bounds.origin.y),
            false => anchor_top + LINE_HEIGHT,
        };
        let widget_bounds = self.debug_hover.widget_bounds.clone();
        let measure = canvas(
            move |bounds, window, _| {
                let bounds: Bounds<f32> = bounds.map(f32::from);
                if widget_bounds.get().map(|old| old.size) != Some(bounds.size) {
                    window.refresh();
                }
                widget_bounds.set(Some(bounds));
            },
            |_, _, _, _| (),
        )
        .absolute()
        .inset_0();
        let contents = match shown.value.has_children() {
            true => self.debug_hover_complex_value(shown, editor_bounds.size.height, cx),
            false => self.debug_hover_simple_value(&shown.value, editor_bounds.size.width),
        };
        let radius = super::content_hover_view::RADIUS;
        let widget = div()
            .id("debug-hover")
            .debug_selector(|| "debug-hover".into())
            .track_focus(&self.debug_hover_focus)
            .absolute()
            .left(px(left))
            .top(px(top))
            .border_1()
            .border_color(self.color("editorHoverWidget.border"))
            .rounded(px(radius))
            .bg(self.color("editorHoverWidget.background"))
            .text_color(self.foreground_or("editorHoverWidget.foreground"))
            .font_family(EDITOR_FONT)
            .text_size(px(EDITOR_FONT_SIZE))
            .cursor_default()
            .occlude()
            .when(measured.is_none(), |widget| widget.invisible())
            // --vscode-shadow-lg.
            .shadow(vec![BoxShadow { color: rgba(0x00000024).into(), offset: point(px(0.), px(0.)), blur_radius: px(12.), spread_radius: px(0.), inset: false }])
            .on_mouse_move(cx.listener(|workbench, event: &MouseMoveEvent, window, cx| {
                workbench.debug_hover_mouse_moved(MouseTarget::Widget, event.position, event.modifiers, event.pressed_button.is_some(), window, cx);
            }))
            .on_any_mouse_down(cx.listener(|_, _: &MouseDownEvent, _, cx| cx.stop_propagation()))
            // The widget is in the editor's DOM: leaving it for outside the editor is the editor's `onMouseLeave`.
            .on_hover(cx.listener(|workbench, hovered: &bool, window, cx| {
                if !*hovered && !workbench.text_area_bounds.get().contains(&window.mouse_position().map(f32::from)) {
                    workbench.debug_hover_mouse_left(window.mouse_position(), window, cx);
                }
            }))
            .child(measure)
            .child(contents)
            // workbench.css `[tabindex="0"]:focus` on a simple value's container; a complex value focuses the tree, no outline.
            .when(!shown.value.has_children() && self.debug_hover_focus.is_focused(window), |widget| widget.child(div().absolute().inset_0().rounded(px(radius - 1.)).border_1().border_color(self.color("focusBorder"))))
            .with_animation(("debug-hover-fade-in", self.debug_hover.shows), Animation::new(Duration::from_millis(150)), |widget, delta| widget.opacity(delta));
        Some(deferred(widget).with_priority(1).into_any_element())
    }

    /// `.value`: a value without children, colored by its kind.
    fn debug_hover_simple_value(&self, value: &Variable, max_width: f32) -> AnyElement {
        div()
            .id("debug-hover-value")
            .max_w(px(max_width))
            .max_h(px(500.))
            .overflow_y_scroll()
            .px(px(5.))
            .py(px(4.))
            .line_height(px(LINE_HEIGHT))
            .text_color(self.value_color(value))
            .child(value.value.clone())
            .into_any_element()
    }

    /// `.complex-value`: the value as the title, its children as a tree, and the Alt tip.
    fn debug_hover_complex_value(&self, shown: &ShownValue, editor_height: f32, cx: &mut Context<Self>) -> AnyElement {
        let mut rule = self.color("editorHoverWidget.foreground");
        (rule.r, rule.g, rule.b, rule.a) = (128. / 255., 128. / 255., 128. / 255., 0.35);
        let caption = |text: Div| text.h(px(ROW_HEIGHT)).pl(px(15.)).pr(px(2.)).text_size(px(11.)).line_height(px(ROW_HEIGHT)).overflow_hidden().whitespace_nowrap().text_ellipsis();
        let mut rows = Vec::new();
        self.debug_hover_rows(&shown.session_id, shown.value.variables_reference, "hover", 0, &mut rows, cx);
        // shortcut: the tree takes 400 to 550px and up to max(266, 55% of the editor) of height, without layoutTree's
        // cap that keeps an above hover off the hovered line; needs the tree's content size measured.
        let tree = div().id("debug-hover-tree").flex().flex_col().max_h(px(266f32.max(editor_height * 0.55))).overflow_y_scroll().cursor_pointer().children(rows);
        div()
            .min_w(px(400.))
            .max_w(px(550.))
            .flex()
            .flex_col()
            .child(caption(div()).border_b_1().border_color(rule).text_color(self.value_color(&shown.value)).child(shown.value.value.clone()))
            .child(tree)
            .child(caption(div()).border_t_1().border_color(rule).opacity(0.5).child("Hold Option key to switch to editor language hover"))
            .into_any_element()
    }

    /// The tree rows of a reference's children (`VariablesRenderer`), with the expanded ones' children under them.
    fn debug_hover_rows(&self, session: &str, reference: i64, parent: &str, depth: usize, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let Some(children) = self.debug.children.get(&(session.to_owned(), reference)) else { return };
        let foreground = self.foreground_or("icon.foreground");
        for variable in children {
            let key = format!("{parent}/{}", variable.name);
            let expandable = variable.has_children();
            let expanded = expandable && self.debug_hover.expanded.contains(&key);
            // tree.css `.monaco-tl-twistie`: 16px wide, `padding-right: 6px`, the chevron moved 3px right.
            let twistie = div().w(px(22.)).pl(px(3.)).pr(px(3.)).flex_none().when(expandable, |twistie| {
                twistie.child(self.icon(if expanded { "chevron-down" } else { "chevron-right" }, 16., 16., foreground))
            });
            let (row_key, session_id, child_reference) = (key.clone(), session.to_owned(), variable.variables_reference);
            // abstractTree.ts `TreeRenderer.DefaultIndent` (8px) plus `workbench.tree.indent` per level.
            let indent = 8. + INDENT * depth as f32;
            let mut row = div().id(gpui::SharedString::from(key.clone())).h(px(ROW_HEIGHT)).flex().items_center().pl(px(indent)).child(twistie).child(self.expression_label(variable));
            if expandable {
                row = row.on_click(cx.listener(move |workbench, _: &ClickEvent, window, cx| {
                    if !workbench.debug_hover.expanded.remove(&row_key) {
                        workbench.debug_hover.expanded.insert(row_key.clone());
                        workbench.fetch_children(&session_id, child_reference, window, cx);
                    }
                    cx.notify();
                }));
            }
            rows.push(row.into_any_element());
            if expanded {
                self.debug_hover_rows(session, variable.variables_reference, &key, depth + 1, rows, cx);
            }
        }
    }
}

/// `DebugHoverWidget.showAt`: the expression at `position`, unchanged when its range is the shown one, then its value.
async fn show_at(workbench: &WeakEntity<Workbench>, cx: &mut AsyncWindowContext, position: Anchor, focus: bool, mouse: Option<Point<f32>>) -> ShowResult {
    let Ok(Some(session_id)) = on_workbench(workbench, cx, |workbench, _, _| workbench.debug.focus.session.clone()) else { return ShowResult::NotAvailable };
    let Some((range, expression)) = evaluatable_expression_at(workbench, cx, position).await else { return ShowResult::NotAvailable };
    let Ok(unchanged) = on_workbench(workbench, cx, |workbench, _, _| {
        let unchanged = workbench.debug_hover.current == Some(range);
        workbench.debug_hover.current = Some(range);
        unchanged && workbench.debug_hover.shown.is_some()
    }) else {
        return ShowResult::NotAvailable;
    };
    if unchanged {
        return ShowResult::NotChanged;
    }
    let Some(value) = evaluate_hover(workbench, cx, &session_id, range, &expression).await else { return ShowResult::NotAvailable };
    let _ = on_workbench(workbench, cx, |workbench, window, cx| workbench.set_debug_hover_value(range, session_id, value, focus, mouse, window, cx));
    ShowResult::Shown
}

/// debugUtils.ts `getEvaluatableExpressionAtPosition`: the first `EvaluatableExpressionProvider` answer, its text
/// the range's when it names no expression; without providers, the expression around the position on its line.
async fn evaluatable_expression_at(workbench: &WeakEntity<Workbench>, cx: &mut AsyncWindowContext, position: Anchor) -> Option<(Anchor, String)> {
    let calls = on_workbench(workbench, cx, |workbench, _, _| {
        let editor = workbench.editors.editor_by_id(position.model_id)?;
        let document = editor.document();
        let uri = document.uri();
        let candidate = Candidate { uri: &uri, language: &document.language_id };
        let column = utf16_column(&document.lines[position.line], position.start) + 1;
        let at = json!({ "lineNumber": position.line + 1, "column": column });
        let handles: Vec<u64> = workbench.language_features.ordered(REGISTER, &candidate).iter().map(|registration| registration.handle).collect();
        Some(handles.into_iter().map(|handle| workbench.host.call_cancellable("ExtHostLanguageFeatures", "$provideEvaluatableExpression", vec![json!(handle), uri.clone(), at.clone()])).collect::<Vec<_>>())
    })
    .ok()??;
    if calls.is_empty() {
        let line = on_workbench(workbench, cx, |workbench, _, _| workbench.editors.editor_by_id(position.model_id).map(|editor| editor.document().lines[position.line].clone())).ok()??;
        let (start, end) = exact_expression_start_and_end(&line, position.start + 1, position.start + 1);
        let expression: String = line.chars().skip(start.max(1) - 1).take((end + 1).saturating_sub(start.max(1))).collect();
        if start == 0 || expression.is_empty() {
            return None;
        }
        let length = expression.chars().count();
        return Some((Anchor { start: start - 1, end: start - 1 + length, ..position }, expression));
    }
    let mut answers = Vec::new();
    for call in calls {
        answers.push(call.await);
    }
    let found = answers.into_iter().find_map(|answer| answer.ok()?.ok().filter(|value| value["range"].is_object()))?;
    on_workbench(workbench, cx, |workbench, _, _| {
        let editor = workbench.editors.editor_by_id(position.model_id)?;
        let (start, end) = super::host_requests::range(editor, &found["range"]);
        let expression = match found["expression"].as_str().filter(|expression| !expression.is_empty()) {
            Some(expression) => expression.to_owned(),
            None => editor.document().lines[position.line].chars().skip(start.column).take(end.column.saturating_sub(start.column)).collect(),
        };
        let end_column = if end.line == start.line { end.column } else { editor.document().lines[start.line].chars().count() };
        Some((Anchor { model_id: position.model_id, line: start.line, start: start.column, end: end_column }, expression))
    })
    .ok()?
}

/// DebugHoverComputer `evaluate`: with `supportsEvaluateForHovers` the `hover` evaluation at the range in the focused
/// frame, else the variable the dotted names reach in its scopes. `None` when it is not available.
async fn evaluate_hover(workbench: &WeakEntity<Workbench>, cx: &mut AsyncWindowContext, session_id: &str, range: Anchor, expression: &str) -> Option<Variable> {
    let (frame, for_hovers, column) = on_workbench(workbench, cx, |workbench, _, _| {
        let frame = workbench.debug.focused_frame()?.clone();
        let for_hovers = workbench.debug.session(session_id)?.capabilities["supportsEvaluateForHovers"] == true;
        let line = &workbench.editors.editor_by_id(range.model_id)?.document().lines[range.line];
        Some((frame, for_hovers, utf16_column(line, range.start) + 1))
    })
    .ok()??;
    if for_hovers {
        let arguments = json!({ "expression": expression, "frameId": frame.id, "context": "hover", "line": range.line + 1, "column": column, "source": frame.source });
        let reply = on_workbench(workbench, cx, |workbench, _, _| workbench.dap_request(session_id, "evaluate", arguments)).ok()?;
        let body = answer(reply).await.ok().filter(|body| !body.is_null())?;
        return Some(Variable { name: expression.to_owned(), ..Variable::from_dap(&body) });
    }
    let names: Vec<&str> = expression.split('.').map(str::trim).filter(|name| !name.is_empty()).collect();
    find_expression_in_frame(workbench, cx, session_id, frame.id, &names).await
}

/// debugHover.ts `findExpressionInStackFrame`: in each scope that is not expensive, the variable named by the first
/// name, then its child named by the next; shown only when every scope that has it has the same value.
async fn find_expression_in_frame(workbench: &WeakEntity<Workbench>, cx: &mut AsyncWindowContext, session_id: &str, frame_id: i64, names: &[&str]) -> Option<Variable> {
    let reply = on_workbench(workbench, cx, |workbench, _, _| workbench.dap_request(session_id, "scopes", json!({ "frameId": frame_id }))).ok()?;
    let scopes = answer(reply).await.ok()?;
    let mut found: Vec<Variable> = Vec::new();
    for scope in scopes["scopes"].as_array().into_iter().flatten().filter(|scope| scope["expensive"] != true) {
        let mut reference = scope["variablesReference"].as_i64().unwrap_or(0);
        let mut variable = None;
        for name in names {
            let reply = on_workbench(workbench, cx, |workbench, _, _| workbench.dap_request(session_id, "variables", json!({ "variablesReference": reference }))).ok()?;
            let body = answer(reply).await.unwrap_or_default();
            let children: Vec<Variable> = body["variables"].as_array().into_iter().flatten().map(Variable::from_dap).filter(|child| child.name == *name).collect();
            variable = match <[Variable; 1]>::try_from(children) {
                Ok([child]) => Some(child),
                Err(_) => None,
            };
            let Some(child) = &variable else { break };
            reference = child.variables_reference;
        }
        found.extend(variable);
    }
    let first = found.first()?;
    found.iter().all(|variable| variable.value == first.value).then(|| first.clone())
}

static EXPRESSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:[^()\[\]{}<>\s+\-/%~#^;=|,`!]|->)+").expect("a valid pattern"));
/// JavaScript's `\w` is ASCII.
static SUB_EXPRESSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:[0-9A-Za-z_]|\p{L})+").expect("a valid pattern"));

/// debugUtils.ts `getExactExpressionStartAndEnd`: the 1-based first and last column of the expression around
/// `loose_start..loose_end` (`a.b.c`, `a?.b`, `a->b`, `A::b`, `...a` as `a`), cut after the word under the end;
/// `(0, 0)` without one. Columns count chars where JavaScript counts UTF-16 units.
pub(super) fn exact_expression_start_and_end(line: &str, loose_start: usize, loose_end: usize) -> (usize, usize) {
    let chars = |bytes: &str| bytes.chars().count();
    let Some(found) = EXPRESSION.find_iter(line).find(|found| {
        let start = chars(&line[..found.start()]) + 1;
        start <= loose_start && start + chars(found.as_str()) >= loose_end
    }) else {
        return (0, 0);
    };
    let mut start = chars(&line[..found.start()]) + 1;
    let mut expression = found.as_str();
    if let Some(spread) = expression.strip_prefix("...").filter(|rest| !rest.is_empty()) {
        expression = spread;
        start += 3;
    }
    for sub in SUB_EXPRESSION.find_iter(expression) {
        if chars(&expression[..sub.end()]) + start >= loose_end {
            expression = &expression[..sub.end()];
            break;
        }
    }
    (start, start + chars(expression) - 1)
}

/// mouseTarget.ts `createMouseTargetFromHitTestPosition`'s position on the text: the caret position nearest the
/// mouse, as the empty anchor there; `None` past the line's end.
// shortcut: a tab's nearest boundary is taken half a column from the mouse, not half the tab; upgrade when a hover misses after a tab.
fn hover_position(editor: &OpenEditor, line: usize, visible: f32) -> Option<Anchor> {
    let under = anchor_at(editor, line, visible)?;
    let column = anchor_at(editor, line, visible + 0.5).map_or(under.end.max(under.start), |nearest| nearest.start);
    Some(Anchor { start: column, end: column, ..under })
}

/// dom.ts `SafeTriangle.contains`: the four triangles from the origin to the widget's corners, in its point order.
fn in_safe_triangle(origin: Point<f32>, bounds: Bounds<f32>, mouse: Point<f32>) -> bool {
    let (left, top, right, bottom) = (bounds.origin.x, bounds.origin.y, bounds.origin.x + bounds.size.width, bounds.origin.y + bounds.size.height);
    let corners = [point(left, top), point(right, top), point(left, bottom), point(right, bottom)];
    (0..4).any(|index| is_point_within_triangle(mouse, origin, corners[index], corners[(index + 1) % 4]))
}

/// numbers.ts `isPointWithinTriangle`.
fn is_point_within_triangle(p: Point<f32>, a: Point<f32>, b: Point<f32>, c: Point<f32>) -> bool {
    let (v0, v1, v2) = (c - a, b - a, p - a);
    let dot = |u: Point<f32>, v: Point<f32>| u.x * v.x + u.y * v.y;
    let (dot00, dot01, dot02, dot11, dot12) = (dot(v0, v0), dot(v0, v1), dot(v0, v2), dot(v1, v1), dot(v1, v2));
    let inverse = 1. / (dot00 * dot11 - dot01 * dot01);
    let u = (dot11 * dot02 - dot01 * dot12) * inverse;
    let v = (dot00 * dot12 - dot01 * dot02) * inverse;
    u >= 0. && v >= 0. && u + v < 1.
}
