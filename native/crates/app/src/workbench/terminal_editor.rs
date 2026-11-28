//! terminalEditorService.ts, terminalEditorInput.ts and terminalEditor.ts: terminals the editor area shows, each
//! a `vscode-terminal` editor whose body is the instance's pane.

use std::path::{Path, PathBuf};

use gpui::{Context, Div, Rgba, Window, div, prelude::*, px};
use serde_json::{Value, json};

use super::Workbench;
use super::terminal_view::TerminalLocation;
use super::webview_panels::SIDE_GROUP;
use crate::commands::Outcome;
use crate::editor::{OpenEditor, TextDocument};
use crate::terminal::profiles::Profile;

/// network.ts `Schemas.vscodeTerminal`.
pub const TERMINAL_EDITOR_SCHEME: &str = "vscode-terminal";

/// Where `createTerminal({ location: { viewColumn } })` opens the editor.
#[derive(Clone, Copy)]
pub(super) enum EditorTarget {
    /// `ACTIVE_GROUP`: the active group, or an unlocked one when it is locked.
    Active,
    /// The active group even when it is locked (`CreateTerminalEditorSameGroup`).
    SameGroup,
    /// `SIDE_GROUP`.
    Side,
}

/// shortcut: the path is `/{instanceId}` without terminalUri.ts's workspace id segment and title fragment, enough
/// while nothing reads terminal editor resources back; add both when serializing terminal editors.
fn terminal_editor_path(id: u32) -> PathBuf {
    PathBuf::from(format!("/{id}"))
}

pub(super) fn terminal_editor_id(editor: &OpenEditor) -> Option<u32> {
    let document = editor.document();
    if document.scheme != TERMINAL_EDITOR_SCHEME {
        return None;
    }
    document.path.to_str()?.strip_prefix('/')?.parse().ok()
}

impl Workbench {
    pub(super) fn register_terminal_editor_actions(&mut self) {
        self.commands.register("workbench.action.createTerminalEditor", |workbench, _, window, cx| {
            workbench.create_terminal_editor(None, EditorTarget::Active, window, cx);
            Outcome::done()
        });
        self.commands.register("workbench.action.createTerminalEditorSameGroup", |workbench, _, window, cx| {
            workbench.create_terminal_editor(None, EditorTarget::SameGroup, window, cx);
            Outcome::done()
        });
        self.commands.register("workbench.action.createTerminalEditorSide", |workbench, _, window, cx| {
            workbench.create_terminal_editor(None, EditorTarget::Side, window, cx);
            Outcome::done()
        });
        self.commands.register("workbench.action.terminal.moveToEditor", |workbench, _, window, cx| {
            if let Some(id) = workbench.terminal_view.group_active_instance_id() {
                workbench.move_terminal_to_editor(id, window, cx);
            }
            Outcome::done()
        });
        self.commands.register("workbench.action.terminal.moveToTerminalPanel", |workbench, _, window, cx| {
            if let Some(id) = workbench.active_terminal_editor() {
                workbench.move_terminal_to_panel(id, window, cx);
            }
            Outcome::done()
        });
    }

    /// `terminalEditorService.activeInstance`: the terminal of the active editor.
    pub(super) fn active_terminal_editor(&self) -> Option<u32> {
        terminal_editor_id(self.editors.active()?)
    }

    /// `createTerminal({ location: { viewColumn } })`: the instance joins no group and opens as an editor.
    pub(super) fn create_terminal_editor(&mut self, profile: Option<Profile>, target: EditorTarget, window: &mut Window, cx: &mut Context<Self>) {
        let profile = profile.unwrap_or_else(|| self.default_terminal_profile());
        let launch = self.shell_launch_config(&profile, self.terminal_initial_cwd());
        let id = self.add_terminal_at(launch, TerminalLocation::Editor, window, cx);
        self.open_terminal_editor(id, target, window, cx);
    }

    /// terminalService.ts `moveToEditor`: the pane leaves its group, which hides the panel when it was the last one.
    pub(super) fn move_terminal_to_editor(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal_view.editor_instances.contains(&id) {
            return;
        }
        self.terminal_view.remove_from_groups(id);
        if self.terminal_view.groups.is_empty() {
            self.hide_terminal_view_on_last_closed(cx);
        }
        self.open_terminal_editor(id, EditorTarget::Active, window, cx);
    }

    /// terminalService.ts `moveToTerminalView`: the editor closes without killing the instance, which becomes a group
    /// of its own in the shown panel.
    pub(super) fn move_terminal_to_panel(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal_view.editor_instances.retain(|instance| *instance != id);
        self.close_terminal_editor(id, cx);
        self.terminal_view.add_group(id);
        self.terminal_view.set_active(id);
        self.show_terminal_tab(window, cx);
        cx.notify();
    }

    /// terminalEditorService.ts `openEditor`.
    fn open_terminal_editor(&mut self, id: u32, target: EditorTarget, window: &mut Window, cx: &mut Context<Self>) {
        let path = terminal_editor_path(id);
        match target {
            EditorTarget::Active => self.leave_locked_group(TERMINAL_EDITOR_SCHEME, &path),
            EditorTarget::SameGroup => {}
            EditorTarget::Side => {
                if let Some(group) = self.webview_target_group(&json!(SIDE_GROUP)) {
                    self.activate_group(group);
                }
            }
        }
        self.terminal_view.editor_instances.push(id);
        let document = TextDocument::from_text(TERMINAL_EDITOR_SCHEME, &path, "", "utf8".into(), None, &self.languages, &self.settings.lock().unwrap());
        self.editors.open(document, false);
        self.terminal_view.set_active(id);
        self.editors_changed(cx);
        window.focus(&self.terminal_view.focus, cx);
        self.sync_terminals_to_host();
        cx.notify();
    }

