//! The diff editor's gutter (gutterFeature.ts): a 35px column with a toolbar per change, the built-in Revert Block
//! and the `diffEditor/gutter/hunk` actions of extensions (git's Stage Block), shown for the change at the cursor
//! and for every change while the pointer is over the column. The text diff editor and each multi diff file have one.

use std::collections::HashMap;

use gpui::{Bounds, Context, Div, MouseButton, MouseDownEvent, Pixels, SharedString, div, prelude::*, px};
use serde_json::{Value, json};

use super::Workbench;
use crate::diff_editor::{DiffInput, Side};
use crate::editor::{EditReason, OpenEditor, Position};
use crate::menus::{MenuAction, MenuId, menu_actions};
use crate::workbench::host_requests::uri_parts;
use crate::workbench::hover::{HoverContent, HoverOptions};

/// gutterFeature.ts `width`.
pub(super) const GUTTER_WIDTH: f32 = 35.;
/// actionbar.css: a 16px codicon with `padding: 1px 2px`.
const BUTTON_HEIGHT: f32 = 18.;
const REVERT: &str = "diffEditor.revert";

/// One toolbar action: the command, its icon, its title.
#[derive(Clone)]
pub(super) struct HunkAction {
    command: String,
    icon: String,
    title: String,
}

/// One change's place in a gutter: its top and height in the gutter, whether it shows without the pointer over the
/// gutter (the cursor is in it) and its toolbar's context.
pub(super) struct GutterItem {
    pub(super) top: f32,
    pub(super) height: f32,
    pub(super) show_always: bool,
    pub(super) context: Value,
}

impl Workbench {
    pub(in crate::workbench) fn register_diff_gutter_commands(&mut self) {
        self.commands.register(REVERT, |workbench, args, _, cx| {
            let Some(context) = args.first() else { return crate::commands::Outcome::done() };
            let Some((original, modified)) = line_range(&context["mapping"]["original"]).zip(line_range(&context["mapping"]["modified"])) else {
                return crate::commands::Outcome::done();
            };
            workbench.revert_block(&context["originalUri"], &context["modifiedUri"], original, modified, cx)
        });
    }

    /// gutterFeature.ts `width`: 35px while the hunk toolbar has actions and `diffEditor.renderGutterMenu` is on.
    pub(super) fn gutter_width(&self, actions: &[HunkAction]) -> f32 {
        let shown = self.setting("diffEditor.renderGutterMenu") != json!(false) && !actions.is_empty();
        if shown { GUTTER_WIDTH } else { 0. }
    }

    pub(super) fn diff_gutter_width(&self, input: &DiffInput) -> f32 {
        self.gutter_width(&self.diff_hunk_actions(input))
    }

    fn diff_hunk_actions(&self, input: &DiffInput) -> Vec<HunkAction> {
        let mut context = HashMap::new();
        self.insert_diff_editor_context(&mut context);
        self.hunk_actions(Some(&input.modified), input.inline_now, &context)
    }

    /// `MenuId.DiffEditorHunkToolbar` in a diff editor's `context`: Revert Block where the modified side is writable
    /// (diffEditor.contribution.ts, an arrow side by side and a discard icon inline), then the extensions' `primary`
    /// items. A missing modified side is an empty read-only model (multiDiffEditorInput.ts `getReadonlyConfiguration`).
    pub(super) fn hunk_actions(&self, modified: Option<&Side>, inline: bool, context: &HashMap<String, Value>) -> Vec<HunkAction> {
        let mut actions = Vec::new();
        if modified.is_some_and(|modified| self.readonly(&modified.scheme, &modified.path).is_none()) {
            let icon = if inline { "discard" } else { "arrow-right" };
            actions.push(HunkAction { command: REVERT.into(), icon: icon.into(), title: "Revert Block".into() });
        }
        for action in menu_actions(&self.menus, MenuId::DiffEditorHunkToolbar, context) {
            let MenuAction::Command { id, title, enabled: true, .. } = action else { continue };
            let icon = match self.command_icons.get(&id) {
                Some(crate::menus::CommandIcon::Codicon(name)) => name.clone(),
                _ => "symbol-misc".into(),
            };
            actions.push(HunkAction { command: id, icon, title });
        }
        actions
    }

