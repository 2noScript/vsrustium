# VSRustium agent instructions

VSRustium is a Rust/GPUI port of VS Code 1.147.0 (README.md). Upstream VS Code is a checkout in `upstream/` (`VSCODE_SRC`) and is never edited: upstream changes the port needs are `port/patches/*.patch` and `port/product.json`.

Read before working:

- `port/roadmap.md`: the open work (one table per area; an item's row goes in the commit that closes it), then milestones, decisions (Artur) and what each milestone's "done when" checks.
- `port/notes.md`: decisions, traps and findings per milestone; the ledger rows point here.
- `port/ledger.md`: one row per upstream unit with its status and the narrowest check that proves it.

Rules:

- Port 1:1: match upstream 1.147.0's behavior, look and tests, citing the upstream file. A difference is a decision in `port/notes.md` or a ledger row that is not `verified`.
- Builds, tests and GUI runs go to the Studio through `port/tools/studio`; GUI tools through `--lane`.
- Markdown: one paragraph per source line, no hard wrapping.
- UI labels use title-style capitalization, as upstream's.
- The repository is public: no credentials, personal data or internal links in code, commits or docs.
- Remove temporary files and scripts made while working.
