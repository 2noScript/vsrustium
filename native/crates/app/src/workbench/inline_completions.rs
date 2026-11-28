//! inlineCompletionsController.ts, inlineCompletionsModel.ts, inlineCompletionsSource.ts, provideInlineCompletions.ts,
//! ghostTextView.ts and controller/commands.ts for the providers extensions register: the completions at the cursor
//! are asked after typing (or explicitly), the selected one shows as ghost text, Tab accepts it.
// The AI parts (inline edits, next edit suggestions, the chat agent's completions) are removed by decision; a list
// item with `isInlineEdit` is dropped.

use std::time::Duration;

use gpui::{AnyElement, Context, Task, div, prelude::*, px};
use serde_json::{Value, json};

use super::Workbench;
use super::editor_view::EDITOR_FONT;
use crate::commands::Outcome;
use crate::editor::injected_text::{InjectedText, InjectionOwner};
use crate::editor::{ContentChanged, EditReason, OpenEditor, Position, char_column, utf16_column};
use crate::ghost_text::{GhostText, GhostTextMode, Replacement, compute_ghost_text, end_positions_after_applying, inline_completion_is_visible, remove_common_prefix_and_suffix, secondary_edits};
use crate::language_features::Candidate;

pub(super) const REGISTER: &str = "$registerInlineCompletionsSupport";
/// `InlineCompletionsDebounce` of the feature debounce service (`min: 50, max: 50`).
const DEBOUNCE: Duration = Duration::from_millis(50);
/// `InlineCompletionEndOfLifeReasonKind`.
const ACCEPTED: u64 = 0;
const REJECTED: u64 = 1;
const IGNORED: u64 = 2;

#[derive(Default)]
pub(super) struct InlineCompletions {
    model_id: Option<u32>,
    /// `_isActive`: a trigger started the session; a stop ends it.
    active: bool,
    items: Vec<Item>,
    /// The (handle, pid) of the lists the items came from, freed when replaced (`$freeInlineCompletionsList`).
    lists: Vec<(u64, u64)>,
    /// `_selectedInlineCompletionId`: the edit Alt+] and Alt+[ moved to; the first visible item otherwise.
    selected: Option<Replacement>,
    /// The model version the items' edits are in; `createStateWithAppliedEdit` moves them through each edit since.
    version: u32,
    /// The item whose show the provider heard (`handleItemDidShow`).
    shown: Option<(u64, u64, u64)>,
    request: Option<Task<()>>,
    /// The view zones of the ghost texts' additional lines and the lines each shows.
    zones: Vec<(u32, Vec<String>)>,
    /// `state`: the ghost text at each cursor, the primary one first; the injection ids number their parts in order.
    ghosts: Vec<GhostText>,
    /// `state.edits`: the edit behind each ghost text, applied together on accept.
    edits: Vec<Replacement>,
}

#[derive(Clone, Debug)]
struct Item {
    handle: u64,
    pid: u64,
    idx: u64,
    edit: Replacement,
    /// `_originalRange`: the range the provider gave, before the edits since moved it.
    original: (Position, Position),
    /// `forwardStable`: the list's `enableForwardStability`; its shown item stays first when it is asked again.
    forward_stable: bool,
    command: Value,
    /// `insertText.snippet`: the template the snippet controller inserts; `edit.text` is its plain text.
    snippet: Option<String>,
    additional_edits: Vec<(Position, Position, String)>,
}

impl Workbench {
    /// `InlineCompletionSchemaContribution`: the `providerId` enum of the keybindings schema, each provider's
    /// `extensionId:groupId` and `extensionId:*` (`inlineCompletionProviderGetMatcher`).
    pub(super) fn inline_completion_providers_changed(&mut self) {
        let mut matchers = Vec::new();
        for registration in self.language_features.all(REGISTER) {
            let extension = registration.args[3].as_str().unwrap_or_default();
            let exact = match registration.args[5].as_str() {
                Some(group) => format!("{extension}:{group}"),
                None => extension.to_owned(),
            };
            for matcher in [exact, format!("{extension}:*")] {
                if !matchers.contains(&matcher) {
                    matchers.push(matcher);
                }
            }
        }
        self.settings.lock().unwrap().registry.inline_completion_providers = matchers;
    }

