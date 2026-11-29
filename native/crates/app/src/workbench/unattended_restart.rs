//! `UnattendedRestartService` (workbench/services/lifecycle/common/unattendedRestart.ts) with its participants
//! (contrib/update/browser/unattendedRestartParticipants.ts and the ones other areas register), called directly.

#![expect(dead_code, reason = "the unattended restart scheduler, the next step of the lifecycle row's unattendedRestart gap, calls it")]

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use super::Workbench;
use crate::terminal::TerminalInstance;
use crate::terminal::prompt_input::PromptInputState;

/// A participant's answer: the blocker id and, for the log only, what exactly blocks.
type Blocker = (&'static str, Option<String>);

/// `IUnattendedRestartReadiness`: sorted blocker ids, and what blocks by id.
#[derive(Debug, Default, PartialEq)]
pub struct Readiness {
    pub blockers: Vec<&'static str>,
    pub details: BTreeMap<&'static str, String>,
}

/// `LifecyclePhase.Eventually` comes 2.5 s after `Restored` (lifecycleService.ts).
const EVENTUALLY: Duration = Duration::from_millis(2500);

impl Workbench {
    /// `canRestartUnattended`: logs the blockers when they change, since the main process asks every minute.
    pub fn can_restart_unattended(&mut self) -> Readiness {
        let blockers = [
            self.starting_blocker(),
            (!self.dialogs.is_empty()).then_some(("workbench.dialogOpen", None)),
            self.quick_inputs.current().is_some().then_some(("workbench.quickInputOpen", None)),
            self.workspace_restart_blocker(),
            self.editors_restart_blocker(),
            (!self.debug.sessions.is_empty()).then_some(("debug.sessionActive", None)),
            (!self.tasks.active.is_empty()).then_some(("tasks.running", None)),
            self.working_copy_restart_blocker().map(|id| (id, None)),
            (!self.wait_files.is_empty()).then_some(("cli.waitingForEditorClose", None)),
            self.terminal_restart_blocker().map(|id| (id, None)),
            self.testing.is_running().then_some(("testing.runInProgress", None)),
            self.testing.is_continuous().then_some(("testing.continuousRun", None)),
            self.webview_panels.panels.iter().any(|panel| panel.retain_context_when_hidden).then_some(("webview.retainedContext", None)),
            self.notebook_kernel_selected().then_some(("notebook.kernelSelected", None)),
        ];
        let readiness = readiness(blockers.into_iter().flatten());
        if let Some(message) = changed_log(&mut self.unattended_restart_logged, &readiness) {
            self.output.log_window(3, &message);
        }
        readiness
    }

    /// `workbench.starting`: before `LifecyclePhase.Eventually`.
    fn starting_blocker(&self) -> Option<Blocker> {
        let started = self.restored_at.is_some_and(|restored| restored.elapsed() >= EVENTUALLY);
        (!started).then_some(("workbench.starting", None))
    }

    /// `getWorkspaceBlocker`: a transient workspace would not be reopened as it is. The port opens no `tmp:`
    /// (temporary) workspace.
    fn workspace_restart_blocker(&self) -> Option<Blocker> {
        self.folder.as_ref().is_some_and(|tree| tree.workspace.transient).then_some(("workspace.notRestorable", None))
    }

    /// `getEditorsBlocker`.
    fn editors_restart_blocker(&self) -> Option<Blocker> {
        if self.modal_group_open() {
            return Some(("workbench.modalEditorOpen", None));
        }
        let editors: Vec<_> = self.editors.all_editors().collect();
        if editors.is_empty() {
            return None;
        }
        if self.setting("workbench.editor.restoreEditors") == false {
            return Some(("workbench.editorsNotRestored", None));
        }
        let untitled = self.setting("files.hotExit") != "off";
        let not_restorable: Vec<_> = editors.into_iter().filter(|editor| self.serialized_editor(editor, untitled).is_none()).collect();
        if not_restorable.is_empty() {
            return None;
        }
        // `describeEditors` names the editor's `typeId`; the port's editors have none, so their scheme stands in.
        let detail = not_restorable.iter().map(|editor| format!("{} [{}]", self.editor_name(editor), editor.document().scheme)).collect::<Vec<_>>().join(", ");
        Some(("workbench.editorNotRestorable", Some(detail)))
    }
}

/// terminalUnattendedRestart.ts `INTERACTIVE_SHELLS`, of the shell types the port detects.
const INTERACTIVE_SHELLS: [&str; 8] = ["bash", "csh", "fish", "ksh", "sh", "zsh", "nu", "pwsh"];

impl Workbench {
    /// notebookUnattendedRestart.ts `hasSelectedKernel`.
    fn notebook_kernel_selected(&self) -> bool {
        let notebooks = &self.host.notebooks;
        notebooks.models.iter().any(|model| notebooks.kernels.matching(&model.view_type, &model.uri_string()).1.is_some())
    }

    /// terminalUnattendedRestart.ts `TerminalUnattendedRestartParticipant._check`.
    fn terminal_restart_blocker(&self) -> Option<&'static str> {
        let view = &self.terminal_view;
        if view.instances.is_empty() {
            return None;
        }
        if let Some(blocker) = view.instances.iter().find_map(terminal_instance_blocker) {
            return Some(blocker);
        }
        let foreground = !view.editor_instances.is_empty() || view.groups.iter().any(|group| !group.instances.is_empty());
        if self.setting("terminal.integrated.confirmOnExit") == "always" && foreground {
            return Some("terminal.confirmOnExit");
        }
        let not_restorable = self.setting("terminal.integrated.persistentSessionReviveProcess") == "never" || !view.instances.iter().all(|instance| self.terminal_persists(instance));
        not_restorable.then_some("terminal.notRestorable")
    }
}

