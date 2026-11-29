# VSRustium

VS Code rebuilt as a native macOS app in Rust on [GPUI](https://www.gpui.rs). The workbench, editor and services are Rust; extensions run unchanged in VS Code's own extension host, on Bun. The target is 1:1 with VS Code 1.147.0: same look, keyboard, mouse, settings and extension API, checked row by row against the upstream source.

Not a fork of VS Code's TypeScript: this repository holds the port only. Upstream VS Code is a plain checkout of its release tag in `upstream/`, read by the build and never edited; the few edits the extension host needs are `port/patches/*.patch`, applied to a build copy.

## Coverage

<!-- coverage:start -->
Coverage of VS Code 1.147.0, from [port/ledger.md](port/ledger.md) (586 rows). Verified means 1:1 with a named check; ported means written, with its open gaps in the same row.

```mermaid
pie showData
    "verified" : 402
    "ported" : 30
    "removed" : 126
    "n/a" : 28
```

| area | verified | ported | removed | n/a | verified of in scope |
|---|---:|---:|---:|---:|---|
| workbench contribution | 55 | 15 | 30 | 3 | `████████████████░░░░ 79%` |
| src/vs/platform | 68 | 1 | 30 | 13 | `████████████████████ 99%` |
| built-in extension | 88 | 1 | 6 | 0 | `████████████████████ 99%` |
| MainThread* shape (Rust side) | 58 | 1 | 30 | 0 | `████████████████████ 98%` |
| workbench service | 59 | 6 | 23 | 7 | `██████████████████░░ 91%` |
| src/vs/editor/contrib | 51 | 3 | 2 | 1 | `███████████████████░ 94%` |
| workbench part | 10 | 1 | 2 | 0 | `██████████████████░░ 91%` |
| extension host seam | 7 | 0 | 0 | 0 | `████████████████████ 100%` |
| cross-cutting check | 5 | 0 | 0 | 0 | `████████████████████ 100%` |
| src/vs/editor | 0 | 2 | 1 | 1 | `░░░░░░░░░░░░░░░░░░░░ 0%` |
| src/vs/base | 0 | 0 | 2 | 3 | `████████████████████ 100%` |
| port feature | 1 | 0 | 0 | 0 | `████████████████████ 100%` |
| **all** | **402** | **30** | **126** | **28** | `███████████████████░ 93%` |
<!-- coverage:end -->

`removed` are parts left out by decision: AI features, Microsoft services, telemetry, remote and tunnels ([port/notes.md](port/notes.md)). `n/a` are upstream test infrastructure and the Electron process, IPC and DOM layers the native architecture replaces.

## Download

Releases are on [GitHub](https://github.com/rokartur/vsrustium/releases), signed with a Developer ID and notarized, one zip per Mac:

| Mac | file |
|---|---|
| Apple silicon (arm64), M1 and later | `VSRustium-<version>-darwin-arm64.zip` |
| Intel (x64) | `VSRustium-<version>-darwin-x64.zip` |

The app updates itself from there, with the build for its Mac:

| channel | builds | setting |
|---|---|---|
| latest | stable releases | `update.releaseChannel: latest` (default) |
| pre-release | Insiders builds, `1.147.0-insider` | `update.releaseChannel: pre-release` |

Settings, keybindings, snippets and extensions can be imported from VS Code, Cursor and VSCodium on first start.

## Build

Needs macOS on Apple silicon, Rust (stable), [Bun](https://bun.sh) and Node.

```sh
git clone https://github.com/rokartur/vsrustium && cd vsrustium
git clone --branch 1.147.0 --depth 1 https://github.com/microsoft/vscode upstream
(cd upstream && VSCODE_SKIP_NODE_VERSION_CHECK=1 npx -y pnpm@12.16.0 install)   # the extension host's and built-in extensions' packages
(cd upstream && npx -y pnpm@12.16.0 run compile)   # the built-in extensions' out/, which the app runs
port/tools/fetch-builtin-extensions          # js-debug and its companions from Open VSX
bun port/tools/build-exthost                 # the extension host bundle, out-exthost/
cd native && cargo run --release -p app -- <folder>
```

`VSCODE_SRC` points the build and the tools at another VS Code checkout than `upstream/`; `VSCODE_GPUI_EXTENSIONS` at another compiled copy of the built-in extensions. The checks and `port/tools/package-app` (the signed `VSRustium.app`, its update zip and feed entry; header of the script for its options) take the built-in extensions, the test extensions and the Info.plist document types from a compiled reference checkout of the same tag, `REF` (default `~/Developer/vscode-ref`, with `pnpm run compile` and `pnpm run electron` run in it).

## Repository

| path | what |
|---|---|
| `native/crates/app` | the app: workbench, editor, services, the main-thread side of the extension API |
| `native/crates/exthost` | the extension host seam: framing, RPC and handshake with VS Code's host |
| `native/crates/{config,diff,files,search,storage,textmate,pixeldiff}` | configuration, diff, file system, search, storage, TextMate grammars, pixel comparison |
| `port/ledger.md` | the port's state in one file: the work (decisions, milestones and their done-when checks) and one row per unit of VS Code 1.147.0 with its milestone, status, open gaps and the check behind it |
| `port/notes.md` | design notes and accepted platform differences |
| `port/tools` | build, packaging and the checks against the reference: api-tests, pixel-check, ui-pair, settings-check |

## License

[MIT](LICENSE.txt): the port by Artur Rok, derived from VS Code by Microsoft, whose notice it keeps. Third-party notices: VS Code's `ThirdPartyNotices.txt` in `upstream/`, which the packaged app ships with the licenses of the packages it adds.


Unmerged paths: README.md. Read the resolving-merge-conflicts skill and follow it to the end.