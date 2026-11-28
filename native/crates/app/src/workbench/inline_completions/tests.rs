use super::*;

#[test]
fn next_word_takes_the_whitespace_and_one_word() {
    assert_eq!(next_word("  foo bar"), "  foo");
    assert_eq!(next_word("(x)"), "(");
    assert_eq!(next_word("bar"), "bar");
}

#[test]
fn a_completion_without_range_replaces_the_word_before_the_cursor() {
    let lines = vec!["let co".to_owned()];
    let indentation = crate::editor::Indentation { tab_size: 4, indent_size: None, insert_spaces: true };
    let item = completion_item(&lines, Position::new(0, 6), indentation, 1, 2, &json!({ "insertText": "console", "idx": 3 })).unwrap();
    assert_eq!((item.edit.start, item.edit.end, item.idx), (Position::new(0, 4), Position::new(0, 6), 3));
    let ranged = completion_item(&lines, Position::new(0, 6), indentation, 1, 2, &json!({ "insertText": { "snippet": "co${1:nsole}" }, "range": { "startLineNumber": 1, "startColumn": 5, "endLineNumber": 1, "endColumn": 7 } })).unwrap();
    assert_eq!((ranged.edit.text.as_str(), ranged.snippet.as_deref()), ("console", Some("co${1:nsole}")));
    let reversed = completion_item(&lines, Position::new(0, 6), indentation, 1, 2, &json!({ "insertText": "console", "range": { "startLineNumber": 1, "startColumn": 7, "endLineNumber": 1, "endColumn": 5 } })).unwrap();
    assert_eq!((reversed.edit.start, reversed.edit.end), (Position::new(0, 4), Position::new(0, 6)));
}

/// The `providerId` schema lists each provider as `extensionId:groupId` and `extensionId:*`, once.
#[gpui::test]
fn the_provider_id_schema_lists_each_provider_matcher(cx: &mut gpui::TestAppContext) {
    let (workbench, cx, _, _) = crate::workbench::goto_symbol::tests::open(cx, "inline-provider-ids", "one\n");
    let matchers = workbench.update(cx, |workbench, cx| {
        let provider = |handle: u64, group: Value| vec![json!(handle), json!("*"), json!(false), json!("pub.ext"), json!("1.0.0"), group];
        workbench.language_features.register(REGISTER, provider(1, json!("ghost")));
        workbench.language_features.register(REGISTER, provider(2, Value::Null));
        workbench.language_providers_changed(REGISTER, cx);
        workbench.settings.lock().unwrap().registry.inline_completion_providers.clone()
    });
    assert_eq!(matchers, ["pub.ext:ghost", "pub.ext:*", "pub.ext"]);
}

use std::sync::mpsc::Receiver;

use exthost::session::ForwardedRequest;
use gpui::{TestAppContext, VisualTestContext};

use crate::host_sync::HostMessage;
use crate::workbench::goto_symbol::tests::{open, run};

const PROVIDER: u64 = 9;

/// `a.txt` holding `text` with the cursor at its end, and one inline completions provider (MockInlineCompletionsProvider).
fn open_with_provider<'a>(cx: &'a mut TestAppContext, name: &str, text: &str) -> (gpui::Entity<Workbench>, &'a mut VisualTestContext, Receiver<HostMessage>) {
    let (workbench, cx, receiver, _) = open(cx, name, text);
    workbench.update(cx, |workbench, _| workbench.language_features.register(REGISTER, vec![json!(PROVIDER), json!("*"), json!(false), json!("pub.ext"), json!("1.0.0"), Value::Null]));
    run(&workbench, cx, "cursorBottom");
    run(&workbench, cx, "cursorEnd");
    (workbench, cx, receiver)
}

/// Waits out the debounce and answers every `$provideInlineCompletions` call with `items`; returns the calls'
/// position and context.
fn provide(receiver: &Receiver<HostMessage>, items: Value, cx: &mut VisualTestContext) -> Vec<(Value, Value)> {
    provide_list(receiver, json!({ "items": items }), cx)
}