    pub(super) fn register_inline_completions(&mut self) {
        self.commands.register("editor.action.inlineSuggest.trigger", |workbench, _, _, cx| {
            workbench.trigger_inline_completions(true, false, None, cx);
            Outcome::done()
        });
        self.commands.register("editor.action.inlineSuggest.commit", |workbench, _, window, cx| {
            workbench.accept_inline_completion(window, cx);
            Outcome::done()
        });
        self.commands.register("editor.action.inlineSuggest.hide", |workbench, _, _, cx| {
            workbench.stop_inline_completions(true, cx);
            Outcome::done()
        });
        self.commands.register("editor.action.inlineSuggest.showNext", |workbench, _, _, cx| {
            workbench.cycle_inline_completions(1, cx);
            Outcome::done()
        });
        self.commands.register("editor.action.inlineSuggest.showPrevious", |workbench, _, _, cx| {
            workbench.cycle_inline_completions(-1, cx);
            Outcome::done()
        });
        self.commands.register("editor.action.inlineSuggest.acceptNextWord", |workbench, _, window, cx| {
            workbench.accept_inline_completion_part(PartialKind::Word, window, cx);
            Outcome::done()
        });
        self.commands.register("editor.action.inlineSuggest.acceptNextLine", |workbench, _, window, cx| {
            workbench.accept_inline_completion_part(PartialKind::Line, window, cx);
            Outcome::done()
        });
    }

    /// `inlineSuggestionVisible`, `inlineSuggestionHasIndentation`, `inlineSuggestionHasIndentationLessThanTabSize`,
    /// `editor.hasSelection` and `cursorBeforeGhostText`.
    pub(super) fn inline_completions_context(&self, context: &mut std::collections::HashMap<String, Value>) {
        let ghost = self.inline_completions.ghosts.first().filter(|ghost| !ghost.is_empty());
        context.insert("inlineSuggestionVisible".into(), json!(ghost.is_some()));
        let Some(editor) = self.editors.active() else { return };
        context.insert("editor.hasSelection".into(), json!(editor.selections.iter().any(|selection| !selection.is_empty())));
        // `cursorBeforeGhostText`: the cursor sits where the first ghost text part starts.
        let head = editor.selection().head;
        context.insert("cursorBeforeGhostText".into(), json!(ghost.is_some_and(|ghost| ghost.line == head.line && ghost.parts[0].column == head.column)));
        // `getIndentationInfo`: the ghost text starts in the line's indentation, and how its indentation compares
        // to the tab size.
        let (starts_with_indentation, less_than_tab_size) = ghost.map_or((false, true), |ghost| {
            let line = &editor.document().lines[ghost.line];
            let first = line.chars().position(|c| c != ' ' && c != '\t').unwrap_or(line.chars().count());
            let part = &ghost.parts[0];
            let in_indentation = part.column <= first;
            let text: String = line.chars().take(part.column).collect::<String>() + &part.text;
            let indentation = text.chars().take_while(|c| *c == ' ' || *c == '\t').fold(0, |visible, c| if c == '\t' { visible + editor.document().indentation.tab_size - visible % editor.document().indentation.tab_size } else { visible + 1 });
            (in_indentation, !in_indentation || indentation < editor.document().indentation.tab_size || first < part.column)
        });
        context.insert("inlineSuggestionHasIndentation".into(), json!(starts_with_indentation));
        context.insert("inlineSuggestionHasIndentationLessThanTabSize".into(), json!(less_than_tab_size));
    }

    fn inline_completion_handles(&self, editor: &OpenEditor) -> Vec<(u64, Vec<Value>)> {
        let uri = editor.document().uri();
        let language = editor.document().language_id.clone();
        let candidate = Candidate { uri: &uri, language: &language };
        self.language_features.ordered(REGISTER, &candidate).iter().map(|registration| (registration.handle, registration.args.clone())).collect()
    }

    /// `createStateWithAppliedEdit`, then the refetch of a text change: typing (and the keyboard's deletes and Tab,
    /// `onDidType`) starts a session or asks again, any other edit asks again while a session runs.
    pub(super) fn inline_completions_edited(&mut self, change: &ContentChanged, source: &str, cx: &mut Context<Self>) {
        self.rebase_inline_completions();
        self.update_ghost_text(cx);
        let Some(editor) = self.editors.active() else { return };
        let starts = match source == "keyboard" {
            true => self.suggest_setting(editor, "editor.inlineSuggest.enabled") != json!(false),
            false => self.inline_completions.active,
        };
        if !starts {
            return;
        }
        // `_preserveCurrentCompletionReasons`: undo, redo and a partial accept keep the shown item first.
        let preserve_current = change.is_undoing || change.is_redoing || source == "inlineSuggestion.accept";
        self.trigger_inline_completions(false, preserve_current, None, cx);
    }

