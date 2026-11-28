//! viewCursors.ts `_updateBlinking` for the focused code editor.

use std::time::Duration;

use gpui::{Context, Task};
use serde_json::json;

use super::super::Workbench;
use crate::editor::{OpenEditor, Selection};

/// viewCursors.ts `BLINK_INTERVAL`.
const BLINK_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(in crate::workbench) struct CursorBlink {
    /// The focused editor and its cursors the interval started for: a change starts it again, shown.
    key: Option<(u32, Vec<Selection>)>,
    pub(in crate::workbench) hidden: bool,
    /// Whether a focused editor drew since the last toggle; the interval stops once none does.
    drawn: bool,
    interval: Option<Task<()>>,
}

impl Workbench {
    /// Whether the focused `editor`'s cursors show in this frame. `editor.cursorBlinking` "blink" toggles them every
    /// 500ms (`_cursorFlatBlinkInterval`), "solid" and a read-only editor keep them. shortcut: "smooth", "phase" and
    /// "expand" are CSS animations, drawn solid.
    pub(in crate::workbench) fn focused_cursor_shown(&self, editor: &OpenEditor, cx: &mut Context<Self>) -> bool {
        let mut blink = self.cursor_blink.borrow_mut();
        // A screenshot draws the cursor as ref-screenshot's `editor.cursorBlinking: solid` does.
        let blinking = !self.input_carets_hidden
            && self.language_setting(editor, "editor.cursorBlinking") == json!("blink") && self.readonly(&editor.document().scheme, &editor.document().path).is_none();
        if !blinking {
            *blink = CursorBlink::default();
            return true;
        }
        blink.drawn = true;
        let key = (editor.model_id, editor.selections.clone());
        if blink.key.as_ref() != Some(&key) {
            blink.key = Some(key);
            blink.hidden = false;
            blink.interval = Some(cx.spawn(async move |workbench, cx| {
                loop {
                    cx.background_executor().timer(BLINK_INTERVAL).await;
                    let running = workbench.update(cx, |workbench, cx| {
                        let mut blink = workbench.cursor_blink.borrow_mut();
                        if !std::mem::take(&mut blink.drawn) {
                            blink.key = None;
                            return false;
                        }
                        blink.hidden = !blink.hidden;
                        cx.notify();
                        true
                    });
                    if !matches!(running, Ok(true)) {
                        break;
                    }
                }
            }));
        }
        !blink.hidden
    }
}
