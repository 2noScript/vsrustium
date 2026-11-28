# Port to-do

The one list of open work on the port, now and later. `port/ledger.md` stays the source of truth for row status and evidence; `port/roadmap.md` keeps the milestone history and decisions. An item leaves this file in the commit that closes it.

Classes from the gap audit: 1 stale (prove with a named test, drop the comment), 2 platform limit (Artur: accepted, one line in port/notes.md "Accepted platform differences"), 3 behavior gap vs 1.147.0 (port 1:1 with a fail-without-fix test), 4 removed by an existing decision (cite it). S/M/L is size. A row whose items are open goes back to `ported` before the port starts.

## Now

Session e868a7f6 (worktree `gaps-workbench`, branch `port-gaps-workbench`), row `platform/hover` and `workbench/services/layout`:
- [ ] Editor tab Shift+F10 context menu; tab close action and the editor actions toolbar as tab stops; other title bar toolbars (`platform/hover`)

## Decisions waiting on Artur

- [ ] Merge gate additions: `/skill:retro` and a window-open check (count of app windows, not only "process alive").
- [ ] Set the `verified` rows that the audit below found gaps in to `ported`, naming the gap (no code). Until then the "verified" count overstates the port.
- [ ] Restart the gap audit (sessions stopped by Artur). Unfinished work saved on branches `port-audit-shell-wip` (accepted platform differences section in notes, class 2 comment rewrites, part_grid tests) and `port-audit-editor-wip` (screen reader alerts in editor_message.rs, editor_commands.rs, editor_status.rs, content_hover.rs), both on 5e5b1b0a915.

## Gap audit: editor

