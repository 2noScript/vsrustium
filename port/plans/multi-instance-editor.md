# Multi-instance code editor

Ledger task: the "M20 multi-instance code editor" row of port/ledger.md's Work table. Upstream every diff side, multi diff file side,
notebook cell and walkthrough snippet is its own `CodeEditorWidget`; commands run in
`ICodeEditorService.getFocusedCodeEditor() || getActiveCodeEditor()` (codeEditorService.ts: a diff editor's modified
editor, a composite editor's `activeCodeEditor`).

## The seam

The port already draws other editor groups by swapping their state into the active group's fields
(`with_group`, `swapped_group_body`, `drawing_inactive`). A code editor instance gets the same treatment one level down.

- Per-instance state stays where it is: an `OpenEditor` (selections, scroll, view zones, folding, word wrap, snippet
  session, decorations). A diff side, a notebook cell, a snippet and a multi diff file side each are one `OpenEditor`,
  named by its `model_id` (unique in the part).
- `EditorGroup::focused_code_editors: HashMap<tab, instance>` (replaces `stacked_editors`): the code editor of a tab that
  has the focus, `activeCodeEditor`. `active()` and `active_mut()` resolve it first, then the old defaults (a diff's
  modified editor, a merge's result, the tab). So every command, the cursor, find, suggest and IME keep using
  `editors.active()` unchanged, as upstream's commands use the focused code editor.
- The group's viewport is the focused instance's. The others' sizes wait in `EditorGroup::unfocused_viewports` by
  instance; `editors.viewport()` reads the focused one, or the drawn one while an unfocused instance draws.
- Focus moves with `Workbench::focus_code_editor(instance)`: the old instance blurs as `editor_widget_blurred` does
  (word highlights, suggest, parameter hints, code actions, rename end; no auto save, the editor pane keeps the focus),
  the viewports and the text area bounds swap, the pointer moves, the new instance refreshes its highlights, and the
  one `editor_focus` handle takes the keyboard. Notebook cells and snippets keep their own focus paths
  (`focus_notebook_cell`, `focus_snippet`), which set the pointer.
- Drawing: `text_area` draws any instance. An unfocused one draws inside `EditorGroup::drawing(instance, ..)` (a
  `Cell`, as render is `&self`): `active()` and `viewport()` answer for it, and `text_area` treats it like an inactive
  group's editor: no focus tracking, no input handler, no overlay widgets, the inactive selection color. Its layout
  goes through `with_code_editor` (a real swap, `&mut`) so `editor_laid_out` measures it. Its listeners: a press
  focuses it first (capture phase, as an inactive group's guard does), pointer moves do not reach the focused editor,
  the wheel scrolls it.

No registry and no events: the pointer is a map entry, focus moves by a direct call, drawing is a scoped override.

## Consumers

1. Notebook cells and Editor Playground snippets: unfocused models draw through `text_area` instead of their lines
   only (selections, view zones, decorations), their own wheel.
2. Diff editor original pane, side by side: `original_editor` draws through `text_area` with its own view zones (the
   diff's original alignment zones, as the modified editor gets them), the deleted line and char decorations, scroll
   synced with the modified editor both ways, read-only (`originalEditable` false). A press focuses it; selection,
   copy and find run in it. Inline the original stays the line number strip it is upstream.
3. Multi diff editor: each file gets an original and a modified `OpenEditor` drawn through `text_area` at the part
   of the file the list shows (diffEditorItemTemplate.ts `render`: editor height and scroll top from the list), the
   modified side editable; edits recompute the file's diff.

## Status

- Done: the focus pointer for the diff editor's original side (`DiffInput.original_focused`, `EditorGroup::focus_diff_side`,
  `active_diff_modified_mut`); the pane stays hand drawn, with plain selection and cursor (port/notes.md, Diff editor).
- Done: the drawing seam, workbench/code_editors.rs. Simpler than the design above: no `focused_code_editors` map
  (the existing pointers stay: `stacked_editors`, `original_focused`) and no `Cell` viewport. The focused code editor
  owns the group's viewport, text area cells and minimap info; the others park theirs by (group, model id).
  `editor_group_body` draws, before the tab body, the unfocused ones its body asked for last frame
  (`code_editor_area`), each through `text_area` inside `with_code_editor` (`EditorGroup::drawn`: `active()` answers
  with it); layout and wheel go through the same swap. Notebook cells and playground snippets draw this way (their
  press still goes through the cell's or snippet's cover, which focuses it first). Each text area's element id carries
  its model id: two text areas sharing one id shared one hover state and redrew forever.
- Done: a notebook cell's editor takes a wheel it can scroll before the list (`cell_editor_wheel`, capture phase: GPUI
  bubbles in reverse paint order, so the list layer painted after the cells would run first in either phase).
- Done: the focused code editor's cursor blinks (`editor_view/cursor_blink.rs`).
- Done: the diff original pane side by side draws through `code_editor_area`: the original editor takes its side's
  alignment zones and unchanged region placeholders (`place_original_zones`), its removed line decorations
  (`diff_side_of`), and its scroll is synced with the modified one each frame (`sync_diff_scroll`: the side that moved
  since the last sync wins). Comment thread zone widgets draw in an unfocused editor too. Inline the original stays the
  line number strip.
- Done: multi diff files as `OpenEditor`s per side (`MultiDiffInput::editors`, `focus(file, side)`): the modified side
  edits in place, find and suggest run in the focused side, the host gets the file's edit (`send_content_change` takes
  the edited code editor), one color detector per drawn code editor (`ColorDetector.editors`).
- Done: cursor blink checked against viewCursors.ts and viewCursors.css (keyframes, 500ms delay, 20 alternate
  iterations, flat blink interval, focus restarts it shown); a smooth wheel over an unfocused snippet or group animates
  that editor, not the focused one (`a_smooth_wheel_over_an_unfocused_snippet_animates_that_snippet`,
  `a_smooth_wheel_over_an_unfocused_group_animates_its_editor`).
- Done: content hover per code editor, in any group. A move over an unfocused one or another group's runs its hover
  inside `with_group` and `with_code_editor` (`code_editor_mouse_moved`, hit test `active_editor_text_at`), a move
  off it hides that hover; the hover's computation looks its editor up by model id in every group, and
  `follow_content_hover_editor` hides it once its editor did not draw it (`the_mouse_over_an_unfocused_cell_shows_its_hover`,
  `the_mouse_over_another_groups_editor_shows_its_hover`). A press on an unfocused cell or snippet shares the hit test,
  view zones and wrapped segments counted (`a_click_on_a_wrapped_line_of_an_unfocused_cell_places_the_cursor_there`).
- Done: a find widget per code editor (findController.ts: a controller and widget per `CodeEditorWidget`).
  `Workbench::find` is the active code editor's; the others park in `CodeEditors::finds` by group and instance (the
  group's text editor pane, whose model changes with the tab and restarts a visible find as `onDidChangeModel` does;
  a diff's original or modified side; a merge result; a stacked editor by model id). `find_editor_changed` binds it
  (`bind_find_widget`) on every path that changes the active code editor: `activate_group`, `with_code_editor`,
  `focus_code_editor`, the editors-changed hook and each find action. The histories move with the binding (one per
  window); the query options come from workspace storage on each model change. A parked widget whose model another
  editor edited finds again once bound (`FindController::edited_elsewhere`, by version id). An unfocused code editor
  and another group's editor draw their own widget and find decorations, without tracking the shared focus handles
  (`each_group_keeps_its_own_find_widget_and_shares_the_history`, `the_original_side_takes_the_focus_selection_and_find`).
- Done: comment reply and edit inputs are code editors (simpleCommentEditor.ts, commentReply.ts, commentNode.ts). The
  input is a `comment`-scheme markdown model (`comments::INPUT_SCHEME`), out of the tabs; `EditorGroup::comment_editor`
  is the focused one and `active()` answers with it, so typing, cursor, suggest and find run in it; the tab's own
  editor draws unfocused in the group. Features that describe the tab (outline, commenting ranges, title actions,
  resource keys) read `pane_editor()`. Host sync sends its document, no text editor (`isSimpleWidget`). Its options:
  no glyph margin, line numbers or folding, `scrollBeyondLastLine` false, height from `calculateEditorHeight`
  (`an_expanded_thread_shows_a_zone_and_replies_run_the_form_actions`,
  `a_comment_switched_to_editing_runs_the_edit_actions`; ui-pair steps-comment-reply-editor.json).
- Deferred (manager, session 87944dab): the notebook cell and playground instance pass, and the ui-pair pairs for the
  diff original side.