    /// The gutter column over the modified editor's rows: per change a 2px line over its lines and the zones above
    /// them, and its toolbar centered on it, kept inside the change and the view.
    pub(super) fn diff_gutter(&self, input: &DiffInput, modified: &OpenEditor, cx: &mut Context<Self>) -> Div {
        let Some(computed) = &input.diff else { return div().w(px(GUTTER_WIDTH)).flex_none().h_full() };
        let viewport = self.editors.viewport;
        let cursor = modified.selection().head.line + 1;
        let line_count = modified.document().lines.len();
        let top_of = |line: usize| match line {
            line if line < line_count => modified.line_top(modified.view_line(line), viewport),
            _ => modified.line_top(modified.view_line(line_count - 1), viewport) + viewport.line_height,
        };
        // getTopForLineNumber(includeViewZones): the zones above the line belong to the change.
        let zones_above = |line: usize| match line {
            0 => top_of(0) - viewport.line_top(0),
            line if line < line_count => top_of(line) - top_of(line - 1) - viewport.line_height,
            _ => 0.,
        };
        let mut items = Vec::new();
        for change in &computed.diff.changes {
            let start = change.modified.start - 1;
            let top = top_of(start) - zones_above(start) - modified.scroll.top;
            let bottom = top_of(change.modified.end - 1).max(top_of(start)) - modified.scroll.top;
            let context = hunk_context(self, Some(&input.original), &input.modified, change);
            items.push((change.original.start, GutterItem { top, height: bottom - top, show_always: change.modified.contains(cursor), context }));
        }
        let actions = self.diff_hunk_actions(input);
        self.gutter("diff-gutter".into(), &actions, items, 0., viewport.height, cx).h_full()
    }

