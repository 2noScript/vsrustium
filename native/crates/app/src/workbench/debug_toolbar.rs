//! The floating debug toolbar (debugToolBar.ts): the `MenuId.DebugToolBar` actions over the window while a
//! session runs, dragged by its gripper and stored at `debug.actionswidgetposition`.

use gpui::{ClickEvent, Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, Window, div, prelude::*, px};

use std::collections::HashMap;

use serde_json::Value;

use super::Workbench;
use super::hover::{HoverContent, HoverOptions};
use crate::debug::session::State;
use crate::menus::{CommandIcon, MenuAction, MenuId, menu_actions};

const DEBUG_STATUS_ID: &str = "status.debug";
const POSITION_KEY: &str = "debug.actionswidgetposition";
const Y_KEY: &str = "debug.actionswidgety";
const HEIGHT: f32 = 28.;
const ACTION_WIDTH: f32 = 26.;
const DRAG_AREA_WIDTH: f32 = 20.;

/// The drag that moves the toolbar: the pointer and the toolbar's x fraction and y where it started, and where
/// it is now; the position is stored when the button is released.
#[derive(Clone, Copy, Default)]
pub struct ToolbarDrag {
    origin: (f32, f32),
    start: (f32, f32),
    current: (f32, f32),
}

/// debugIcons.ts: the codicons of the toolbar's own commands.
const COMMAND_ICONS: [(&str, &str); 10] = [
    ("workbench.action.debug.continue", "debug-continue"),
    ("workbench.action.debug.pause", "debug-pause"),
    ("workbench.action.debug.stepOver", "debug-step-over"),
    ("workbench.action.debug.stepInto", "debug-step-into"),
    ("workbench.action.debug.stepOut", "debug-step-out"),
    ("workbench.action.debug.stepBack", "debug-step-back"),
    ("workbench.action.debug.reverseContinue", "debug-reverse-continue"),
    ("workbench.action.debug.restart", "debug-restart"),
    ("workbench.action.debug.stop", "debug-stop"),
    ("workbench.action.debug.disconnect", "debug-disconnect"),
];

/// debugColors.ts: the toolbar codicons' colors, by codicon.
const ICON_COLORS: [(&str, &str); 10] = [
    ("debug-continue", "debugIcon.continueForeground"),
    ("debug-pause", "debugIcon.pauseForeground"),
    ("debug-step-over", "debugIcon.stepOverForeground"),
    ("debug-step-into", "debugIcon.stepIntoForeground"),
    ("debug-step-out", "debugIcon.stepOutForeground"),
    ("debug-step-back", "debugIcon.stepBackForeground"),
    ("debug-reverse-continue", "debugIcon.reverseContinueForeground"),
    ("debug-restart", "debugIcon.restartForeground"),
    ("debug-stop", "debugIcon.stopForeground"),
    ("debug-disconnect", "debugIcon.disconnectForeground"),
];

impl Workbench {
    /// debugToolBar.ts: `getFlatActionBarActions` of `MenuId.DebugToolBar`, the workbench's and the extensions' items.
    fn debug_toolbar_actions(&self, context: &HashMap<String, Value>) -> Vec<(String, String, bool)> {
        let mut actions = Vec::new();
        for action in menu_actions(&self.menus, MenuId::DebugToolBar, context) {
            if let MenuAction::Command { id, title, enabled, .. } = action {
                actions.push((id, title, enabled));
            }
        }
        actions
    }

