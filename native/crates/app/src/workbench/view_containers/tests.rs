use std::path::Path;
use std::sync::{Arc, Mutex};

use config::registry::Registry;
use config::service::Settings;
use exthost::scan::scan_extension;
use gpui::TestAppContext;

use crate::host_sync::HostSync;
use crate::languages::Languages;
use crate::theme::load_theme;
use crate::workbench::Workbench;
use crate::workbench::view_panes::{OUTLINE_VIEW, PaneContainer, TIMELINE_VIEW};

#[gpui::test]
fn focus_view_commands_open_the_explorer_pane_and_focus_it(cx: &mut TestAppContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let themes = scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
    let theme = load_theme(&[themes], "Dark Modern").unwrap();
    let dir = std::env::temp_dir().join(format!("vsrustium-focus-view-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let workspace = config::workspace::Workspace::folder(dir.clone());
    let settings = Arc::new(Mutex::new(Settings::load(Registry::with_extensions(&[]), dir.join("User"), Some(workspace.clone()))));
    let (workbench, cx) = cx.add_window_view(|_, cx| Workbench::new(theme, app_root.clone(), Some(workspace), Languages::new(&[]), settings, HostSync::new(std::sync::mpsc::channel().0), cx));
    cx.update(|window, cx| {
        window.activate_window();
        drop(window.draw(cx));
    });
    cx.run_until_parked();

    for view in [TIMELINE_VIEW, OUTLINE_VIEW] {
        workbench.update_in(cx, |workbench, window, cx| _ = workbench.execute_command(&format!("{view}.focus"), vec![], window, cx));
        cx.run_until_parked();
        workbench.update_in(cx, |workbench, window, _| {
            assert!(workbench.view_pane_expanded(PaneContainer::Explorer, view), "{view} expanded");
            if view == TIMELINE_VIEW {
                assert!(workbench.timeline.focus.is_focused(window), "{view} focused");
            } else {
                assert!(workbench.timeline.focus.is_focused(window), "no editor: the outline shows a message and its hidden tree takes no focus");
            }
        });
    }

    let reference: serde_json::Value = serde_json::from_str(include_str!("../../command_palette/reference-commands.json")).unwrap();
    let built_in = ["workbench.explorer.fileView.focus", "workbench.view.search.focus", "workbench.scm.focus", "workbench.view.testing.focus", "workbench.views.extensions.installed.focus", "workbench.action.problems.focus"];
    workbench.read_with(cx, |workbench, _| {
        for id in built_in {
            assert!(reference["commandPalette"].as_array().unwrap().iter().any(|item| item["id"] == id), "{id} is a reference command");
            assert!(workbench.commands.get(id).is_some(), "{id} registered");
        }
    });
}

/// paneCompositeBar.ts shows every side bar container in the activity bar wherever it sits: with
/// `workbench.activityBar.location` `top`, an extension's `viewsContainers.activitybar` entry appears in the side bar's
/// header from startup and after an install, titled from package.nls.json, and its tab opens the container.
#[gpui::test]
fn the_top_activity_bar_shows_contributed_containers(cx: &mut TestAppContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let themes = scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
    let theme = load_theme(&[themes], "Dark Modern").unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../port/fixtures/extensions/activity-bar-containers");
    let containers = scan_extension(&fixtures.join("vscode-containers"), false).unwrap();
    let todo_tree = scan_extension(&fixtures.join("todo-tree"), false).unwrap();
    let dir = std::env::temp_dir().join(format!("vsrustium-top-activity-bar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let workspace = config::workspace::Workspace::folder(dir.clone());
    let settings = Arc::new(Mutex::new(Settings::load(Registry::with_extensions(&[]), dir.join("User"), Some(workspace.clone()))));
    let (workbench, cx) = cx.add_window_view(|_, cx| {
        let mut workbench = Workbench::new(theme, app_root.clone(), Some(workspace), Languages::new(&[]), settings, HostSync::new(std::sync::mpsc::channel().0), cx);
        workbench.update_setting("workbench.activityBar.location", serde_json::json!("top"));
        workbench.set_tree_views(std::slice::from_ref(&containers));
        workbench
    });
    let containers_id = "workbench.view.extension.containersView";
    let todo_tree_id = "workbench.view.extension.todo-tree-container";
    cx.update(|window, cx| drop(window.draw(cx)));
    assert!(cx.debug_bounds("workbench.view.explorer").is_some(), "the top activity bar shows the built-in containers");
    assert!(cx.debug_bounds(containers_id).is_some(), "a container of an extension scanned at startup shows");
    assert!(cx.debug_bounds(todo_tree_id).is_none());

    workbench.update(cx, |workbench, cx| workbench.set_running_extensions(vec![containers, todo_tree], cx));
    cx.update(|window, cx| drop(window.draw(cx)));
    assert!(cx.debug_bounds(todo_tree_id).is_some(), "a container of an extension installed at runtime shows");
    workbench.read_with(cx, |workbench, _| {
        let titles: Vec<_> = workbench.activity_bar_containers().into_iter().filter(|(id, _)| id.starts_with("workbench.view.extension.")).collect();
        assert_eq!(titles, [(containers_id, "Containers"), (todo_tree_id, "TODOs")]);
    });

    let tab = cx.debug_bounds(containers_id).unwrap().center();
    cx.simulate_click(tab, gpui::Modifiers::none());
    cx.run_until_parked();
    workbench.read_with(cx, |workbench, _| assert_eq!(workbench.side_bar_view, crate::workbench::search_view::SideBarView::Contributed(containers_id)));
    let _ = std::fs::remove_dir_all(&dir);
}
