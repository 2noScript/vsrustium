use std::path::Path;
use std::sync::{Arc, Mutex};

use gpui::TestAppContext;
use serde_json::json;

use crate::menus::MenuAction;
use crate::testing::{GROUP_DEBUG, GROUP_RUN, Profile};
use crate::workbench::Workbench;
use crate::workspace_trust::{Startup, WorkspaceTrust};

fn profile(profile_id: i64, label: &str, group: u64, is_default: bool) -> Profile {
    Profile { controller_id: "c".into(), profile_id, label: label.into(), group, is_default, tag: None, supports_continuous_run: true }
}

/// testingExplorerView.ts `onContextMenu` on a test with a uri under a controller with two run profiles and a
/// debug one: testExplorerActions.ts's `MenuId.TestItem` actions but the inline group, run on the row's test.
#[gpui::test]
fn a_test_rows_context_menu_shows_and_runs_the_test_item_actions(cx: &mut TestAppContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let theme = crate::theme::load_theme(&[exthost::scan::scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap()], "Dark Modern").unwrap();
    let (sender, host) = std::sync::mpsc::channel();
    let (workbench, cx) = cx.add_window_view(|_, cx| {
        let mut workbench = Workbench::new(theme, app_root.clone(), None, crate::languages::Languages::new(&[]), crate::default_settings(), crate::host_sync::HostSync::new(sender), cx);
        let mut storage = storage::Storage::in_memory();
        let startup = Startup { enabled: false, workspace: None, empty_window_trusted: false, workspace_storage: &mut storage };
        workbench.workspace_trust = WorkspaceTrust::new(Arc::new(Mutex::new(storage::Storage::in_memory())), startup);
        let uri = json!({ "scheme": "file", "path": "/a.test.js" });
        workbench.testing.collection.apply(&[json!({ "op": 0, "item": { "expand": 0, "item": { "extId": "c", "label": "c", "tags": [] } } }), json!({ "op": 0, "item": { "expand": 0, "item": { "extId": "c\0t", "label": "t", "tags": [], "uri": uri } } })]);
        workbench.testing.profiles = vec![profile(1, "Run", GROUP_RUN, true), profile(2, "Run Slow", GROUP_RUN, false), profile(3, "Debug", GROUP_DEBUG, true)];
        workbench
    });

    let (titles, args) = workbench.update_in(cx, |workbench, window, cx| {
        workbench.show_test_item_menu("c\0t", gpui::Bounds::default(), window, cx);
        let menu = workbench.context_menu.as_ref().expect("a context menu shows");
        let titles: Vec<String> = menu.levels[0].actions.iter().map(|action| match action {
            MenuAction::Command { title, .. } => title.clone(),
            _ => "---".into(),
        }).collect();
        (titles, menu.args.clone())
    });
    assert_eq!(titles, ["Run Test", "Debug Test", "Go to Test", "Turn on Continuous Run", "---", "Start Continous Run Using...", "Execute Using Profile..."]);
    assert_eq!(args, [json!({ "$mid": 16, "tests": [{ "expand": 0, "item": { "extId": "c\0t", "label": "t", "tags": [], "uri": { "scheme": "file", "path": "/a.test.js" } } }] })]);

    workbench.update_in(cx, |workbench, window, cx| {
        workbench.hide_context_menu(window, cx);
        drop(workbench.execute_command("testing.run", args, window, cx));
    });
    cx.run_until_parked();
    let runs: Vec<_> = host.try_iter().filter(|message| message.method == "$runControllerTests").map(|message| message.args[0][0]["testIds"].clone()).collect();
    assert_eq!(runs, [json!(["c\0t"])], "Run Test runs the row's test with the default run profile");
}