/// terminalUnattendedRestart.ts `getTerminalInstanceBlocker`.
fn terminal_instance_blocker(instance: &TerminalInstance) -> Option<&'static str> {
    let command_detection = instance.shell_integration.has_command_detection.then(|| {
        let prompt = &instance.prompt_input;
        (instance.shell_integration.executing(), prompt.state(), format!("{}{}", prompt.prefix(), prompt.suffix()))
    });
    instance_blocker(instance.has_child_processes(), instance.shell_type, command_detection)
}

fn instance_blocker(has_child_processes: bool, shell_type: Option<&str>, command_detection: Option<(bool, PromptInputState, String)>) -> Option<&'static str> {
    if has_child_processes || !shell_type.is_some_and(|shell| INTERACTIVE_SHELLS.contains(&shell)) {
        return Some("terminal.runningProcess");
    }
    let Some((executing, state, input)) = command_detection else { return Some("terminal.idleUnknown") };
    if executing {
        return Some("terminal.runningProcess");
    }
    if state != PromptInputState::Input {
        return Some("terminal.idleUnknown");
    }
    // Typed but not run: the revived shell starts with an empty prompt.
    (!input.trim().is_empty()).then_some("terminal.pendingInput")
}

/// The service's aggregation: ids deduplicated and sorted, details of one id joined with "; ".
fn readiness(blockers: impl IntoIterator<Item = Blocker>) -> Readiness {
    let mut ids = BTreeSet::new();
    let mut details: BTreeMap<&'static str, String> = BTreeMap::new();
    for (id, detail) in blockers {
        ids.insert(id);
        if let Some(detail) = detail {
            details.entry(id).and_modify(|joined| *joined = format!("{joined}; {detail}")).or_insert(detail);
        }
    }
    Readiness { blockers: ids.into_iter().collect(), details }
}

/// platform/lifecycle/common/unattendedRestart.ts `describeUnattendedRestartBlockers`.
pub fn describe_blockers(readiness: &Readiness) -> String {
    let described: Vec<String> = readiness
        .blockers
        .iter()
        .map(|blocker| match readiness.details.get(blocker) {
            Some(detail) => format!("{blocker} ({detail})"),
            None => blocker.to_string(),
        })
        .collect();
    described.join(", ")
}

