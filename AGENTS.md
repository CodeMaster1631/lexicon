# AGENTS.md — Lexicon

## Mission and current state

Build an offline-first Rust dictionary app for KDE Plasma 6 with a native Qt 6 / Kirigami interface and a standalone D-Bus KRunner plugin. Read `ARCHITECTURE.md` completely before coding, especially sections 4 (existing workspace), 8 (runner contract), 10 (installation), and 12 (phases). The previously researched target is Plasma 6.8.4; verify actual installed Plasma, Qt and Frameworks versions independently.

This is an **existing RustRover project**, not a greenfield scaffold. The maintainer's IDE working directory is `/home/abby/RustroverProjects/lexicon`; use the actual repository root, not a hardcoded home path. The expected baseline below comes from the setup instructions and IDE screenshot, not a direct repository inspection. Verify what actually exists before editing.

```text
lexicon/
├── AGENTS.md
├── ARCHITECTURE.md
├── Cargo.toml                    # virtual Cargo workspace
├── Cargo.lock                    # expected after initial Cargo checks
├── crates/
│   ├── lexicon-core/             # library: Cargo.toml, src/lib.rs
│   ├── lexicon-app/              # binary: Cargo.toml, src/main.rs, src/qml/
│   ├── lexicon-runner/           # binary: Cargo.toml, src/main.rs
│   └── lexicon-import/           # binary: Cargo.toml, src/main.rs
├── data/{migrations,licenses}/
├── packaging/
├── scripts/
├── docs/
└── tests/
```

The workspace uses resolver `3`, `members = ["crates/*"]`, Rust edition 2024 and provisional shared version `0.1.0` / license `GPL-3.0-or-later`. The app, runner and importer should already have local path dependencies on `lexicon-core`; verify them. Empty folders may not be tracked. `.git`, `.idea`, `.run`, `.gitignore` and `target` may also exist. Do not assume application logic or Qt/D-Bus dependencies are already implemented.

## Preserve the existing project and IDE workflow

- Inspect Git state (if initialized), manifests, source and existing run configurations first. Run `cargo metadata --no-deps --format-version 1` and baseline `cargo check --workspace` if possible. Report discrepancies with the expected structure.
- Do not rerun `cargo new`, `cargo init` or `git init`, regenerate the workspace, delete existing source, reset changes, or overwrite IDE settings. Extend the existing crates. Never discard user edits. Keep generated `target/` artifacts out of version control.
- Preserve the existing `crates/lexicon-app/src/qml/` location and all four package names. Preserve the default binary target names `lexicon-app`, `lexicon-runner`, `lexicon-import`; the installed app may be named `lexicon` via an explicit packaging rename, not by renaming the Cargo target.
- Preserve `.idea/` and shared `.run/` configurations if present; no machine-specific paths in shared settings. Do not assume the guided configurations are already saved. The existing IDE workflow is described below. An old root `lexicon` run target is obsolete after workspace conversion; inspect before updating it.
- Cargo is the primary developer build system. The desktop app must be runnable through Cargo in RustRover; CMake/ECM is a thin optional installation/packaging layer. No separate GUI IDE required.

| RustRover configuration | Command field (without `cargo`) |
|---|---|
| Lexicon Desktop | `run --package lexicon-app --bin lexicon-app` |
| Lexicon KRunner | `run --package lexicon-runner --bin lexicon-runner` |
| Dictionary Importer | `run --package lexicon-import --bin lexicon-import` |
| Run All Tests | `test --workspace` |
| Clippy | `clippy --workspace --all-targets -- -D warnings` |

Use the project root as working directory, stable toolchain, debug profile and no root privileges. Document importer arguments when implemented. Running the runner manually is not KRunner discovery/activation; install metadata and service files for live testing. Avoid conflicting owners of the same D-Bus name. Use a private bus for automated tests.

## Non-negotiable constraints

