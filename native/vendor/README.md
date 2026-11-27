# Vendored crates

`wu/` holds GPUI crates from https://github.com/dstrml/wu at a3ced2864abd933055b0d0afc5821e6cd9b0db2a, the commit
`native/Cargo.toml` depends on. `[patch."https://github.com/dstrml/wu"]` points every use of them, the port's and the
other wu crates', at these copies.

- `wu/crates/gpui`, `wu/crates/gpui_apple`: Apache-2.0 (`wu/LICENSE-APACHE`, linked from each crate).
- `wu/Cargo.toml`: the workspace part of wu's root manifest (package metadata, dependencies, lints) that the crates
  inherit. Its members are the two crates; the other wu crates stay git dependencies at the same commit.

The first commit that added them is the unchanged copy, so `git log -p native/vendor` shows only the port's changes.
To move to a newer wu, copy the crates at the new commit, then reapply those changes.