/// `provide` with a whole list, each answer under a new pid.
fn provide_list(receiver: &Receiver<HostMessage>, list: Value, cx: &mut VisualTestContext) -> Vec<(Value, Value)> {
    static PID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    cx.executor().advance_clock(Duration::from_millis(1000));
    cx.run_until_parked();
    let mut calls = Vec::new();
    for message in receiver.try_iter().filter(|message| message.method == "$provideInlineCompletions") {
        calls.push((message.args[2].clone(), message.args[3].clone()));
        let mut list = list.clone();
        list["pid"] = json!(PID.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let _ = message.reply.expect("a call").send(Ok(list));
    }
    cx.run_until_parked();
    calls
}

/// The calls' (line, column, triggerKind), as `getAndClearCallHistory` lists them.
fn asked(calls: &[(Value, Value)]) -> Vec<(u64, u64, u64)> {
    calls.iter().map(|(position, context)| (position["lineNumber"].as_u64().unwrap(), position["column"].as_u64().unwrap(), context["triggerKind"].as_u64().unwrap())).collect()
}

/// `getAndClearViewStates`' view: the text with each ghost text part in brackets where it shows.
fn view(workbench: &gpui::Entity<Workbench>, cx: &mut VisualTestContext) -> String {
    workbench.read_with(cx, |workbench, _| {
        let mut lines = workbench.editors.active().unwrap().document().lines.clone();
        if let Some(ghost) = &workbench.inline_completions.ghost {
            let mut line: Vec<char> = lines[ghost.line].chars().collect();
            for part in ghost.parts.iter().rev() {
                line.splice(part.column..part.column, format!("[{}]", part.text).chars());
            }
            lines[ghost.line] = line.into_iter().collect();
        }
        lines.join("\n")
    })
}

fn type_text(workbench: &gpui::Entity<Workbench>, cx: &mut VisualTestContext, text: &str) {
    workbench.update_in(cx, |workbench, window, cx| _ = workbench.execute_command("type", vec![json!({ "text": text })], window, cx));
    cx.run_until_parked();
}

fn range(start_line: u64, start_column: u64, end_line: u64, end_column: u64) -> Value {
    json!({ "startLineNumber": start_line, "startColumn": start_column, "endLineNumber": end_line, "endColumn": end_column })
}

fn text(workbench: &gpui::Entity<Workbench>, cx: &mut VisualTestContext) -> String {
    workbench.read_with(cx, |workbench, _| workbench.editors.active().unwrap().document().lines.join("\n"))
}

fn ghost_text(workbench: &gpui::Entity<Workbench>, cx: &mut VisualTestContext) -> Option<String> {
    workbench.read_with(cx, |workbench, _| workbench.inline_completions.ghost.as_ref().map(|ghost| ghost.parts[0].text.clone()))
}

/// inlineCompletions.test.ts "Additional Text Edits".
#[gpui::test]
fn accepting_applies_the_additional_text_edits(cx: &mut TestAppContext) {
    let (workbench, cx, receiver) = open_with_provider(cx, "inline-additional-edits", "buzz\nbaz");
    run(&workbench, cx, "editor.action.inlineSuggest.trigger");
    let items = json!([{ "insertText": "bazz", "range": range(2, 1, 2, 4), "additionalTextEdits": [{ "range": range(1, 1, 1, 5), "text": "bla" }], "idx": 0 }]);
    let calls = provide(&receiver, items, cx);
    assert_eq!(calls.iter().map(|(position, context)| (position.clone(), context["triggerKind"].clone())).collect::<Vec<_>>(), [(json!({ "lineNumber": 2, "column": 4 }), json!(1))]);
    assert_eq!(ghost_text(&workbench, cx).as_deref(), Some("z"));
    run(&workbench, cx, "editor.action.inlineSuggest.commit");
    assert_eq!(text(&workbench, cx), "bla\nbazz");
}

/// inlineCompletions.test.ts "Change hint is passed from onDidChange to provideInlineCompletions" and "Change hint is
/// undefined when onDidChange fires without hint": the provider alone is asked again, at the moved cursor.
#[gpui::test]
fn a_provider_change_asks_it_again_with_its_change_hint(cx: &mut TestAppContext) {
    let (workbench, cx, receiver) = open_with_provider(cx, "inline-change-hint", "foo");
    run(&workbench, cx, "editor.action.inlineSuggest.trigger");
    let items = json!([{ "insertText": "foobar", "range": range(1, 1, 1, 4), "idx": 0 }]);
    let first = provide(&receiver, items.clone(), cx);
    assert_eq!(first.len(), 1);
    assert!(first[0].1.get("changeHint").is_none(), "{:?}", first[0].1);
    run(&workbench, cx, "cursorLeft");
    for (hint, expected) in [(json!({ "data": { "reason": "modelUpdated", "version": 42 } }), Some(json!({ "data": { "reason": "modelUpdated", "version": 42 } }))), (Value::Null, None)] {
        workbench.update_in(cx, |workbench, window, cx| {
            let request = ForwardedRequest { req: 1, proxy: "MainThreadLanguageFeatures", method: "$emitInlineCompletionsChange".into(), args: vec![json!(PROVIDER), hint] };
            _ = workbench.handle_host_request(request, window, cx);
        });
        let calls = provide(&receiver, items.clone(), cx);
        assert_eq!(calls.len(), 1);
        assert_eq!((calls[0].0.clone(), calls[0].1["triggerKind"].clone(), calls[0].1.get("changeHint").cloned()), (json!({ "lineNumber": 1, "column": 3 }), json!(0), expected));
    }
}

/// inlineCompletions.test.ts "Forward Stability: Typing agrees": typing what the ghost text shows keeps it before
/// the provider answers again.
#[gpui::test]
fn typing_what_the_ghost_text_shows_keeps_it(cx: &mut TestAppContext) {
    let (workbench, cx, receiver) = open_with_provider(cx, "inline-typing-agrees", "");
    let items = json!([{ "insertText": "foobar", "idx": 0 }]);
    type_text(&workbench, cx, "foo");
    assert_eq!(asked(&provide(&receiver, items.clone(), cx)), [(1, 4, 0)]);
    assert_eq!(view(&workbench, cx), "foo[bar]");
    type_text(&workbench, cx, "b");
    assert_eq!(view(&workbench, cx), "foob[ar]");
    assert_eq!(asked(&provide(&receiver, items.clone(), cx)), [(1, 5, 0)]);
    assert_eq!(view(&workbench, cx), "foob[ar]");
    type_text(&workbench, cx, "a");
    assert_eq!(view(&workbench, cx), "fooba[r]");
    assert_eq!(asked(&provide(&receiver, items, cx)), [(1, 6, 0)]);
    assert_eq!(view(&workbench, cx), "fooba[r]");
}

/// The forward stability tests' `setupScenario`: "f" typed, an explicit request shows "foo bar", then the provider
/// answers "foo baz".
fn setup_scenario<'a>(cx: &'a mut TestAppContext, name: &str) -> (gpui::Entity<Workbench>, &'a mut VisualTestContext, Receiver<HostMessage>, Value) {
    let (workbench, cx, receiver) = open_with_provider(cx, name, "");
    assert_eq!(view(&workbench, cx), "");
    type_text(&workbench, cx, "f");
    run(&workbench, cx, "editor.action.inlineSuggest.trigger");
    assert_eq!(asked(&provide(&receiver, json!([{ "insertText": "foo bar", "idx": 0 }]), cx)), [(1, 2, 1)]);
    assert_eq!(view(&workbench, cx), "f[oo bar]");
    (workbench, cx, receiver, json!([{ "insertText": "foo baz", "idx": 0 }]))
}

