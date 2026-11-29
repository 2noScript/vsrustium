# Port roadmap

Milestones from today to a shippable port, each with its scope, its done-when check and the ledger rows it moves. `port/ledger.md` stays the source of truth for status and evidence; this file only says in which milestone a row moves. Open work, now and later, is the "Open work" section below. Every `todo`, `stub` and `ported` row of the ledger is named exactly once below (checked by the command at the end).

Rule for every milestone (Artur): a feature ships end to end and 1:1 with VS Code 1.147.0: UI, keyboard and mouse, the main-thread side the extension host calls, persistence, same look and behavior, upstream logic and tests ported, checked against the reference. Fewer complete features beat more partial ones; a `shortcut:` is only for a missing platform capability or a product decision.

Mouse cursors are part of the look (Artur): every element gets the cursor the reference CSS gives it (`rg 'cursor:' src/vs --glob '*.css'`): `pointer` on clickable items (activity bar, tabs, list rows, status bar items with a command, buttons, links), `text` over editor text and input fields, the resize cursors on sashes, `default` elsewhere. GPUI: `.cursor_pointer()`, `.cursor_text()`, `.cursor_ew_resize()` and the like on the element, never a window-wide cursor.

Ledger today: 368 verified, 71 ported, 0 stub, 0 todo, 126 removed, 28 n/a (of 593 rows).

## Open work

The one list of open work, now and later. An item leaves it in the commit that closes it: delete its table row.

Classes from the gap audit: 1 stale (prove with a named test, drop the comment), 2 platform limit (Artur: accepted, one line in port/notes.md "Accepted platform differences"), 3 behavior gap vs 1.147.0 (port 1:1 with a fail-without-fix test), 4 removed by an existing decision (cite it). Size: S, M, L. A row whose items are open stays `ported` until they close.