    /// Moves the items' edits through the model's edits since `version`; without the log of them the items go.
    fn rebase_inline_completions(&mut self) {
        let Some(editor) = self.editors.active() else { return };
        let model = editor.text_model();
        let seen = self.inline_completions.version;
        if model.version_id == seen {
            return;
        }
        if !model.edits.first().is_some_and(|(version, ..)| *version <= seen) {
            self.inline_completions.items.clear();
        }
        for &(_, start, end, new_end) in model.edits.iter().filter(|(version, ..)| *version >= seen) {
            for item in &mut self.inline_completions.items {
                item.edit = rebased(&item.edit, start, end, new_end);
            }
        }
        self.inline_completions.version = model.version_id;
    }

    /// `onDidChangeInlineCompletions` of a provider (`$emitInlineCompletionsChange`): it alone is asked again with its
    /// change hint, unless the ghost text shows another provider's completion.
    pub(crate) fn inline_completions_provider_changed(&mut self, handle: u64, change_hint: Value, cx: &mut Context<Self>) {
        let Some(editor) = self.editors.active() else { return };
        if self.suggest_setting(editor, "editor.inlineSuggest.enabled") == json!(false) {
            return;
        }
        if !self.inline_completions.ghosts.is_empty() && self.selected_item().is_some_and(|item| item.handle != handle) {
            return;
        }
        self.trigger_inline_completions(false, false, Some((handle, change_hint)), cx);
    }

    /// `onDidChangeCursorPosition` by the user or the API without an edit: a shown ghost text stops.
    pub(super) fn inline_completions_cursor_moved(&mut self, cx: &mut Context<Self>) {
        if !self.inline_completions.active {
            return;
        }
        if !self.inline_completions.ghosts.is_empty() {
            self.stop_inline_completions(false, cx);
        } else {
            self.update_ghost_text(cx);
        }
    }

    /// Another model: the session stops.
    pub(super) fn inline_completions_model_changed(&mut self, cx: &mut Context<Self>) {
        let model_id = self.editors.active().map(|editor| editor.model_id);
        if model_id != self.inline_completions.model_id {
            self.stop_inline_completions(false, cx);
            self.inline_completions.model_id = model_id;
        }
    }

    /// `trigger` and `_fetchInlineCompletionsPromise`: after the debounce (none for an explicit request) every
    /// provider is asked at the cursor, or only the `provider` that changed, with its change hint. The selected item
    /// is preserved for the answer when `preserve_current`, explicit or forward stable (`itemToPreserve`).
    fn trigger_inline_completions(&mut self, explicit: bool, preserve_current: bool, provider: Option<(u64, Value)>, cx: &mut Context<Self>) {
        let preserve = self.selected_item().filter(|item| explicit || preserve_current || item.forward_stable).map(|item| (item.handle, item.pid, item.idx));
        let Some(editor) = self.editors.active() else { return };
        let mut providers = self.inline_completion_handles(editor);
        let mut change_hint = Value::Null;
        if let Some((handle, hint)) = provider {
            providers.retain(|(provider, _)| *provider == handle);
            change_hint = hint;
        }
        self.inline_completions.active = true;
        self.inline_completions.model_id = Some(editor.model_id);
        if providers.is_empty() {
            return;
        }
        let model_id = editor.model_id;
        let version = editor.text_model().version_id;
        // `debounceDelayMs` of the providers, the feature's otherwise.
        let delay = match explicit {
            true => Duration::ZERO,
            false => providers.iter().filter_map(|(_, args)| args.get(8).and_then(Value::as_u64)).max().map_or(DEBOUNCE, Duration::from_millis),
        };
        self.inline_completions.request = Some(cx.spawn(async move |workbench, cx| {
            cx.background_executor().timer(delay).await;
            let Ok(calls) = workbench.update(cx, |workbench, _| workbench.request_inline_completions(model_id, explicit, &change_hint, &providers)) else { return };
            let mut lists = Vec::new();
            for (handle, call) in calls {
                if let Ok(Ok(list)) = call.await
                    && !list.is_null()
                {
                    lists.push((handle, list));
                }
            }
            let _ = workbench.update(cx, |workbench, cx| {
                workbench.inline_completions.request = None;
                let current = workbench.editors.active().is_some_and(|editor| editor.model_id == model_id && editor.text_model().version_id == version);
                if !current || !workbench.inline_completions.active {
                    for (handle, list) in &lists {
                        workbench.free_inline_completion_list(*handle, list["pid"].as_u64().unwrap_or_default(), "lostRace");
                    }
                    return;
                }
                workbench.set_inline_completion_lists(lists, preserve, cx);
            });
        }));
    }