/// "Support forward instability": typing keeps the ghost text until the provider answers another one.
#[gpui::test]
fn a_new_answer_replaces_the_item_typing_agreed_with(cx: &mut TestAppContext) {
    let (workbench, cx, receiver, baz) = setup_scenario(cx, "inline-forward-instability");
    type_text(&workbench, cx, "o");
    assert_eq!(view(&workbench, cx), "fo[o bar]");
    assert_eq!(asked(&provide(&receiver, baz, cx)), [(1, 3, 0)]);
    assert_eq!(view(&workbench, cx), "fo[o baz]");
}

/// "when accepting word by word": the partly accepted item stays first, also for an explicit request.
#[gpui::test]
fn accepting_a_word_keeps_the_item_over_a_new_answer(cx: &mut TestAppContext) {
    let (workbench, cx, receiver, baz) = setup_scenario(cx, "inline-accept-word");
    run(&workbench, cx, "editor.action.inlineSuggest.acceptNextWord");
    assert_eq!(view(&workbench, cx), "foo[ bar]");
    assert_eq!(asked(&provide(&receiver, baz.clone(), cx)), [(1, 4, 0)]);
    assert_eq!(view(&workbench, cx), "foo[ bar]");
    run(&workbench, cx, "editor.action.inlineSuggest.trigger");
    provide(&receiver, baz, cx);
    assert_eq!(view(&workbench, cx), "foo[ bar]");
}

