//! activitybarPart.ts `fillContextMenuActions`: the activity bar's context menu. compositeBar.ts `getContextMenuActions`
//! lists the view containers, checked while pinned, then globalCompositeBar.ts's Accounts toggle and
//! `getActivityBarContextMenuActions`.

use std::collections::HashMap;

use gpui::{Bounds, Context, Pixels, Point, Window};
use serde_json::{Value, json};

use super::Workbench;
use super::search_view::SideBarView;
use super::side_bar::VIEW_CONTAINERS;
use crate::commands::Outcome;
use crate::menus::{MenuAction, MenuId, menu_actions};

/// compositeBar.ts `CompositeBarModel` items, stored by paneCompositeBar.ts as `{ id, pinned, visible }`.
const PINNED_CONTAINERS_KEY: &str = "workbench.activity.pinnedViewlets2";
/// globalCompositeBar.ts `ACCOUNTS_VISIBILITY_PREFERENCE_KEY`.
const ACCOUNTS_VISIBILITY_KEY: &str = "workbench.activity.showAccounts";
const TOGGLE_PINNED_PREFIX: &str = "workbench.action.activityBar.togglePinned.";

impl Workbench {
    /// The containers the activity bar can show (`visibleItems`), pinned or not, in its order: id and title.
    pub(super) fn activity_bar_containers(&self) -> Vec<(&'static str, &'static str)> {
        let mut containers: Vec<_> = VIEW_CONTAINERS.into_iter().filter(|(_, _, _, command, _)| !self.container_hidden_if_empty(command) && self.container_location(command) == super::layout::Part::SideBar).map(|(_, _, title, command, _)| (command, title)).collect();
        if self.testing_container_shown() && self.container_location(super::view_locations::TESTING_CONTAINER) == super::layout::Part::SideBar {
            containers.push(("workbench.view.testing", "Testing"));
        }
        for container in &self.tree_views.containers {
            if self.container_location(container.id) == super::layout::Part::SideBar && !self.shown_views_of(&container.key).is_empty() {
                containers.push((container.id, super::tree_view::static_id(&container.title)));
            }
        }
        for id in self.generated_containers_in(super::layout::Part::SideBar) {
            containers.push((id, super::tree_view::static_id(&self.container_title(id))));
        }
        containers
    }

    /// The containers unpinned from the activity bar.
    pub(super) fn unpinned_containers(&self) -> Vec<String> {
        let storage = self.profile_storage.lock().unwrap();
        let items: Vec<Value> = storage.get(PINNED_CONTAINERS_KEY).and_then(|stored| serde_json::from_str(stored).ok()).unwrap_or_default();
        items.into_iter().filter(|item| item["pinned"] == false).filter_map(|item| item["id"].as_str().map(str::to_owned)).collect()
    }

