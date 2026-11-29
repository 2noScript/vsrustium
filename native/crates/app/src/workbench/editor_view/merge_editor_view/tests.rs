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

/// commands.ts `ToggleBetweenInputs`: input 1 takes the focus unless it has it, else input 2; typing then reaches no
/// editor and the result's `isMergeResultEditor` goes with its focus.
#[gpui::test]
fn toggle_between_inputs_moves_the_keyboard_focus(cx: &mut TestAppContext) {
    let (dir, workbench, _receiver, cx) = workbench_in("merge-toggle-inputs", cx);
    let args = json!({ "base": file_uri(&dir.join("base.txt")), "input1": { "uri": file_uri(&dir.join("incoming.txt")) }, "input2": { "uri": file_uri(&dir.join("current.txt")) }, "output": file_uri(&dir.join("result.txt")) });
    run(&workbench, cx, "_open.mergeEditor", vec![args]);
    workbench.update_in(cx, |workbench, window, cx| {
        workbench.load_keybindings(crate::keybindings::default_keybindings(&[]), dir.join("keybindings.json"));
        window.focus(&workbench.editor_focus, cx);
    });
    cx.run_until_parked();
    let focus = |cx: &mut VisualTestContext| {
        workbench.update_in(cx, |workbench, window, _| {
            let [input1, input2] = &workbench.merge_input_focus;
            ([input1.is_focused(window), input2.is_focused(window)], workbench.key_context(window)["isMergeResultEditor"].clone())
        })
    };
    assert_eq!(focus(cx), ([false, false], json!(true)));
    cx.simulate_keystrokes("shift-cmd-t");
    assert_eq!(focus(cx), ([true, false], json!(false)));
    cx.simulate_keystrokes("x");
    let result = workbench.read_with(cx, |workbench, _| workbench.editors.active().unwrap().document().lines.join("\n"));
    assert_eq!(result, "one\ntwo\nthree", "a focused input takes no typing into the result");
    cx.simulate_keystrokes("shift-cmd-t");
    assert_eq!(focus(cx), ([false, true], json!(false)));
    cx.simulate_keystrokes("shift-cmd-t");
    assert_eq!(focus(cx), ([true, false], json!(false)));
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui::test]
fn a_press_in_an_input_moves_its_cursor_and_the_active_range_follows_it(cx: &mut TestAppContext) {
    let (dir, workbench, _receiver, cx) = workbench_in("merge-input-press", cx);
    std::fs::write(dir.join("base.txt"), "a\nb\nc\nd\ne").unwrap();
    std::fs::write(dir.join("incoming.txt"), "a\nB1\nc\nD1\ne").unwrap();
    std::fs::write(dir.join("current.txt"), "a\nB2\nc\nD2\ne").unwrap();
    std::fs::write(dir.join("result.txt"), "a\nb\nc\nd\ne").unwrap();
    let args = json!({ "base": file_uri(&dir.join("base.txt")), "input1": { "uri": file_uri(&dir.join("incoming.txt")) }, "input2": { "uri": file_uri(&dir.join("current.txt")) }, "output": file_uri(&dir.join("result.txt")) });
    run(&workbench, cx, "_open.mergeEditor", vec![args]);
    let state = |cx: &mut VisualTestContext| {
        workbench.update_in(cx, |workbench, window, _| {
            let input1 = workbench.editors.active_merge().unwrap().input1.side.clone();
            let head = workbench.editors.model(&input1.scheme, &input1.path).unwrap().selection().head;
            (head, workbench.merge_input_focus[0].is_focused(window), workbench.active_merge_range())
        })
    };
    workbench.update(cx, |workbench, _| workbench.editors.active_mut().unwrap().set_selections(vec![crate::editor::Selection::caret(Position::new(1, 0))]));
    assert_eq!(state(cx), (Position::new(0, 0), false, Some(0)));
    workbench.update_in(cx, |workbench, window, cx| {
        let x = workbench.merge_input_left[0].get() + 1.2 * workbench.editors.viewport.char_width;
        workbench.press_merge_input(Input::One, 3, x, window, cx);
    });
    assert_eq!(state(cx), (Position::new(3, 1), true, Some(1)), "the input's cursor picks the range, not the result's");
    std::fs::remove_dir_all(dir).unwrap();
}

/// The unhandled conflicts after the next frame's `update_merge_editor`.
fn unhandled_after_frame(workbench: &gpui::Entity<Workbench>, cx: &mut VisualTestContext) -> usize {
    workbench.update(cx, |workbench, cx| workbench.update_merge_editor(cx));
    workbench.read_with(cx, |workbench, _| workbench.editors.active_merge().unwrap().model.as_ref().unwrap().unhandled_count())
}
