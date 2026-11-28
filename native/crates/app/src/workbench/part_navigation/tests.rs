use std::path::Path;
use std::sync::{Arc, Mutex};

use exthost::scan::scan_extension;
use gpui::TestAppContext;

use super::FocusPart;
use crate::host_sync::HostSync;
use crate::languages::Languages;
use crate::theme::load_theme;
use crate::workbench::Workbench;
use config::workspace::Workspace;
use storage::Storage;

/// navigationActions.ts: F6 goes editor, panel, auxiliary bar, status bar, activity bar, side bar, skipping the hidden
/// parts, and Shift+F6 goes back.
#[gpui::test]
fn f6_walks_the_visible_parts(cx: &mut TestAppContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let themes = scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
    let theme = load_theme(&[themes], "Dark Modern").unwrap();
    let dir = std::env::temp_dir().join(format!("code-gpui-f6-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    let workspace = Workspace::open(dir.clone());
    let (workbench, cx) = cx.add_window_view(|_, cx| {
        let mut workbench = Workbench::new(theme, app_root.clone(), Some(workspace), Languages::new(&[]), crate::default_settings(), HostSync::new(std::sync::mpsc::channel().0), cx);
        workbench.load_keybindings(crate::keybindings::default_keybindings(&[]), dir.join("keybindings.json"), cx);
        let storage = Arc::new(Mutex::new(Storage::in_memory()));
        workbench.restore_profile_state(storage.clone(), storage);
        workbench
    });
    workbench.update_in(cx, |workbench, window, cx| workbench.open_file(dir.join("a.txt"), true, window, cx));
    let walk = |keys: &str, cx: &mut gpui::VisualTestContext| {
        let mut parts = Vec::new();
        for key in keys.split(' ') {
            cx.simulate_keystrokes(key);
            cx.run_until_parked();
            parts.push(workbench.update_in(cx, |workbench, window, cx| workbench.focused_part(window, cx)));
        }
        parts
    };
    use FocusPart::*;

    assert_eq!(walk("f6 f6 f6 f6", cx), [Some(StatusBar), Some(ActivityBar), Some(SideBar), Some(Editor)]);
    workbench.update_in(cx, |workbench, window, cx| drop(workbench.execute_command("workbench.action.togglePanel", Vec::new(), window, cx)));
    workbench.update_in(cx, |workbench, window, cx| workbench.focus_group(workbench.editors.id, window, cx));
    assert_eq!(walk("f6 f6 shift-f6 shift-f6", cx), [Some(Panel), Some(StatusBar), Some(Panel), Some(Editor)]);
    assert_eq!(walk("shift-f6 shift-f6", cx), [Some(SideBar), Some(ActivityBar)]);
    std::fs::remove_dir_all(dir).unwrap();
}
