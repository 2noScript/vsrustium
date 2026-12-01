# Benchmark

VSRustium against VS Code 1.148.0, both packaged release builds, opening the VS Code 1.148.0 checkout (21627 files, a git repository with its `node_modules`), measured from outside with `port/tools/bench`. Median of 5 runs after one warm-up run per app, runs alternating between the apps.

| | VSRustium | VS Code 1.148.0 |
|---|---|---|
| Window with the folder | 0.65 s | 2.38 s |
| Ready (CPU settled) | 6.21 s | 13.38 s |
| CPU time until ready | 2.19 s | 9.35 s |
| Memory (footprint, all processes) | 218 MiB | 584 MiB |
| of which the extension host | 76 MiB | 108 MiB |
| Idle CPU, 60 to 90 s after launch | 0.4 % of a core | 0.3 % of a core |
| Quit | 0.15 s | 1.28 s |

Setup:

- Machine: Mac Studio, Apple M1 Max (10 cores), 32 GB, macOS 27.2.1. The Studio is shared with other build and test jobs (load average 17 to 32 during the runs), so single runs vary; the medians are steadier.
- VSRustium: `port/tools/package-app` of the `worktree-idle-reveal` branch at f461b689c0d, on `vsrustium/main` bbf7e6dd0ca (a release build, ad-hoc signed, the reference's built-in extensions).
- VS Code: the official 1.148.0 darwin-arm64 build from `update.code.visualstudio.com`, started with `--disable-extension GitHub.copilot-chat`: the port leaves Copilot Chat out by decision (`port/notes.md`), so both run the same built-in extensions.
- Both: default settings except `"chat.disableAIFeatures": true` (without it VS Code opens its Copilot sign-in dialog on every start of a fresh profile and keeps a core busy drawing it), `--disable-workspace-trust` (otherwise both open the folder in Restricted Mode, without git and most extensions), an empty extensions folder, and one user data folder per app for all its runs, so caches are warm after the warm-up.

Method (`port/tools/bench`, header): window is launch to the first on-screen window of the launched process; ready is launch to the start of the first 2 s after the window in which the process tree used under 10% of a core in each 0.5 s; CPU time is the tree's at ready, without processes that exited before; idle CPU is the tree's from 60 s to 90 s after launch; memory is `footprint` summed over the tree after that; quit is the quit Apple event until every process of the tree is gone.

Read with care:

- The idle window changed: it was the 10 s after each app's own ready, and is now the same 60 to 90 s after launch for both, and memory moved with it. From ready, the window caught each app in a different state: VSRustium's ready (2 to 8 s) comes before its extension activation ends (git and the extension host busy until about 9 s), and VS Code's ready is bimodal (a 2 s pause at about 5 s passes as settled) and VS Code 1.148.0 has a burst of 30 to 50 % of a core at about 30 s after launch. Per-second traces of both trees from 20 to 60 s after launch show that burst as the last busy stretch of either app. The 1.147.0 numbers from the old window (VSRustium 1.9 %, VS Code 1.147.0 0.2 %) are in this file's git history.
- VS Code's window and quit medians carry load outliers (window 0.53 to 2.64 s, quit 0.20 to 2.29 s); VSRustium's ready spreads from 2.12 to 8.01 s with the load. All stay in the samples.

Samples (s, %, MiB), in run order:

| metric | VSRustium | VS Code 1.148.0 |
|---|---|---|
| window | 0.65 1.30 0.64 1.46 0.48 | 1.71 0.53 2.40 2.38 2.64 |
| ready | 6.21 8.01 2.94 7.28 2.12 | 13.38 12.04 13.45 6.28 14.44 |
| CPU until ready | 1.65 2.19 2.90 2.08 2.28 | 10.02 8.78 9.35 7.05 10.35 |
| idle CPU | 0.5 0.4 0.4 0.4 0.4 | 0.2 0.3 0.3 0.6 0.2 |
| memory | 229 215 217 218 219 | 583 603 611 580 584 |
| extension host | 84 70 76 76 79 | 108 112 111 107 107 |
| quit | 0.23 0.12 0.15 0.14 0.24 | 2.29 0.26 1.28 0.20 1.58 |

To rerun, on the Studio after a release build and `port/tools/package-app`, with the VS Code build unpacked in `/tmp/vscode`:

```
FOLDER=$HOME/Developer/vscode-ref-1.148.0 SETTINGS='{"chat.disableAIFeatures": true}' \
APPS='vsrustium=native/target/VSRustium.app/Contents/MacOS/vsrustium;vscode="/tmp/vscode/Visual Studio Code.app/Contents/MacOS/Code" --disable-extension GitHub.copilot-chat' \
port/tools/bench
```

Earlier memory-only numbers (milestones 1 and 2: an idle empty window, a dev build of the reference) are in this file's git history.
