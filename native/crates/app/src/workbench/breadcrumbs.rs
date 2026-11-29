//! breadcrumbsControl.ts focus mode: Focus Breadcrumbs focuses the last item, Left and Right move the focus, Space
//! reveals the focused item and Escape goes back to the editor (breadcrumbsWidget.ts `_focus`).

use std::path::PathBuf;

use gpui::{Context, FocusHandle, Window};
use serde_json::json;

use super::Workbench;
use crate::commands::Outcome;

#[cfg(test)]
mod tests;

pub(super) struct Breadcrumbs {
    /// The widget's DOM focus, `breadcrumbsActive`.
    pub focus: FocusHandle,
    /// The group whose breadcrumbs have a focused item, and that item.
    focused: Option<(u32, usize)>,
}

impl Breadcrumbs {
    pub fn new(cx: &mut gpui::App) -> Self {
        Self { focus: cx.focus_handle(), focused: None }
    }
}

/// What an item reveals: breadcrumbsControl.ts `FileItem` and `OutlineItem`.
enum BreadcrumbElement {
    /// The resource's scheme and path.
    File(String, PathBuf),
    Folder,
    /// An outline symbol by id; the `…` item and a notebook's cells have none.
    Symbol(Option<String>),
}

impl Workbench {
    pub(super) fn register_breadcrumbs_commands(&mut self) {
        self.commands.register("breadcrumbs.focus", |workbench, _, window, cx| {
            workbench.focus_breadcrumbs(window, cx);
            Outcome::done()
        });
        for (id, step) in [("breadcrumbs.focusNext", 1), ("breadcrumbs.focusPrevious", -1)] {
            self.commands.register(id, move |workbench, _, _, cx| {
                workbench.move_breadcrumbs_focus(step, cx);
                Outcome::done()
            });
        }
        self.commands.register("breadcrumbs.revealFocused", |workbench, _, window, cx| {
            workbench.reveal_focused_breadcrumb(window, cx);
            Outcome::done()
        });
        self.commands.register("breadcrumbs.selectEditor", |workbench, _, window, cx| {
            workbench.breadcrumbs.focused = None;
            workbench.focus_group(workbench.editors.id, window, cx);
            Outcome::done()
        });
    }

    /// breadcrumbsControl.ts `update`: every editor with a resource has breadcrumbs but untitled and merge editors.
    pub(super) fn breadcrumbs_possible(&self, editor: &crate::editor::OpenEditor) -> bool {
        !matches!(editor.document().scheme.as_str(), "untitled" | super::terminal_editor::TERMINAL_EDITOR_SCHEME) && self.editors.active_merge().is_none()
    }

    pub(super) fn breadcrumbs_visible(&self, editor: &crate::editor::OpenEditor) -> bool {
        self.breadcrumbs_possible(editor) && !self.drawing_compact_part() && self.setting("breadcrumbs.enabled") != json!(false)
    }

    /// The focused item of the breadcrumbs of the group being drawn.
    pub(super) fn breadcrumbs_focused(&self) -> Option<usize> {
        self.breadcrumbs.focused.filter(|(group, _)| *group == self.editors.id).map(|(_, index)| index)
    }

    /// `focusAndSelectHandler` without the selection: the active group's last item.
    fn focus_breadcrumbs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editors.active() else { return };
        if !self.breadcrumbs_visible(editor) {
            return;
        }
        let last = self.breadcrumb_elements().len() - 1;
        self.breadcrumbs.focused = Some((self.editors.id, last));
        window.focus(&self.breadcrumbs.focus, cx);
        cx.notify();
    }

    /// breadcrumbsWidget.ts `focusNext` and `focusPrev`: the focus stops at either end.
    fn move_breadcrumbs_focus(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(focused) = self.breadcrumbs_focused() else { return };
        let Some(next) = focused.checked_add_signed(step).filter(|next| *next < self.breadcrumb_elements().len()) else { return };
        self.breadcrumbs.focused = Some((self.editors.id, next));
        cx.notify();
    }

    /// `_onSelectEvent` with `Payload_Reveal` and `_revealInEditor`: a file opens in the group, a symbol is revealed at
    /// the start of its name; a folder focuses the next item, whose picker is not ported.
    fn reveal_focused_breadcrumb(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(focused) = self.breadcrumbs_focused() else { return };
        let element = self.breadcrumb_elements().swap_remove(focused);
        let group = self.editors.id;
        match element {
            BreadcrumbElement::Folder => return self.move_breadcrumbs_focus(1, cx),
            BreadcrumbElement::File(scheme, path) => {
                self.breadcrumbs.focused = None;
                self.focus_group(group, window, cx);
                self.open_file_in_active_group(&scheme, path, false, window, cx);
            }
            BreadcrumbElement::Symbol(id) => {
                self.breadcrumbs.focused = None;
                self.focus_group(group, window, cx);
                if let Some(id) = id {
                    self.reveal_outline_symbol(&id, false, window, cx);
                }
            }
        }
        cx.notify();
    }

    /// The items of the active group's breadcrumbs, as `breadcrumbs_widget` draws them.
    fn breadcrumb_elements(&self) -> Vec<BreadcrumbElement> {
        let editor = self.active_text_editor_control().or(self.editors.active()).expect("breadcrumbs of an editor");
        let foreground = self.color("breadcrumb.foreground");
        let (notebook_path, notebook_items) = self.notebook_breadcrumbs_of(editor, foreground, super::editor_view::BREADCRUMBS_HEIGHT).unzip();
        let path = self.breadcrumbs_resource(editor, notebook_path);
        // shortcut: a notebook's or custom editor's resource opens as a file, upgrade when breadcrumbs keep the URI.
        let scheme = if path == editor.document().path { editor.document().scheme.clone() } else { "file".into() };
        let (segments, _, _) = self.breadcrumb_file_segments(&path);
        let mut elements: Vec<_> = (1..segments.len()).map(|_| BreadcrumbElement::Folder).collect();
        elements.push(BreadcrumbElement::File(scheme, path));
        match notebook_items {
            Some(items) => elements.extend(items.iter().map(|_| BreadcrumbElement::Symbol(None))),
            None => {
                let mut ids = self.breadcrumb_symbol_ids(editor).into_iter();
                elements.extend(self.breadcrumb_symbols(editor).iter().map(|_| BreadcrumbElement::Symbol(ids.next())));
            }
        }
        elements
    }
}
