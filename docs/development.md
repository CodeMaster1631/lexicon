# Lexicon development

## Phase 1 dictionary engine

The importer builds a read-only SQLite dictionary from the standard Open English WordNet 2025 WN-LMF 1.3 XML gzip archive pinned in [data/sources.toml](../data/sources.toml). Cargo builds with bundled SQLite through rusqlite 0.44.0, so the engine and importer require a C compiler and work without Qt. The pinned dependency bundle uses SQLite 3.55.0, ICU4X case mapping 2.4.0, and roxmltree 0.21.2.

Download the archive explicitly, then use the local importer:

```bash
mkdir -p target/phase1-source
curl --fail --location --output target/phase1-source/english-wordnet-2025.xml.gz \
  https://en-word.net/downloads/english-wordnet-2025.xml.gz
cargo run --locked -p lexicon-import -- import \
  --input target/phase1-source/english-wordnet-2025.xml.gz \
  --output target/phase1-source/dictionary.sqlite
cargo run --locked -p lexicon-import -- check \
  --database target/phase1-source/dictionary.sqlite
LEXICON_TEST_DATABASE="$PWD/target/phase1-source/dictionary.sqlite" \
  cargo test --locked -p lexicon-import looks_up_the_full_wordnet -- --ignored
```

The importer verifies the archive's SHA-256 before decompression. It limits compressed input to 32 MiB and XML to 160 MiB, builds the database in a transaction, and runs `ANALYZE`, `integrity_check`, and `foreign_key_check` before publishing it. The output directory must exist. Pass `--replace` to atomically update an existing Lexicon database. The importer runs offline and does not download or install data during a Cargo build. In RustRover, enter the arguments beginning with `import --input … --output …` after the existing Cargo command's `--` separator for **Dictionary Importer**. The no-argument CLI shows usage.

The shared store uses NFC, locale-independent Unicode case folding, and whitespace collapse for index keys. It preserves source spelling, accents, apostrophes, and hyphens. Results rank exact lemmas before explicit source forms, then indexed prefixes of at least two characters. Search returns up to 30 sense previews. Entry and sense lookups return the full details. Stable IDs qualify upstream entry and sense IDs with the source ID. Ties use the normalized lemma, source sense order, and stable IDs. Sense order follows the source XML order.

The import retains definitions, alternative definitions, pronunciations and their varieties, and synset or sense examples. It derives synonyms from entries sharing a synset and deduplicates equivalent normalized forms per entry. SQLite stores the definitions as plain text. WN-LMF semantic relation links, syntactic frames and ILI cross-references are outside the lookup schema.