    pub(super) fn show_activity_bar_context_menu(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let context = self.key_context(window);
        let containers = self.activity_bar_containers();
        let unpinned = self.unpinned_containers();
        let pinned_count = containers.iter().filter(|(id, _)| !unpinned.iter().any(|other| other == id)).count();
        let mut actions = Vec::new();
        let mut keybinding_commands = HashMap::new();
        for (id, title) in containers {
            let command = format!("{TOGGLE_PINNED_PREFIX}{id}");
            if self.commands.get(&command).is_none() {
                self.commands.register(command.clone(), move |workbench, _, window, cx| {
                    workbench.toggle_container_pinned(id, window, cx);
                    Outcome::done()
                });
            }
            let pinned = !unpinned.iter().any(|other| other == id);
            keybinding_commands.insert(command.clone(), id.to_owned());
            actions.push(MenuAction::Command { id: command, title: title.to_owned(), enabled: !pinned || pinned_count > 1, checked: pinned, alt: None });
        }
        actions.push(MenuAction::Separator);
        // Unchecked unless toggled: the port has no accounts UI (port/notes.md), as if upstream's default were false.
        let accounts_visible = self.profile_storage.lock().unwrap().get(ACCOUNTS_VISIBILITY_KEY) == Some("true");
        actions.push(MenuAction::Command { id: "toggleAccountsVisibility".into(), title: "Accounts".into(), enabled: true, checked: accounts_visible, alt: None });
        actions.push(MenuAction::Separator);
        let position_actions = menu_actions(&self.menus, MenuId::ActivityBarPositionMenu, &context).into_iter().filter(|action| !matches!(action, MenuAction::Separator)).collect();
        actions.push(MenuAction::Submenu { title: "Activity Bar Position".into(), actions: position_actions, checked: false });
        if self.setting("workbench.activityBar.location") == "default" {
            let compact = self.setting("workbench.activityBar.compact") == true;
            let size = |id: &str, title: &str, checked: bool| MenuAction::Command { id: id.into(), title: title.into(), enabled: true, checked, alt: None };
            let sizes = vec![size("workbench.action.activityBar.size.default", "Default", !compact), size("workbench.action.activityBar.size.compact", "Compact", compact)];
            actions.push(MenuAction::Submenu { title: "Activity Bar Size".into(), actions: sizes, checked: false });
        }
        let side_bar_right = self.arrangement().side_bar == super::layout::Position::Right;
        let title = if side_bar_right { "Move Primary Side Bar Left" } else { "Move Primary Side Bar Right" };
        actions.push(MenuAction::Command { id: "workbench.action.toggleSidebarPosition".into(), title: title.into(), enabled: true, checked: false, alt: None });
        self.show_context_menu_with_keybindings(actions, &keybinding_commands, &context, Bounds::new(position, Default::default()), window, cx);
    }

    pub(super) fn register_activity_bar_context_menu_commands(&mut self) {
        self.commands.register("toggleAccountsVisibility", |workbench, _, _, cx| {
            let mut storage = workbench.profile_storage.lock().unwrap();
            let visible = storage.get(ACCOUNTS_VISIBILITY_KEY) == Some("true");
            storage.set(ACCOUNTS_VISIBILITY_KEY, (!visible).to_string());
            drop(storage);
            cx.notify();
            Outcome::done()
        });
        for (command, compact) in [("workbench.action.activityBar.size.default", false), ("workbench.action.activityBar.size.compact", true)] {
            self.commands.register(command, move |workbench, _, _, cx| {
                workbench.update_setting("workbench.activityBar.compact", json!(compact));
                cx.notify();
                Outcome::done()
            });
        }
    }

    /// compositeBar.ts `pin` and `unpin`; unpinning the open container opens the default one (`resetActiveComposite`).
    fn toggle_container_pinned(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let containers = self.activity_bar_containers();
        let mut unpinned = self.unpinned_containers();
        let was_pinned = !unpinned.iter().any(|other| other == id);
        match was_pinned {
            true => unpinned.push(id.to_owned()),
            false => unpinned.retain(|other| other != id),
        }
        let items: Vec<_> = containers.iter().map(|(container, _)| json!({ "id": container, "pinned": !unpinned.iter().any(|other| other == container), "visible": true })).collect();
        self.profile_storage.lock().unwrap().set(PINNED_CONTAINERS_KEY, json!(items).to_string());
        if was_pinned && self.active_activity_container() == Some(id) {
            let default = VIEW_CONTAINERS[0].3;
            let next = if default != id && !unpinned.iter().any(|other| other == default) { Some(default) } else { containers.iter().map(|(container, _)| *container).find(|container| *container != id && !unpinned.iter().any(|other| other == container)) };
            if let Some(next) = next {
                self.execute_command(next, Vec::new(), window, cx);
            }
        }
        cx.notify();
    }

    fn active_activity_container(&self) -> Option<&'static str> {
        if !self.side_bar_visible() {
            return None;
        }
        match self.side_bar_view {
            SideBarView::Testing => Some("workbench.view.testing"),
            SideBarView::Contributed(id) | SideBarView::Generated(id) => Some(id),
            view => VIEW_CONTAINERS.into_iter().find(|container| container.4 == Some(view)).map(|container| container.3),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use exthost::scan::scan_extension;
    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};
    use storage::Storage;