    /// The action's codicon colored as debugColors.ts colors it, an extension command's icon, else its title.
    fn debug_toolbar_icon(&self, id: &str, title: &str, enabled: bool) -> Div {
        let disabled = self.color("disabledForeground");
        if let Some((_, codicon)) = COMMAND_ICONS.iter().find(|(command, _)| *command == id) {
            let color = ICON_COLORS.iter().find(|(icon, _)| icon == codicon).map(|(_, color)| self.color(color)).expect("every toolbar codicon has a color");
            return self.icon(codicon, 22., 16., if enabled { color } else { disabled });
        }
        let foreground = if enabled { self.foreground_or("icon.foreground") } else { disabled };
        match self.command_icons.get(id) {
            Some(CommandIcon::Codicon(name)) => {
                let color = ICON_COLORS.iter().find(|(icon, _)| icon == name).filter(|_| enabled).map(|(_, color)| self.color(color)).unwrap_or(foreground);
                self.icon(name, 22., 16., color)
            }
            icon => self.command_icon(icon, title, foreground),
        }
    }

    fn debug_toolbar_position(&self) -> (f32, f32) {
        if let Some(drag) = self.debug_view.toolbar_drag {
            return drag.current;
        }
        let storage = self.profile_storage.lock().unwrap();
        let x = storage.get(POSITION_KEY).and_then(|value| value.parse::<f32>().ok()).filter(|x| !x.is_nan()).unwrap_or(0.5);
        let y = storage.get(Y_KEY).and_then(|value| value.parse::<f32>().ok()).unwrap_or(0.);
        (x, y)
    }

    fn store_debug_toolbar_position(&mut self, x: f32, y: f32) {
        let mut storage = self.profile_storage.lock().unwrap();
        storage.set(POSITION_KEY, x.to_string());
        storage.set(Y_KEY, y.to_string());
    }