    fn request_inline_completions(&self, model_id: u32, explicit: bool, change_hint: &Value, providers: &[(u64, Vec<Value>)]) -> Vec<(u64, futures::channel::oneshot::Receiver<Result<Value, Value>>)> {
        let Some(editor) = self.editors.active().filter(|editor| editor.model_id == model_id) else { return Vec::new() };
        let uri = editor.document().uri();
        let head = editor.selection().head;
        let position = json!({ "lineNumber": head.line + 1, "column": utf16_column(&editor.document().lines[head.line], head.column) + 1 });
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_millis() as u64);
        let min_show_delay = self.suggest_setting(editor, "editor.inlineSuggest.minShowDelay").as_u64().unwrap_or(0);
        let mut context = json!({
            "triggerKind": if explicit { 1 } else { 0 },
            "includeInlineCompletions": true,
            "includeInlineEdits": false,
            "requestIssuedDateTime": now,
            "earliestShownDateTime": now + if explicit { 0 } else { min_show_delay },
            "requestUuid": format!("icr-{now}"),
        });
        if !change_hint.is_null() {
            context["changeHint"] = change_hint.clone();
        }
        providers.iter().map(|(handle, _)| (*handle, self.host.call_cancellable("ExtHostLanguageFeatures", "$provideInlineCompletions", vec![json!(handle), uri.clone(), position.clone(), context.clone()]))).collect()
    }

    /// `createStateWithAppliedResults`: the items of the new lists, the item to preserve first while it can be reused
    /// at the cursor; the old lists are freed, but the preserved item's.
    fn set_inline_completion_lists(&mut self, lists: Vec<(u64, Value)>, preserve: Option<(u64, u64, u64)>, cx: &mut Context<Self>) {
        let Some(editor) = self.editors.active() else { return };
        let lines = editor.document().lines.clone();
        let head = editor.selection().head;
        let mut items = Vec::new();
        let mut list_ids = Vec::new();
        for (handle, list) in &lists {
            let pid = list["pid"].as_u64().unwrap_or_default();
            let forward_stable = list["enableForwardStability"] == json!(true);
            list_ids.push((*handle, pid));
            for completion in list["items"].as_array().into_iter().flatten() {
                if completion["isInlineEdit"] == json!(true) {
                    continue;
                }
                if let Some(item) = completion_item(&lines, head, editor.document().indentation, *handle, pid, completion) {
                    items.push(Item { forward_stable, ..item });
                }
            }
        }
        let version = editor.text_model().version_id;
        let preserved = preserve.and_then(|id| self.inline_completions.items.iter().find(|item| (item.handle, item.pid, item.idx) == id)).filter(|item| can_be_reused(item, &lines, head)).cloned();
        if let Some(preserved) = preserved {
            match items.iter().position(|item| item.edit == preserved.edit) {
                Some(index) => items[..=index].rotate_right(1),
                None => {
                    list_ids.push((preserved.handle, preserved.pid));
                    items.insert(0, preserved);
                }
            }
        }
        let old = std::mem::replace(&mut self.inline_completions.lists, list_ids);
        self.inline_completions.items = items;
        self.inline_completions.version = version;
        for (handle, pid) in old {
            if !self.inline_completions.lists.contains(&(handle, pid)) {
                self.free_inline_completion_list(handle, pid, "tokenCancellation");
            }
        }
        self.update_ghost_text(cx);
    }

    fn free_inline_completion_list(&self, handle: u64, pid: u64, reason: &str) {
        self.host.send("ExtHostLanguageFeatures", "$freeInlineCompletionsList", vec![json!(handle), json!(pid), json!({ "kind": reason })]);
    }

    /// The items whose edit shows at the cursor (`inlineCompletionIsVisible`), without duplicates.
    fn visible_items(&self) -> Vec<&Item> {
        let Some(editor) = self.editors.active() else { return Vec::new() };
        let lines = &editor.document().lines;
        let head = editor.selection().head;
        let mut visible: Vec<&Item> = Vec::new();
        for item in &self.inline_completions.items {
            // shortcut: the edit stands for `semanticId`, the edit without the common prefix and suffix; trim it when two
            // ranges around the same change must count as one item.
            if inline_completion_is_visible(&item.edit, Some(item.original.0), lines, head) && !visible.iter().any(|other| other.edit == item.edit) {
                visible.push(item);
            }
        }
        visible
    }

    fn selected_item(&self) -> Option<Item> {
        let visible = self.visible_items();
        let selected = visible.iter().find(|item| Some(&item.edit) == self.inline_completions.selected.as_ref());
        selected.or(visible.first()).map(|item| (*item).clone())
    }

    /// `state`: the selected item's ghost text in `editor.inlineSuggest` mode (`subwordSmart`) at each cursor its edit
    /// repeats at, drawn as injected text on its line and a view zone for its other lines.
    fn update_ghost_text(&mut self, cx: &mut Context<Self>) {
        // `selectedInlineCompletionIndex`: a selection no visible item has resets, so it does not jump back later.
        if let Some(selected) = &self.inline_completions.selected
            && !self.visible_items().iter().any(|item| &item.edit == selected)
        {
            self.inline_completions.selected = None;
        }
        let (edits, ghosts) = self.current_ghost_texts();
        self.inline_completions.edits = edits;
        if ghosts == self.inline_completions.ghosts {
            return;
        }
        self.inline_completions.ghosts = ghosts.clone();
        let line_height = self.editors.viewport.line_height;
        let Some(editor) = self.editors.active_mut() else { return };
        for (zone, _) in std::mem::take(&mut self.inline_completions.zones) {
            editor.remove_view_zone(zone);
        }
        let mut injections = Vec::new();
        for ghost in &ghosts {
            let mut extra_lines: Vec<String> = Vec::new();
            for part in &ghost.parts {
                let mut part_lines = part.text.split('\n');
                let first = part_lines.next().unwrap_or_default();
                injections.push(InjectedText { position: Position::new(ghost.line, part.column), columns: first.chars().count() as f32, owner: InjectionOwner::GhostText, id: injections.len(), at_range_start: false });
                extra_lines.extend(part_lines.map(String::from));
            }
            // `additionalLinesOriginalSuffix`: the rest of the line after a multi-line ghost text moves to its last line.
            if !extra_lines.is_empty() {
                let line_end = editor.document().lines[ghost.line].chars().count();
                let zone = editor.add_view_zone(Some(Position::new(ghost.line, line_end)), extra_lines.len() as f32 * line_height);
                self.inline_completions.zones.push((zone, extra_lines));
            }
        }
        editor.set_injected_text(InjectionOwner::GhostText, injections);
        if let Some(item) = self.selected_item().filter(|_| !ghosts.is_empty()) {
            let key = (item.handle, item.pid, item.idx);
            if self.inline_completions.shown != Some(key) {
                self.inline_completions.shown = Some(key);
                // `handleItemDidShow` with the text the ghost text shows.
                self.host.send("ExtHostLanguageFeatures", "$handleInlineCompletionDidShow", vec![json!(item.handle), json!(item.pid), json!(item.idx), json!(item.edit.text)]);
            }
        }
        cx.notify();
    }

    /// The edits and ghost texts of `state`: the selected item's edit and its `getSecondaryEdits` at the other
    /// cursors, each kept where its ghost text shows; nothing when the primary one does not.
    fn current_ghost_texts(&self) -> (Vec<Replacement>, Vec<GhostText>) {
        let Some(editor) = self.editors.active().filter(|_| self.inline_completions.active) else { return Default::default() };
        if self.suggest_setting(editor, "editor.inlineSuggest.suppressInSnippetMode") != json!(false) && editor.snippet_session.is_some() {
            return Default::default();
        }
        let Some(item) = self.selected_item() else { return Default::default() };
        let mode = match self.suggest_setting(editor, "editor.inlineSuggest.mode").as_str() {
            Some("prefix") => GhostTextMode::Prefix,
            Some("subword") => GhostTextMode::Subword,
            _ => GhostTextMode::SubwordSmart,
        };
        let lines = &editor.document().lines;
        let positions: Vec<Position> = editor.selections.iter().map(|selection| selection.end()).collect();
        let mut all_edits = vec![item.edit.clone()];
        all_edits.extend(secondary_edits(lines, &positions, &item.edit));
        let (mut edits, mut ghosts) = (Vec::new(), Vec::new());
        // Upstream pairs the filtered secondary edits with `positions[idx]` too.
        for (edit, position) in all_edits.into_iter().zip(&positions) {
            if let Some(ghost) = compute_ghost_text(&edit, lines, mode, Some(*position), 0) {
                edits.push(edit);
                ghosts.push(ghost);
            }
        }
        if ghosts.first().is_none_or(|ghost| ghost.parts.is_empty()) {
            return Default::default();
        }
        (edits, ghosts)
    }

    /// `stop`: the ghost text goes; an explicit cancel tells the provider the item was rejected.
    fn stop_inline_completions(&mut self, explicit: bool, cx: &mut Context<Self>) {
        if explicit && let Some(item) = self.selected_item().filter(|_| !self.inline_completions.ghosts.is_empty()) {
            self.end_of_lifetime(&item, REJECTED);
        } else if let Some(item) = self.selected_item().filter(|_| !self.inline_completions.ghosts.is_empty()) {
            self.end_of_lifetime(&item, IGNORED);
        }
        self.inline_completions.active = false;
        self.inline_completions.request = None;
        self.inline_completions.items.clear();
        self.inline_completions.shown = None;
        for (handle, pid) in std::mem::take(&mut self.inline_completions.lists) {
            self.free_inline_completion_list(handle, pid, "empty");
        }
        self.update_ghost_text(cx);
    }

    fn end_of_lifetime(&self, item: &Item, kind: u64) {
        self.host.send("ExtHostLanguageFeatures", "$handleInlineCompletionEndOfLifetime", vec![json!(item.handle), json!(item.pid), json!(item.idx), json!({ "kind": kind })]);
    }

    /// `next`/`previous`: the selection wraps around the visible items; an explicit request asks first when the
    /// session has only the automatic ones.
    fn cycle_inline_completions(&mut self, delta: isize, cx: &mut Context<Self>) {
        let visible = self.visible_items();
        if visible.is_empty() {
            return;
        }
        let index = visible.iter().position(|item| Some(&item.edit) == self.inline_completions.selected.as_ref()).unwrap_or(0);
        let next = (index as isize + delta).rem_euclid(visible.len() as isize) as usize;
        self.inline_completions.selected = Some(visible[next].edit.clone());
        self.update_ghost_text(cx);
    }

    /// `accept`: the item's edit at every cursor it shows at (through the snippet controller for a snippet) and its
    /// command; then a new request without delay.
    fn accept_inline_completion(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let Some(item) = self.selected_item().filter(|_| !self.inline_completions.ghosts.is_empty()) else { return };
        let state_edits = self.inline_completions.edits.clone();
        let additional_edits = item.additional_edits.iter().map(|(start, end, text)| Replacement { start: *start, end: *end, text: text.clone() });
        let all_edits: Vec<Replacement> = state_edits.iter().cloned().chain(additional_edits).collect();
        // `TextEdit.fromParallelReplacementsUnsorted` throws on overlapping edits, before anything is accepted.
        if item.snippet.is_none() && end_positions_after_applying(&all_edits).is_none() {
            return;
        }
        self.end_of_lifetime(&item, ACCEPTED);
        self.inline_completions.shown = None;
        self.inline_completions.items.clear();
        self.update_ghost_text(cx);
        match &item.snippet {
            // The edit's range is deleted with the additional edits, then the snippet goes in at its start.
            Some(template) => {
                let Some(editor) = self.editors.active_mut() else { return };
                editor.push_undo_stop();
                let mut edits = vec![(item.edit.start, item.edit.end, String::new(), false)];
                edits.extend(item.additional_edits.iter().map(|(start, end, text)| (*start, *end, text.clone(), false)));
                let change = editor.execute_edits(edits, Some(vec![crate::editor::Selection::caret(item.edit.start)]), EditReason::Unknown("inlineSuggestion.accept"));
                self.editor_edited(change, true, "inlineSuggestion.accept", cx);
                let snippets = [(item.edit.start, item.edit.start, template.as_str(), false)];
                self.insert_snippets(super::snippet_controller::SnippetInsert { snippets: &snippets, clipboard: None, undo_stop_before: false, undo_stop_after: true, reason: "inlineSuggestion.accept" }, cx);
            }
            None => {
                let Some(editor) = self.editors.active_mut() else { return };
                editor.push_undo_stop();
                // The cursors go to the ends of the edits less their common suffix with the text they replace.
                let minimal_edits: Vec<Replacement> = state_edits.iter().map(|edit| remove_common_prefix_and_suffix(edit, &editor.document().lines)).collect();
                let selections = end_positions_after_applying(&minimal_edits).expect("parts of edits that do not overlap").into_iter().map(crate::editor::Selection::caret).collect();
                let mut edits: Vec<_> = state_edits.into_iter().map(|edit| (edit.start, edit.end, edit.text, false)).collect();
                edits.extend(item.additional_edits.iter().map(|(start, end, text)| (*start, *end, text.clone(), false)));
                let change = editor.execute_edits(edits, Some(selections), EditReason::Unknown("inlineSuggestion.accept"));
                editor.push_undo_stop();
                self.editor_edited(change, true, "inlineSuggestion.accept", cx);
            }
        }
        if let Some(id) = item.command["id"].as_str().filter(|id| !id.is_empty()) {
            let args = item.command["arguments"].as_array().cloned().unwrap_or_default();
            self.execute_command(id, args, window, cx);
        }
        self.trigger_inline_completions(false, false, None, cx);
    }

    /// `acceptNextWord`/`acceptNextLine` (`_acceptNext`): the primary ghost text's first word (or line) goes in at
    /// every cursor `getSecondaryEdits` repeats it at, and the session goes on; all of a one-part ghost text accepts.
    fn accept_inline_completion_part(&mut self, kind: PartialKind, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let (Some(item), Some(ghost)) = (self.selected_item(), self.inline_completions.ghosts.first().cloned()) else { return };
        if ghost.is_empty() {
            return;
        }
        let part = &ghost.parts[0];
        let text = match kind {
            PartialKind::Word => next_word(&part.text),
            PartialKind::Line => part.text.split_inclusive('\n').next().unwrap_or_default().to_owned(),
        };
        // A snippet's partial commit might change it, so it is accepted whole.
        if item.snippet.is_some() || (text == part.text && ghost.parts.len() == 1) {
            self.accept_inline_completion(window, cx);
            return;
        }
        let ghost_position = Position::new(ghost.line, part.column);
        let Some(editor) = self.editors.active_mut() else { return };
        let positions: Vec<Position> = editor.selections.iter().map(|selection| selection.end()).collect();
        let (start, end) = (positions[0].min(ghost_position), positions[0].max(ghost_position));
        let primary = Replacement { start, end, text: crate::editor::text_between(&editor.document().lines, start, end) + &text };
        let mut replacements = vec![primary.clone()];
        replacements.extend(secondary_edits(&editor.document().lines, &positions, &primary));
        let Some(ends) = end_positions_after_applying(&replacements) else { return };
        let selections = ends.into_iter().map(crate::editor::Selection::caret).collect();
        editor.push_undo_stop();
        let edits = replacements.into_iter().map(|edit| (edit.start, edit.end, edit.text, false)).collect();
        let change = editor.execute_edits(edits, Some(selections), EditReason::Unknown("inlineSuggestion.accept"));
        self.host.send("ExtHostLanguageFeatures", "$handleInlineCompletionPartialAccept", vec![json!(item.handle), json!(item.pid), json!(item.idx), json!(text.encode_utf16().count()), json!({ "kind": if kind == PartialKind::Word { 0 } else { 1 }, "acceptedLength": text.encode_utf16().count() })]);
        self.editor_edited(change, true, "inlineSuggestion.accept", cx);
    }

    /// ghostTextView.ts: a ghost text part drawn in the gap of its injected text, italic in `editorGhostText.foreground`.
    pub(super) fn ghost_text_element(&self, id: usize, left: f32, line_height: f32) -> Option<AnyElement> {
        let part = self.inline_completions.ghosts.iter().flat_map(|ghost| &ghost.parts).nth(id)?;
        let text: String = part.text.split('\n').next().unwrap_or_default().to_owned();
        Some(self.ghost_text_row(text).absolute().left(px(left)).top_0().h(px(line_height)).into_any_element())
    }

    fn ghost_text_row(&self, text: String) -> gpui::Div {
        let mut row = div().flex().items_center().whitespace_nowrap().italic().font_family(EDITOR_FONT).text_color(self.foreground_or("editorGhostText.foreground"));
        if let Some(background) = self.theme.color("editorGhostText.background") {
            row = row.bg(background);
        }
        if let Some(border) = self.theme.color("editorGhostText.border") {
            row = row.border_1().border_color(border);
        }
        row.child(text)
    }

    /// `AdditionalLinesWidget`: each ghost text's other lines in the view zone below its line.
    pub(super) fn ghost_text_lines(&self, editor: &OpenEditor, content_left: f32) -> Vec<AnyElement> {
        let line_height = self.editors.viewport.line_height;
        let mut elements = Vec::new();
        for (zone, lines) in &self.inline_completions.zones {
            let Some(top) = editor.view_zone_top(*zone, self.editors.viewport) else { continue };
            let mut column = div().absolute().left(px(content_left - editor.scroll.left)).top(px(top - editor.scroll.top)).flex().flex_col();
            for line in lines {
                column = column.child(self.ghost_text_row(crate::editor::expand_tabs(line, editor.document().indentation.tab_size)).h(px(line_height)));
            }
            elements.push(column.into_any_element());
        }
        elements
    }
}

