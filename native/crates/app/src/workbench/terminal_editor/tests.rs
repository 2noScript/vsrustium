use std::path::Path;

use exthost::scan::scan_extension;
use gpui::TestAppContext;

use crate::host_sync::HostSync;
use crate::languages::Languages;
use crate::menus::{MenuAction, MenuId};
use crate::theme::load_theme;
use crate::workbench::Workbench;

use super::{TERMINAL_EDITOR_SCHEME, terminal_editor_id};

fn menu_titles(workbench: &Workbench) -> Vec<String> {
    let actions = &workbench.context_menu.as_ref().expect("a context menu is open").levels[0].actions;
    actions.iter().filter_map(|action| if let MenuAction::Command { title, .. } = action { Some(title.clone()) } else { None }).collect()
}

#[gpui::test]
fn terminals_move_between_the_editor_area_and_the_panel(cx: &mut TestAppContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let theme = load_theme(&[scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap()], "Dark Modern").unwrap();
    let dir = std::env::temp_dir().join(format!("code-gpui-terminal-editor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let settings = std::sync::Arc::new(std::sync::Mutex::new(config::service::Settings::load(config::registry::Registry::with_extensions(&[]), dir.join("User"), None)));
    let (workbench, cx) = cx.add_window_view(|_, cx| Workbench::new(theme, app_root.clone(), None, Languages::new(&[]), settings, HostSync::new(std::sync::mpsc::channel().0), cx));

    // terminalMenus.ts: an empty group's context menu creates a terminal editor in it.
    let id = workbench.update_in(cx, |workbench, window, cx| {
        workbench.auxiliary_windows.main_window = Some(window.window_handle());
        workbench.show_empty_group_context_menu(workbench.editors.id, gpui::point(gpui::px(10.), gpui::px(10.)), window, cx);
        assert!(menu_titles(workbench).contains(&"New Terminal".to_string()));
        workbench.hide_context_menu(window, cx);
        workbench.execute_command("workbench.action.createTerminalEditorSameGroup", Vec::new(), window, cx);
        let id = workbench.active_terminal_editor().expect("the new terminal is the active editor");
        assert_eq!(workbench.editors.active().unwrap().document().scheme, TERMINAL_EDITOR_SCHEME);
        assert!(workbench.terminal_view.groups.is_empty(), "an editor's terminal joins no panel group");
        assert_eq!(workbench.terminal_view.active_instance_id(), Some(id));
        id
    });

    workbench.update_in(cx, |workbench, window, cx| {
        let context = workbench.key_context(window);
        let actions = crate::menus::menu_actions(&workbench.menus, MenuId::EditorTitleContext, &context);
        assert!(actions.iter().any(|action| matches!(action, MenuAction::Command { title, .. } if title == "Move Terminal into Panel")));
        // The terminal editor is registered `exclusive`, so it cannot be reopened with another editor.
        assert!(!actions.iter().any(|action| matches!(action, MenuAction::Command { title, .. } if title == "Reopen Editor With...")));
        workbench.execute_command("workbench.action.terminal.moveToTerminalPanel", Vec::new(), window, cx);
        assert!(workbench.editors.all_editors().all(|editor| terminal_editor_id(editor).is_none()));
        assert_eq!(workbench.terminal_view.group_instances(), vec![vec![id]]);
        assert!(workbench.terminal_view.instance(id).is_some(), "moving keeps the process");

        workbench.execute_command("workbench.action.terminal.moveToEditor", Vec::new(), window, cx);
        assert_eq!(workbench.active_terminal_editor(), Some(id));
        assert!(workbench.terminal_view.groups.is_empty());
        assert_eq!(workbench.host.terminal_tabs.len(), 1);

        workbench.execute_command("workbench.action.closeActiveEditor", Vec::new(), window, cx);
    });
    cx.run_until_parked();
    // TerminalEditorInput.dispose: closing the editor kills its terminal.
    workbench.update(cx, |workbench, _| {
        assert!(workbench.terminal_view.instance(id).is_none());
        assert!(workbench.terminal_view.editor_instances.is_empty());
        assert_eq!(workbench.terminal_view.active_editor, None);
    });
}
