//! `UnattendedRestartService` (workbench/services/lifecycle/common/unattendedRestart.ts) with its participants
//! (contrib/update/browser/unattendedRestartParticipants.ts and the ones other areas register), called directly.

#![expect(dead_code, reason = "the unattended restart scheduler, the next step of the lifecycle row's unattendedRestart gap, calls it")]

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use super::Workbench;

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
}
