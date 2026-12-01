# Documents

[ARCHITECTURE.md](../ARCHITECTURE.md) is the map of the whole project. Read it first. Each file here goes one level deeper into one area, in the same style: what is where, why, the invariants, and what not to do. A file cites code as a path plus a symbol. If a cited path or symbol is gone, `bun port/tools/docs-check.ts` fails.

The state of the work, per upstream folder, is not here. It is in `port/ledger.md`, with the decisions and measurements in `port/notes.md`.

## What exists

| File | Area |
|---|---|
| [memory-safety.md](memory-safety.md) | Where `unsafe` code is allowed, the inventory of every file that has it, how to add a block, and the checks that fail. |

## What is missing

These areas have only their section in ARCHITECTURE.md and the `//!` headers of their modules.

| Area | Start reading at | Note |
|---|---|---|
| Performance | `port/results/benchmark.md` | The budgets, the rules for hot paths and the regression gate. |
| Workbench layout, parts, keys and commands | `app/src/workbench.rs`, `app/src/workbench/layout.rs`, `app/src/workbench/keyboard.rs` | |
| Editor and text model | `app/src/editor.rs`, `app/src/workbench/editor_view.rs` | |
| Extension host bridge | `exthost/src/session.rs`, `app/src/host_sync.rs` | |
| Testing | `.agents/skills/gpui-test` | Test layout, the GPUI test harness, the comparison tools. |
| Terminal | `app/src/terminal.rs` | The backend moves to libghostty-vt on another branch. Write this file after that lands. |
| Webviews | `app/src/webview.rs` | The three backends merge on another branch. Write this file after that lands. |
| Files, search and watchers | `files/src/lib.rs`, `search/src/text_search.rs` | |
| Settings, storage, profiles, keybinding tables | `config/src/service.rs`, `storage/src/lib.rs` | |
| Platform glue per OS | `app/src/power.rs` as a small example | Windows (M24) and Linux (M23) are in progress. |
| Extensions: scan, install, gallery, signatures | `exthost/src/extension_management.rs`, `exthost/src/gallery.rs` | |
| Debug, testing, SCM, notebooks | `app/src/debug.rs`, `app/src/testing.rs`, `app/src/scm.rs`, `app/src/notebook.rs` | |
| Packaging, signing, the update feed | `port/tools/package-app`, `app/src/update.rs` | `port/notes.md` has the feed format. |
| Accessibility | `app/src/workbench/accessibility.rs` | |