    /// A gutter column (`DiffEditorGutter`) of `items`, each with the original start line of its change; the
    /// column's top is `view_top` in a view `view_height` tall, where the toolbars stay.
    pub(super) fn gutter(&self, group: SharedString, actions: &[HunkAction], items: Vec<(usize, GutterItem)>, view_top: f32, view_height: f32, cx: &mut Context<Self>) -> Div {
        let mut gutter = div().w(px(GUTTER_WIDTH)).flex_none().relative().overflow_hidden().group(group.clone());
        let separator = self.color("menu.separatorBackground");
        for (index, (original_start, item)) in items.into_iter().enumerate() {
            let (top, height) = (item.top, item.height);
            if view_top + top + height < 0. || view_top + top > view_height {
                continue;
            }
            let small = original_start == 1 && height < 30.;
            let max_items = if small { 1 } else { 3 };
            let (primary, overflow) = if actions.len() >= max_items { actions.split_at(max_items - 1) } else { (actions, &[][..]) };
            let count = primary.len() + usize::from(!overflow.is_empty());
            let buttons_top = toolbar_top(view_top + top, height, count as f32 * BUTTON_HEIGHT, view_height) - view_top - top;
            let key = format!("{group}-{index}");
            let mut buttons = div().flex().flex_col().rounded(px(4.)).bg(self.color("editorGutter.itemBackground"));
            for action in primary {
                buttons = buttons.child(self.hunk_button(&key, &action.icon, &action.title, &action.command, item.context.clone(), cx));
            }
            if !overflow.is_empty() {
                let overflow = overflow.to_vec();
                let context = item.context.clone();
                buttons = buttons.child(self.hunk_button(&key, "ellipsis", "More Actions...", "", Value::Null, cx).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |workbench, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        let actions = overflow.iter().map(|action| MenuAction::Command { id: action.command.clone(), title: action.title.clone(), enabled: true, checked: false, alt: None }).collect();
                        let anchor: Bounds<Pixels> = Bounds::new(event.position, Default::default());
                        workbench.show_context_menu_actions(actions, &Default::default(), anchor, vec![context.clone()], window, cx);
                    }),
                ));
            }
            let toolbar = div().absolute().top(px(buttons_top)).w_full().flex().justify_center().child(buttons);
            let group = group.clone();
            let element = div()
                .absolute()
                .top(px(top))
                .h(px(height))
                .left_0()
                .w(px(GUTTER_WIDTH - 1.))
                .when(!item.show_always, |element| element.opacity(0.).group_hover(group, |element| element.opacity(1.)))
                .child(div().absolute().top_0().bottom_0().left(px(((GUTTER_WIDTH - 1.) / 2.).floor())).w(px(2.)).bg(separator))
                .child(toolbar);
            gutter = gutter.child(element);
        }
        gutter
    }

    fn hunk_button(&self, key: &str, icon: &str, title: &str, command: &str, context: Value, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let id = SharedString::from(format!("diff-hunk-{key}-{command}-{icon}"));
        let mut button = div()
            .id(id.clone())
            .px(px(2.))
            .py(px(1.))
            .rounded(px(4.))
            .cursor_pointer()
            .hover(|button| button.bg(self.color("toolbar.hoverBackground")))
            .child(self.icon(icon, 16., 16., self.color("editorGutter.itemGlyphForeground")))
            .child(self.hover_target(SharedString::from(format!("{id}-hover")), HoverContent::Text(title.to_string()), HoverOptions::mouse()));
        if !command.is_empty() {
            let command = command.to_string();
            button = button.on_mouse_down(MouseButton::Left, cx.listener(move |workbench, _: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                drop(workbench.execute_command(&command, vec![context.clone()], window, cx));
            }));
        }
        button
    }

    /// commands.ts `RevertHunkOrSelection` of a whole block: the modified lines get the original's (none for an
    /// added file). The active diff editor's modified editor edits; a multi diff file's model edits as
    /// `workspace.applyEdit` edits a model without an editor.
    fn revert_block(&mut self, original_uri: &Value, modified_uri: &Value, original: diff::LineRange, modified: diff::LineRange, cx: &mut Context<Self>) -> crate::commands::Outcome {
        let modified_side = match (uri_parts(modified_uri), self.editors.active_diff()) {
            (Ok((scheme, path)), _) => Side { scheme: scheme.to_string(), path },
            (Err(_), Some(input)) => input.modified.clone(),
            (Err(_), None) => return crate::commands::Outcome::done(),
        };
        let Side { scheme, path } = &modified_side;
        let active_diff = self.editors.active_diff().filter(|input| input.modified == modified_side);
        let in_active_diff = active_diff.is_some();
        let original_side = match active_diff {
            Some(input) => Some(input.original.clone()),
            None => uri_parts(original_uri).ok().map(|(scheme, path)| Side { scheme: scheme.to_string(), path }),
        };
        // commands.ts `findDiffEditor`: only a shown diff editor of these resources reverts, and only a writable one.
        let in_multi_diff = self.editors.active_multi_diff().is_some_and(|input| input.files.iter().any(|file| file.original == original_side && file.modified.as_ref() == Some(&modified_side)));
        if !(in_active_diff || in_multi_diff) || self.readonly(scheme, path).is_some() {
            return crate::commands::Outcome::done();
        }
        // The ranges come from the command's arguments, which any extension can pass.
        let fits = |range: diff::LineRange, count: usize| range.start >= 1 && range.start <= range.end && range.end <= count + 1;
        let Some(modified_count) = self.editors.model(scheme, path).map(|model| model.document().lines.len()) else { return crate::commands::Outcome::done() };
        if !fits(modified, modified_count) {
            return crate::commands::Outcome::done();
        }
        let original_lines = match original_side {
            Some(side) => match self.editors.model(&side.scheme, &side.path) {
                Some(model) if fits(original, model.document().lines.len()) => model.document().lines[original.start - 1..original.end - 1].to_vec(),
                _ => return crate::commands::Outcome::done(),
            },
            None => Vec::new(),
        };
        if in_active_diff {
            return self.run_indenting(
                |editor, _| {
                    let eol = editor.document().eol;
                    let (start, end, text) = block_edit(&editor.document().lines, modified, &original_lines, eol);
                    editor.execute_edits(vec![(start, end, text, false)], None, EditReason::Unknown("revert")).into_iter().collect()
                },
                cx,
            );
        }
        let Some(model) = self.editors.model_mut(scheme, path) else { return crate::commands::Outcome::done() };
        let (start, end, text) = block_edit(&model.document().lines, modified, &original_lines, model.document().eol);
        model.push_undo_stop();
        let change = model.execute_edits(vec![(start, end, text, false)], None, EditReason::Unknown("revert"));
        model.push_undo_stop();
        if let Some(change) = change {
            self.send_model_edit(scheme, path, &change, cx);
        }
        cx.notify();
        crate::commands::Outcome::done()
    }
}

/// The edit replacing the modified `lines` with `replacement`: whole lines, an empty range inserting before its line
/// (or after the last), an empty replacement deleting the lines with one line break.
fn block_edit(lines: &[String], range: diff::LineRange, replacement: &[String], eol: &str) -> (Position, Position, String) {
    let (start, end) = (range.start - 1, range.end - 1);
    let joined = replacement.join(eol);
    if end < lines.len() {
        let text = if replacement.is_empty() { String::new() } else { format!("{joined}{eol}") };
        return (Position::new(start, 0), Position::new(end, 0), text);
    }
    // The block reaches the end of the model: the break before it goes or comes with the text.
    let last = lines.len() - 1;
    let end_position = Position::new(last, lines[last].chars().count());
    match (start, replacement.is_empty()) {
        (0, _) => (Position::new(0, 0), end_position, joined),
        (start, true) => (Position::new(start - 1, lines[start - 1].chars().count()), end_position, String::new()),
        (start, false) if start > last => (end_position, end_position, format!("{eol}{joined}")),
        (start, false) => (Position::new(start, 0), end_position, joined),
    }
}