#[derive(Clone, Copy, PartialEq)]
enum PartialKind {
    Word,
    Line,
}

/// stringEdit.ts `applyEditsToRanges` for one range and one edit (`start..end` now ending at `new_end`): a range the
/// edit touches grows over its new text.
fn rebased(edit: &Replacement, start: Position, end: Position, new_end: Position) -> Replacement {
    let moved = |position: Position| match position.line == end.line {
        true => Position::new(new_end.line, new_end.column + position.column - end.column),
        false => Position::new(position.line + new_end.line - end.line, position.column),
    };
    let range = if edit.end < start {
        (edit.start, edit.end)
    } else if edit.start > end {
        (moved(edit.start), moved(edit.end))
    } else {
        (edit.start.min(start), if edit.end <= end { new_end } else { moved(edit.end) })
    };
    Replacement { start: range.0, end: range.1, text: edit.text.clone() }
}

/// `canBeReused`: the item's edit holds the cursor, shows, and is not shorter than the provider's range.
fn can_be_reused(item: &Item, lines: &[String], head: Position) -> bool {
    let length = |start: Position, end: Position| (end.line - start.line, if end.line == start.line { end.column - start.column } else { end.column });
    item.edit.start <= head && head <= item.edit.end && inline_completion_is_visible(&item.edit, Some(item.original.0), lines, head) && length(item.edit.start, item.edit.end) >= length(item.original.0, item.original.1)
}