- Rust for core, importer, runner and application controller; QML for UI; only minimal necessary Qt-generated/interop C++.
- KRunner integration is `org.kde.krunner1` on the session bus using zbus, not a Plasmoid, C++ plugin, GNOME search provider or KRunner fork.
- `Match(s) -> a(sssida{sv})`; `Actions() -> a(sss)`; `Run(ss) -> ()`; `Teardown() -> ()`. Use case-sensitive method names. The tested KF6 KRunner expects signed 32-bit category relevance. Verify introspection and actual KDE behavior.
- `define WORD` and `dict WORD` are default triggers. Return real local definitions in KRunner after the explicitly synthetic Phase 0 spike; no GUI startup, writes or network in Match. Enter opens selected entry/sense. No unprefixed query results by default.
- Keep all query/ranking logic in shared core. SQLite packaged data is read-only; writable user data is separate. No fabricated definitions; include source version, checksums and attribution. History off by default.
- No shell interpolation, raw query logs, hardcoded home paths, unsafe FFI workarounds, unlimited results or unbounded background jobs. Use XDG directories and configured install paths. Never claim a test passed if it was not run.

## Workflow — start at Phase 0, not project creation

1. **0A:** Inspect existing repository and environment, preserve scaffolding and user edits, verify package/bin names, local dependencies, Rust, Qt and KDE versions. Record baseline checks and blockers. Use provisional app ID `io.github.example.Lexicon` until the maintainer supplies a controlled ID.
2. **0B:** Implement the standalone zbus runner in `lexicon-runner` first with one explicitly synthetic spike result for `define serendipity`. Validate protocol on a private session bus, keyword guard, actual KRunner metadata and D-Bus activation. Provide reversible local installation and verify Alt+Space on real Plasma when available.
3. **0C:** Implement a minimal native CXX-Qt/Kirigami window in `lexicon-app` using its existing `src/qml/` folder. Prove the existing Cargo run configuration builds and launches the app. Connect the spike's Run behavior to the app.
4. **0D:** Document dependency versions, test results, local setup, registration, rollback and exact commands for manual verification. If the live desktop is unavailable, finish relevant headless work and mark the live gate pending. Do not silently move beyond Phase 0; report the status to the maintainer.
5. Implement phases 1–4 incrementally when the preceding gates are validated and the maintainer requests continuation. Keep code focused, tests beside behavior and docs current. Replace synthetic result with imported lexical data in Phase 2. Do not implement optional features unless requested.
6. Check dependency compatibility using upstream docs for the pinned versions. Do not assume illustrative snippets compile unchanged. Commit Cargo.lock for the application. No network during app launch or search, and no implicit dataset downloads during normal builds.

## Validation commands

Initial baseline (before Qt-dependent code is added, or on a complete Qt host):

```sh
cargo metadata --no-deps --format-version 1
cargo check --workspace
cargo test --workspace
```

Headless (once relevant crates are implemented):

```sh
cargo fmt --all -- --check
cargo test -p lexicon-core -p lexicon-runner -p lexicon-import
cargo clippy -p lexicon-core -p lexicon-runner -p lexicon-import --all-targets -- -D warnings
```

Qt/KDE-equipped host (once dependencies and lockfile exist):

```sh
cargo build --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run -p lexicon-app
```

Use `dbus-run-session` for integration tests, and verify local installation, activation, Alt+Space results, open-entry behavior, unrelated queries, Wayland focus/clipboard, keyboard access and light/dark themes manually on actual Plasma. See architecture section 11 for the checklist. Never mark a direct D-Bus test as proof of live KRunner discovery.

## Completion reporting

For each task report: inspected baseline, implemented changes, important files, test commands/results, deviations from architecture, and any blockers or manual verification outstanding. Never perform destructive system changes, install global packages, modify Plasma system configuration or use elevated privileges without maintainer authorization. Do not commit or push on the maintainer's behalf unless requested. If there is a conflict between this file and a verified upstream API, document the evidence and update the implementation and architecture consistently.
