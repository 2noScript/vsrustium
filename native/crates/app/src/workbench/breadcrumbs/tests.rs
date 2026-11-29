use gpui::TestAppContext;
use serde_json::json;

use crate::editor::Position;
use crate::workbench::goto_symbol::tests::{answer, open};

/// breadcrumbsControl.ts: Focus Breadcrumbs focuses the last item, Left and Right move the focus and stop at the
/// ends, Space reveals the focused symbol in the editor, and Escape gives the editor the focus back.
#[gpui::test]
fn the_keyboard_focuses_moves_through_and_reveals_the_breadcrumbs(cx: &mut TestAppContext) {
    let (workbench, cx, receiver, dir) = open(cx, "breadcrumbs-focus", "class A {\n  run() {}\n}\n");
    workbench.update(cx, |workbench, cx| {
        workbench.load_keybindings(crate::keybindings::default_keybindings(&[]), dir.join("User/keybindings.json"));
        workbench.language_features.register(crate::workbench::document_symbols::REGISTER, vec![json!(11), json!("*"), json!("Test")]);
        workbench.language_providers_changed(crate::workbench::document_symbols::REGISTER, cx);
    });
    let range = |start: usize, end: usize| json!({ "startLineNumber": start, "startColumn": 1, "endLineNumber": end, "endColumn": 20 });
    let selection = |line: usize, column: usize| json!({ "startLineNumber": line, "startColumn": column, "endLineNumber": line, "endColumn": column + 1 });
    answer(&receiver, "$provideDocumentSymbols", json!([
        { "name": "A", "detail": "", "kind": 4, "range": range(1, 3), "selectionRange": selection(1, 7), "children": [
            { "name": "run", "detail": "", "kind": 5, "range": range(2, 2), "selectionRange": selection(2, 3), "children": [] },
        ] },
    ]), cx);
    workbench.update_in(cx, |workbench, window, cx| {
        workbench.refresh_outline_pane(cx);
        workbench.reveal_outline_symbol("root/provider_0/A/run", false, window, cx);
    });
    let state = |cx: &mut gpui::VisualTestContext| {
        workbench.update_in(cx, |workbench, window, _| {
            let active = workbench.key_context(window)["breadcrumbsActive"] == json!(true);
            (workbench.breadcrumbs_focused(), active, workbench.editor_focus.is_focused(window), workbench.editors.active().unwrap().selection().head)
        })
    };
    assert_eq!(state(cx), (None, false, true, Position::new(1, 2)));

    cx.simulate_keystrokes("cmd-shift-;");
    assert_eq!(state(cx), (Some(2), true, false, Position::new(1, 2)), "a.txt, A, run: the last item");
    cx.simulate_keystrokes("left left left");
    assert_eq!(state(cx).0, Some(0), "the focus stops at the first item");
    cx.simulate_keystrokes("right");
    assert_eq!(state(cx).0, Some(1));
    cx.simulate_keystrokes("space");
    assert_eq!(state(cx), (None, false, true, Position::new(0, 6)), "Space reveals A at the start of its name");

    cx.simulate_keystrokes("cmd-shift-; escape");
    assert_eq!(state(cx), (None, false, true, Position::new(0, 6)), "Escape focuses the editor");
}