    use crate::host_sync::HostSync;
    use crate::languages::Languages;
    use crate::menus::MenuAction;
    use crate::theme::load_theme;
    use crate::workbench::Workbench;

    fn right_click_explorer_icon(workbench: &gpui::Entity<Workbench>, cx: &mut VisualTestContext) -> Vec<(String, bool, bool, Option<String>)> {
        cx.update(|window, cx| drop(window.draw(cx)));
        let icon = cx.debug_bounds("workbench.view.explorer").expect("the Explorer icon").center();
        cx.simulate_mouse_down(icon, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(icon, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        let items = workbench.read_with(cx, |workbench, _| {
            let menu = workbench.context_menu.as_ref().expect("a context menu shows");
            menu.levels[0].actions.iter().map(|action| match action {
                MenuAction::Command { id, title, enabled, checked, .. } => (title.clone(), *enabled, *checked, menu.keybindings.get(id).cloned()),
                MenuAction::Submenu { title, .. } => (format!("{title} >"), true, false, None),
                MenuAction::Separator => ("---".into(), false, false, None),
            }).collect()
        });
        cx.simulate_keystrokes("escape");
        items
    }

    /// activitybarPart.ts `fillContextMenuActions` as the reference shows it (port/fixtures/ui-pair/icons/activity-bar-menu.json):
    /// the containers checked while pinned with their keybindings, Accounts, then the activity bar's own actions.
    /// Unpinning a container hides its icon and leaves the last pinned one disabled.
    #[gpui::test]
    fn the_activity_bar_context_menu_pins_view_containers(cx: &mut TestAppContext) {
        let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
        let themes = scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
        let theme = load_theme(&[themes], "Dark Modern").unwrap();
        let dir = std::env::temp_dir().join(format!("code-gpui-activity-bar-menu-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (workbench, cx) = cx.add_window_view(|_, cx| {
            let mut workbench = Workbench::new(theme, app_root.clone(), None, Languages::new(&[]), crate::default_settings(), HostSync::new(std::sync::mpsc::channel().0), cx);
            workbench.load_keybindings(crate::keybindings::default_keybindings(&[]), dir.join("keybindings.json"));
            let storage = Arc::new(Mutex::new(Storage::in_memory()));
            workbench.restore_profile_state(storage.clone(), storage);
            workbench
        });
        cx.run_until_parked();
        let item = |title: &str, checked: bool, keybinding: Option<&str>| (title.to_owned(), true, checked, keybinding.map(str::to_owned));
        let separator = ("---".to_owned(), false, false, None);
        let rest = [separator.clone(), item("Accounts", false, None), separator, item("Activity Bar Position >", false, None), item("Activity Bar Size >", false, None), item("Move Primary Side Bar Right", false, None)];
        let containers = [item("Explorer", true, Some("⇧⌘E")), item("Search", true, Some("⇧⌘F")), item("Source Control", true, Some("⌃⇧G")), item("Run and Debug", true, Some("⇧⌘D")), item("Extensions", true, Some("⇧⌘X"))];
        assert_eq!(right_click_explorer_icon(&workbench, cx), [containers.as_slice(), rest.as_slice()].concat());

        workbench.update_in(cx, |workbench, window, cx| {
            let _ = workbench.execute_command("workbench.action.activityBar.togglePinned.workbench.view.search", Vec::new(), window, cx);
        });
        cx.update(|window, cx| drop(window.draw(cx)));
        assert!(cx.debug_bounds("workbench.view.search").is_none(), "an unpinned container leaves the bar");
        assert_eq!(right_click_explorer_icon(&workbench, cx)[1], item("Search", false, Some("⇧⌘F")));

        for id in ["workbench.view.scm", "workbench.view.debug", "workbench.view.extensions"] {
            workbench.update_in(cx, |workbench, window, cx| {
                let _ = workbench.execute_command(&format!("workbench.action.activityBar.togglePinned.{id}"), Vec::new(), window, cx);
            });
        }
        assert_eq!(right_click_explorer_icon(&workbench, cx)[0], ("Explorer".to_owned(), false, true, Some("⇧⌘E".to_owned())), "the last pinned container stays");
    }
}