    /// The toolbar while a session runs and `debug.toolBarLocation` is `floating`.
    pub(super) fn debug_toolbar(&self, window: &Window, cx: &mut Context<Self>) -> Option<gpui::Stateful<Div>> {
        if self.debug.state() == State::Inactive || self.setting("debug.toolBarLocation").as_str().unwrap_or("floating") != "floating" {
            return None;
        }
        if !self.debug.sessions.is_empty() && self.debug.sessions.iter().all(|session| session.options["suppressDebugToolbar"] == true) {
            return None;
        }
        let context = self.key_context(window);
        let actions = self.debug_toolbar_actions(&context);
        let width = 2. + DRAG_AREA_WIDTH + actions.len() as f32 * ACTION_WIDTH;
        let window_width = f32::from(window.viewport_size().width);
        let (x, y) = self.debug_toolbar_position();
        // debugToolBar.ts `yRange`: from the top to the bottom of the title bar and the editor tabs.
        let y = y.clamp(0., 28. + 35.);
        let left = (x * window_width - width / 2.).clamp(0., (window_width - width).max(0.));
        let mut bar = div()
            .id("debug-toolbar")
            .absolute()
            .left(px(left))
            .top(px(y))
            .h(px(HEIGHT))
            .pl(px(2.))
            .flex()
            .items_center()
            .rounded(px(8.))
            .bg(self.color("debugToolBar.background"))
            .shadow(vec![gpui::BoxShadow { color: self.color("widget.shadow").into(), offset: gpui::point(px(0.), px(2.)), blur_radius: px(8.), spread_radius: px(0.), inset: false }])
            .when_some(self.theme.color("contrastBorder"), |bar, border| bar.border_1().border_color(border))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                self.icon("gripper", DRAG_AREA_WIDTH, 16., self.foreground_or("icon.foreground"))
                    .id("debug-toolbar-drag-area")
                    .opacity(0.5)
                    .cursor_grab()
                    .on_mouse_down(MouseButton::Left, cx.listener(move |workbench, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        // Double click on the gripper centers the toolbar again (#8250).
                        if event.click_count == 2 {
                            workbench.store_debug_toolbar_position(0.5, 0.);
                            cx.notify();
                            return;
                        }
                        let (x, y) = workbench.debug_toolbar_position();
                        workbench.debug_view.toolbar_drag = Some(ToolbarDrag { origin: (f32::from(event.position.x), f32::from(event.position.y)), start: (x, y), current: (x, y) });
                    })),
            );
        for (command, title, enabled) in actions {
            let tooltip = self.keybindings.resolver.append_keybinding(&title, &command, &context);
            bar = bar.child(
                self.debug_toolbar_icon(&command, &title, enabled)
                    .id(gpui::SharedString::from(format!("debug-toolbar-{command}")))
                    .mr(px(4.))
                    .rounded(px(4.))
                    .child(self.hover_target(gpui::SharedString::from(format!("debug-toolbar-hover-{command}")), HoverContent::Text(tooltip), HoverOptions::mouse()))
                    .when(enabled, |item| {
                        item.cursor_pointer().hover(|item| item.bg(self.color("toolbar.hoverBackground"))).on_click(cx.listener(move |workbench, _: &ClickEvent, window, cx| {
                            workbench.execute_command(&command, Vec::new(), window, cx);
                        }))
                    }),
            );
        }
        Some(bar)
    }

    /// statusbarColorProvider.ts `isStatusbarInDebugMode` with `debug.enableStatusBarColor`.
    pub(super) fn statusbar_in_debug_mode(&self) -> bool {
        let state = self.debug.state();
        if self.setting("debug.enableStatusBarColor") == false || state == State::Inactive || state == State::Initializing {
            return false;
        }
        !self.debug.sessions.iter().all(|session| session.options["suppressDebugStatusbar"] == true || session.configuration["noDebug"] == true)
    }

    /// debugStatus.ts: the `status.debug` entry with the selected configuration, by `debug.showInStatusBar`.
    pub(crate) fn update_debug_status(&mut self) {
        let shown = self.status_entries.iter().any(|entry| entry.entry_id == DEBUG_STATUS_ID);
        let show = match self.setting("debug.showInStatusBar").as_str() {
            Some("always") => true,
            Some("never") => false,
            _ => shown || self.debug.first_session_started,
        };
        if !show {
            self.status_entries.retain(|entry| entry.entry_id != DEBUG_STATUS_ID);
            return;
        }
        let (folder, name) = self.selected_launch();
        let mut text = name.unwrap_or_default();
        if let Some(folder) = folder.filter(|_| !text.is_empty() && self.workspace_folders().len() > 1) {
            text = format!("{text} ({})", folder.file_name().unwrap_or_default().to_string_lossy());
        }
        let entry = crate::main_thread_status_bar::StatusEntry {
            entry_id: DEBUG_STATUS_ID.into(),
            extension_id: None,
            id: DEBUG_STATUS_ID.into(),
            name: "Debug".into(),
            text: format!("$(debug-alt-small) {text}"),
            tooltip: Some("Select and Start Debug Configuration".into()),
            command: Some(serde_json::json!("workbench.action.debug.selectandstart")),
            color: None,
            background_color: None,
            kind: None,
            align_left: true,
            priority: 30.,
            secondary: 0,
            show_progress: false,
        };
        crate::main_thread_status_bar::set_or_update_entry(&mut self.status_entries, entry);
    }

    /// The pointer moves over the window while the gripper is held.
    pub(super) fn drag_debug_toolbar(&mut self, event: &MouseMoveEvent, window: &Window, cx: &mut Context<Self>) {
        if self.debug_view.toolbar_drag.is_none() {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.end_debug_toolbar_drag();
            return;
        }
        let window_width = f32::from(window.viewport_size().width);
        let drag = self.debug_view.toolbar_drag.as_mut().expect("checked above");
        let x = drag.start.0 + (f32::from(event.position.x) - drag.origin.0) / window_width;
        let y = drag.start.1 + f32::from(event.position.y) - drag.origin.1;
        drag.current = (x.clamp(0., 1.), y.clamp(0., 28. + 35.));
        cx.notify();
    }

    pub(super) fn end_debug_toolbar_drag(&mut self) {
        let Some(drag) = self.debug_view.toolbar_drag.take() else { return };
        self.store_debug_toolbar_position(drag.current.0, drag.current.1);
    }
}
