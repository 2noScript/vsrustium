# VSRustium agent instructions

VSRustium is a Rust/GPUI port of VS Code 1.147.0 (README.md). Upstream VS Code is a checkout in `upstream/` (`VSCODE_SRC`) and is never edited: upstream changes the port needs are `port/patches/*.patch` and `port/product.json`.

Read before working:

- `port/ledger.md`: the one source of truth for the port's state. Work: decisions, milestones with their "done when" checks, each with its status. Units: one row per upstream unit with its milestone, status, open gaps and the narrowest check that proves it. A gap leaves its cell and an item turns `done` in the commit that closes it; `bun port/tools/ledger-check.ts` checks the two tables agree.
- `port/notes.md`: decisions, traps and findings per milestone; the ledger rows point here.

Rules:

- Port 1:1: match upstream 1.147.0's behavior, look and tests, citing the upstream file. A difference is a decision in `port/notes.md` or a ledger row that is not `verified`.
- Builds, tests and GUI runs go to the Studio through `port/tools/studio`; GUI tools through `--lane`.
- Markdown: one paragraph per source line, no hard wrapping.
- UI labels use title-style capitalization, as upstream's.
- The repository is public: no credentials, personal data or internal links in code, commits or docs.
- Remove temporary files and scripts made while working.
