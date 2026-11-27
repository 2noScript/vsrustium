//! workbench/contrib/update (update.ts `UpdateContribution` and `ProductContribution`, update.contribution.ts) over
//! the app's update service (`crate::update`): the update commands, the Manage menu's update items (menus.rs, group
//! `7_update`) and badge, "There are currently no updates available." after an explicit check, the error of an
//! explicit check, and the release notes prompt after an update. The title bar's update entry and tooltip
//! (updateTitleBarEntry.ts) are not ported: the port behaves as upstream with `update.titleBar: false`, which shows
//! an error as the notification upstream showed before the title bar entry (update.ts before #306251).

use gpui::{Context, PromptLevel, Window};

use super::Workbench;
use super::lifecycle::quit_all_windows;
use crate::commands::Outcome;
use crate::notifications::{Notification, Severity};
use crate::update::State;

impl Workbench {
    pub fn register_update_actions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let service = crate::update::service(cx);
        self.update_state = service.read(cx).state().clone();
        cx.subscribe_in(&service, window, |workbench, _, state, window, cx| workbench.update_state_changed(state, window, cx)).detach();
        for id in ["update.check", "update.checkForUpdate"] {
            self.commands.register(id, |_, _, _, cx| {
                crate::update::service(cx).update(cx, |service, cx| service.check_for_updates(true, cx));
                Outcome::done()
            });
        }
        // The disabled menu items' commands, and applyUpdate, which does nothing on macOS.
        for id in ["update.checking", "update.downloading", "update.install", "update.installUpdate"] {
            self.commands.register(id, |_, _, _, _| Outcome::done());
        }
        for id in ["update.restart", "update.restartToUpdate"] {
            self.commands.register(id, |_, _, window, cx| {
                quit_and_install(window, cx);
                Outcome::done()
            });
        }
    }

    /// Hands `update.mode` and `update.releaseChannel` to the service on every render, as `onDidChangeConfiguration`
    /// reconfigures upstream's; the service ignores an unchanged mode.
    pub(super) fn sync_update_settings(&mut self, cx: &mut Context<Self>) {
        let mode = self.setting("update.mode");
        let channel = self.setting("update.releaseChannel");
        let service = crate::update::service(cx);
        service.update(cx, |service, cx| service.reconfigure(mode.as_str().unwrap_or("default"), channel.as_str().unwrap_or("latest"), cx));
    }

    /// `onUpdateStateChange`.
    fn update_state_changed(&mut self, state: &State, window: &mut Window, cx: &mut Context<Self>) {
        match state {
            State::Idle { error: Some(error), .. } => {
                if let Some(message) = preprocess_error(error) {
                    let mut notification = Notification::new(Severity::Error, message);
                    notification.source = Some("Update Service".into());
                    notification.legacy_links = true;
                    self.notify(notification);
                }
            }
            // Shown by the window that had the focus last.
            State::Idle { not_available: true, .. } if window.is_window_active() => {
                let _ = window.prompt(PromptLevel::Info, "There are currently no updates available.", None, &["OK"], cx);
            }
            _ => {}
        }
        self.update_state = state.clone();
        cx.notify();
    }

    /// `updateBadge` on the Manage item: 1 while an update waits, a progress badge while checking or downloading;
    /// its description joins the item's hover title.
    pub(super) fn update_badge(&self) -> Option<(Option<String>, String)> {
        let name = crate::product::get("nameShort").as_str().unwrap_or("VSRustium");
        match &self.update_state {
            State::Downloaded { .. } | State::Ready { .. } => Some((Some("1".into()), format!("New {name} update available."))),
            State::CheckingForUpdates { .. } => Some((None, format!("Checking for {name} updates..."))),
            State::Downloading { .. } => Some((None, format!("Downloading {name} update..."))),
            _ => None,
        }
    }

    /// `ProductContribution`: after an update to a new major or minor version, with `update.showReleaseNotes` on and
    /// `update.showPostInstallInfo` off, the release notes. The port has no release notes editor
    /// (releaseNotesEditor.ts), so this is the editor's fallback: a prompt that opens product.json `releaseNotesUrl`.
    pub(crate) fn show_release_notes_after_update(&mut self, cx: &mut Context<Self>) {
        const KEY: &str = "releaseNotes/lastVersion";
        let current = crate::product::get("version").as_str().unwrap_or_default().to_owned();
        let last = self.application_storage.lock().unwrap().get(KEY).map(str::to_owned);
        self.application_storage.lock().unwrap().set(KEY, current.clone());
        let (Some(last), Some(url)) = (last, crate::product::get("releaseNotesUrl").as_str()) else { return };
        let wanted = self.setting("update.showReleaseNotes") == true && self.setting("update.showPostInstallInfo") != true;
        if !wanted || !is_major_minor_update(&last, &current) {
            return;
        }
        let message = format!("Welcome to {} v{current}! Would you like to read the Release Notes?", crate::product::name_long());
        let reply = self.prompt_notification(Severity::Info, message, &["Release Notes"]);
        let url = url.to_owned();
        cx.spawn(async move |_, cx| {
            if let Ok(Ok(choice)) = reply.await
                && choice == 0
            {
                let _ = cx.update(|cx| cx.open_url(&url));
            }
        })
        .detach();
    }
}

