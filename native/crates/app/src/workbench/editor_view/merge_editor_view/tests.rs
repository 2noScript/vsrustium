use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use exthost::scan::scan_extension;
use gpui::{TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use crate::host_sync::{HostMessage, HostSync};
use crate::editor::Position;
use crate::languages::Languages;
use crate::merge_editor::Input;
use crate::theme::load_theme;
use crate::workbench::Workbench;

fn workbench_in<'a>(name: &str, cx: &'a mut TestAppContext) -> (PathBuf, gpui::Entity<Workbench>, Receiver<HostMessage>, &'a mut VisualTestContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let themes = scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
    let theme = load_theme(&[themes], "Dark Modern").unwrap();
    let dir = std::env::temp_dir().join(format!("code-gpui-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("base.txt"), "one\ntwo\nthree").unwrap();
    std::fs::write(dir.join("incoming.txt"), "one\nTWO incoming\nthree").unwrap();
    std::fs::write(dir.join("current.txt"), "one\nTWO current\nthree").unwrap();
    std::fs::write(dir.join("result.txt"), "one\n<<<<<<< HEAD\nTWO current\n=======\nTWO incoming\n>>>>>>> theirs\nthree").unwrap();
    let (sender, receiver) = channel();
    let settings = std::sync::Arc::new(std::sync::Mutex::new(config::service::Settings::load(config::registry::Registry::with_extensions(&[]), dir.join("User"), None)));
    let (workbench, cx) = cx.add_window_view(|_, cx| Workbench::new(theme, app_root.clone(), None, Languages::new(&[]), settings, HostSync::new(sender), cx));
    (dir, workbench, receiver, cx)
}

fn file_uri(path: &Path) -> Value {
    json!({ "scheme": "file", "path": path.to_string_lossy() })
}

fn run(workbench: &gpui::Entity<Workbench>, cx: &mut VisualTestContext, command: &str, args: Vec<Value>) {
    workbench.update_in(cx, |workbench, window, cx| drop(workbench.execute_command(command, args, window, cx)));
    cx.run_until_parked();
}

#[gpui::test]
fn open_merge_editor_resets_the_conflict_and_accepts_incoming(cx: &mut TestAppContext) {
    let (dir, workbench, receiver, cx) = workbench_in("merge-open", cx);
    let args = json!({
        "base": file_uri(&dir.join("base.txt")),
        "input1": { "uri": file_uri(&dir.join("incoming.txt")), "title": "Incoming", "description": "theirs" },
        "input2": { "uri": file_uri(&dir.join("current.txt")), "title": "Current", "detail": "HEAD" },
        "output": file_uri(&dir.join("result.txt")),
    });
    run(&workbench, cx, "_open.mergeEditor", vec![args]);

    let (name, result, unhandled) = workbench.read_with(cx, |workbench, _| {
        let name = workbench.editor_name(&workbench.editors.editors[0]);
        let result = workbench.editors.active().unwrap().document().lines.join("\n");
        (name, result, workbench.editors.active_merge().unwrap().model.as_ref().unwrap().unhandled_count())
    });
    assert_eq!(name, "Merging: result.txt");
    // mergeEditorInputModel.ts: conflict markers reset the result to base with the conflict unhandled.
    assert_eq!(result, "one\ntwo\nthree");
    assert_eq!(unhandled, 1);

    let opened = receiver.try_iter().filter(|message| message.method == "$acceptTabOperation").map(|message| message.args[0].clone()).filter(|operation| operation["kind"] == 0).last().unwrap();
    assert_eq!(opened["tabDto"]["input"]["kind"], 3);
    assert_eq!(opened["tabDto"]["input"]["result"]["path"], json!(dir.join("result.txt").to_string_lossy()));

    run(&workbench, cx, "merge.goToNextUnhandledConflict", Vec::new());
    run(&workbench, cx, "merge.toggleActiveConflictInput1", Vec::new());
    let (result, unhandled) = workbench.read_with(cx, |workbench, _| {
        let result = workbench.editors.active().unwrap().document().lines.join("\n");
        (result, workbench.editors.active_merge().unwrap().model.as_ref().unwrap().unhandled_count())
    });
    assert_eq!(result, "one\nTWO incoming\nthree");
    assert_eq!(unhandled, 0);

    run(&workbench, cx, "merge.acceptAllInput2", Vec::new());
    let result = workbench.read_with(cx, |workbench, _| workbench.editors.active().unwrap().document().lines.join("\n"));
    assert_eq!(result, "one\nTWO incoming\nTWO current\nthree");

    run(&workbench, cx, "mergeEditor.resetResultToBaseAndAutoMerge", Vec::new());
    let result = workbench.read_with(cx, |workbench, _| workbench.editors.active().unwrap().document().lines.join("\n"));
    assert_eq!(result, "one\ntwo\nthree");

    // viewModel.ts `AttachedHistory`: undoing an accept makes its conflict unhandled again.
    run(&workbench, cx, "merge.goToNextUnhandledConflict", Vec::new());
    run(&workbench, cx, "merge.toggleActiveConflictInput2", Vec::new());
    assert_eq!(unhandled_after_frame(&workbench, cx), 0);
    run(&workbench, cx, "undo", Vec::new());
    assert_eq!(unhandled_after_frame(&workbench, cx), 1);
    run(&workbench, cx, "redo", Vec::new());
    assert_eq!(unhandled_after_frame(&workbench, cx), 0);

    run(&workbench, cx, "merge.columnLayout", Vec::new());
    run(&workbench, cx, "merge.showBase", Vec::new());
    let context = workbench.update_in(cx, |workbench, window, _| workbench.key_context(window));
    assert_eq!((&context["isMergeEditor"], &context["mergeEditorLayout"], &context["mergeEditorShowBase"]), (&json!(true), &json!("columns"), &json!(true)));

    // Complete Merge without unhandled conflicts saves the result and closes the editor.
    run(&workbench, cx, "mergeEditor.acceptMerge", Vec::new());
    assert_eq!(std::fs::read_to_string(dir.join("result.txt")).unwrap(), "one\nTWO current\nthree");
    assert!(workbench.read_with(cx, |workbench, _| workbench.editors.editors.is_empty()));
}

/// conflictActions.ts Ignore: mergeEditorModel.ts `setInputHandled` pushes an element on the result's undo stack.
#[gpui::test]
fn ignore_is_undone_and_redone_on_the_results_stack(cx: &mut TestAppContext) {
    let (dir, workbench, _receiver, cx) = workbench_in("merge-ignore", cx);
    let args = json!({ "base": file_uri(&dir.join("base.txt")), "input1": { "uri": file_uri(&dir.join("incoming.txt")) }, "input2": { "uri": file_uri(&dir.join("current.txt")) }, "output": file_uri(&dir.join("result.txt")) });
    run(&workbench, cx, "_open.mergeEditor", vec![args]);
    workbench.update(cx, |workbench, _| assert!(workbench.sync_merge()));
    let handled = |cx: &mut VisualTestContext| workbench.read_with(cx, |workbench, _| workbench.editors.active_merge().unwrap().model.as_ref().unwrap().handled[0]);
    workbench.update(cx, |workbench, cx| workbench.run_merge_action(super::MergeAction::Ignore(0, crate::merge_editor::Input::One), cx));
    assert_eq!(handled(cx), (true, false));
    run(&workbench, cx, "undo", Vec::new());
    assert_eq!(handled(cx), (false, false));
    run(&workbench, cx, "redo", Vec::new());
    assert_eq!(handled(cx), (true, false));
    std::fs::remove_dir_all(dir).unwrap();
}

/// devCommands.ts `MergeEditorOpenContentsFromJSON`: the JSON in an input box with the clipboard's text, the result
/// or initial result from a quick pick, the files named with the language's extension.
#[gpui::test]
fn open_contents_json_asks_for_the_json_and_the_result(cx: &mut TestAppContext) {
    let (dir, workbench, _receiver, cx) = workbench_in("merge-contents-json", cx);
    workbench.update(cx, |workbench, _| workbench.languages = Languages::new(&[scan_extension(&Path::new(env!("VSCODE_SRC")).join("extensions/typescript-basics"), true).unwrap()]));
    let data = json!({ "base": "a\n", "input1": "b\n", "input2": "c\n", "result": "a\n", "initialResult": "initial\n", "languageId": "typescript" });
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(data.to_string()));
    run(&workbench, cx, "merge.dev.openContentsJson", Vec::new());
    let accept = |handle: Option<i64>, cx: &mut VisualTestContext| {
        let shown = workbench.update_in(cx, |workbench, window, cx| {
            let id = workbench.quick_inputs.current().expect("a quick input shows").id;
            let input = workbench.quick_inputs.get_mut(id).unwrap();
            let shown = (input.prompt.clone(), input.input_box.value.clone(), input.items().len());
            if let Some(handle) = handle {
                input.set_active_items(&[handle]);
            }
            input.accept_from_ui();
            workbench.flush_quick_input_events(window, cx);
            shown
        });
        cx.run_until_parked();
        shown
    };
    assert_eq!(accept(None, cx), (Some("Enter JSON".to_string()), data.to_string(), 0));
    assert_eq!(accept(Some(1), cx), (None, String::new(), 2));
    let (name, result) = workbench.read_with(cx, |workbench, _| (workbench.editor_name(&workbench.editors.editors[0]), workbench.editors.active().unwrap().document().lines.join("\n")));
    assert_eq!((name.as_str(), result.as_str()), ("Merging: result.ts", "initial\n"));
    std::fs::remove_dir_all(dir).unwrap();
}

/// commands.ts `ToggleBetweenInputs`: input 1 takes the focus unless it has it, else input 2; typing then edits
/// neither the read-only input nor the result, and the result's `isMergeResultEditor` goes with its focus.
#[gpui::test]
fn toggle_between_inputs_moves_the_keyboard_focus(cx: &mut TestAppContext) {
    let (dir, workbench, _receiver, cx) = workbench_in("merge-toggle-inputs", cx);
    open_with_keybindings(&workbench, &dir, cx);
    let focus = |cx: &mut VisualTestContext| workbench.update_in(cx, |workbench, window, _| (workbench.editors.active_merge().unwrap().focused_input, workbench.key_context(window)["isMergeResultEditor"].clone()));
    assert_eq!(focus(cx), (None, json!(true)));
    cx.simulate_keystrokes("shift-cmd-t");
    assert_eq!(focus(cx), (Some(Input::One), json!(false)));
    cx.simulate_keystrokes("x");
    let texts = workbench.read_with(cx, |workbench, _| {
        let merge = workbench.editors.active_merge().unwrap();
        let text = |side: &crate::diff_editor::Side| workbench.editors.model(&side.scheme, &side.path).unwrap().document().lines.join("\n");
        (text(&merge.input1.side), text(&merge.result))
    });
    assert_eq!(texts, ("one\nTWO incoming\nthree".to_string(), "one\ntwo\nthree".to_string()), "a focused input takes no typing");
    cx.simulate_keystrokes("shift-cmd-t");
    assert_eq!(focus(cx), (Some(Input::Two), json!(false)));
    cx.simulate_keystrokes("shift-cmd-t");
    assert_eq!(focus(cx), (Some(Input::One), json!(false)));
    std::fs::remove_dir_all(dir).unwrap();
}

/// inputCodeEditorView.ts: an input is a read-only code editor; its cursor keys move its cursor and extend its
/// selection, and the active range follows its cursor, not the result's.
#[gpui::test]
fn the_cursor_keys_move_and_select_in_a_focused_input(cx: &mut TestAppContext) {
    let (dir, workbench, _receiver, cx) = workbench_in("merge-input-keys", cx);
    std::fs::write(dir.join("base.txt"), "a\nb\nc\nd\ne").unwrap();
    std::fs::write(dir.join("incoming.txt"), "a\nB1\nc\nD1\ne").unwrap();
    std::fs::write(dir.join("current.txt"), "a\nB2\nc\nD2\ne").unwrap();
    std::fs::write(dir.join("result.txt"), "a\nb\nc\nd\ne").unwrap();
    open_with_keybindings(&workbench, &dir, cx);
    let input1 = workbench.update_in(cx, |workbench, window, cx| {
        let input1 = workbench.editors.active_merge().unwrap().input_editors[0].as_ref().unwrap().model_id;
        workbench.editors.active_mut().unwrap().set_selections(vec![crate::editor::Selection::caret(Position::new(1, 0))]);
        workbench.focus_code_editor(input1, window, cx);
        input1
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("down down down shift-right");
    let state = workbench.read_with(cx, |workbench, _| {
        let editor = workbench.editors.active().unwrap();
        (editor.model_id, editor.selection().anchor, editor.selection().head, workbench.active_merge_range(), workbench.active_editor_readonly().is_some())
    });
    assert_eq!(state, (input1, Position::new(3, 0), Position::new(3, 1), Some(1), true));
    std::fs::remove_dir_all(dir).unwrap();
}

/// scrollSynchronizer.ts in the mixed layout: the result scrolls each input to the line beside its first line, and an
/// input scrolls the other input to its own scroll top and the result to the line beside its first line.
#[gpui::test]
fn the_result_and_the_inputs_scroll_together(cx: &mut TestAppContext) {
    let (dir, workbench, _receiver, cx) = workbench_in("merge-scroll-sync", cx);
    let base: Vec<String> = (0..300).map(|line| format!("line {line}")).collect();
    let mut incoming = base.clone();
    incoming.splice(5..5, (0..10).map(|line| format!("new {line}")));
    std::fs::write(dir.join("base.txt"), base.join("\n")).unwrap();
    std::fs::write(dir.join("incoming.txt"), incoming.join("\n")).unwrap();
    std::fs::write(dir.join("current.txt"), base.join("\n")).unwrap();
    std::fs::write(dir.join("result.txt"), base.join("\n")).unwrap();
    open_with_keybindings(&workbench, &dir, cx);
    let first_lines = |cx: &mut VisualTestContext| {
        workbench.update(cx, |workbench, cx| {
            workbench.update_merge_editor(cx);
            let viewport = workbench.editors.viewport;
            let first_line = |editor: &crate::editor::OpenEditor| editor.model_line(editor.view_line_at(editor.scroll.top, viewport));
            let merge = workbench.editors.active_merge().unwrap();
            let [input1, input2] = merge.input_editors.each_ref().map(|editor| first_line(editor.as_ref().unwrap()));
            [input1, input2, first_line(workbench.merge_result().unwrap())]
        })
    };
    workbench.update(cx, |workbench, _| {
        let viewport = workbench.editors.viewport;
        let result = workbench.editors.active_mut().unwrap();
        let top = result.line_top(result.view_line(100), viewport);
        result.set_scroll(top, 0., viewport);
    });
    assert_eq!(first_lines(cx), [110, 100, 100]);
    workbench.update(cx, |workbench, _| {
        let viewport = workbench.editors.viewport;
        let input2 = workbench.editors.active_merge_mut().unwrap().input_editors[1].as_mut().unwrap();
        let top = input2.line_top(input2.view_line(200), viewport);
        input2.set_scroll(top, 0., viewport);
    });
    // Input 2 has a 10 line spacer where input 1 has its inserted lines: the inputs keep one scroll top.
    assert_eq!(first_lines(cx), [210, 200, 200], "the inputs scroll together, the result to input 2's line");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Opens the merge editor of the files in `dir` with the default keybindings and the result focused.
fn open_with_keybindings(workbench: &gpui::Entity<Workbench>, dir: &Path, cx: &mut VisualTestContext) {
    let args = json!({ "base": file_uri(&dir.join("base.txt")), "input1": { "uri": file_uri(&dir.join("incoming.txt")) }, "input2": { "uri": file_uri(&dir.join("current.txt")) }, "output": file_uri(&dir.join("result.txt")) });
    run(workbench, cx, "_open.mergeEditor", vec![args]);
    workbench.update_in(cx, |workbench, window, cx| {
        workbench.load_keybindings(crate::keybindings::default_keybindings(&[]), dir.join("keybindings.json"));
        window.focus(&workbench.editor_focus, cx);
    });
    cx.run_until_parked();
}

/// The unhandled conflicts after the next frame's `update_merge_editor`.
fn unhandled_after_frame(workbench: &gpui::Entity<Workbench>, cx: &mut VisualTestContext) -> usize {
    workbench.update(cx, |workbench, cx| workbench.update_merge_editor(cx));
    workbench.read_with(cx, |workbench, _| workbench.editors.active_merge().unwrap().model.as_ref().unwrap().unhandled_count())
}