/// The service logs only when the blockers change: the main process asks every minute while the screen is locked.
fn changed_log(last_logged: &mut String, readiness: &Readiness) -> Option<String> {
    let summary = describe_blockers(readiness);
    if summary == *last_logged {
        return None;
    }
    let message = if readiness.blockers.is_empty() { "[unattended restart] no longer blocked".to_owned() } else { format!("[unattended restart] blocked by: {summary}") };
    *last_logged = summary;
    Some(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// unattendedRestart.test.ts "aggregates blockers, treats failures as blockers and forgets disposed participants",
    /// without the failing participant: the port's checks are calls that cannot fail or time out.
    #[test]
    fn aggregates_blockers() {
        let blockers = [None, Some(("terminal.runningProcess", None)), Some(("debug.sessionActive", None)), Some(("terminal.runningProcess", None))];
        assert_eq!(readiness([]), Readiness::default());
        assert_eq!(readiness(blockers.into_iter().flatten()).blockers, ["debug.sessionActive", "terminal.runningProcess"]);
    }

    /// unattendedRestart.test.ts "logs and passes on what exactly blocks", with a second detail for the same id.
    #[test]
    fn logs_and_passes_on_what_exactly_blocks() {
        let release_notes = "Release Notes: 1.145.0 [workbench.editors.webviewInput, releaseNotes]";
        let readiness = readiness([("terminal.runningProcess", None), ("workbench.editorNotRestorable", Some(release_notes.to_owned()))]);
        let details = BTreeMap::from([("workbench.editorNotRestorable", release_notes.to_owned())]);
        assert_eq!(readiness, Readiness { blockers: vec!["terminal.runningProcess", "workbench.editorNotRestorable"], details });
        let mut logged = String::new();
        let message = format!("[unattended restart] blocked by: terminal.runningProcess, workbench.editorNotRestorable ({release_notes})");
        assert_eq!(changed_log(&mut logged, &readiness), Some(message));
        assert_eq!(changed_log(&mut logged, &readiness), None);
        assert_eq!(changed_log(&mut logged, &Readiness::default()), Some("[unattended restart] no longer blocked".to_owned()));

        let joined = super::readiness([("workbench.editorNotRestorable", Some("A [a]".to_owned())), ("workbench.editorNotRestorable", Some("B [b]".to_owned()))]);
        assert_eq!(describe_blockers(&joined), "workbench.editorNotRestorable (A [a]; B [b])");
    }

    /// testingUnattendedRestart.test.ts "blocks while tests run".
    #[test]
    fn testing_blocks_while_tests_run() {
        let mut testing = crate::workbench::testing_service::TestingService::default();
        assert!(!testing.is_running(), "noResults");
        let mut completed = crate::testing::TestResult::new("completed".into(), serde_json::Value::Null);
        completed.completed_at = Some(1);
        testing.results.push(completed);
        assert!(!testing.is_running(), "completed");
        testing.results.insert(0, crate::testing::TestResult::new("running".into(), serde_json::Value::Null));
        assert!(testing.is_running(), "running");
    }

    /// terminalUnattendedRestart.test.ts "only an interactive shell idle at an empty prompt can be restarted".
    #[test]
    fn only_an_idle_interactive_shell_can_be_restarted() {
        let idle = || Some((false, PromptInputState::Input, String::new()));
        let typed = |input: &str| Some((false, PromptInputState::Input, input.to_owned()));
        assert_eq!(instance_blocker(false, Some("bash"), idle()), None, "idleShell");
        assert_eq!(instance_blocker(true, Some("bash"), idle()), Some("terminal.runningProcess"), "childProcess");
        assert_eq!(instance_blocker(false, Some("python"), idle()), Some("terminal.runningProcess"), "replAsShell");
        assert_eq!(instance_blocker(false, None, idle()), Some("terminal.runningProcess"), "unknownShell");
        assert_eq!(instance_blocker(false, Some("bash"), None), Some("terminal.idleUnknown"), "noShellIntegration");
        assert_eq!(instance_blocker(false, Some("bash"), Some((true, PromptInputState::Execute, String::new()))), Some("terminal.runningProcess"), "builtinLoop");
        assert_eq!(instance_blocker(false, Some("bash"), Some((false, PromptInputState::Unknown, String::new()))), Some("terminal.idleUnknown"), "promptNotDetected");
        assert_eq!(instance_blocker(false, Some("bash"), typed("git push")), Some("terminal.pendingInput"), "typedCommand");
        assert_eq!(instance_blocker(false, Some("bash"), typed("  ")), None, "typedWhitespace");
    }
}