| section | open | owner |
|---|---:|---|
| [Decisions waiting on Artur](#decisions-waiting-on-artur) | 2 | Artur |
| [Gap audit: editor](#gap-audit-editor) | 38 | branch `port-audit-editor` |
| [Gap audit: views](#gap-audit-views) | 18 | branch `port-audit-views` |
| [Gap audit: shell](#gap-audit-shell) | 30 | branch `port-audit-shell` |
| [Gap audit: platform](#gap-audit-platform) | 15 | branch `port-audit-platform` |
| [Linux](#linux) | 18 | branch `port-linux` (milestone 23) |
| [Later](#later) | 8 | manager |

### Decisions waiting on Artur

| item | note |
|---|---|
| Windows signing | Authenticode certificate for milestone 24 |
| Merge gate additions | `/skill:retro` and a window-open check (count of app windows, not only "process alive") |

### Gap audit: editor

Inputs at 5e5b1b0a915. Scheduling items (manager's rule): accepted as "Scheduling differences" only with a measured same result and typing on a 50k-line TS file under 16 ms per edit; otherwise class 3.

| where | gap | ledger row | class | size |
|---|---|---|---|---|
| define_keybinding.rs:182 | mark message in the editor hover | workbench/contrib/preferences | 3 | S |
| inspect_tokens.rs:3 | semantic token rows | workbench/contrib/codeEditor | 3 | M |
| accessibility.rs:74 | BreakpointTextProperty; ledger "breakpoints wait for milestone 16" | workbench/contrib/accessibilitySignals | 3 | M |
| inline_progress.rs:2 | room via injected text | editor/contrib/inlineProgress | 3 | M |
| clipboard.rs:298, word_wrap.rs:138 | wide chars as two columns, full-width advance | editor/common, editor/browser | 3 | L |
| text_input.rs:194, :262 | IME candidate window placement and multi-line; caret in marked text | editor/browser | 3 | M |
| injected_text.rs:4, :35 | cursor stops after injections (L); tab stops (S) | editor/contrib/inlayHints | 3 | L |
| word_wrap.rs:121 | breaks inside injected text | editor/browser | 3 | M |
| linked_editing.rs:20, semantic_tokens.rs:28, color_detector.rs:21 | LanguageFeatureDebounceService | linkedEditing, semanticTokens, colorPicker | 3 | M |
| linked_editing.rs:274 | empty range 1px | editor/contrib/linkedEditing | 3 | S |
| semantic_tokens.rs:87, :89, :136 | per-model tokens (M); reset on language change (S); setting vs theme split (S) | semanticTokens | 3 | M |
| brackets.rs:423 | unclosed pair range | editor/contrib/bracketMatching | 3 | M |
| `word_at` callers: suggest_controller.rs, snippets.rs, goto_definition_link.rs, marker_decorations.rs, goto_symbol.rs | `model.getWordAtPosition` takes the language's `wordPattern` through `getWordAtText`; the port matches `DEFAULT_WORD_REGEXP` | editor/common | 3 | M |
| find/controller.rs:101 | model EOL in the seed string | editor/contrib/find | 3 | S |
| edit.rs:795 | pushEOL on the undo stack | editor/common, platform/undoRedo | 3 | M |
| unchanged_regions.rs:170 | regions tracked through edits | diff editor | 3 | M |
| bulk_text_edits.rs:159 | delete soft-revert, move onto an open model | workbench/contrib/bulkEdit | 3 | M |
| bulk_undo.rs:96 | reload other schemes | platform/undoRedo | 3 | S |
| language_detection.rs:4 | all untitled models | workbench/contrib/languageDetection | 3 | M |
| code_actions.rs:267, :888 | action widget focus (L); menu-contributed hover actions (S, AI entry class 4) | editor/contrib/codeAction | 3 | L |
| suggest_controller.rs:803, :822 | additional edits position tracking (S); snippet items in `_executeCompletionItemProvider` (M) | editor/contrib/suggest | 3 | M |
| text_input.rs:160 | local history source after undo/redo | workbench/contrib/localHistory | 3 | S |
| content_hover_view.rs:449, content_hover.rs:481 | tooltip target (S); Tab stops inside parts (M) | editor/contrib/hover | 3 | M |
| host_requests.rs:243, :360, :387, :566 | FS provider model read (L); computeMoreMinimalEdits (M); save answer after dialogs (M); cursorStyle/lineNumbers (M) | MainThreadDocuments, MainThreadTextEditors | 3 | L |
| marker_navigation.rs:447, parameter_hints.rs | 6px scrollbars | gotoError, parameterHints | 3 | S |
| inline_completions.rs:424 | semanticId | editor/contrib/inlineCompletions | 3 | S |
| inspect_tokens.rs:192 | long lines | workbench/contrib/codeEditor | 3 | S |
| standalone_color_picker.rs:4 | focus | editor/contrib/colorPicker | 3 | M |
| editor_view.rs:933 | suppressMouseDown diagonal zones | workbench/contrib/multiDiffEditor | 3 | S |
| text_decorations.rs:55, :65 | outline outside the box (S); inline content text (M) | editor/browser | 3 | M |
| peek_view.rs:352, quick_diff_widget.rs:138, :524 | embedded editor | editor/contrib/peekView, workbench/contrib/scm | 3 | L |
| multi_diff_editor_view.rs:94, :128, :167, :195, :618, :1077 | six gaps, M each | workbench/contrib/multiDiffEditor | 3 | L |
| diff_editor_view.rs:129 | models keyed without the URI query | workbench/services/textmodelResolver | 3 | L |
| merge_editor_view.rs:5, :118, :182, :250, :471, :1088 | L, M, S, S, M, M | workbench/contrib/mergeEditor | 3 | L |
| notes.md:897 | sticky scroll Cmd+click cursor move | editor/contrib/stickyScroll | 3 | S |
| diagnostics.rs:151, :318, find_widget.rs:680, editor_view.rs:1763, :1778 | dotted borders: rewrite the comments, notes entry | editor | 2 | S |
| action_widget.rs:239, word_operations.rs:98, editor_placeholder.rs:49, minimap.rs:415, inlay_hints_accessibility.rs:2 | scale animation; ICU; line wrapper; no CPU glyph raster at scale 2/3; focused synthetic a11y node: rewrite, notes entry | editor | 2 | S |
| word_wrap.rs:477 | measure first; class 3 if GPUI gives the offset | editor/browser | 2 | S |
| syntax.rs:266, :301, :328; minimap.rs:87; minimap_view.rs:432; unicode_highlight.rs:63; indentation.rs:43; comment.rs:45; smart_select.rs:243 | incremental bracket tree, background tokenizer and the rest: scheduling evidence rule above | editor | scheduling | L |

### Gap audit: views

| where | gap | ledger row | class | size |
|---|---|---|---|---|
| debug restart | `workbench.action.debug.restart` (a `terminated` event with `restart`) starts a new session; debugService.ts `restartSession` relaunches the same session object, so its Debug Console output stays | contrib/debug | 3 | M |
| Disassembly view | not ported | contrib/debug | 3 | L |
| extensionHost launch type | not ported | contrib/debug | 3 | L |
| debug hover, inline values | debugHover.ts (`$provideEvaluatableExpression`, evaluate on hover) and the `debug.inlineValues` decorations (`$provideInlineValues`) | contrib/debug | 3 | L |
| Testing view count badge | testingExplorerView.ts `renderActivityBadge` (`testing.countBadge` number, running spinner, continuous icon) | contrib/testing | 3 | M |
| local_history_actions.rs:133 | extension FS provider resources | contrib/localHistory | 3 | M |
| webview_views.rs:76, :204, workbench.rs:1545 | badge; other view containers and `when`; webview views in view_panes | contrib/webviewView | 3 | L |
| Files m12, explorer.rs:664, files/operations.rs:111 | unreadable folder error in the tree, non-file workspace folders, Finder file paste, reorder folders by drag, revert dirty editors on move, screen reader compact check | contrib/files | 3 | M |
| sticky tab | shrink with badge | contrib/files | 3 | S |
| backup_tracker.rs:168, :278 | orphaned backups (services/workingCopy); interactive window backup (contrib/interactive) | services/workingCopy, contrib/interactive | 3 | M |
| output_actions.rs:296 | open `output:` resource (the panel model holds the filtered text, so the editor needs its own model or hidden areas) | contrib/output | 3 | M |
| comment_thread_widget.rs:5, :29, comments_view.rs:4, comment_navigation.rs:3 | several forms; body line height; thread menus, filter highlights and history, markdown body; focus and whole-line ranges | contrib/comments | 3 | M |
| scm_view.rs:80, :492 | headers as view_panes panes; labels.ts shorten | contrib/scm | 3 | M |
| notebook_outline.rs:95, folding.rs:122, dnd.rs:89, m17d | sticky rows; levels above 1; multi-range drag; stale cell toolbar actions, restored status bar items, unfocused cell hovers, breadcrumbs `...` | contrib/notebook | 3 | M |
| extension/ipynb | "differences left" (notes m17 765/775/779/785): mostly class 1, prove; the rest class 3 | extension/ipynb | 1 | M |
| media_preview.rs:101, :127, :156 | non-file resources; several previews per file; mediaCodecs.ts | contrib/mediaPreview | 3 | M |
| terminal_view.rs:776, :890 | Ctrl+D exit exception; contributed profiles | contrib/terminal | 3 | M |
| custom_editors.rs:142, :303, :480, :548 | ask between two defaults; replacement in the closed one's place; user associations; several panels per resource | contrib/customEditor | 3 | M |
| problems_view.rs:5 | indent guides, focus (multi-select exists) | contrib/markers | 3 | S |

Class 2, accepted: webview_panels.rs:276 and the notebook webview under overlays (NSView over Metal); explorer_find.rs:362 filterMatchBorder; logs_actions.rs:46 focus marker; files tooltip line wrapper, pin hover after Cmd+W, compact row folder. logs_actions.rs:56 main.log: one process, no main log; the Open Logs picker lists only logs that exist. Class 4: notebook "Add Cell Output to Chat" (AI).

### Gap audit: shell

| where | gap | ledger row | class | size |
|---|---|---|---|---|
| extension/theme-* | breadcrumb symbol, light bulb, language status: likely class 1, prove with pixel-check (host lane) | extension/theme-* | 1 | S |
| platform/quickinput | anchored pickers for editor tabs, separator buttons (terminal run recent), item hovers; QuickWidget class 1; QuickTree class 4 (chat) | platform/quickinput | 3 | M |
| contributes.menus | about 38 unmapped ids: debug/*, terminal/*, testing/*, scm/repository*, scm/artifact*, viewContainer/title, webview/context, extension/context, editor/title/run, modalEditor/editorTitle, notebook/cell/execute, notebook/kernelSource, mergeEditor/result/title, comments peek, issue/reporter; chat/*, agents/*, ports/*, statusBar/remoteIndicator class 4; touchBar class 2 | workbench/services/actions | 3 | L |
| view_locations.rs:523 | extension containers take no added views, hidden state keyed by Explorer | workbench/services/views | 3 | M |
| workspace_editing.rs:243, :379 | window reopens in place (L); (S) | workbench/services/workspaces | 3 | L |
| opener.rs:268 | fromWorkspace | workbench/contrib/url | 3 | S |
| side-by-side editor | editor type for custom editors and media, copied/reopened opens as primary, host sees primary only | workbench/services/preferences | 3 | M |
| actions.rs:277, :287 | small | MainThreadEditorTabs | 3 | S |
| command_line.rs:159, :197 | small | | 3 | S |
| workspace_actions.rs:129 | small | | 3 | S |
| relauncher.rs:49 | small | | 3 | S |
| scroll_locking.rs:21 | small | | 3 | S |
| quick_pick_pin.rs:72 | small | | 3 | S |
| keyboard.rs:53, :173 | small | | 3 | S |
| configuration.rs:19 | small | | 3 | S |
| terminal_editor.rs:35 | small | | 3 | S |
| inlay_hints.rs:21, :659 | small | | 3 | S |
| code_lens.rs:67, :312 | small | | 3 | S |
| settings_editor_view.rs:1346, :1381 | small | | 3 | S |
| extension_editor.rs:544 | small | | 3 | S |
| proxy_auth.rs:98 | small | | 3 | S |
| problems_quick_fix.rs:4 | small | | 3 | S |
| view_panes.rs:510 | small | | 3 | S |
| editor_groups.rs:1051 | small | | 3 | S |
| modal_editor_group.rs:25, keybindings_editor_view.rs:1009 | editor pane registry | | 3 | L |
| references_peek.rs:67 | embedded editor preview | | 3 | L |
| terminal_editor.rs:249 | panel terminal persistence | | 3 | L |
| extension_editor.rs:485 | feature tables | | 3 | L |
| proxy_auth.rs:48 | proxy login dialog | | 3 | L |
| welcome_page.rs, walkthrough_part.rs | tests for bold/italic/code runs (422615446e4) and h4 uppercase (f65b6c41a04) go through the rendered path, fail without the call | welcomeGettingStarted, welcomeWalkthrough | 1 | S |
| language_status.rs | hover 4 px wider; no background under the hovered item | languageStatus | 3 | S |

Class 2 (done on `port-audit-shell-wip`): workbench.rs:1695, quick_input_view.rs:928, search_editor_view.rs:436 (dotted borders); context_menu.rs:406, quick_input_view.rs:420 (transforms); middle_scroll.rs:77 (all-scroll cursor); dialog_view.rs:285; settings_editor_view.rs:1451; search_editor_view.rs:487 (screen reader alert); localization.rs:260. Class 4: editor_group_watermark.rs:69 (chat); workspace_trust_view.rs:53 (branding); release_notes.rs:5 (GitHub release feed).

### Gap audit: platform

| where | gap | ledger row | class | size |
|---|---|---|---|---|
| language_features (MainThreadLanguageFeatures `$setLanguageConfiguration`) | `languages.setLanguageConfiguration` is dropped: comments, brackets, wordPattern, indentationRules, onEnterRules of extensions (typescript-language-features JSDoc ` * ` continuation, html) | mainthread/MainThreadLanguageFeatures | 3 | L |
| host_sync.rs (ExtHostEditors `$acceptEditorDiffInformation`, `$getDiffInformation`) | `TextEditor.diffInformation` is never sent: git's blame status bar item and editor decoration need it (textEditorDiffInformation, enabled by git and markdown) | mainthread/MainThreadTextEditors | 3 | L |
| proxy_auth.rs (MainThreadWorkspace `$resolveProxy`, `$lookupKerberosAuthorization`) | extension requests ignore the system proxy and PAC: `session.resolveProxy` answers per URL upstream | mainthread/MainThreadWorkspace | 3 | M |
| host_requests.rs (MainThreadTextEditors `$tryShowEditor`, `$tryHideEditor`) | deprecated `TextEditor.show`/`hide` do nothing | mainthread/MainThreadTextEditors | 3 | S |
| terminal_host.rs (MainThreadTerminalService `$startLinkProvider`, `$stopLinkProvider`) | `window.registerTerminalLinkProvider` links never show | mainthread/MainThreadTerminalService | 3 | M |
| terminal_host.rs (MainThreadTerminalService `$registerProfileProvider`) | `window.registerTerminalProfileProvider` profiles cannot be launched | mainthread/MainThreadTerminalService | 3 | M |
| scm.rs (MainThreadSCM `$onDidChangeHistoryProviderHistoryItemRefs`) | the graph and its ref filter do not follow added, changed or removed refs | mainthread/MainThreadSCM | 3 | M |
| scm.rs (MainThreadSCM `$onDidChangeArtifacts`) | no artifacts (branches, tags, stashes) under repositories in the Repositories view (scmArtifactProvider, enabled by git) | mainthread/MainThreadSCM | 3 | M |
| custom_editors.rs (MainThreadCustomEditors `$onDidChangeCustomTextEditorSelection`) | a custom text editor's selection does not reach editor navigation history (customTextEditorNavigation, enabled by markdown) | mainthread/MainThreadCustomEditors | 3 | S |
| config/workspace.rs:101 | folders of non-file schemes, with the `notSupportedInWorkspace` message for a dependency disabled by a virtual workspace | platform/workspace, MainThreadExtensionService | 3 | L |
| config/json_schema.rs:13 | schema registries of installed extensions | platform/jsonschemas | 3 | L |
| host_sync.rs:179 | notebook cells: only the ones a ListView template holds (rowCache.ts keeps a released template's model, listView.ts `render` order; markup cells only after edit mode) | MainThreadTextEditors | 3 | L |
| nls.rs:29 | per-module messages: 353 English strings have more than one German translation; needs (module, key) per call from a build-time source map, no heuristic (manager), last | workbench/services/localization | 3 | L |
| webview.rs:398 | non-file resources: `localResourceRoots` as URIs, the scheme handler answers from the provider's `$readFile` | workbench/contrib/webview | 3 | L |
| output/filter.rs:100 | hidden areas: last, after the editor audit lands hidden areas; report if it never does | workbench/contrib/output | 3 | M |

### Linux

Gaps of the Linux build (roadmap milestone 23): a macOS feature the Linux build does not have yet. One row per gap, with the state the app shows instead.

| where | gap | Linux shows now | size |
|---|---|---|---|
| app/src/webview/linux.rs:14 | webviews through WebKitGTK (wry): webview panels and views, editor insets, notebook outputs, extension details, release notes | no webview: `supported()` is false and each webview surface stays empty | L |
| exthost/src/main_thread_secret_state.rs:46 | secrets in the Secret Service (libsecret) | secrets kept in memory, lost on quit | M |
| app/src/clipboard.rs:97 | clipboard file lists, HTML and other custom formats, the find text | text only; the other formats read empty | M |
| app/src/workbench/themes.rs:47 | host color scheme and high contrast from the xdg-desktop-portal Settings | always light, never high contrast | S |
| app/src/dialog.rs:63 | native message box (GTK) | the custom workbench dialog | M |
| app/src/system_wide_keybindings/linux.rs:20 | system-wide keybindings (xdg-desktop-portal GlobalShortcuts, X11 grabs) | registration fails | M |
| app/src/power/linux.rs:8 | powerMonitor: idle time, lock state, battery, sleep and resume events, power save blockers (logind) | idle 0, never locked, on AC, no events, blockers return an id but hold nothing | M |
| app/src/accessibility_signals.rs:119 | accessibility signal sounds | no sound, an error in the log | S |
| app/src/metered_connection.rs:57 | metered connection (NetworkManager) | never metered | S |
| app/src/keyboard_layout/linux.rs:8 | keyboard layout info and raw mapping (xkbcommon) | empty layout, US scan code fallback | M |
| app/src/workbench/host.rs:330 | always on top | the commands do nothing, the context key stays false | S |
| app/src/workbench/accessibility.rs:531 | screen reader and reduced motion detection (AT-SPI, portal) | never on | S |
| app/src/file_dialog.rs:28 | dialog title, button label, filters and default folder in the portal file chooser | the portal chooser with its defaults | S |
| exthost/src/request/linux.rs:24 | the `<local>` proxy bypass rule | left out of `--noproxy` | S |
| app/src/workbench/shell_command.rs:65 | `code` CLI install to `~/.local/bin` | the macOS osascript install | S |
| app/src/update/install.rs:51 | updates as a download link (no in-place install) | the macOS ditto and codesign install | M |
| app/src/diagnostics.rs:308 | machine info from `/proc` (CPU model, memory, release) | sysctl fails, fields empty | S |
| app/src/workbench/menubar.rs:173 | menu bar in the custom title bar | not checked yet (step 3 run) | M |

### Later

| item | note |
|---|---|
| M20 completion check | once every row is `verified`, `removed` or `n/a` (api-tests and pixel-check already met) |
| M21 uplift to 1.148.0 | postponed by Artur; plan `port/plans/uplift-1.147.0-to-1.148.0.md`, summary `port/notes.md` "VS Code 1.148.0" |
| M24 Windows build | after milestone 23 (roadmap) |
| Oniguruma warnings | the app logs "Invalid regular expression ... unmatched range specifier" for the css, html, less, scss, handlebars and jsx-tags grammars at start (release clean clone), not investigated |
| Bun host size | dropped from 57 to 41 MiB between milestones 1 and 2, not investigated (`port/results/benchmark.md`) |
| Wu memory | measured 99 MiB once and 154 to 156 MiB later, cause not investigated |
| Bun native-watchdog | Bun runs without `@vscode/native-watchdog` (oven-sh/bun#18546): a host with a stuck event loop is not killed; recheck on each Bun upgrade |
| files pass leftovers | no TypeScript suggest list after typing `x` in the ui-pair run (unchecked); Explorer not paired in the light and high contrast themes |

## Milestones

Status of every milestone. Built means its scope works end to end and its done-when checks ran; the rows it left `ported` name their gaps, and those gaps are the "Open work" tables above. Ported counts are from the ledger today.

| milestone | status | evidence or what is left |
|---|---|---|
| 1 extension host seam | done | `exthost-probe` 30/30 built-ins on Bun, `port/results/benchmark.md`; `seam/rpc` ported |
| 2 empty workbench | done | `port/results/pixels.md` milestone 2 |
| 3 open a folder | done | `port/results/pixels.md` milestone 3 |
| 4 open a file | done | `port/results/pixels.md` milestone 4 |
| 5 edit and save | done | `port/notes.md` milestone 5, `cargo test -p app` with `live_host` |
| 6 API test harness | done | `port/tools/api-tests`, `port/results/api-tests.md`; 1 row ported |
| 7 syntax colors and themes | done | colorize fixtures match the reference; 1 row ported |
| 8 editor viewport and editing | built, gaps open | 11 rows ported |
| 9 commands, keybindings, menus, quick input | built, gaps open | 3 rows ported |
| 10 settings, storage, profiles | built, gaps open | 4 rows ported |
| 11 workbench layout and chrome | built, gaps open | 5 rows ported |
| 12 files, explorer, search, workspace | built, gaps open | 6 rows ported |
| 13 language features | built, gaps open | 19 rows ported |
| 14 source control and diff | built, gaps open | 4 rows ported |
| 15 terminal, tasks, output | built, gaps open | 3 rows ported |
| 16 debug and testing | built, gaps open | 2 rows ported |
| 17 webviews and notebooks | built, gaps open | 6 rows ported |
| 18 extensions: install, update, gallery | built, gaps open | 3 rows ported |
| 19 product shell, privacy, accessibility, release | built, gaps open | 2 rows ported; signed and notarized `v1.147.0-insider` published |
| 20 parity | partly met | api-tests 318/28/0 and 4/0/0 met, pixel-check met; ledger not met: 71 rows ported |
| 21 uplift to 1.148.0 | waiting | starts when milestone 20 closes; what changed and what it needs: `port/notes.md` "VS Code 1.148.0" |
| 22 split from the VS Code tree | done | `main` holds the port only, `upstream/` at 1.147.0; clean clone build and api-tests (release check) |
| 23 Linux build | in progress | branch `port-linux`: build container done, `cargo check` on Linux next |
| 24 Windows build | planned | after milestone 23; Authenticode certificate waits on Artur |

## 5. Edit and save

Scope: one cursor with selection, the `coreCommands.ts` cursor and delete commands, typing with IME through GPUI's input handler, undo/redo with `editStack.ts` stops, clipboard, save and dirty state; the host hears `$acceptModelChanged`, `$acceptDirtyStateChanged`, `$acceptModelSaved` and selection changes. Written in `editor/cursor.rs`, `editor/edit.rs`, `workbench/text_input.rs`, `host_sync.rs`.

Done when: `cargo test -p app` passes with the cursor, edit and host sync tests (including `live_host_takes_edits_and_typescript_sees_the_new_text`); typing in `notes.txt` then Cmd+S writes the file and the tab loses its dirty dot; pixel-check of the three earlier windows unchanged.

Notes shortcuts closed here: no editing and no keyboard. The cursor still does not blink. Rows this milestone left `todo` or `stub` moved to milestone 8.

Rows: `editor/contrib/clipboard` `editor/contrib/wordOperations`

## 6. API test harness

Scope: run `extensions/vscode-api-tests` against the port, so every later milestone reports a pass count against the reference baseline (`port/results/api-tests-reference.md`: folder 356/46/0, workspace 4/0/0). Needs `--extensionDevelopmentPath` / `--extensionTestsPath` in `code-gpui`, the test runner's exit code reaching the parent, host errors and console forwarded to the port's log, and a `port/tools/api-tests` script on the Studio.

Done when: `port/tools/api-tests` prints passing/pending/failing per suite for the port and writes them to `port/results/api-tests.md`; the run finishes (failures allowed) without a hang.

Rows: `extension/vscode-api-tests` `mainthread/MainThreadExtensionService` `mainthread/MainThreadErrors` `mainthread/MainThreadConsole` `mainthread/MainThreadLogger` `platform/log` `workbench/services/log` `workbench/services/driver` `base/test` `editor/test` `platform/test`

## 7. Syntax colors and themes

Scope: TextMate grammars from `contributes.grammars` (vscode-textmate's algorithm, Oniguruma regexes), token colors from the theme's `tokenColors` and `semanticTokenColors`, bracket pair colorization and matching, every built-in color theme including High Contrast Light, `firstLine` language detection.

Done when: `vscode-colorize-tests` give the same token scopes and colors as the reference for every fixture; pixel-check gains a `src/main.ts` window in 4 themes (+ hc-light); `cargo test -p app` grammar tests.

Notes shortcuts closed here: High Contrast Light not ported; no `firstLine` detection.

Rows: `workbench/services/textMate` `workbench/services/treeSitter` `workbench/services/themes` `workbench/services/language` `mainthread/MainThreadTheming` `platform/theme` `editor/contrib/tokenization` `editor/contrib/bracketMatching` `extension/vscode-colorize-tests` `extension/vscode-colorize-perf-tests` `extension/theme-defaults` `extension/theme-abyss` `extension/theme-kimbie-dark` `extension/theme-monokai` `extension/theme-monokai-dimmed` `extension/theme-quietlight` `extension/theme-red` `extension/theme-solarized-dark` `extension/theme-solarized-light` `extension/theme-tomorrow-night-blue` `extension/bat` `extension/clojure` `extension/coffeescript` `extension/cpp` `extension/csharp` `extension/css` `extension/dart` `extension/diff` `extension/docker` `extension/dotenv` `extension/fsharp` `extension/go` `extension/groovy` `extension/handlebars` `extension/hlsl` `extension/html` `extension/ini` `extension/java` `extension/javascript` `extension/json` `extension/julia` `extension/latex` `extension/less` `extension/log` `extension/lua` `extension/make` `extension/markdown-basics` `extension/objective-c` `extension/perl` `extension/php` `extension/powershell` `extension/pug` `extension/python` `extension/r` `extension/razor` `extension/restructuredtext` `extension/ruby` `extension/rust` `extension/scss` `extension/shaderlab` `extension/shellscript` `extension/sql` `extension/swift` `extension/typescript-basics` `extension/vb` `extension/xml` `extension/yaml`

## 8. Editor viewport and editing commands

Scope: scrolling (wheel, scrollbar, reveal), real `visibleRanges`, minimap, folding, sticky scroll, multi-cursor, find/replace widget, comment toggling, line operations, smart select, font zoom, the editor context menu, editor splits left for milestone 11.

Done when: api-tests `editor.test`, `window.test` (text editor parts) and `documents.test` pass as in the reference; pixel-check gains a scrolled long-file window with minimap and a folded region; `cargo test -p app` folding and multi-cursor tests.

Notes shortcuts closed here: no minimap; `visibleRanges` covers the whole document; High Contrast dotted borders drawn dashed (needs a dotted border in GPUI or a custom path).

Rows: `editor/browser` `workbench/parts/editor` `workbench/contrib/codeEditor` `editor/contrib/folding` `workbench/contrib/folding` `editor/contrib/stickyScroll` `editor/contrib/longLinesHelper` `editor/contrib/middleScroll` `editor/contrib/fontZoom` `editor/contrib/multicursor` `editor/contrib/find` `editor/contrib/comment` `editor/contrib/linesOperations` `editor/contrib/smartSelect` `editor/contrib/inPlaceReplace` `editor/contrib/anchorSelect` `editor/contrib/unicodeHighlighter` `editor/contrib/sectionHeaders` `editor/contrib/placeholderText` `editor/contrib/contextmenu` `editor/contrib/message` `editor/contrib/floatingMenu` `editor/contrib/dnd` `mainthread/MainThreadDocuments` `mainthread/MainThreadTextEditors` `mainthread/MainThreadClipboard` `mainthread/MainThreadEditorTabs` `editor/common` `editor/contrib/cursorUndo` `editor/contrib/wordPartOperations` `editor/contrib/caretOperations` `editor/contrib/lineSelection` `editor/contrib/indentation` `editor/contrib/insertFinalNewLine` `editor/contrib/toggleTabFocusMode` `editor/contrib/editorState` `editor/contrib/readOnlyMessage` `editor/contrib/unusualLineTerminators` `platform/undoRedo` `platform/clipboard` `platform/editor` `workbench/services/clipboard` `workbench/services/textfile` `workbench/services/workingCopy` `workbench/services/untitled` `workbench/services/textmodelResolver` `workbench/services/model` `workbench/services/textresourceProperties` `workbench/services/filesConfiguration`

## 9. Commands, keybindings, menus, quick input

Scope: command registry shared by the workbench and `vscode.commands`, context keys and `when` clauses, keybinding resolution from `contributes.keybindings` and `keybindings.json`, the native macOS menu bar, context menus, hovers, Command Palette and Quick Open (files, symbols, commands, theme picker), title bar and activity bar clicks.

Done when: api-tests `commands.test` and `quickInput.test` pass as in the reference; Cmd+Shift+P runs a command contributed by an extension; Cmd+P opens a fixture file; `cargo test -p app` `when`-clause and keybinding resolution tests against upstream cases.

Rows: `mainthread/MainThreadCommands` `mainthread/MainThreadQuickOpen` `platform/commands` `platform/action` `platform/actions` `platform/actionWidget` `platform/contextkey` `platform/contextview` `platform/keybinding` `platform/keyboardLayout` `platform/globalKeybindings` `platform/quickinput` `platform/menubar` `platform/hover` `platform/list` `platform/registry` `workbench/services/commands` `workbench/services/actions` `workbench/services/keybinding` `workbench/services/quickinput` `workbench/services/contextmenu` `workbench/services/menubar` `workbench/contrib/commands` `workbench/contrib/quickaccess` `workbench/contrib/keybindings` `workbench/contrib/keybindingsExport` `workbench/contrib/themes` `workbench/contrib/list` `editor/contrib/quickAccess` `workbench/parts/titlebar` `workbench/parts/activitybar`

## 10. Settings, storage, profiles

Scope: `settings.json` (user, workspace, folder, language overrides) feeding both the workbench and `vscode.workspace.getConfiguration`, configuration schema from `contributes.configuration`, the Settings editor and JSON settings with schema validation, global and workspace storage on disk, secret storage in the macOS Keychain, profiles, real `environment` in init data. Import from VS Code, Cursor and VSCodium (Artur, port feature with no upstream counterpart): a command and a first-run offer that read each installed editor's user data (`~/Library/Application Support/{Code,Cursor,VSCodium}/User`: settings.json, keybindings.json, snippets, the color and icon theme ids) and its extension list (`~/.vscode/extensions`, `~/.cursor/extensions`, `~/.vscode-oss/extensions`, installed again from Open VSX once milestone 18 has the gallery), show what will be imported, write it into the active profile and skip settings and extensions the port has removed (AI, sign-in, Microsoft services, telemetry, remote).

Done when: api-tests `configuration.test` and `state.test` pass as in the reference; a setting changed in `settings.json` reaches an extension's `onDidChangeConfiguration`; storage survives a restart; importing from a fixture VS Code, Cursor and VSCodium user data folder gives the same settings, keybindings, snippets and theme in the port.

Rows: `seam/init-data` `mainthread/MainThreadConfiguration` `mainthread/MainThreadStorage` `mainthread/MainThreadSecretState` `mainthread/MainThreadProfileContentHandlers` `platform/configuration` `platform/storage` `platform/state` `platform/environment` `platform/userData` `platform/userDataProfile` `platform/policy` `platform/jsonschemas` `platform/secrets` `platform/encryption` `workbench/services/configuration` `workbench/services/configurationResolver` `workbench/services/storage` `workbench/services/preferences` `workbench/services/environment` `workbench/services/userData` `workbench/services/userDataProfile` `workbench/services/policies` `workbench/services/secrets` `workbench/services/encryption` `workbench/contrib/preferences` `workbench/contrib/userDataProfile` `workbench/contrib/encryption` `workbench/contrib/policyExport` `extension/configuration-editing` `port/settings-import`

## 11. Workbench layout and chrome

Scope: the part grid with sashes and hidden parts, panel and secondary side bar, view containers and collapsible views, tree views from extensions (with the Refactor Preview of workbench/contrib/bulkEdit, which file operation participants open), editor groups and splits, notifications, dialogs (native open/save), progress, banner, status bar entries from extensions, decorations, window lifecycle (close, quit, hot exit backup), multiple windows, focus and inactive look.

Done when: api-tests `window.test` (messages, progress, tree views, status bar) pass as in the reference; pixel-check gains a window with panel and split editor; hot exit restores an unsaved buffer after quit.

Notes shortcuts closed here: active-window look only; window radius fixed at macOS 26 value; tree rows without focus, hover, keyboard or scrolling.

Rows: `mainthread/MainThreadStatusBar` `mainthread/MainThreadMessageService` `mainthread/MainThreadProgress` `mainthread/MainThreadDiaglogs` `mainthread/MainThreadTreeViews` `mainthread/MainThreadDecorations` `mainthread/MainThreadWindow` `workbench/parts/partGrid` `workbench/parts/views` `workbench/parts/sidebar` `workbench/parts/statusbar` `workbench/parts/panel` `workbench/parts/auxiliarybar` `workbench/parts/notifications` `workbench/parts/dialogs` `workbench/parts/banner` `workbench/contrib/sash` `workbench/contrib/modernUI` `workbench/contrib/limitIndicator` `workbench/services/layout` `workbench/services/views` `workbench/services/panecomposite` `workbench/services/activity` `workbench/services/editor` `workbench/services/history` `workbench/services/notification` `workbench/services/dialogs` `workbench/services/progress` `workbench/services/banner` `workbench/services/statusbar` `workbench/services/decorations` `workbench/services/title` `workbench/services/host` `workbench/services/lifecycle` `workbench/services/auxiliaryWindow` `platform/layout` `platform/history` `platform/notification` `platform/dialogs` `platform/progress` `platform/window` `platform/windows` `platform/auxiliaryWindow` `platform/lifecycle` `platform/backup` `platform/native` `platform/launch` `platform/dnd`

## 12. Files, explorer, search, workspace

Scope: file system service with watcher (FSEvents) and extension file system providers, Explorer file operations (new, rename, delete to Trash, drag and drop, copy/paste), Seti file icons, numeric name collation, workspace trust, multi-root `.code-workspace`, recent workspaces, text search through ripgrep, search view and search editor, bulk edits, local history, opener and URL handling.

Done when: api-tests `workspace.test`, `workspace.fs.test`, `workspace.event.test`, `workspace.tasks` excluded, and the api-workspace suite pass as in the reference; pixel-check folder window with Seti icons (reference captured without `workbench.iconTheme: null`); `cargo test -p app` sorting test with `file9`/`file10`.

Notes shortcuts closed here: no file icon theme; no watcher; plain lowercase sort; unreadable folder shows nothing; breadcrumb icon slot empty; UTF-8 only reads, no binary detection.

Rows: `mainthread/MainThreadFileSystem` `mainthread/MainThreadFileSystemEventService` `mainthread/MainThreadWorkspace` `mainthread/MainThreadLabelService` `mainthread/MainThreadSearch` `mainthread/MainThreadDocumentContentProviders` `mainthread/MainThreadBulkEdits` `mainthread/MainThreadUrls` `mainthread/MainThreadUriOpeners` `platform/files` `platform/label` `platform/uriIdentity` `platform/path` `platform/workspace` `platform/workspaces` `platform/opener` `platform/url` `workbench/services/files` `workbench/services/label` `workbench/services/path` `workbench/services/workspaces` `workbench/services/search` `workbench/services/url` `workbench/contrib/files` `workbench/contrib/workspace` `workbench/contrib/workspaces` `workbench/contrib/search` `workbench/contrib/searchEditor` `workbench/contrib/bulkEdit` `workbench/contrib/localHistory` `workbench/contrib/opener` `workbench/contrib/externalUriOpener` `workbench/contrib/url` `extension/theme-seti` `extension/theme-modern-icons` `extension/search-result`

## 13. Language features

Scope: everything `MainThreadLanguageFeatures` registers, drawn by the native editor: completion, hover, signature help, code actions and lightbulb, code lens, inlay hints, go to definition and peek, references, rename, formatting, document symbols and Outline, semantic tokens, semantic word highlight, links, color picker, linked editing, snippets, call and type hierarchy, inline completions from extensions; diagnostics with squiggles and the Problems panel; comments threads; Emmet; the language status item.

Done when: api-tests `languages.test`, `languagefeatures.test`-family and `comments` cases pass as in the reference; with `src/main.ts` open TypeScript completion, hover, go to definition and a diagnostic squiggle work (pixel-check window with a squiggle and the suggest widget).

Rows: `mainthread/MainThreadLanguageFeatures` `mainthread/MainThreadLanguages` `mainthread/MainThreadDiagnostics` `mainthread/MainThreadComments` `editor/contrib/suggest` `editor/contrib/hover` `editor/contrib/parameterHints` `editor/contrib/codeAction` `editor/contrib/codelens` `editor/contrib/inlayHints` `editor/contrib/gotoSymbol` `editor/contrib/gotoError` `editor/contrib/peekView` `editor/contrib/zoneWidget` `editor/contrib/rename` `editor/contrib/format` `editor/contrib/documentSymbols` `editor/contrib/semanticTokens` `editor/contrib/wordHighlighter` `editor/contrib/links` `editor/contrib/colorPicker` `editor/contrib/linkedEditing` `editor/contrib/snippet` `editor/contrib/symbolIcons` `editor/contrib/inlineCompletions` `editor/contrib/inlineProgress` `editor/contrib/dropOrPasteInto` `editor/contrib/structuralDiff` `platform/markers` `platform/markdown` `workbench/services/outline` `workbench/services/languageStatus` `workbench/services/languageDetection` `workbench/services/inlineCompletions` `workbench/contrib/markers` `workbench/contrib/outline` `workbench/contrib/codeActions` `workbench/contrib/format` `workbench/contrib/inlayHints` `workbench/contrib/inlineCompletions` `workbench/contrib/callHierarchy` `workbench/contrib/typeHierarchy` `workbench/contrib/comments` `workbench/contrib/snippets` `workbench/contrib/emmet` `workbench/contrib/languageStatus` `workbench/contrib/languageDetection` `workbench/contrib/dropOrPasteInto` `extension/typescript-language-features` `extension/css-language-features` `extension/html-language-features` `extension/json-language-features` `extension/php-language-features` `extension/emmet` `extension/references-view` `extension/extension-editing`

## 14. Source control and diff

Scope: SCM view and input box, quick diff gutter, the diff editor (side by side and inline), multi-file diff, merge editor and merge-conflict decorations, timeline, the git, git-base and github extensions fully working (no sign-in: github features that need a token stay off).

Done when: api-tests SCM cases pass as in the reference; with the fixture copied into a git repository the SCM view lists a changed file and opening it shows the diff (pixel-check window).

Rows: `mainthread/MainThreadSCM` `mainthread/MainThreadQuickDiff` `mainthread/MainThreadDocumentDiff` `mainthread/MainThreadGitExtension` `mainthread/MainThreadGitHub` `mainthread/MainThreadTimeline` `platform/git` `platform/github` `workbench/services/github` `workbench/contrib/scm` `workbench/contrib/git` `workbench/contrib/github` `workbench/contrib/timeline` `workbench/contrib/mergeEditor` `workbench/contrib/multiDiffEditor` `workbench/contrib/scrollLocking` `editor/contrib/diffEditorBreadcrumbs` `extension/git` `extension/git-base` `extension/github` `extension/merge-conflict`

## 15. Terminal, tasks, output

Scope: integrated terminal (PTY from Rust, VT parser and renderer in GPUI, or Wu's terminal if it has one), shell integration, extension terminals and pseudoterminals, tasks and problem matchers, npm/grunt/gulp/jake task providers, external terminal, Output panel and log viewer.

Done when: api-tests `terminal.test`, `terminal.shellIntegration.test` and `workspace.tasks.test` pass as in the reference (run with `SHELL=/bin/bash` as the baseline was); `npm: build` task from the fixture runs in a terminal.

Rows: `mainthread/MainThreadTerminalService` `mainthread/MainThreadTerminalShellIntegration` `mainthread/MainThreadTask` `mainthread/MainThreadOutputService` `platform/terminal` `platform/shell` `platform/process` `platform/externalTerminal` `workbench/services/terminal` `workbench/services/output` `workbench/services/process` `workbench/contrib/terminal` `workbench/contrib/terminalContrib` `workbench/contrib/tasks` `workbench/contrib/externalTerminal` `workbench/contrib/output` `workbench/contrib/logs` `extension/terminal-suggest` `workbench/services/suggest` `extension/npm` `extension/grunt` `extension/gulp` `extension/jake`

## 16. Debug and testing

Scope: debug adapter protocol client, launch.json, breakpoints in the gutter, call stack, variables, watch, debug console, JS debugger (`ms-vscode.js-debug` is a marketplace built-in, check its license and Open VSX availability), Test Explorer and test results.

Done when: api-tests `debug.test` and testing cases pass as in the reference; a breakpoint in a Node script from the fixture stops and shows variables.

Rows: `mainthread/MainThreadDebugService` `mainthread/MainThreadTesting` `platform/debug` `workbench/contrib/debug` `workbench/contrib/testing` `extension/debug-auto-launch` `extension/debug-server-ready`

## 17. Webviews and notebooks

Scope: a WKWebView embedded in the GPUI window for webview panels, webview views and custom editors, with the upstream message and resource protocol; Markdown preview, image/media preview, simple browser, editor insets; notebooks (ipynb) with renderers and kernels.

Done when: api-tests `webview.test`, `customEditor` and `notebook*.test` cases pass as in the reference; Markdown preview of the fixture README draws next to its source.

Rows: `mainthread/MainThreadWebviews` `mainthread/MainThreadWebviewPanels` `mainthread/MainThreadWebviewViews` `mainthread/MainThreadCustomEditors` `mainthread/MainThreadEditorInsets` `mainthread/MainThreadNotebook` `mainthread/MainThreadNotebookEditors` `mainthread/MainThreadNotebookDocuments` `mainthread/MainThreadNotebookKernels` `mainthread/MainThreadNotebookRenderers` `mainthread/MainThreadInteractive` `mainthread/MainThreadBrowsers` `platform/webview` `platform/browserView` `workbench/services/browserView` `workbench/services/notebook` `workbench/contrib/webview` `workbench/contrib/webviewPanel` `workbench/contrib/webviewView` `workbench/contrib/customEditor` `workbench/contrib/notebook` `workbench/contrib/interactive` `workbench/contrib/replNotebook` `workbench/contrib/markdown` `workbench/contrib/mediaPreview` `workbench/contrib/browserView` `workbench/contrib/imageCarousel` `extension/markdown-language-features` `extension/markdown-math` `extension/mermaid-markdown-features` `extension/ipynb` `extension/notebook-renderers` `extension/simple-browser`

## 18. Extensions: install, update, gallery

Scope: Extensions view backed by Open VSX, install/uninstall/update/disable, VSIX install, signature and checksum checks, recommendations, ESM extensions added after startup on Bun, language packs and display language.

Done when: installing an extension from Open VSX activates it without restart (an ESM one included); api-tests `extensions.test` pass as in the reference.

Notes shortcuts closed here: ESM extensions added after startup not matched on Bun.

Rows: `seam/vscode-module-bun` `mainthread/MainThreadDownloadService` `mainthread/MainThreadLocalization` `gallery/open-vsx` `platform/extensionManagement` `platform/extensionRecommendations` `platform/extensionResourceLoader` `platform/extensions` `platform/download` `platform/request` `platform/checksum` `platform/sign` `platform/languagePacks` `workbench/services/extensionManagement` `workbench/services/extensionRecommendations` `workbench/services/extensions` `workbench/services/request` `workbench/services/checksum` `workbench/services/integrity` `workbench/services/localization` `workbench/contrib/extensions` `workbench/contrib/localization`

## 19. Product shell, privacy, accessibility, release

Scope: welcome page and walkthroughs, update channel for the port's own builds, relaunch, splash, accessibility (VoiceOver through GPUI's accessibility tree, accessibility signals, high-contrast checks), process explorer and performance views, telemetry inert end to end, packaged and signed `.app`.

Done when: the telemetry source search (no telemetry endpoint string reachable) and network capture (zero outbound requests in a 10 min session with no user action) pass; VoiceOver reads the editor line and the Explorer rows; the signed `.app` passes `spctl -a`; benchmark rerun against a packaged reference build.

Rows: `telemetry/source-search` `telemetry/network-capture` `mainthread/MainThreadTelemetry` `mainthread/MainThreadPower` `mainthread/MainThreadMeteredConnection` `platform/telemetry` `platform/product` `platform/update` `platform/accessibility` `platform/accessibilitySignal` `platform/userInteraction` `platform/meteredConnection` `platform/diagnostics` `platform/profiling` `platform/onboarding` `workbench/services/telemetry` `workbench/services/update` `workbench/services/accessibility` `workbench/services/power` `workbench/services/timer` `workbench/services/userActivity` `workbench/services/userAttention` `workbench/contrib/telemetry` `workbench/contrib/update` `workbench/contrib/relauncher` `workbench/contrib/splash` `workbench/contrib/accessibility` `workbench/contrib/accessibilitySignals` `workbench/contrib/performance` `workbench/contrib/processExplorer` `workbench/contrib/meteredConnection` `workbench/contrib/onboarding` `workbench/contrib/welcomeBanner` `workbench/contrib/welcomeGettingStarted` `workbench/contrib/welcomeOnboarding` `workbench/contrib/welcomeViews` `workbench/contrib/welcomeWalkthrough`

## 20. Parity

Scope: nothing new; close the gaps the earlier milestones left.

Done when: `port/tools/api-tests` gives 318/28/0 (folder) and 4/0/0 (workspace): the reference baseline 356/46/0 less the suites and tests of removed features (chat, lm, the integrated browser, `env.remoteName`) (port/results/api-tests-reference.md); pixel-check of every window has no difference beyond anti-aliasing and the causes listed in `port/results/pixels.md`; every ledger row is `verified`, `removed` or `n/a`.

Status: api-tests met (318/28/0 in the target's suites, 4/0/0, port/results/api-tests.md); pixel-check met, the remaining differences are the causes in port/results/pixels.md; ledger not met: the `ported` rows, whose gaps are the Open work tables.

Closed in workbench/contrib/comments: comment threads in diff and multi diff editors, floating ones included, with the floating style's `FloatingWidgetRoom`.

Task: a multi-instance code editor. Upstream every diff side, multi diff file side, notebook cell and walkthrough snippet is its own CodeEditorWidget; the port draws one editable code editor per group. Bound to that one instance today: `text_area` (workbench/editor_view.rs) and its `text_area_bounds`, the group's `viewport` (`EditorGroup`, editor.rs), `editor_focus` and its listeners (workbench.rs), `editors.active()` as the target of every editor command, the cursor, find and suggest, IME through `EntityInputHandler for Workbench` (text_input.rs), mouse selection in `editor_lines`, and the content widgets (hover, suggest, parameter hints, zone widgets) placed against that one area. Rows that need it: `workbench/contrib/multiDiffEditor` (its modified sides are read-only, upstream edits them in place); the diff editor's original pane, drawn by hand (`original_pane`, diff_editor_view.rs), which upstream can focus, select and search in; the stacked editors of notebook cells and the Editor Playground (port/notes.md, Stacked code editors), which draw every unfocused model as lines only and leave its rows exposed to the active editor's mouse handling. Done when: N code editors with their own viewport, focus, cursor and widgets render in one group, and a multi diff modified side takes typing and undo.

## 21. Uplift to VS Code 1.148.0

Starts after milestones 11 to 20 close on 1.147.0 and after milestone 22 (the split); until then every reference, baseline and ui-pair stays on 1.147.0.

Plan: `port/plans/uplift-1.147.0-to-1.148.0.md` (`bun port/tools/uplift-diff.ts 1.148.0`, every change triaged; refreshed against the ledger with 17 rows still open).

Scope: of about 209,000 changed upstream lines, 6,548 are ported. About 3,500 of those are Rust work. The rest is 1,977 lines of grammar data and colorize fixtures, about 770 that arrive with upstream or the reference's extensions, and 308 of the floating comment style, a gap older than the uplift. 100,284 lines are skipped: AI, chat, sessions, agent host, remote, GitHub sign-in, experiments, telemetry and the integrated browser. The empty-editor hint rewrite is a move with no visible change. The largest items:
- SCM providers hidden and shown at runtime: the new `$setSourceControlsHidden`, used by the git extension through `scmProviderOptions`.
- `$getWorkspaceFolderLocations` for the git extension's `workspaceFolderLocations` proposal (primary locations only).
- The add-tab menu and wrapped tabs.
- The comment widgets.
- The multi diff file list as a split button.
- Folder merge on drop in the Explorer.
- The remove-folder vetoes (workspace editing, tasks, debug).
- Named pipes in the disk provider.
- Debug Console completion ranges.
- Theme and modern UI color changes.

Steps:
1. Session 1 does the setup and milestones 7 to 11. Setup: the 1.148.0 reference on the Studio; `upstream/` moved to the tag with `git -C upstream reset --hard 1.148.0` (1.148.0 does not descend from 1.147.0, so no fast-forward); the 9 upstream patches checked with `git apply --check` (1.148.0 does not touch those files); the extension host rebuilt; `gen-proxy-ids.ts` (the ids move after the new `MainThreadRemoteAgentHosts`); the reference dumps, the baselines and the version bump.
2. Session 2 does milestones 12 and 14: files, workspace, the remove-folder vetoes and SCM.
3. Session 3 does milestones 13 and 15 to 19.
Sessions 2 and 3 can run in parallel after session 1.

Done when: the ledger names 1.148.0. Every row the diff touches is `verified`, `removed` or `n/a` again, or keeps its 1.147.0 status where the gap is older than the uplift (the floating comment style). The full check passes against the 1.148.0 reference.

## 22. Split the port from the VS Code tree

Artur: in the end `main` holds the Rust port only and upstream VS Code is a plain checkout of an upstream tag beside it. Order: milestones 11 to 20 finish, everything lands on `main` (after its full check), then this split, then milestone 21, which becomes moving `upstream/` to the new tag.

Today the port reads upstream from the same tree: the extension host is built from `src/` (`port/tools/build-exthost`) with 11 upstream files edited (288 lines: `src/bootstrap-exthost.ts`, `extHostExtensionService.ts`, `extensionHostProcess.ts`, `extHostInertModules.ts`, `extHostRequireInterceptor.ts`, `proxyResolver.ts`, `ipc.net.ts`, `product.json`, `extensions/configuration-editing/package.json`); the built-in extensions come from `extensions/`; `native/crates/app/build.rs` builds the NLS index from `src/vs`; `port/tools/package-app` copies media from `src/vs`; the tools (`gen-ledger.ts`, `gen-proxy-ids.ts`, `uplift-diff.ts`, `api-tests`, `extension-tests`, `ref-*`, `dump-settings`, `privacy-check`, `shipped-files.ts`) read `src/`, `extensions/` and `product.json`.

Target:
- `upstream/` (ignored): upstream VS Code checked out detached at the followed tag (`git -C upstream checkout 1.147.0`), never edited; an uplift moves it with `git -C upstream checkout 1.148.0`. No `vscode` branch.
- `main`: `native/`, `port/`, the port's skills, README and licenses. Every build step and tool reads upstream from `upstream/`, or the path in `VSCODE_SRC`.
- The 11 upstream edits move to `port/patches/*.patch`, applied to a build copy by `build-exthost` and `package-app`, never committed to upstream; `product.json` changes become an overlay in `port/`.

Steps: 1) route every upstream path through one setting (`VSCODE_SRC`, default `upstream/`, the repo root while the tree is not split) in build.rs, the tools and the app's dev paths, in today's tree, with the full check green; 2) turn the 11 edits into patches applied at build time, full check green; 3) create the new `main` (decision below), check out `upstream/` at 1.147.0, rebuild the Studio mirrors and `vscode-ref`; 4) a clean clone builds, tests, packages and passes the full check.

Decision (Artur): the new `main` keeps its history: a fast-forward of `main` (aee21790069) by the port's branch plus one commit that removes the VS Code tree. No orphan commit, no `git filter-repo`, no force-push.

Done: steps 1 and 2 (branch `port-m22-split`). `VSCODE_SRC` is resolved by `native/vscode_src.rs` (build scripts of app, diff, files; `env!("VSCODE_SRC")`), `port/tools/vscode-src.sh` and `port/tools/vscode-src.ts`; the dev app root is `VSCODE_SRC` (runtime env over the build's value), the host bundle stays in the checkout's `out-exthost/`. The edits are `port/patches/src-*.patch` (build-exthost, on a copy in `out-exthost/build`, product and package inlined) and `extensions-*.patch` (package-app), `port/product.json` is the overlay; the VS Code files in the tree equal the 1.147.0 tag except `.gitignore` (the port's two lines, gone with step 3).

Done: step 3 (branch `port-release`). One commit `git rm`s the VS Code tree (21458 files); the root keeps `native/`, `port/`, `.agents/skills/vscode-uplift`, the port's README (a0f82180e34, its Build section corrected to the clean clone's steps: pnpm, not `npm ci`, and the compiled reference package-app reads), an AGENTS.md for the port, `LICENSE.txt` and a `.gitignore` for the port (`ThirdPartyNotices.txt` ships from `VSCODE_SRC`, `LICENSE.txt` from the repo root with Artur's copyright line beside Microsoft's, package-app). `VSCODE_SRC` defaults to `upstream/` with no repo-root fallback. Three step 1 leftovers read the repo root and now read `VSCODE_SRC`: `exthost`'s `proposed_api.rs` `include_str!` (exthost gained the shared build script), `run-app-check`'s extensions default (now the reference's, as pixel-check) and the dev host's AMD modules (iconv-lite-umd, jschardet: `nodeModulesPath` is the folder beside `out-exthost`, so `build-exthost` links `node_modules` there to `VSCODE_SRC`'s; the clean clone's api-tests failed the 4 workspace `encoding:` tests without it). `native/Cargo.lock` gains exthost's missing `objc2` entry, which every unlocked build had been adding. A Studio mirror of a tree without `src/` links `upstream` to `~/Developer/vscode-ref` (`port/tools/studio`), so the mirrors move with their branch and need no rebuild; `vscode-ref` stays the 1.147.0 checkout. The vscode-uplift skill reads the versions and the diff from `upstream/`.

Port version after the split: the followed VS Code version is `package.json`'s `version` in `VSCODE_SRC` (upstream's, at the checked-out tag), which `uplift-diff.ts` reads as its default `from` and package-app as its default `VERSION`; `VERSION` in main.rs (the API version extensions see) repeats it.

Done when: `main` holds no upstream file; checking out `upstream/` at the tag plus the documented build gives the same app, unit tests, api-tests and pixel-check as before the split.

## 23. Linux build

Artur: a Linux build now, Windows after it (milestone 24). The app is macOS-only today: 24 files of `native/crates` call AppKit, Foundation, WebKit, Security or Core Foundation directly (objc2, core-foundation, security-framework), with one `cfg(target_os)` in the port's own code; GPUI (`native/vendor/wu`) already has its Linux platform (Wayland and X11).

Scope: every macOS call goes behind `cfg(target_os = "macos")` with the Linux counterpart VS Code uses there, in the same function where the two are a few lines, in a `platform/linux.rs` beside a `platform/macos.rs` where they are not: webview (WebKitGTK through wry, as VS Code's Electron webview on Linux), file dialogs (xdg-desktop-portal, rfd), the application menu (VS Code on Linux draws the menu bar in the window: `window.titleBarStyle`, `window.menuBarVisibility`), clipboard and the find pasteboard (GPUI's), proxy (`http.proxy` and the system proxy via reqwest instead of NSURLSession), secrets (Secret Service, keyring), `code` CLI install (`~/.local/bin`), file watching (inotify, notify), the updater (Linux has no in-app install upstream: a download link, as `update.mode` on a tar.gz), and the settings import paths (`~/.config/Code`, `~/.config/Cursor`, `~/.config/VSCodium`). Packaging: `port/tools/package-app` gains a Linux target writing `VSRustium-linux-<arch>.tar.gz` (and the `linux-<arch>` feed entry); deb and AppImage after it.

Where it builds: a Linux container on the Studio (`docker`, linux/arm64) for the build and the unit tests; linux-x64 on a GitHub Actions `ubuntu` runner once the arm64 build is green.

Done when: `cargo build --release -p app` and the area tests pass on Linux arm64 and x64; the app opens a folder, edits, saves, runs an extension (the exthost handshake, emmet and git activate) and shows a webview under Xvfb or Wayland in the container; `v1.147.0-insider` carries `VSRustium-linux-arm64.tar.gz` and `VSRustium-linux-x64.tar.gz`; the macOS build is unchanged (its area tests and api-tests as before).

## 24. Windows build

After milestone 23, on the same seams: WebView2 (wry), the Win32 file dialogs, the in-window menu bar and custom title bar (VS Code's default on Windows), Credential Manager (keyring), the user-setup install path and `code` on PATH, `%APPDATA%\Code` settings import, ConPTY for the terminal (alacritty_terminal has it), an x64 and arm64 zip and a user installer, Authenticode signing (needs a certificate: Artur's decision). Builds on a GitHub Actions `windows` runner.

Done when: as milestone 23, for win32-x64 and win32-arm64.

## Decisions (Artur)

Made: AI, Microsoft-service and telemetry parts and remote/tunnels are `removed` (41 rows); upstream test infrastructure (`base/test`, `editor/test`, `platform/test`, `workbench/services/driver`) is `n/a`; the api-tests suites of removed features leave the milestone 20 target; Electron process, IPC and DOM layers (`base/browser` `base/parts` `platform/domWidget` `platform/ipc` `platform/protocol` `platform/sandbox` `platform/sharedProcess` `platform/utilityProcess`) are `n/a`; `workbench/services/sharedProcess` and `workbench/services/utilityProcess` stay `todo`; internal infrastructure and developer tools with no 1:1 counterpart (base/common, base/node, platform/instantiation, platform/observable, platform/webWorker, platform/gpu, platform/cssDev, editor/standalone, editor/contrib/gpu, workbench/contrib/screenshotTool) are `removed`, replaced by the native architecture.

Made later: the integrated browser (`browserView`, `MainThreadBrowsers`) is `removed`, Simple Browser stays.

Open:

1. Closed in the milestone 20 sweep: `workbench/services/sharedProcess` `workbench/services/utilityProcess` (Artur: not `n/a`) are documented 1:1 by what replaces each channel (port/notes.md milestone 20).

## Coverage check

Every `todo`, `stub` and `ported` ledger row appears once in this file. The first command lists rows missing here, the second rows named twice; both print nothing when the file is complete:

```
comm -23 <(rg -o '^\| (\S+) \| .* \| (todo|stub|ported) \|' -r '$1' port/ledger.md | sort) <(rg -o '`([a-z]+/[A-Za-z0-9/.-]+)`' -r '$1' port/roadmap.md | sort -u)
rg '^(Rows:|[0-9]\. )' port/roadmap.md | rg -o '`[a-z]+/[A-Za-z0-9/.-]+`' | sort | uniq -d
```
