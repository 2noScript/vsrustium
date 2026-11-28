//! Several code editors in one group (a diff's sides, a multi diff's file sides, a notebook's cells, the playground's
//! snippets), each its own
//! `OpenEditor`. The focused one owns the group's viewport and text area cells; the others keep theirs here and draw
//! swapped in (`with_code_editor`) before the tab's body, which places them with `code_editor_area`.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui::{AnyElement, Bounds, Context, IntoElement, Window};

use super::Workbench;
use crate::editor::minimap::MinimapLayoutInfo;
use crate::editor::{OpenEditor, Viewport};

#[derive(Default)]
pub(super) struct CodeEditors {
    /// The code editor of each group that owns the group's viewport and text area cells.
    owners: HashMap<u32, u32>,
    /// Those of the other code editors, by group and model id.
    parked: HashMap<(u32, u32), Area>,
    /// The unfocused code editors the bodies asked for, by group and model id: each frame draws those of the last.
    wanted: RefCell<HashSet<(u32, u32)>>,
    /// The ones drawn for the body that draws now, by model id.
    drawn: RefCell<HashMap<u32, AnyElement>>,
}

struct Area {
    viewport: Viewport,
    left: Rc<Cell<f32>>,
    bounds: Rc<Cell<Bounds<f32>>>,
    minimap: Option<(MinimapLayoutInfo, f64)>,
}

impl Workbench {
    /// The group's viewport and text area cells go to the code editor that has the focus now (codeEditorWidget.ts: each
    /// editor keeps its own layout).
    pub(super) fn code_editor_focus_moved(&mut self) {
        let group = self.editors.id;
        let Some(focused) = self.editors.active().map(|editor| editor.model_id) else { return };
        let Some(owner) = self.code_editors.owners.insert(group, focused).filter(|owner| *owner != focused) else { return };
        let incoming = self.code_editors.parked.remove(&(group, focused)).unwrap_or_else(|| self.new_area());
        let outgoing = self.swap_area(incoming);
        self.code_editors.parked.insert((group, owner), outgoing);
    }

    /// A press on an unfocused code editor of the active tab focuses it (codeEditorWidget.ts: the DOM focus moves).
    pub(super) fn focus_code_editor(&mut self, model_id: u32, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editors.focus_multi_diff_side(model_id) {
            let original = self.editors.active_diff().and_then(|diff| diff.original_editor.as_ref()).is_some_and(|editor| editor.model_id == model_id);
            self.editors.focus_diff_side(original);
        }
        self.code_editor_focus_moved();
        window.focus(&self.editor_focus, cx);
        cx.notify();
    }

    /// Runs `run` with `model_id`, a code editor of the group without the focus, as the active editor in its own area.
    pub(super) fn with_code_editor<R>(&mut self, model_id: u32, run: impl FnOnce(&mut Self) -> R) -> R {
        self.code_editor_focus_moved();
        if self.editors.drawn.is_some() || self.editors.active().is_some_and(|editor| editor.model_id == model_id) {
            return run(self);
        }
        let group = self.editors.id;
        let area = self.code_editors.parked.remove(&(group, model_id)).unwrap_or_else(|| self.new_area());
        let focused = self.swap_area(area);
        self.editors.drawn = Some(model_id);
        let result = run(self);
        self.editors.drawn = None;
        let area = self.swap_area(focused);
        self.code_editors.parked.insert((group, model_id), area);
        result
    }

    /// The viewport unfocused code editor `model_id` of the group was last laid out in.
    pub(super) fn code_editor_viewport(&self, model_id: u32) -> Viewport {
        self.code_editors.parked.get(&(self.editors.id, model_id)).map_or(self.first_viewport(), |area| area.viewport)
    }

    /// A first layout: the focused editor's size until its own is measured, without the space its find widget keeps.
    fn first_viewport(&self) -> Viewport {
        Viewport { top_whitespace: 0., ..self.editors.viewport }
    }

    fn new_area(&self) -> Area {
        Area { viewport: self.first_viewport(), left: Rc::new(Cell::new(self.text_area_left.get())), bounds: Rc::new(Cell::new(self.text_area_bounds.get())), minimap: None }
    }

    fn swap_area(&mut self, area: Area) -> Area {
        Area {
            viewport: std::mem::replace(&mut self.editors.viewport, area.viewport),
            left: std::mem::replace(&mut self.text_area_left, area.left),
            bounds: std::mem::replace(&mut self.text_area_bounds, area.bounds),
            minimap: std::mem::replace(&mut self.minimap.info, area.minimap),
        }
    }

    /// Draws the unfocused code editors of the active group that its body asked for last frame, as an inactive group's
    /// editor draws: no focus, no input handler, no overlay widgets.
    pub(super) fn draw_unfocused_code_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.code_editor_focus_moved();
        let group = self.editors.id;
        let mut ids = Vec::new();
        self.code_editors.wanted.borrow_mut().retain(|&(wanted_group, id)| {
            if wanted_group == group {
                ids.push(id);
            }
            wanted_group != group
        });
        let was_inactive = std::mem::replace(&mut self.editor_groups.drawing_inactive, true);
        for id in ids {
            if self.editors.editor_by_id(id).is_none() || self.editors.active().is_some_and(|editor| editor.model_id == id) {
                continue;
            }
            let area = self.with_code_editor(id, |workbench| {
                workbench.detect_colors_of_drawn_editor(cx);
                let editor = workbench.editors.active().expect("drawn above");
                workbench.text_area(editor, window, cx).into_any_element()
            });
            self.code_editors.drawn.borrow_mut().insert(id, area);
        }
        self.editor_groups.drawing_inactive = was_inactive;
    }

    /// Whether the active group's body asked for unfocused code editor `model_id` last frame.
    pub(super) fn code_editor_shown(&self, model_id: u32) -> bool {
        self.code_editors.wanted.borrow().contains(&(self.editors.id, model_id))
    }

    /// The body drew: what it did not place is dropped.
    pub(super) fn unfocused_code_editors_placed(&self) {
        self.code_editors.drawn.borrow_mut().clear();
    }

    /// `editor`'s code editor: the focused one's text area, another's as drawn before the body. On an unfocused one's
    /// first frame `None`, and the next frame draws it.
    pub(super) fn code_editor_area(&self, editor: &OpenEditor, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.editors.active().is_some_and(|active| std::ptr::eq(active, editor)) {
            return Some(self.text_area(editor, window, cx).into_any_element());
        }
        self.code_editors.wanted.borrow_mut().insert((self.editors.id, editor.model_id));
        let area = self.code_editors.drawn.borrow_mut().remove(&editor.model_id);
        if area.is_none() {
            window.request_animation_frame();
        }
        area
    }
}
