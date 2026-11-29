//! scrollLocking.ts `SyncScroll`: Toggle and Hold Locked Scrolling Across Editors and the "Scrolling Locked" status
//! bar entry.
// shortcut: locked scrolling moves no other visible editor yet (`SyncScroll.onDidScroll`), ledger row scrollLocking.

use serde_json::json;

use super::Workbench;
use crate::commands::Outcome;
use crate::main_thread_status_bar::{StatusEntry, set_or_update_entry};

const ENTRY_ID: &str = "status.scrollLockingEnabled";
const TOGGLE: &str = "workbench.action.toggleLockedScrolling";
const HOLD: &str = "workbench.action.holdLockedScrolling";

impl Workbench {
    pub(super) fn register_scroll_locking_commands(&mut self) {
        self.commands.register(TOGGLE, |workbench, _, _, cx| {
            workbench.toggle_locked_scrolling();
            cx.notify();
            Outcome::done()
        });
        // Locked while its key is held; from anywhere else it toggles.
        self.commands.register(HOLD, |workbench, _, window, cx| {
            workbench.toggle_locked_scrolling();
            workbench.enable_keybinding_hold_mode(HOLD, Workbench::toggle_locked_scrolling, window, cx);
            cx.notify();
            Outcome::done()
        });
    }

    pub(super) fn locked_scrolling(&self) -> bool {
        self.status_entries.iter().any(|entry| entry.entry_id == ENTRY_ID)
    }

    /// `toggle` and `toggleStatusbarItem`: the prominent entry at priority 102 on the right while active.
    fn toggle_locked_scrolling(&mut self) {
        if self.locked_scrolling() {
            self.status_entries.retain(|entry| entry.entry_id != ENTRY_ID);
            return;
        }
        let entry = StatusEntry {
            entry_id: ENTRY_ID.into(),
            extension_id: None,
            id: ENTRY_ID.into(),
            name: "Scrolling Locked".into(),
            text: "Scrolling Locked".into(),
            tooltip: Some("Lock Scrolling Enabled".into()),
            command: Some(json!(TOGGLE)),
            color: None,
            background_color: None,
            kind: Some("prominent"),
            align_left: false,
            priority: 102.,
            secondary: 0,
            show_progress: false,
        };
        set_or_update_entry(&mut self.status_entries, entry);
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::host_sync::HostSync;
    use crate::languages::Languages;
    use crate::theme::load_theme;
    use crate::workbench::Workbench;

    #[gpui::test]
    fn toggling_adds_and_removes_the_status_entry(cx: &mut gpui::TestAppContext) {
        let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
        let themes = exthost::scan::scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
        let theme = load_theme(&[themes], "Dark Modern").unwrap();
        let (sender, _receiver) = std::sync::mpsc::channel();
        let (workbench, cx) = cx.add_window_view(|_, cx| Workbench::new(theme, app_root.clone(), None, Languages::new(&[]), crate::default_settings(), HostSync::new(sender), cx));
        workbench.update_in(cx, |workbench, window, cx| {
            drop(workbench.execute_command("workbench.action.toggleLockedScrolling", Vec::new(), window, cx));
            assert!(workbench.locked_scrolling());
            let entry = workbench.status_entries.iter().find(|entry| entry.entry_id == "status.scrollLockingEnabled").unwrap();
            assert_eq!((entry.text.as_str(), entry.kind, entry.align_left), ("Scrolling Locked", Some("prominent"), false));
            drop(workbench.execute_command("workbench.action.toggleLockedScrolling", Vec::new(), window, cx));
            assert!(!workbench.locked_scrolling());
        });
    }

    /// keybindingService.ts `enableKeybindingHoldMode`: a key bound to Hold Locked Scrolling locks while it is down,
    /// ignores its repeats, and unlocks on its key up; run from elsewhere, Hold toggles.
    #[gpui::test]
    fn a_held_key_locks_scrolling_until_it_goes_up(cx: &mut gpui::TestAppContext) {
        use gpui::{KeyDownEvent, KeyUpEvent, Keystroke};
        let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
        let themes = exthost::scan::scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
        let theme = load_theme(&[themes], "Dark Modern").unwrap();
        let (workbench, cx) = cx.add_window_view(|_, cx| {
            let mut workbench = Workbench::new(theme, app_root.clone(), None, Languages::new(&[]), crate::default_settings(), HostSync::new(std::sync::mpsc::channel().0), cx);
            let hold = crate::keybindings::Item::new(crate::keybindings::parse_keybinding("ctrl+alt+l"), super::HOLD, None, None, true);
            workbench.set_default_keybindings(vec![hold]);
            workbench.set_user_keybindings(Vec::new());
            workbench
        });
        workbench.update_in(cx, |workbench, window, cx| window.focus(&workbench.action_bar_focus("activity", "workbench.view.explorer", cx), cx));
        cx.run_until_parked();
        let keystroke = Keystroke::parse("ctrl-alt-l").unwrap();
        let locked = |cx: &mut gpui::VisualTestContext| workbench.read_with(cx, |workbench, _| workbench.locked_scrolling());
        cx.simulate_event(KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false });
        assert!(locked(cx), "the key down locks");
        cx.simulate_event(KeyDownEvent { keystroke: keystroke.clone(), is_held: true, prefer_character_input: false });
        assert!(locked(cx), "a repeat is ignored");
        cx.simulate_event(KeyUpEvent { keystroke });
        assert!(!locked(cx), "the key up unlocks");
        workbench.update_in(cx, |workbench, window, cx| drop(workbench.execute_command(super::HOLD, Vec::new(), window, cx)));
        assert!(locked(cx), "the command palette's Hold toggles");
        workbench.update(cx, |workbench, cx| workbench.reset_keybinding_hold_mode(cx));
        assert!(locked(cx), "without a held key there is no hold mode");
    }
}
