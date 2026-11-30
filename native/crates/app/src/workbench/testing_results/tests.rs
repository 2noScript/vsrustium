use gpui::TestAppContext;
use serde_json::{Value, json};

use super::{InspectSubject, ResultsElement};
use crate::menus::{Entry, MenuId, MenuItem};
use crate::testing::{ResultState, TestResult};
use crate::workbench::Workbench;
use crate::workbench::testing_gutter::tests::{contributed, titles, workbench_with_tests};

const TESTS: &[(&str, &str, u32)] = &[("c\0f", "math", 0), ("c\0f\0a", "adds", 1), ("c\0f\0b", "subtracts", 2), ("c\0f\0c", "throws", 3)];

fn error(text: &str) -> Value {
    json!({ "type": 0, "message": text, "expected": null, "actual": null, "contextValue": "diff", "location": null })
}

/// A result of one task in which `adds` passed, `subtracts` failed with one message and `throws` with two, and an
/// older result in which `adds` passed.
fn add_results(workbench: &mut Workbench) {
    let chain = |workbench: &Workbench, id: &str| -> Vec<Value> {
        let file = workbench.testing.collection.items["c\0f"].item.clone();
        vec![workbench.testing.collection.items["c"].item.clone(), file, workbench.testing.collection.items[id].item.clone()]
    };
    let mut older = TestResult::new("r0".into(), json!({ "group": 2, "targets": [{ "testIds": ["c\0f\0a"] }] }));
    older.add_task(&json!({ "id": "t0", "name": "Old Task", "ctrlId": "c", "running": false }));
    older.add_chain(&chain(workbench, "c\0f\0a"));
    older.update_state("c\0f\0a", "t0", ResultState::Passed, Some(1.));
    older.mark_complete(1);
    let mut newest = TestResult::new("r1".into(), json!({ "group": 2, "targets": [{ "testIds": ["c\0f"] }] }));
    newest.add_task(&json!({ "id": "t1", "name": "Task A", "ctrlId": "c", "running": false }));
    for id in ["c\0f\0a", "c\0f\0b", "c\0f\0c"] {
        newest.add_chain(&chain(workbench, id));
    }
    newest.update_state("c\0f\0a", "t1", ResultState::Passed, Some(1.));
    newest.update_state("c\0f\0b", "t1", ResultState::Failed, Some(1.));
    newest.append_message("c\0f\0b", "t1", error("expected 1\nbut got 2"));
    newest.update_state("c\0f\0c", "t1", ResultState::Failed, Some(1.));
    newest.append_message("c\0f\0c", "t1", error("first"));
    newest.append_message("c\0f\0c", "t1", error("second"));
    newest.mark_complete(2);
    workbench.testing.results = vec![newest, older];
}

fn drawn_rows(workbench: &Workbench) -> Vec<String> {
    workbench
        .results_rows()
        .iter()
        .map(|row| {
            let (label, description, _) = workbench.results_row_label(row);
            format!("{}{label} | {}{}", "  ".repeat(row.depth), description.unwrap_or_default(), if row.collapsed { " +" } else { "" })
        })
        .collect()
}

/// testResultsTree.ts `getRootChildren`: the newest result's tasks with the tests that ran, worst first, a test with
/// one error message drawn with it on one row, then the older results collapsed.
#[gpui::test]
fn the_results_tree_shows_tasks_tests_and_messages_as_testresultstree(cx: &mut TestAppContext) {
    let (workbench, cx, _host) = workbench_with_tests("test-results-tree", TESTS, cx);
    let rows = workbench.update(cx, |workbench, _| {
        add_results(workbench);
        drawn_rows(workbench)
    });
    assert_eq!(rows, ["Task A | ", "  subtracts | expected 1 @ math", "  throws | math", "    first | ", "    second | ", "  adds | math", "1 older result |  +"]);

    let rows = workbench.update(cx, |workbench, _| {
        workbench.testing_view.results_toggled.insert("older-1".into());
        drawn_rows(workbench)
    });
    assert_eq!(rows[6..], ["1 older result | ", "  adds |  +"]);
}