    /// Closes every editor of `id`'s terminal, as `detachInstance` and the instance's disposal do.
    pub(super) fn close_terminal_editor(&mut self, id: u32, cx: &mut Context<Self>) {
        let path = terminal_editor_path(id);
        for group in self.editors.group_ids_mru() {
            self.with_group(group, |workbench| {
                while let Some(index) = workbench.editors.editors.iter().position(|editor| editor.document().is(TERMINAL_EDITOR_SCHEME, &path)) {
                    workbench.editors.close(index);
                }
            });
        }
        self.editors_changed(cx);
    }

    /// After a change of the editors: the active terminal editor's instance is the active one
    /// (`onDidActiveEditorChange`), and the terminal of a closed terminal editor is killed (`TerminalEditorInput.dispose`).
    pub(super) fn sync_terminal_editors(&mut self, cx: &mut Context<Self>) {
        match self.active_terminal_editor() {
            Some(id) => self.terminal_view.set_active(id),
            None => self.terminal_view.active_editor = None,
        }
        let others = self.editors.other_groups.iter().flat_map(|group| &group.editors);
        let open: Vec<u32> = self.editors.editors.iter().chain(others).filter_map(terminal_editor_id).collect();
        self.host.terminal_tabs = open.iter().map(|id| (terminal_editor_path(*id), self.terminal_editor_name(&terminal_editor_path(*id)))).collect();
        let closed: Vec<u32> = self.terminal_view.editor_instances.iter().copied().filter(|id| !open.contains(id)).collect();
        let Some(main_window) = self.auxiliary_windows.main_window.filter(|_| !closed.is_empty()) else { return };
        let workbench = cx.entity();
        cx.defer(move |cx| {
            let _ = main_window.update(cx, |_, window, cx| {
                workbench.update(cx, |workbench, cx| {
                    for id in closed {
                        workbench.kill_terminal(id, window, cx);
                    }
                })
            });
        });
    }

    /// `TerminalEditorInput.getName`: the instance's title.
    pub(super) fn terminal_editor_name(&self, path: &Path) -> String {
        let id = path.to_str().and_then(|path| path.strip_prefix('/')).and_then(|id| id.parse().ok());
        id.and_then(|id| self.terminal_view.instance(id)).map(|instance| instance.title()).unwrap_or_default()
    }

    /// `TerminalEditorInput.getIcon`: the instance's icon.
    pub(super) fn terminal_editor_icon(&self, editor: &OpenEditor, foreground: Rgba) -> Option<Div> {
        let instance = self.terminal_view.instance(terminal_editor_id(editor)?)?;
        Some(self.terminal_instance_icon(instance, foreground))
    }

    /// terminalMenus.ts `EditorTitle` navigation: New Terminal (order 0) with terminalEditor.ts's profile dropdown.
    pub(super) fn terminal_editor_title_action(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        self.active_terminal_editor()?;
        let foreground = self.color("icon.foreground");
        let new = self.search_action("add", "workbench.action.createTerminalEditorSameGroup", true, cx);
        let chevron = self.terminal_profile_chevron(foreground, vec![json!({ "location": { "viewColumn": -1 } })], cx);
        // The fixed width of terminal_view.rs's panel title pair: taffy sizes a row with a negative-margin child to 0.
        Some(div().w(px(35.)).flex_none().flex().items_center().child(new).child(chevron).into_any_element())
    }

    /// terminalEditor.ts: the instance's pane fills the editor, on `terminal.background` over the editor's.
    pub(super) fn terminal_editor_body(&self, editor: &OpenEditor, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let id = terminal_editor_id(editor).expect("a terminal editor's resource names its instance");
        // `TerminalEditor.focus`: the editor's focus is its terminal's.
        if self.editor_focus.is_focused(window) {
            cx.defer_in(window, |workbench, window, cx| window.focus(&workbench.terminal_view.focus, cx));
        }
        let view = &self.terminal_view;
        let background = self.theme.color("terminal.background").unwrap_or(self.color("editor.background"));
        let focused = view.focus.is_focused(window) && view.active_instance_id() == Some(id);
        let shows_widgets = view.active_instance_id() == Some(id) && view.active_editor.is_some();
        let mut pane = div().id("terminal-editor").track_focus(&view.focus).relative().flex_1().min_h_0().flex().bg(background).child(self.terminal_pane(id, false, self.color("terminal.border"), focused, cx));
        if shows_widgets {
            pane = pane.children(self.terminal_find_widget(window, cx)).children(self.terminal_suggest_widget(window, cx));
        }
        div().flex_1().min_h_0().flex().child(pane)
    }
}

#[cfg(test)]
mod tests;

/// `newWithProfile`'s `location` argument: an editor location (`TerminalLocation.Editor` or a `viewColumn`).
pub(super) fn profile_location_is_editor(args: &[Value]) -> bool {
    let location = args.first().map(|args| &args["location"]);
    location.is_some_and(|location| location.is_object() || *location == json!(2))
}