/// `quitAndInstall`: Restarting, then every window's shutdown; a veto puts Ready back. The helper starts when the
/// app quits (`UpdateService::install_on_quit`).
fn quit_and_install(window: &mut Window, cx: &mut Context<Workbench>) {
    let service = crate::update::service(cx);
    if !service.update(cx, |service, cx| service.begin_restart(cx)) {
        return;
    }
    cx.spawn_in(window, async move |_, cx| {
        if !quit_all_windows(cx).await {
            let _ = service.update(cx, |service, cx| service.cancel_restart(cx));
        }
    })
    .detach();
}

/// updateUtils.ts `preprocessError`: network drops are not shown; Squirrel's read-only hint points at quarantine.
fn preprocess_error(error: &str) -> Option<String> {
    let lower = error.to_lowercase();
    if lower.contains("the request timed out") || lower.contains("the network connection was lost") {
        return None;
    }
    Some(error.replace(
        "See https://github.com/Squirrel/Squirrel.Mac/issues/182 for more information",
        "This might mean the application was put on quarantine by macOS. See [this link](https://github.com/microsoft/vscode/issues/7426#issuecomment-425093469) for more information",
    ))
}

/// update.ts `isMajorMinorUpdate` over updateUtils.ts `tryParseVersion` (`major.minor.patch` at the start).
fn is_major_minor_update(before: &str, after: &str) -> bool {
    let parse = |version: &str| -> Option<(u64, u64)> {
        let mut parts = version.split(['.', '-']);
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        parts.next()?.parse::<u64>().ok()?;
        Some((major, minor))
    };
    let (Some(before), Some(after)) = (parse(before), parse(after)) else { return false };
    before.0 < after.0 || before.1 < after.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_notes_follow_a_major_or_minor_update_only() {
        assert!(is_major_minor_update("1.147.0", "1.148.0"));
        assert!(is_major_minor_update("1.147.3", "2.0.0"));
        assert!(!is_major_minor_update("1.147.0", "1.147.1"));
        assert!(!is_major_minor_update("1.147.0", "1.147.0"));
        assert!(!is_major_minor_update("", "1.148.0"));
        // isMajorMinorUpdate compares each part on its own, as upstream does.
        assert!(is_major_minor_update("2.5.0", "1.6.0"));
    }

    #[test]
    fn squirrels_read_only_hint_points_at_quarantine_and_network_drops_are_quiet() {
        let message = crate::update::install::check_writable(std::path::Path::new("/System/Applications/Calculator.app")).unwrap_err().to_string();
        let shown = preprocess_error(&message).unwrap();
        assert!(shown.starts_with("Cannot update while running on a read-only volume."));
        assert!(shown.ends_with("This might mean the application was put on quarantine by macOS. See [this link](https://github.com/microsoft/vscode/issues/7426#issuecomment-425093469) for more information."));
        assert_eq!(preprocess_error("The request timed out."), None);
    }
}
