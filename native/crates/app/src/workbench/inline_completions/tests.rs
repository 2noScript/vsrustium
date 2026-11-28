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
    cx.executor().advance_clock(Duration::from_millis(1000));
    cx.run_until_parked();
    let mut calls = Vec::new();
    for message in receiver.try_iter().filter(|message| message.method == "$provideInlineCompletions") {
        calls.push((message.args[2].clone(), message.args[3].clone()));
        let _ = message.reply.expect("a call").send(Ok(json!({ "pid": calls.len(), "items": items.clone() })));
    }
    cx.run_until_parked();
    calls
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