Inputs at 5e5b1b0a915. Scheduling items (manager's rule): accepted as "Scheduling differences" only with a measured same result and typing on a 50k-line TS file under 16 ms per edit; otherwise class 3.

Class 3, the port already has what the comment waits for:
- [ ] editor_message.rs:58 alert (editor/contrib/message) S
- [ ] editor_commands.rs:199 "Anchor set at" alert (editor/contrib/anchorSelect) S
- [ ] marker_navigation.rs:446 aria alert (editor/contrib/gotoError) S
- [ ] editor_status.rs:100 tab focus alert (editor/contrib/toggleTabFocusMode) S
- [ ] parameter_hints.rs:276 "hint" announcement and docs scroll (editor/contrib/parameterHints) S/M
- [ ] editor_status.rs:150 read-only indentation pick (editor/contrib/indentation) S
- [ ] action_widget.rs:87 preview opens Refactor Preview (editor/contrib/codeAction) S
- [ ] define_keybinding.rs:182 mark message in editor hover (workbench/contrib/preferences) S
- [ ] inspect_tokens.rs:3 semantic token rows (workbench/contrib/codeEditor) M
- [ ] accessibility.rs:74 BreakpointTextProperty; ledger "breakpoints wait for milestone 16" (workbench/contrib/accessibilitySignals) M
- [ ] inline_progress.rs:2 room via injected text (editor/contrib/inlineProgress) M

Class 3, behavior gaps:
- [ ] editor_view.rs:2147 drag select outside the lines, by word and line (editor/browser) M
- [ ] clipboard.rs:298, word_wrap.rs:138 wide chars as two columns, full-width advance (editor/common, editor/browser) L
- [ ] text_input.rs:194 IME candidate window placement and multi-line; :262 caret in marked text (editor/browser) M
- [ ] injected_text.rs:4 cursor stops after injections L; :35 tab stops S (editor/contrib/inlayHints)
- [ ] word_wrap.rs:121 breaks inside injected text (editor/browser) M
- [ ] linked_editing.rs:20, semantic_tokens.rs:28, color_detector.rs:21 LanguageFeatureDebounceService M
- [ ] linked_editing.rs:274 empty range 1px (linkedEditing) S
- [ ] semantic_tokens.rs:87 per-model tokens M; :89 reset on language change S; :136 setting vs theme split S
- [ ] brackets.rs:423 unclosed pair range (bracketMatching) M
- [ ] editor.rs:467 number branch of the default word pattern (editor/common) S
- [ ] smart_select.rs:188 50-char window (smartSelect) S
- [ ] find/controller.rs:101 model EOL in the seed string (find) S
- [ ] edit.rs:795 pushEOL on the undo stack (editor/common, platform/undoRedo) M
- [ ] unchanged_regions.rs:170 regions tracked through edits (diff editor) M
- [ ] bulk_text_edits.rs:159 delete soft-revert, move onto an open model (workbench/contrib/bulkEdit) M
- [ ] bulk_undo.rs:96 reload other schemes (platform/undoRedo) S
- [ ] language_detection.rs:4 all untitled models (workbench/contrib/languageDetection) M
- [ ] code_actions.rs:267 action widget focus L; :456 file and cell edits M; :888 menu-contributed hover actions S (AI entry class 4) (codeAction)
- [ ] suggest_controller.rs:803 additional edits position tracking S; :822 snippet items in `_executeCompletionItemProvider` M (suggest)
- [ ] text_input.rs:160 local history source after undo/redo (workbench/contrib/localHistory) S
- [ ] content_hover_view.rs:449 tooltip target S; content_hover.rs:481 Tab stops inside parts M (hover)
- [ ] host_requests.rs:243 FS provider model read L; :360 computeMoreMinimalEdits M; :387 save answer after dialogs M; :566 cursorStyle/lineNumbers M (MainThreadDocuments, MainThreadTextEditors)
- [ ] marker_navigation.rs:447 6px scrollbars (gotoError) S
- [ ] inline_completions.rs:424 semanticId (inlineCompletions) S
- [ ] inspect_tokens.rs:192 long lines (codeEditor) S
- [ ] standalone_color_picker.rs:4 focus (colorPicker) M
- [ ] editor_view.rs:933 suppressMouseDown diagonal zones (multiDiffEditor) S
- [ ] text_decorations.rs:55 outline outside the box S; :65 inline content text M (editor/browser)
- [ ] peek_view.rs:352, quick_diff_widget.rs:138, :524 embedded editor (peekView, scm) L
- [ ] multi_diff_editor_view.rs:94, :128, :167, :195, :618, :1077 (workbench/contrib/multiDiffEditor) M each
- [ ] diff_editor_view.rs:129 models keyed without the URI query (textmodelResolver) L
- [ ] merge_editor_view.rs:5 L, :118 M, :182 S, :250 S, :471 M, :1088 M (workbench/contrib/mergeEditor)
- [ ] notes.md:897 sticky scroll Cmd+click cursor move (editor/contrib/stickyScroll) S

Class 2 (rewrite comment, notes entry): diagnostics.rs:151, :318, find_widget.rs:680, editor_view.rs:1763, :1778 (dotted borders); action_widget.rs:239 (scale animation); word_operations.rs:98 (ICU); editor_placeholder.rs:49 (line wrapper); minimap.rs:415 (no CPU glyph raster at scale 2/3); inlay_hints_accessibility.rs:2 (focused synthetic a11y node); word_wrap.rs:477 (measure first, class 3 if GPUI gives the offset).
- [ ] Rewrite these and add the notes entries.

Scheduling (evidence rule above):
- [ ] syntax.rs:266, :301, :328 (incremental bracket tree, background tokenizer); minimap.rs:87; minimap_view.rs:432; unicode_highlight.rs:63; indentation.rs:43; comment.rs:45; smart_select.rs:243

Ledger wording:
- [ ] editor/contrib/stickyScroll "one-line children left out": upstream behavior, reword.
- [ ] workbench/contrib/codeEditor: notes.md:503 "files.insertFinalNewline not ported" looks stale (class 1).

## Gap audit: views

- [ ] debug_service.rs:1329 preLaunchTask/postDebugTask (contrib/debug) M
- [ ] debug_console.rs:225 ANSI SGR; :35 filter box and session picker (contrib/debug) M
- [ ] debug_commands.rs:237 run-to-cursor breakpoint session-only (contrib/debug) S
- [ ] Debug console history across windows (contrib/debug) S
- [ ] Disassembly view (contrib/debug) L
- [ ] extensionHost launch type (contrib/debug) L
- [ ] processExplorer: Debug entry (`debug.startFromConfig`) (contrib/processExplorer) S
- [ ] Debug notes: configurationResolver "not merged", hover/inline values "wait m13", Testing badge "waits m11": likely class 1, prove
- [ ] testing_service.rs:235 workspace trust prompt (contrib/testing) S
- [ ] task_service.rs:394 Tasks output channel; :601 `${selectedText}` (contrib/tasks, configurationResolver) S
- [ ] timeline_view.rs:354 pageSize from view height (contrib/timeline) S
- [ ] local_history_actions.rs:133 extension FS provider resources (contrib/localHistory) M
- [ ] webview_views.rs:76 badge; :204 other view containers and `when`; workbench.rs:1545 webview views in view_panes (contrib/webviewView) L
- [ ] explorer_actions.rs:322 explorerResourceReadonly from readonly.rs (contrib/files) S
- [ ] Files m12: unreadable folder error in tree (also explorer.rs:664), non-file workspace folders, Finder file paste, reorder folders by drag, revert dirty editors on move (also files/operations.rs:111), screen reader compact check (contrib/files) M
- [ ] Files m12: explorer errors as dialog, Add Folder error, readonly: likely class 1, prove
- [ ] Sticky tab shrink with badge (contrib/files; editor tabs belong to the item-focus session)
- [ ] backup_tracker.rs:168 orphaned backups (services/workingCopy) M; :278 interactive window backup (contrib/interactive) M
- [ ] output_actions.rs:296 open `output:` resource; output_view.rs:170 quiet reveal status entry; :278 "..." menu; :3 panel view (likely class 1) (contrib/output) S each
- [ ] comment_thread_widget.rs:5 several forms; :29 body line height; comments_view.rs:4 thread menus, filter highlights and history, markdown body; comment_navigation.rs:3 focus and whole-line ranges (contrib/comments) M
- [ ] scm_view.rs:80 headers as view_panes panes; :492 labels.ts shorten (contrib/scm) M
- [ ] perf_view.rs:119 CPU speed and memory metrics (contrib/performance) S
- [ ] notebook_outline.rs:95 sticky rows; folding.rs:122 levels above 1; dnd.rs:89 multi-range drag; m17d: stale cell toolbar actions, restored status bar items, unfocused cell hovers, breadcrumbs `...` (contrib/notebook) M
- [ ] extension/ipynb "differences left" (notes m17 765/775/779/785): mostly class 1, prove; rest class 3
- [ ] media_preview.rs:101 non-file resources; :127 several previews per file; :156 mediaCodecs.ts (contrib/mediaPreview) M
- [ ] terminal_view.rs:776 Ctrl+D exit exception; :890 contributed profiles (contrib/terminal) M
- [ ] custom_editors.rs:142 ask between two defaults; :303 replacement in the closed one's place; :480 user associations; :548 several panels per resource (contrib/customEditor) M
- [ ] problems_view.rs:5 indent guides, focus (multi-select exists) (contrib/markers) S
Class 2: webview_panels.rs:276 and notebook webview under overlays (NSView over Metal); explorer_find.rs:362 filterMatchBorder; logs_actions.rs:46 focus marker; files tooltip line wrapper, pin hover after Cmd+W, compact row folder. logs_actions.rs:56 main.log: one process, no main log; the Open Logs picker lists only logs that exist.
Class 4: notebook "Add Cell Output to Chat" (AI).

## Gap audit: shell

- [ ] workbench/parts/activitybar: SCM, Debug, Extensions clicks and badges are class 1, add a named test and drop the clause S
- [ ] extension/theme-*: breadcrumb symbol, light bulb, language status likely class 1, prove with pixel-check (host lane) S
- [ ] platform/quickinput: QuickWidget class 1; QuickTree class 4 (chat); anchored pickers for editor tabs, separator buttons (terminal run recent), item hovers class 3 M
- [ ] workbench/services/actions: about 38 unmapped `contributes.menus` ids (debug/*, terminal/*, testing/*, scm/repository*, scm/artifact*, viewContainer/title, webview/context, extension/context, editor/title/run, modalEditor/editorTitle, notebook/cell/execute, notebook/kernelSource, mergeEditor/result/title, comments peek, issue/reporter); chat/*, agents/*, ports/*, statusBar/remoteIndicator class 4; touchBar class 2 L
- [ ] workbench/services/views: view_locations.rs:523 extension containers take no added views, hidden state keyed by Explorer M
- [ ] workbench/services/workspaces: workspace_editing.rs:243 window reopens in place L; :379 S
- [ ] workbench/contrib/url: opener.rs:268 fromWorkspace S
- [ ] workbench/services/preferences: side-by-side editor type for custom editors and media, copied/reopened opens as primary, host sees primary only M
- [ ] Callers landed, port now: editor_menus.rs:209 submenus; preferences.rs:57, :84, :240; unsupported_settings.rs:116 (remote part class 4); welcome_page.rs:148, :608, :1389, :1405; references_peek.rs:243; keybindings_editor_view.rs:1421; url_handlers.rs:49; search_editor_view.rs:270; menubar.rs:193 (Check for Updates, Switch Window, Always on Top: port if GPUI sets window level, else class 2 naming the API) S each
- [ ] Small: actions.rs:277, :287 (MainThreadEditorTabs); command_line.rs:159, :197; workspace_actions.rs:129; relauncher.rs:49; walkthrough_part.rs:324; scroll_locking.rs:21; quick_pick_pin.rs:72; keyboard.rs:53, :173; configuration.rs:19; language_status.rs:525; terminal_editor.rs:35; inlay_hints.rs:21, :659; code_lens.rs:67, :312; settings_editor_view.rs:1346, :1381; extension_editor.rs:544; welcome_page.rs:207, :1469; proxy_auth.rs:98; problems_quick_fix.rs:4; view_panes.rs:510; editor_groups.rs:1051
- [ ] Large: modal_editor_group.rs:25 and keybindings_editor_view.rs:1009 editor pane registry; references_peek.rs:67 embedded editor preview; terminal_editor.rs:249 panel terminal persistence; extension_editor.rs:485 feature tables; proxy_auth.rs:48 proxy login dialog
- [ ] Need hover.rs (after the item-focus session): hover.rs:720; language_status.rs:243, :294
- [ ] preferences.rs:178 macOS default table only: cite the macOS-only scope if written, else port the other tables as data
Class 2 (done on `port-audit-shell-wip`): workbench.rs:1695, quick_input_view.rs:928, search_editor_view.rs:436 (dotted borders); context_menu.rs:406, quick_input_view.rs:420 (transforms); middle_scroll.rs:77 (all-scroll cursor); dialog_view.rs:285; settings_editor_view.rs:1451; search_editor_view.rs:487 (screen reader alert); localization.rs:260.
Class 4: editor_group_watermark.rs:69 (chat); workspace_trust_view.rs:53 (branding); release_notes.rs:5 (GitHub release feed).

## Gap audit: platform

Session audit-platform (branch `port-audit-platform`). Classified and accepted by the manager.

Class 3:
- [ ] exthost/session.rs:755 generic fallback: list the 1.147.0 MainThread* methods that still answer `undefined`, port the ones an extension can observe (seam/rpc) L
- [ ] main_thread_errors: workspace trust and virtual workspace messages for a disabled dependency (MainThreadExtensionService) S
- [ ] exthost/request.rs:3 `http.proxy*` settings not applied (platform/request) M
- [ ] exthost/main_thread_files.rs:29 provider call timeout, upstream waits (MainThreadFileSystem) S
- [ ] config/workspace.rs:101 folders of non-file schemes (platform/workspace) L
- [ ] exthost/settings_file_system.rs:3 `vscode://defaultsettings` only through openTextDocument (MainThreadFileSystem) M
- [ ] exthost/zip.rs:37 zip64 VSIX refused (platform/extensionManagement) S
- [ ] search/text_search.rs:129, search/file_search.rs:90 symlink loop rerun (workbench/services/search) S
- [ ] files/encoding.rs:251 language-scoped `files.encoding` S; :286 cp950 table as data, 1:1 with iconv-lite M (workbench/services/textfile)
- [ ] config/json_schema.rs:13 schema registries of installed extensions (platform/jsonschemas) L
- [ ] host_sync.rs:179 notebook cells: only rendered ones (MainThreadTextEditors) M
- [ ] nls.rs:29 per-module messages (workbench/services/localization) M
- [ ] theme.rs:151 `.tmTheme` tokenColors M; file_icons.rs:245 parent folder keys S (workbench/services/themes)
- [ ] cli.rs:167 stdin terminal encoding (platform/environment) S
- [ ] keybindings_editor.rs:213 command args metadata (workbench/services/keybinding) M
- [ ] settings_editor.rs:935 `@lang:` value M; :992 markdown M (workbench/contrib/preferences)
- [ ] explorer/nesting.rs:126 second `*` (workbench/contrib/files) S
- [ ] walkthroughs.rs:643 `featuredFor` (workbench/contrib/welcomeGettingStarted) S
- [ ] webview.rs:398 non-file resources (workbench/contrib/webview) M
- [ ] output.rs:265 logger group and `when` (workbench/services/output) M
- [ ] terminal/completion_service.rs:348 readdir order (workbench/contrib/terminalContrib) S
- [ ] notebook.rs:690 compressOutputItemStreams (workbench/contrib/notebook) S
- [ ] main.rs:583 custom editors memento (workbench/contrib/customEditor) S
- [ ] snippets.rs:29 SnippetBodyInsights (workbench/contrib/snippets) M
- [ ] main_thread_commands.rs:111 two MainThreadUrls modules, cleanup (MainThreadUrls) S
- [ ] languages.rs:309 glob syntax in `files.associations` (workbench/services/language) S
- [ ] tf_idf.rs:150 `\p{Letter}` through `regex` (platform/quickinput) S
- [ ] output/filter.rs:100 hidden areas (workbench/contrib/output) M: last, after the editor audit lands hidden areas; report if it never does

Class 1: `$setPerformanceMarks` (ledger text, main_thread.rs:61); terminal/completion_model.rs:201 (upstream HACK, reword).
- [ ] Prove and reword these.

Class 2: terminal/serialize.rs:15 (alacritty_terminal private inactive grid); terminal/completion_model.rs:274, command_palette.rs:545, filters.rs:316 (ICU).
- [ ] Rewrite these and add the notes entries.

Class 4: main_thread_workspace.rs:150 (mainthread/MainThreadSearch removed); terminal/completion_service.rs:102 (remote, macOS only).
- [ ] Reword these.

## Later

- [ ] M20 completion check once every row is `verified`, `removed` or `n/a` (api-tests and pixel-check already met).
- [ ] M22 step 3 (new `main`, `upstream/` checkout): needs Artur's go-ahead; then step 4 (clean clone check).
- [ ] M21 uplift to 1.148.0: postponed by Artur; plan `port/plans/uplift-1.147.0-to-1.148.0.md`.
- [ ] Updater publication: Artur's manual step.
- [ ] Bun host dropped from 57 to 41 MiB between milestones 1 and 2, not investigated (`port/results/benchmark.md`).
- [ ] Wu measured 99 MiB once and 154 to 156 MiB later, cause not investigated.
- [ ] Bun runs without `@vscode/native-watchdog` (oven-sh/bun#18546): a host with a stuck event loop is not killed. Recheck on each Bun upgrade.
- [ ] From the workbench/contrib/files pass: no TypeScript suggest list after typing `x` in the ui-pair run (unchecked); Explorer not paired in the light and high contrast themes. (Tooltip wrap and pin hover after Cmd+W are class 2, above.)