/// `{ startLineNumber, endLineNumberExclusive }` as the extension host gets a `LineRange`.
fn line_range(value: &Value) -> Option<diff::LineRange> {
    Some(diff::LineRange::new(value["startLineNumber"].as_u64()? as usize, value["endLineNumberExclusive"].as_u64()? as usize))
}

/// `DiffEditorSelectionHunkToolbarContext`: the change, the original with the change applied (`computeStagedValue`)
/// and both resources; an added file's original is an empty model without a resource.
pub(super) fn hunk_context(workbench: &Workbench, original: Option<&Side>, modified: &Side, change: &diff::LineRangeMapping) -> Value {
    let range = |range: diff::LineRange| json!({ "startLineNumber": range.start, "endLineNumberExclusive": range.end });
    let original_model = original.map(|original| workbench.editors.model(&original.scheme, &original.path));
    let staged = match (original_model, workbench.editors.model(&modified.scheme, &modified.path)) {
        (Some(None), _) | (_, None) => String::new(),
        (original_model, Some(modified_model)) => {
            let (mut lines, eol) = match original_model.flatten() {
                Some(model) => (model.document().lines.clone(), model.document().eol),
                None => (vec![String::new()], modified_model.document().eol),
            };
            let replacement = modified_model.document().lines[change.modified.start - 1..change.modified.end - 1].to_vec();
            lines.splice(change.original.start - 1..change.original.end - 1, replacement);
            lines.join(eol)
        }
    };
    json!({
        "mapping": { "original": range(change.original), "modified": range(change.modified) },
        "originalWithModifiedChanges": staged,
        "originalUri": original.map_or(Value::Null, |original| crate::editor::uri_value(&original.scheme, &original.path)),
        "modifiedUri": crate::editor::uri_value(&modified.scheme, &modified.path),
    })
}

/// `DiffToolBar.layout`: centered on the item, then clipped to the view and to the item, a toolbar height away
/// from their edges, where the item has room for that.
fn toolbar_top(item_top: f32, item_height: f32, toolbar_height: f32, view_height: f32) -> f32 {
    let margin = toolbar_height;
    let centered = item_top + item_height / 2. - toolbar_height / 2.;
    let view = (margin, view_height - margin - toolbar_height);
    let parent = (item_top + margin, item_top + item_height - toolbar_height - margin);
    if view.0 <= view.1 && parent.0 < parent.1 {
        return centered.clamp(view.0, view.1).clamp(parent.0, parent.1);
    }
    centered
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.split('\n').map(str::to_string).collect()
    }

    fn apply(text: &str, range: (usize, usize), replacement: &str) -> String {
        let lines = lines(text);
        let replacement = if replacement.is_empty() { Vec::new() } else { self::lines(replacement) };
        let (start, end, new_text) = block_edit(&lines, diff::LineRange::new(range.0, range.1), &replacement, "\n");
        let offset = |position: Position| lines[..position.line].iter().map(|line| line.len() + 1).sum::<usize>() + position.column;
        let mut result = text.to_string();
        result.replace_range(offset(start)..offset(end), &new_text);
        result
    }

    #[test]
    fn block_edits_replace_whole_lines() {
        assert_eq!(apply("a\nB\nc", (2, 3), "b"), "a\nb\nc");
        assert_eq!(apply("a\nnew\nc", (2, 3), ""), "a\nc");
        assert_eq!(apply("a\nc", (2, 2), "b"), "a\nb\nc");
        assert_eq!(apply("a\nnew", (2, 3), ""), "a");
        assert_eq!(apply("a", (2, 2), "b"), "a\nb");
        assert_eq!(apply("x\ny", (1, 3), "a"), "a");
    }

    #[test]
    fn the_toolbar_stays_inside_its_change() {
        // A tall change centers the toolbar; scrolled mostly above the view it moves down, but stays a toolbar
        // height above the change's bottom.
        assert_eq!(toolbar_top(100., 200., 18., 600.), 191.);
        assert_eq!(toolbar_top(-150., 200., 18., 600.), 14.);
        assert_eq!(toolbar_top(-100., 200., 18., 600.), 18.);
        // A change too short for the margins keeps the centered position.
        assert_eq!(toolbar_top(0., 18., 18., 600.), 0.);
    }
}
