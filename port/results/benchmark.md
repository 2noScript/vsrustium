# Benchmark

VSRustium against VS Code 1.147.0, both packaged release builds, opening the VS Code 1.147.0 checkout (21462 files, a git repository with its `node_modules`), measured from outside with `port/tools/bench`. Median of 5 runs after one warm-up run per app, runs alternating between the apps.

| | VSRustium | VS Code 1.147.0 |
|---|---|---|
| Window with the folder | 0.79 s | 0.99 s |
| Ready (CPU settled) | 2.47 s | 12.10 s |
| CPU time until ready | 2.52 s | 10.07 s |
| Memory (footprint, all processes) | 218 MiB | 975 MiB |
| of which the extension host | 74 MiB | 195 MiB |
| Idle CPU, 10 s after ready | 1.9 % of a core | 0.2 % of a core |
| Quit | 0.14 s | 0.23 s |

Setup:

- Machine: Mac Studio, Apple M1 Max (10 cores), 32 GB, macOS 27.2.1. The Studio is shared with other build and test jobs (load average 28 to 36 during the runs), so single runs vary; the medians are steadier.
- VSRustium: `port/tools/package-app` of `vsrustium/main` at 161bc73f69f (a release build, ad-hoc signed, the reference's built-in extensions).
- VS Code: the official 1.147.0 darwin-arm64 build from `update.code.visualstudio.com`, started with `--disable-extension GitHub.copilot-chat`: the port leaves Copilot Chat out by decision (`port/notes.md`), so both run the same built-in extensions.
- Both: default settings except `"chat.disableAIFeatures": true` (without it VS Code opens its Copilot sign-in dialog on every start of a fresh profile and keeps a core busy drawing it), `--disable-workspace-trust` (otherwise both open the folder in Restricted Mode, without git and most extensions), an empty extensions folder, and one user data folder per app for all its runs, so caches are warm after the warm-up.

Method (`port/tools/bench`, header): window is launch to the first on-screen window of the launched process; ready is launch to the start of the first 2 s after the window in which the process tree used under 10% of a core in each 0.5 s; CPU time is the tree's at ready, without processes that exited before; idle CPU is the tree's over the 10 s after ready; memory is `footprint` summed over the tree after that; quit is the quit Apple event until every process of the tree is gone.

Read with care:

- VS Code's ready is bimodal: in 2 of 5 runs a 2 s pause at about 5 s passed as settled, and those runs then used 20% of a core in the idle window; in the other 3 the tree settled at about 12 s and idled at 0.2%. The median is one of the latter.
- VSRustium idles at 1.9% of a core in the 10 s after ready, VS Code at 0.2%: VS Code wins this row. Not investigated.
- VSRustium's run 5 (window 2.28 s, ready 8.18 s) and VS Code's quit in run 5 (22.3 s) are outliers that the shared Studio's load may explain; they stay in the samples.

Samples (s, %, MiB), in run order:

| metric | VSRustium | VS Code 1.147.0 |
|---|---|---|
| window | 0.98 0.72 0.75 0.79 2.28 | 0.95 0.96 1.00 1.01 0.99 |
| ready | 3.19 2.40 2.43 2.47 8.18 | 4.84 12.10 5.04 12.26 12.80 |
| CPU until ready | 2.95 2.57 2.52 2.51 2.38 | 7.70 10.07 7.97 10.19 10.70 |
| idle CPU | 1.9 1.7 1.9 2.0 1.0 | 19.6 0.2 20.5 0.2 0.2 |
| memory | 218 217 219 219 217 | 975 874 925 986 984 |
| extension host | 73 74 75 74 73 | 196 197 193 195 195 |
| quit | 0.13 0.13 0.16 0.15 0.14 | 0.23 0.20 0.23 1.10 22.30 |

To rerun, on the Studio after a release build and `port/tools/package-app`, with the VS Code build unpacked in `/tmp/vscode`:

```
FOLDER=$HOME/Developer/vscode-ref SETTINGS='{"chat.disableAIFeatures": true}' \
APPS='vsrustium=native/target/VSRustium.app/Contents/MacOS/vsrustium;vscode="/tmp/vscode/Visual Studio Code.app/Contents/MacOS/Code" --disable-extension GitHub.copilot-chat' \
port/tools/bench
```

Earlier memory-only numbers (milestones 1 and 2: an idle empty window, a dev build of the reference) are in this file's git history.