/// `acceptNextWord`'s text: the first word when the text starts with one, else what comes before it; cut after the
/// first whitespace run when that ends earlier.
fn next_word(text: &str) -> String {
    let word_start = text.find(crate::editor::is_word_char);
    let mut until = match word_start {
        Some(0) => text.find(|c: char| !crate::editor::is_word_char(c)).unwrap_or(text.len()),
        Some(start) => start,
        None => text.len(),
    };
    if let Some(start) = text.find(char::is_whitespace) {
        let end = text[start..].find(|c: char| !c.is_whitespace()).map_or(text.len(), |length| start + length);
        until = until.min(end);
    }
    text[..until].to_owned()
}

/// One `InlineCompletion` DTO: its range (or the word before the cursor, `getDefaultRange`) and insert text.
fn completion_item(lines: &[String], head: Position, indentation: crate::editor::Indentation, handle: u64, pid: u64, completion: &Value) -> Option<Item> {
    let (text, snippet) = match &completion["insertText"] {
        Value::String(text) => (text.clone(), None),
        // `snippet.toString()`: the placeholders' text, unresolved variables empty.
        Value::Object(object) => {
            let template = object.get("snippet")?.as_str()?.to_owned();
            (crate::editor::expand_snippet(&template, "", false, indentation, |_| None).text, Some(template))
        }
        _ => return None,
    };
    let position = |line: &Value, column: &Value| {
        let line = (line.as_u64().unwrap_or(1).max(1) as usize - 1).min(lines.len() - 1);
        Position::new(line, char_column(&lines[line], column.as_u64().unwrap_or(1).max(1) as usize - 1))
    };
    // `Range` orders its ends, so a provider's reversed range is the same range.
    let positions = |range: &Value| {
        let (start, end) = (position(&range["startLineNumber"], &range["startColumn"]), position(&range["endLineNumber"], &range["endColumn"]));
        (start.min(end), start.max(end))
    };
    let range = &completion["range"];
    let (start, end) = match range.is_object() {
        true => positions(range),
        // `getDefaultRange`: the word part before the cursor.
        false => {
            let start = crate::editor::word_at(&lines[head.line], head.column).filter(|word| word.start < head.column).map_or(head.column, |word| word.start);
            (Position::new(head.line, start), head)
        }
    };
    let mut additional_edits = Vec::new();
    for edit in completion["additionalTextEdits"].as_array().into_iter().flatten() {
        let (start, end) = positions(&edit["range"]);
        additional_edits.push((start, end, edit["text"].as_str().unwrap_or_default().to_owned()));
    }
    Some(Item { handle, pid, idx: completion["idx"].as_u64().unwrap_or_default(), edit: Replacement { start, end, text }, original: (start, end), forward_stable: false, command: completion["command"].clone(), snippet, additional_edits })
}

#[cfg(test)]
mod tests;
