# Vendored crates

`wu/` holds GPUI crates from https://github.com/dstrml/wu at a3ced2864abd933055b0d0afc5821e6cd9b0db2a, the commit
`native/Cargo.toml` depends on. `[patch."https://github.com/dstrml/wu"]` points every use of them, the port's and the
other wu crates', at these copies.

- `wu/crates/gpui`, `wu/crates/gpui_apple`: Apache-2.0 (`wu/LICENSE-APACHE`, linked from each crate).
- `wu/Cargo.toml`: the workspace part of wu's root manifest (package metadata, dependencies, lints) that the crates
  inherit. Its members are the two crates; the other wu crates stay git dependencies at the same commit.

The first commit that added them is the unchanged copy, so `git log -p native/vendor` shows only the port's changes.
To move to a newer wu, copy the crates at the new commit, then reapply those changes.

`gpui-fast/` holds GPUI crates from https://github.com/longbridge/gpui-fast at f0a91cf952678e4d205da1ec189b6d134e975bcd (base zed a36d4850f3c087bfef8a3552e2e15d72d97efdf4), for the move off wu (port/notes.md "GPUI on gpui-fast").

- `gpui-fast/crates/gpui`, `gpui_apple`, `gpui_windows`: Apache-2.0 (`gpui-fast/LICENSE`, `gpui-fast/LICENSE-APACHE`, linked from each crate).
- `gpui-fast/assets/fonts`: the fonts the crates embed with `include_bytes!` (OFL, each folder's license file).
- `gpui-fast/Cargo.toml`: the workspace part of gpui-fast's root manifest, with its path dependencies turned into git dependencies at the same commit, except the three vendored crates.

Its first commit is the unchanged copy too. To sync, follow gpui-fast's `UPSTREAM` and `docs/upstream-sync.md`: copy the crates at the new commit, then reapply `git log -p native/vendor/gpui-fast`.