/// "when accepting undo": undo and redo of a partial accept move the item back and forth and keep it first.
#[gpui::test]
fn undo_and_redo_of_an_accepted_word_keep_the_item(cx: &mut TestAppContext) {
    let (workbench, cx, receiver, baz) = setup_scenario(cx, "inline-accept-undo");
    run(&workbench, cx, "editor.action.inlineSuggest.acceptNextWord");
    assert_eq!(view(&workbench, cx), "foo[ bar]");
    assert_eq!(asked(&provide(&receiver, baz.clone(), cx)), [(1, 4, 0)]);
    assert_eq!(view(&workbench, cx), "foo[ bar]");
    run(&workbench, cx, "undo");
    assert_eq!(asked(&provide(&receiver, baz.clone(), cx)), [(1, 2, 0)]);
    assert_eq!(view(&workbench, cx), "f[oo bar]");
    run(&workbench, cx, "redo");
    assert_eq!(asked(&provide(&receiver, baz, cx)), [(1, 4, 0)]);
    assert_eq!(view(&workbench, cx), "foo[ bar]");
}

/// "Support backward instability": a deleted char goes back into the ghost text until the provider answers.
#[gpui::test]
fn deleting_moves_the_char_back_into_the_ghost_text(cx: &mut TestAppContext) {
    let (workbench, cx, receiver) = open_with_provider(cx, "inline-backward-instability", "");
    type_text(&workbench, cx, "fooba");
    run(&workbench, cx, "editor.action.inlineSuggest.trigger");
    assert_eq!(asked(&provide(&receiver, json!([{ "insertText": "foobar", "range": range(1, 1, 1, 6), "idx": 0 }]), cx)), [(1, 6, 1)]);
    assert_eq!(view(&workbench, cx), "fooba[r]");
    run(&workbench, cx, "deleteLeft");
    assert_eq!(view(&workbench, cx), "foob[ar]");
    assert_eq!(asked(&provide(&receiver, json!([{ "insertText": "foobaz", "range": range(1, 1, 1, 5), "idx": 0 }]), cx)), [(1, 5, 0)]);
    assert_eq!(view(&workbench, cx), "foob[az]");
}

/// "Push item to preserve to front": a forward stable provider's shown item stays first in its new answer.
#[gpui::test]
fn the_shown_item_of_a_forward_stable_provider_stays_first(cx: &mut TestAppContext) {
    let (workbench, cx, receiver) = open_with_provider(cx, "inline-preserve-front", "");
    let item = |text: &str, idx: u64| json!({ "insertText": text, "range": range(1, 1, 1, 4), "idx": idx });
    type_text(&workbench, cx, "foo");
    assert_eq!(asked(&provide_list(&receiver, json!({ "enableForwardStability": true, "items": [item("foobar", 0)] }), cx)), [(1, 4, 0)]);
    assert_eq!(view(&workbench, cx), "foo[bar]");
    run(&workbench, cx, "editor.action.inlineSuggest.trigger");
    assert_eq!(asked(&provide_list(&receiver, json!({ "enableForwardStability": true, "items": [item("foobar1", 0), item("foobar", 1)] }), cx)), [(1, 4, 1)]);
    assert_eq!(view(&workbench, cx), "foo[bar]");
}

/// A forward stable provider's shown item stays first when typing asks again; another provider's answer wins.
#[gpui::test]
fn typing_keeps_only_a_forward_stable_providers_item_first(cx: &mut TestAppContext) {
    for (stable, expected) in [(true, "foob[ar]"), (false, "foob[ar1]")] {
        let (workbench, cx, receiver) = open_with_provider(cx, &format!("inline-forward-stable-{stable}"), "");
        let item = |text: &str, idx: u64| json!({ "insertText": text, "range": range(1, 1, 1, 4), "idx": idx });
        type_text(&workbench, cx, "foo");
        provide_list(&receiver, json!({ "enableForwardStability": stable, "items": [item("foobar", 0)] }), cx);
        type_text(&workbench, cx, "b");
        let answer = json!([{ "insertText": "foobar1", "range": range(1, 1, 1, 5), "idx": 0 }, { "insertText": "foobar", "range": range(1, 1, 1, 5), "idx": 1 }]);
        assert_eq!(asked(&provide_list(&receiver, json!({ "enableForwardStability": stable, "items": answer }), cx)), [(1, 5, 0)]);
        assert_eq!(view(&workbench, cx), expected);
    }
}