/// `TreeActionsProvider.provideActionBar` in `onContextMenu`: a test row's built-in actions, its
/// `testing/item/result` items with the test and the task as arguments, and a message row's
/// `testing/message/context` items.
#[gpui::test]
fn a_results_rows_menu_shows_its_actions_and_the_contributed_items(cx: &mut TestAppContext) {
    let (workbench, cx, _host) = workbench_with_tests("test-results-menu", TESTS, cx);
    let (test_menu, message_menu, result_menu) = workbench.update_in(cx, |workbench, window, _| {
        add_results(workbench);
        workbench.menus.push(MenuItem { group: "inline".into(), ..contributed(MenuId::TestPeekElement, "ext.inline", "Ext Inline") });
        workbench.menus.push(contributed(MenuId::TestPeekElement, "ext.result", "Ext Result"));
        let when = crate::contextkey::Expr::deserialize("testMessage == diff");
        workbench.menus.push(MenuItem { when, ..contributed(MenuId::TestMessageContext, "ext.message", "Ext Message") });
        let test = ResultsElement::Test { result: "r1".into(), task: 0, test: "c\0f\0b".into() };
        let message = ResultsElement::Message { result: "r1".into(), task: 0, test: "c\0f\0c".into(), message: 1 };
        let result = ResultsElement::Result { result: "r0".into() };
        (workbench.results_menu_actions(&test, window), workbench.results_menu_actions(&message, window), workbench.results_menu_actions(&result, window))
    });
    assert_eq!(titles(&test_menu), ["Go to Test", "Run Test", "Debug Test", "Ext Inline", "---", "Reveal in Test Explorer", "---", "Ext Result"]);
    assert_eq!(titles(&message_menu), ["Go to Test", "Run Test", "Debug Test", "---", "Reveal in Test Explorer", "---", "Ext Message"]);
    assert_eq!(titles(&result_menu), ["Show Result Output", "Rerun Test", "Ext Inline", "---", "Ext Result"]);

    let received = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = received.clone();
    workbench.update_in(cx, |workbench, window, cx| {
        workbench.commands.register("ext.result", move |_, args, _, _| {
            sink.borrow_mut().push(args);
            crate::commands::Outcome::done()
        });
        let id = super::super::testing_gutter::tests::command_titled(&test_menu, "Ext Result");
        drop(workbench.execute_command(&id, Vec::new(), window, cx));
    });
    let args = received.borrow()[0].clone();
    assert_eq!((args[0]["$mid"].clone(), args[0]["tests"][0]["item"]["extId"].clone(), args[1]["taskId"].clone(), args[1]["resultId"].clone()), (json!(16), json!("c\0f\0b"), json!("t1"), json!("r1")));
}

/// testResultsViewContent.ts `populateFloatingClick`: an opened message shows the first `testing/message/content`
/// item, run with the message's `getMessageArgs`; opening a test opens its first message.
#[gpui::test]
fn an_opened_message_shows_the_first_message_content_item(cx: &mut TestAppContext) {
    let (workbench, cx, _host) = workbench_with_tests("test-results-content", TESTS, cx);
    let floating = workbench.update_in(cx, |workbench, window, _| {
        add_results(workbench);
        let entry = |id: &str| Entry::Command { id: id.into(), precondition: None, toggled: None, alt: None };
        let when = crate::contextkey::Expr::deserialize("testMessage == diff");
        workbench.menus.push(MenuItem { menu: MenuId::TestMessageContent, entry: entry("ext.accept"), title: "Accept".into(), group: "a".into(), order: 0., when });
        workbench.menus.push(contributed(MenuId::TestMessageContent, "ext.other", "Other"));
        workbench.open_results_element(&ResultsElement::Test { result: "r1".into(), task: 0, test: "c\0f\0c".into() });
        workbench.results_floating_action(window)
    });
    let subject = workbench.read_with(cx, |workbench, _| workbench.testing_view.results_subject.clone());
    assert_eq!(subject, Some(InspectSubject::Message { result: "r1".into(), task: 0, test: "c\0f\0c".into(), message: 0 }));
    let (command, title, arg) = floating.expect("a floating button");
    assert_eq!((command.as_str(), title.as_str(), arg["$mid"].clone(), arg["message"]["message"].clone(), arg["test"]["item"]["extId"].clone()), ("ext.accept", "Accept", json!(18), json!("first"), json!("c\0f\0c")));
}