The data is derived from the Open English WordNet contributors and Princeton University WordNet. See the upstream [release downloads](https://en-word.net/downloads), the [Open English WordNet and CC BY 4.0 terms](../data/licenses/Open-English-WordNet-LICENSE.txt), and the [Princeton WordNet notice](../data/licenses/WNDB_License.txt). Both notices are embedded in the generated database. Keep the attribution and notices with any distribution of the data.

The full import contained **135,969 entries, 185,129 senses, and 107,519 synsets**, with 4,473 normalized forms, 49,596 examples, 43,534 pronunciations, and five additional definitions. Two imports with the same locked build produced byte-identical files. A separate integrity check passed, and the full-data test exercised exact, multiword, accented, inflected, and prefix queries through the read-only store. The fixture tests cover index plans, ranking, bounded returns, and rejection of malformed or incompatible data.

Workspace and headless unit tests and Clippy passed, along with the locked workspace build, formatting, and the Phase 0 private D-Bus and KDE results-model smoke test.

## Phase 2 KRunner integration

The standalone runner reads WordNet through the shared read-only store. It handles the `define` and `dict` triggers, returns up to three sense previews, and offers labeled prefix suggestions when an exact or inflected result is absent. Match returns an empty list for unrelated input or unavailable data. Stable `v1` result IDs contain lowercase hex-encoded entry and sense IDs.

Selecting a result validates that the sense belongs to the entry, then starts Lexicon with `--entry-id ID --sense-id ID`. The minimal desktop window shows the selected sense and its source. When KRunner provides a Wayland activation token, Lexicon forwards it once for that sender. The compositor controls window focus.

### Requirements

- Rust 1.100.1 with rustfmt and Clippy. Rustup reads the version from `rust-toolchain.toml`. Cargo uses the dependency resolution in `Cargo.lock`.
- A C++ compiler, Qt 6 development tools and libraries for Qt Base, QML, Qt Quick and Qt Quick Controls, and Kirigami at runtime.
- KDE Plasma 6 and a session bus for the desktop check. The isolated smoke script uses Bash, GNU coreutils, `dbus-run-session` and `busctl`. `gdbus` is also useful for manual diagnostics.

Verified on Fedora KDE 45 with Plasma 6.8.4, Frameworks/KRunner/Kirigami 6.32.0, Qt 6.11.2 and GCC 16.2.1. The Fedora development packages are `gcc-c++`, `qt6-qtbase-devel` and `qt6-qtdeclarative-devel`. The tested KDE session supplies `kf6-kirigami`, `kf6-qqc2-desktop-style` and `qt6-qtwayland`. CXX-Qt crates are pinned together at 0.10.0. The runner uses zbus 6.6.0 with its service and Tokio features, and Tokio 1.54.1 in the lockfile. Qt library and QML discovery follow the system Qt installation.

### Build and check

From the repository root:

```bash
cargo fmt --all -- --check
cargo check --workspace --locked
cargo build --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
scripts/smoke-runner.sh
```

On a host without Qt:

```bash
cargo build --locked -p lexicon-runner -p lexicon-import
cargo test --locked -p lexicon-core -p lexicon-runner -p lexicon-import
cargo clippy --locked -p lexicon-core -p lexicon-runner -p lexicon-import --all-targets -- -D warnings
scripts/smoke-runner.sh
```

The smoke script imports the test fixture, installs it into a temporary directory, and launches private buses. It checks missing data, cold activation, wire signatures, typed properties, ranking, overlapping calls, and unrelated queries. It rejects forged ID pairs and actions, and uses a launcher stub to check the exact entry and sense arguments after another query and `Teardown`. Uninstall preserves user data.

On a KDE host, set `LEXICON_QMLTESTRUNNER` to the path to Qt 6's `qmltestrunner` to also check that the installed Milou QML module populates KRunner's results model. On this Fedora host:

```bash
LEXICON_QMLTESTRUNNER=/usr/lib64/qt6/bin/qmltestrunner scripts/smoke-runner.sh
```

### Install and verify in Plasma

```bash
cargo build --locked --workspace
scripts/install-local.sh
```

The installer checks the imported database at `target/phase1-source/dictionary.sqlite` by default. Set `LEXICON_DATABASE_FILE` to select another build artifact. For a custom build directory, set `LEXICON_BIN_DIR` to the directory containing the three binaries. The script installs the runner and desktop app in `$HOME/.local/bin` and writes the database, notices, discovery metadata, activation file, and launcher under `${XDG_DATA_HOME:-$HOME/.local/share}`. For an explicit prefix it uses that prefix's `bin` and `share`. Make that `share` visible in the session's XDG data search path. Pass the same prefix and optional absolute `DESTDIR` to uninstall.

To upgrade a prior local install, identify and stop the old runner with `busctl --user status io.github.example.Lexicon.Runner`, then run `scripts/uninstall-local.sh` before installing the new build. The uninstaller recognizes the Phase 0 manifest and checks owned files before removing them.

1. Close Lexicon and stop any manually launched runner in RustRover. Check that **Lexicon Dictionary** is enabled in Plasma Search. If registration is stale, restart KRunner with `kquitapp6 krunner` and reopen it.
2. Press **Alt+Space**, type `define serendipity`, and highlight **serendipity — noun**. The subtext should read “good luck in making unexpected and fortunate discoveries.” Matching leaves the app closed.
3. Press **Enter** on the Lexicon result. The window should show the same definition with Open English WordNet 2025 attribution.
4. Try `dict take off`, `define aardwolves`, and `define serendipi` for a phrase, inflection, and prefix suggestion. Bare `serendipity` and `define xyzzy` produce no Lexicon rows.

For a direct session-bus diagnostic:

```bash
busctl --user introspect io.github.example.Lexicon.Runner /runner org.kde.krunner1
busctl --user call io.github.example.Lexicon.Runner /runner org.kde.krunner1 Match s 'define serendipity'
```

For KDE Frameworks 6.32.0 the reply starts with `a(sssida{sv})`. If KRunner reports `InvalidSignature` and the reply starts with `a(sssuda{sv})`, rebuild and reinstall from this checkout. The old runner process must be stopped before reactivating the freshly installed binary. Use `busctl --user status io.github.example.Lexicon.Runner` to identify its process or user unit.

To uninstall:

```bash
scripts/uninstall-local.sh
```

The uninstaller removes verified installed files, including its dictionary and notices. Stop the activated runner before uninstalling or replacing the dictionary because its read-only connection stays open for the process lifetime. User dictionaries under `lexicon/dictionaries/` and writable user data are separate.

For development, set `LEXICON_DATABASE` to the absolute path of a built database in the Run/Debug environment. With no override, both clients look for `lexicon/dictionaries/dictionary.sqlite` and then `lexicon/dictionary.sqlite` in the user data directory, followed by `lexicon/dictionary.sqlite` in `XDG_DATA_DIRS`. An entry window uses the same database path that the runner used.

### RustRover

Run or Debug **Lexicon Desktop** for the window. Its Cargo command is `cargo run --package lexicon-app --bin lexicon-app`. Use **Lexicon KRunner** to start a foreground runner. Its command is `cargo run --package lexicon-runner --bin lexicon-runner`. Close any activated runner first or use a fresh session so the two processes do not compete for the same name. Build **Lexicon Desktop** before testing Run through the manual runner so its sibling `lexicon-app` executable exists.

The saved **Dictionary Importer**, **Run All Tests** and **Clippy** configurations use the existing targets and workspace commands. The legacy IDE configuration named **Run** targets the former root binary and is obsolete for this virtual workspace.

### Validation

- Workspace and headless builds, tests, and Clippy passed. QML lint, shell syntax checks, and the private-bus and KDE results-model tests passed.
- The installer kept the existing binary names and manifest-verified the upgrade from Phase 0. The RustRover configurations retain their existing commands.
- On Plasma 6.8.4, the maintainer verified that **Alt+Space → `define serendipity`** displayed the real WordNet definition and **Enter** opened it. The installed runner also passed live session-bus checks for exact, inflected, prefix, and empty replies.

### Upstream references

- [KRunner D-Bus discovery metadata](https://develop.kde.org/docs/plasma/krunner/metadata/)
- [KDE Frameworks 6.32 runner implementation](https://github.com/KDE/krunner/blob/v6.32.0/src/dbusrunner.cpp)
- [KDE's Rust and Kirigami setup](https://develop.kde.org/docs/getting-started/kirigami/setup-rust/)
- [zbus 6.6 connection builder](https://docs.rs/zbus/6.6.0/zbus/connection/struct.Builder.html)
