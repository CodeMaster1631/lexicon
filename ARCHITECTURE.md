# Lexicon — KDE Plasma dictionary architecture

**Status:** Revised implementation specification for Codex — existing RustRover workspace · **Target:** KDE Plasma 6.8.4 / KDE Frameworks 6 / Qt 6 on Linux · **Date:** 2026-12-10

Lexicon is a working name, not an official KDE project. Replace `io.github.example.Lexicon` with a reverse-DNS application ID controlled by the maintainer before distribution. The same ID must be used consistently in all installation metadata, D-Bus names, and resources.

## 1. Product definition

Build a fast, native-looking desktop dictionary, implemented primarily in Rust, with first-class integration into Plasma Search (KRunner, normally Alt+Space). Users must be able to read a short definition directly in the search results, without opening the app. Selecting a result opens the complete dictionary entry. The dictionary must work without Internet access, accounts, telemetry, or a permanently running GUI.

### MVP requirements

- Search English words and multiword expressions; display definitions grouped by part of speech, examples and synonyms where available, and source attribution.
- Responsive search-as-you-type in a dedicated Kirigami window, with exact matches, prefix suggestions and supported inflections.
- KRunner keyword `define`, alias `dict`, e.g. `define serendipity` or `dict take off`. Return definitions directly in the results and allow Enter to open the selected entry.
- Keyboard navigation, selectable/copyable definitions in the app, Breeze light/dark themes, high-DPI and Wayland support.
- Local SQLite dictionary database, built reproducibly from a versioned lexical dataset; local favorites and history in a separate writable database. History defaults off, with explicit opt-in and clear controls.
- Desktop launcher, icon, AppStream metadata, install/uninstall scripts, and on-demand D-Bus activation for the runner.

### Later, not required for MVP

Bare-word KRunner results, typo-tolerant search, pronunciation/audio, IPA where available, etymology, multilingual dictionary packs, optional online providers, custom global shortcuts, runner copy actions, Flatpak, StarDict/DSL import, and pop-up selected-text lookup. Never invent missing lexical data. No browser scraping, AI-generated definitions, background clipboard monitoring, or invasive keyboard hooks.

## 2. Architectural decisions

| Decision | Selected approach | Reason |
|---|---|---|
| Desktop UI | Qt 6 Quick + Kirigami QML + CXX-Qt | Native KDE styling, accessibility and Rust-backed state |
| KRunner | Standalone Rust process using zbus on the session bus | Official out-of-process runner protocol; no KF6 binary plugin ABI coupling |
| Core | Pure Rust library | Shared behavior, independent tests, no Qt/D-Bus dependencies |
| Storage | SQLite via rusqlite | Indexed, predictable offline lookups, straightforward packaging |
| Data | Open English WordNet 2025 (pinned release) | Redistributable lexical data, sense IDs, semantic links, reproducible imports |
| Build | Cargo workspace + CXX-Qt build script; thin CMake/ECM install layer | Rust-first build with KDE-friendly installation paths |
| Distribution | Native package / local prefix first | Reliable host KRunner discovery and D-Bus activation |

Do not create a Plasmoid, modify KRunner itself, register a GNOME SearchProvider, or require a C++ `AbstractRunner` plugin. QML is presentation code; all search, persistence, parsing, ranking, and service logic remains Rust. CXX-Qt-generated C++ and a minimal Qt interoperability shim, if demonstrably necessary, are acceptable.

Plasma 6.8.4 was published on 2026-12-01 according to KDE's release archive [1]. Test the actual installed Plasma and Frameworks versions independently: they are separate release trains. Do not treat Qt 6.8 as implied by Plasma 6.8. Pin a compatible stable Rust toolchain and dependency versions after the initial smoke build; document the tested versions and commit Cargo.lock. Do not add nightly requirements without a demonstrated blocker.

## 3. Runtime topology

```mermaid
flowchart TD
    K[Plasma KRunner / Alt+Space] -->|org.kde.krunner1 / session D-Bus| R[lexicon-runner / Rust + zbus]
    R -->|Match| C[lexicon-core / Rust]
    R -->|Run: spawn with validated entry ID| A[lexicon-app / Rust + CXX-Qt]
    Q[Kirigami QML] <-->|QObject properties, models, invokables| A
    A --> C
    C --> S[(Read-only dictionary.sqlite)]
    A --> U[(Writable user.sqlite)]
    I[lexicon-import / offline build tool] --> S
    D[Pinned lexical data + license] --> I
```

The desktop app and runner are separate executables linking the same core library. Each uses its own read-only SQLite connection(s). There is no mandatory application backend daemon, HTTP server or GUI dependency in the runner. The session bus starts the runner on demand; initially let it live for the session, holding only small indexes/caches and connections. Idle exit is an optional measured optimization, not a v1 dependency. A runner crash must not bring down Plasma or the GUI. The app must still function if KRunner is disabled.

### Runtime sequences

1. KRunner discovers metadata under an XDG data directory, filters a query, and sends `Match` to the registered session-bus name/path. D-Bus activates the runner when necessary.
2. The runner validates and normalizes the term, looks up ranked senses, maps them to KRunner results and returns quickly. No writes, network or window activation on `Match`.
3. Selecting a result calls `Run(matchId, actionId)`. The runner validates the stable ID, resolves it in the database, and launches the installed app using an argument vector, not a shell. GUI focuses the selected entry and full definition.
4. For direct app searches, QML debounces edits, calls the Rust controller, which submits work to a worker. Results return to the Qt event loop and update the view. Stale generations are discarded.

## 4. Repository structure and existing RustRover setup

### 4.1 Starting point — existing workspace, not a greenfield project

The maintainer has been following the RustRover setup guide. The project is already initialized at `/home/abby/RustroverProjects/lexicon` (the working directory visible in the IDE screenshot). Treat the path as local context only: use the actual repository root, `$PROJECT_DIR$`, or discovered paths in commands/configuration, never embed the maintainer's absolute home path in shipped code or shared settings. The repository contents have not been independently inspected; the following is the expected baseline from the setup steps, not a verified inventory. Verify actual files and existing work before changing them.

```text
lexicon/
├── .git/                           # expected existing Git repository
├── .idea/                          # RustRover-managed, if present
├── .run/                           # shared run configurations, if stored here
├── .gitignore
├── Cargo.toml                      # existing virtual workspace manifest
├── Cargo.lock                      # expected after initial Cargo check
├── AGENTS.md                       # place revised file here
├── ARCHITECTURE.md                  # place revised file here
├── crates/
│   ├── lexicon-core/
│   │   ├── Cargo.toml
│   │   └── src/lib.rs
│   ├── lexicon-app/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── main.rs
│   │       └── qml/                # existing QML directory created in setup
│   ├── lexicon-runner/
│   │   ├── Cargo.toml
│   │   └── src/main.rs
│   └── lexicon-import/
│       ├── Cargo.toml
│       └── src/main.rs
├── data/{migrations,licenses}/
├── packaging/
├── scripts/
├── docs/
└── tests/
```

`target/` is generated by Cargo and is not source. Empty folders may be absent from Git. A fresh skeleton may still contain Cargo-generated Hello World binaries and example library tests. Do not infer that any dictionary, Qt, D-Bus, CMake, or installation code exists merely because a directory exists.

The root manifest was set up as follows (verify before editing):

```toml
[workspace]
resolver = "3"
members = ["crates/*"]

[workspace.package]
version = "0.1.0"
edition = "2024"
license = "GPL-3.0-or-later"
```

The three binary crates were intended to depend on `lexicon-core` via local path dependencies (`../lexicon-core`). Preserve those dependencies or add only missing ones. Workspace package fields are not automatically inherited: opt in explicitly in member manifests when consolidating metadata. Keep Rust edition 2024 and the existing stable toolchain unless verified compatibility requires a documented change. Resolver 3 and the edition require Rust 1.85 or newer; individual dependencies may require a newer toolchain. A future change from the wildcard to explicit member paths is optional and must not drop existing crates.

Before making changes, inspect `git status --short` (if Git is initialized), root/member manifests, existing source and IDE run configuration files, then run `cargo metadata --no-deps --format-version 1` and `cargo check --workspace` on the initial skeleton if the toolchain is available. Record failures separately from changes introduced by the implementation. Do not rerun `cargo new`, `cargo init`, `git init`, remove `src/`, or reset the existing project. Add missing files in place and preserve user edits. If the actual structure differs, adapt incrementally and report discrepancies. If the old generated root `lexicon` target remains, verify its status and update stale IDE configurations without deleting source blindly.

### 4.2 RustRover development contract

Open the existing root `Cargo.toml`/workspace in RustRover. Maintain the following package and default binary target names so the maintainer's run/debug configurations continue working. The configurations were guided, not independently verified as saved.

| Configuration | Cargo command field (omit `cargo`) | Purpose |
|---|---|---|
| Lexicon Desktop | `run --package lexicon-app --bin lexicon-app` | Run/debug native app |
| Lexicon KRunner | `run --package lexicon-runner --bin lexicon-runner` | Start runner manually on session bus |
| Dictionary Importer | `run --package lexicon-import --bin lexicon-import` | Run CLI; document required arguments after implementation |
| Run All Tests | `test --workspace` | Test all crates on Qt-equipped host |
| Clippy | `clippy --workspace --all-targets -- -D warnings` | Lint workspace |

All use the repository root as working directory, local machine, default stable toolchain and debug profile by default. No root privileges. Use Full backtrace in IDE or `RUST_BACKTRACE=full` as needed. Preserve existing `.idea/` and shared `.run/` settings; do not replace IDE metadata wholesale or add machine-specific settings to version control. If shared configurations need changes, use portable `$PROJECT_DIR$` and inspect existing XML first. The old generated `run --package lexicon --bin lexicon` is obsolete for this virtual workspace. Cargo commands in terminal use the `cargo` prefix. Ensure `cargo run -p lexicon-app` works directly without requiring a separate CMake build; CMake is the optional packaging/install layer.

For runner debugging distinguish manual IDE launch from installed D-Bus activation. Both use the same bus name; do not run two owners or leave an old service masking the debug binary. Use an isolated `dbus-run-session` for automated tests. Register metadata and the service in the user's XDG paths before testing Alt+Space: pressing Run in RustRover alone does not register a KRunner plugin. Native packaging may install the Cargo `lexicon-app` executable as `lexicon` (see section 10); do not rename the Cargo target for this. Update README/development instructions with exact verified run/import/install commands.

### 4.3 Target structure — build incrementally from the above

This is the intended evolved structure, not a list of files already implemented. Preserve the existing `crates/lexicon-app/src/qml/` location; configure CXX-Qt resources accordingly. Add new files only as each phase requires them.

```text
lexicon/
├── AGENTS.md                       # Coding-agent instructions
├── ARCHITECTURE.md                  # This document
├── Cargo.toml                      # workspace / shared dependency versions
├── Cargo.lock
├── rust-toolchain.toml              # add after compatibility verification
├── CMakeLists.txt                   # optional configure/build/install wrapper
├── crates/
│   ├── lexicon-core/
│   │   ├── Cargo.toml
│   │   └── src/{lib,model,query,normalize,store,rank,error,paths}.rs
│   ├── lexicon-runner/
│   │   ├── Cargo.toml
│   │   └── src/{main,interface,match_mapper,launch}.rs
│   ├── lexicon-app/
│   │   ├── Cargo.toml
│   │   ├── build.rs
│   │   └── src/
│   │       ├── {main,controller,models,worker,user_store}.rs
│   │       └── qml/{Main,SearchPage,EntryPage,HistoryPage,SettingsPage}.qml
│   └── lexicon-import/
│       ├── Cargo.toml
│       └── src/{main,wordnet,schema,validate}.rs
├── data/
│   ├── sources.toml                # URLs, hashes, versions, licenses
│   ├── migrations/                 # dictionary + user DB schema SQL
│   └── licenses/
├── packaging/
│   ├── io.github.example.Lexicon.desktop.in
│   ├── io.github.example.Lexicon.metainfo.xml
│   ├── io.github.example.Lexicon.Runner.desktop
│   ├── io.github.example.Lexicon.Runner.service.in
│   └── icons/hicolor/scalable/apps/io.github.example.Lexicon.svg
├── tests/fixtures/                  # tiny synthetic licensed fixture
├── scripts/{install-local,uninstall-local,smoke-runner}.sh
└── docs/{development,packaging,protocol,benchmarks}.md
```

Brace notation is shorthand, not literal file names. Keep the core dependency graph acyclic. Runner and app depend on core, importer may depend on core models/normalization, but no core crate may depend on the frontend or runner. Add a shared protocol crate only if later needed. Use `cargo test -p lexicon-core -p lexicon-runner -p lexicon-import` on hosts without Qt; test the complete workspace on a Qt/KDE-equipped CI host. Ensure default workspace members support headless development, or document explicit package selection.

### Dependency guidance

- Core: `rusqlite`, `thiserror`, `serde`, `unicode-normalization`, a verified Unicode case-fold implementation if needed, `tracing`, bounded cache library only after profiling. SQLite FTS5 is optional; do not require it for primary lemma lookup.
- Runner: `zbus` and its matching zvariant re-export; choose a compatible async runtime (e.g. Tokio), `tracing-subscriber`, `clap` where appropriate. Select explicit features for the pinned zbus release; avoid incompatible runtime mixes.
- App: `cxx`, `cxx-qt`, `cxx-qt-lib`, `cxx-qt-build`, matching versions. Qt6 QtQuick, QtQuick Controls and Kirigami installed from the distro. Use the official KDE Rust tutorial [3] as the build baseline. `cxx-kde-frameworks` only if a specific API is required and available.
- Importer: `serde_json` (or an XML parser for a documented source format), `sha2`, `clap`, archive reader with decompression limits. No downloads during normal app compilation or launch.
- Dev: `tempfile`, property tests as useful, criterion or a simple reproducible benchmark tool. Avoid unnecessary frameworks.

## 5. Domain model and core API

Representative Rust contract (design sketch, not a compiled implementation):

```rust
pub struct EntryId(pub String);
pub struct SenseId(pub String);

pub enum PartOfSpeech { Noun, Verb, Adjective, Adverb, Other(String) }
pub enum MatchKind { Exact, Inflected, Prefix, Fuzzy }

pub struct Entry {
    pub id: EntryId,
    pub lemma: String,
    pub language: String,
    pub pronunciation: Vec<String>,
    pub senses: Vec<Sense>,
}
pub struct Sense {
    pub id: SenseId,
    pub part_of_speech: PartOfSpeech,
    pub definition: String,
    pub examples: Vec<String>,
    pub synonyms: Vec<String>,
    pub source_id: String,
}
pub struct SearchHit {
    pub entry_id: EntryId,
    pub lemma: String,
    pub kind: MatchKind,
    pub score: f64,
    pub preview_sense: Sense,
}
pub struct SearchOptions {
    pub limit: usize,
    pub allow_prefix: bool,
    pub allow_fuzzy: bool,
}
pub trait DictionaryStore {
    fn search(&self, query: &str, options: SearchOptions)
        -> Result<Vec<SearchHit>, DictionaryError>;
    fn entry(&self, id: &EntryId)
        -> Result<Option<Entry>, DictionaryError>;
    fn sense(&self, id: &SenseId)
        -> Result<Option<Sense>, DictionaryError>;
}
```

Use opaque source-scoped IDs and validated constructors in real code; expose source IDs without SQL internals. Define a deterministic mapping from source lexical entry/sense IDs (or a documented stable composite where missing). Include the POS/homograph discriminator to prevent collisions. If an upstream dataset removes an ID, fail gracefully with a recoverable search or an unavailable entry notice. Do not treat a synset ID as a lexical entry ID: several words can share a synset.

Errors should distinguish invalid query, missing database, incompatible schema, busy/timeout, not found, and I/O/corruption. Not found is normal. Never panic on external input; keep user-facing messages separate from diagnostic detail.

## 6. Data and storage

### Dictionary source

Use the English WordNet 2025 standard dataset (not the proper-noun expansion) as the initial reproducible baseline [7]. It is a lexical network, so definitions may be less comprehensive than a commercial dictionary. Pronunciation/examples depend on source coverage; etymology is out of scope. Include attribution, CC BY 4.0 text, upstream notices including any required WordNet notices, dataset release, source URL, checksum, and description of modifications. Keep code license (proposed GPL-3.0-or-later) separate from data licensing. Confirm all actual source files' licenses before redistribution. Do not rely on unlicensed scraped content.

Importer workflow: download as an explicit maintainer step; verify SHA-256 from a committed manifest (record verified hash rather than inventing one); parse the chosen documented source schema; validate uniqueness, references, and non-empty definitions; insert in a transaction; create indexes; run `ANALYZE`, `PRAGMA integrity_check`, and foreign key checks; publish the generated artifact through a temporary file + atomic rename. Document source format and dataset statistics. Fail visibly on unexpected schema changes instead of dropping records silently. Do not extract arbitrary paths from archives. Use deterministic insertion order and timestamps if claiming byte-identical builds; otherwise claim reproducible logical contents only.

### Logical schema

```sql
CREATE TABLE sources (
  id TEXT PRIMARY KEY, name TEXT NOT NULL,
  version TEXT NOT NULL, license TEXT NOT NULL, url TEXT NOT NULL
);
CREATE TABLE entries (
  id TEXT PRIMARY KEY, source_id TEXT NOT NULL REFERENCES sources(id),
  lemma TEXT NOT NULL, lemma_key TEXT NOT NULL, language TEXT NOT NULL
);
CREATE INDEX entries_lemma ON entries(language, lemma_key, id);
CREATE TABLE synsets (
  id TEXT PRIMARY KEY, source_id TEXT NOT NULL REFERENCES sources(id),
  pos TEXT NOT NULL, definition TEXT NOT NULL
);
CREATE TABLE senses (
  id TEXT PRIMARY KEY, entry_id TEXT NOT NULL REFERENCES entries(id),
  synset_id TEXT NOT NULL REFERENCES synsets(id), sense_order INTEGER NOT NULL
);
CREATE INDEX senses_entry ON senses(entry_id, sense_order, id);
CREATE INDEX senses_synset ON senses(synset_id);
CREATE TABLE examples (
  synset_id TEXT NOT NULL REFERENCES synsets(id), seq INTEGER NOT NULL,
  text TEXT NOT NULL, PRIMARY KEY(synset_id, seq)
);
CREATE TABLE forms (
  form_key TEXT NOT NULL, entry_id TEXT NOT NULL REFERENCES entries(id),
  PRIMARY KEY(form_key, entry_id)
);
CREATE TABLE pronunciations (
  entry_id TEXT NOT NULL REFERENCES entries(id), seq INTEGER NOT NULL,
  text TEXT NOT NULL, PRIMARY KEY(entry_id, seq)
);
```

Add metadata (dataset version/hash, schema version, importer version) and use `PRAGMA user_version` for compatibility. Resolve synonyms through other entries sharing a synset, excluding the queried lemma. Do not lose per-sense examples or multiple pronunciations from a richer source; extend schema if importer inspection reveals these. Keep sense order from source if available; otherwise deterministic ordering, not a claim of usage frequency. Use prepared statements. Exact lookups must use the lemma/form indexes. Prefix lookup should use a bounded lexicographic range with a tested Unicode-safe exclusive upper bound or an escaped indexed LIKE with verified query plan. Always cap results and avoid N+1 fetches. FTS5 may later index definition text but does not replace lemma B-tree or implement edit distance.

### XDG storage

| File | Path |
|---|---|
| Packaged data | `${datadir}/lexicon/dictionary.sqlite` |
| Optional user-installed dictionary | `${XDG_DATA_HOME:-$HOME/.local/share}/lexicon/dictionaries/` |
| Preferences | `${XDG_CONFIG_HOME:-$HOME/.config}/lexicon/settings.toml` |
| Favorites/history | `${XDG_DATA_HOME:-$HOME/.local/share}/lexicon/user.sqlite` |
| Disposable cache | `${XDG_CACHE_HOME:-$HOME/.cache}/lexicon/` |

Both clients must resolve the same dictionary using shared core path logic, preferring an explicit development override only when set. Use a configured installation data directory and/or XDG search paths, never assume current working directory. Open the packaged database read-only (`SQLITE_OPEN_READ_ONLY`); never migrate in place. `immutable=1` only if file replacement/in-place writes are prevented for the connection lifetime; plain read-only is simpler. Open separate user DB with transactions, migrations and a busy timeout. Use WAL only for writable local DB if appropriate. Store favorites by stable entry ID, history by entry/query and timestamp, with bounded retention. Never log raw queries by default. Updates replace files atomically; existing readers may retain their old generation until reopened. Handle stale IDs in favorites/history.

## 7. Search and ranking

Normalize by trimming, collapsing Unicode whitespace, applying a documented Unicode normalization + case-fold policy, preserving apostrophes/hyphens/diacritics unless a tested mapping is intentional. Use the same algorithm at import and query time. Preserve the original display spelling. Reject embedded NUL/control characters and bound input length (e.g. 128 Unicode scalar values and 512 UTF-8 bytes). Do not transliterate by default. Support multiword entries and inflection aliases from source, rather than naive suffix stripping.

Search order: exact normalized lemma > exact known inflection > prefix > optional fuzzy. Example internal scores 1.00, 0.90, 0.55–0.79, 0.30–0.49. Stable ties: source preference, normalized lemma, source sense order, stable ID. Exact results come first even when also matching a prefix. Deduplicate by stable entry/sense ID, not by definition text alone. For GUI return up to 30 suggestions, KRunner at most 5 rows (default 3). Prefix results only when term length is at least 2; optional fuzzy only from 4 characters with strict candidate cap. Never run an unbounded edit-distance scan. Add a separate no-match suggestion path; don't mislabel suggestions as definitions of the original query.

Warm targets, measured on a declared machine and representative full dataset: exact core lookup p95 <= 10 ms, runner Match handler p95 <= 50 ms, cold activation + first result <= 350 ms, GUI debounce 120–180 ms and keyboard/UI response without visible freezing. These are goals, not measured results. KRunner scheduling and rendering are outside the app's direct control. Use bounded worker pools/queues, maximum result counts, SQL deadlines or interrupt/progress hooks where applicable, and bounded LRU cache only if benchmarks justify it. Do not hold a mutex across async awaits. SQLite connections are owned by workers or checked out with explicit lifetimes, not unsafely shared. A timeout of a future alone does not cancel running blocking SQL; cap or interrupt underlying work.

## 8. KRunner integration — mandatory implementation contract

### Discovery and activation

KRunner supports external D-Bus runners discovered via `.desktop` metadata in `krunner/dbusplugins` within an XDG data directory [2]. Use the basic `DBus` API in v1, not `DBus2` (which requires a `Config` method). This does not mean D-Bus protocol version 1 versus 2; it is KDE's metadata API selector. Use keyword filtering in metadata and also enforce it in Rust. Start with this file, adjusting localization and license to the actual project:

```ini
[Desktop Entry]
Type=Service
Name=Lexicon Dictionary
Description=Look up offline word definitions
Icon=io.github.example.Lexicon
X-KDE-ServiceTypes=Plasma/Runner
X-KDE-PluginInfo-Name=io.github.example.Lexicon.Runner
X-KDE-PluginInfo-Version=0.1.0
X-KDE-PluginInfo-License=GPL-3.0-or-later
X-KDE-PluginInfo-EnabledByDefault=true
X-Plasma-API=DBus
X-Plasma-DBusRunner-Service=io.github.example.Lexicon.Runner
X-Plasma-DBusRunner-Path=/runner
X-Plasma-Runner-Match-Regex=(?i)^(define|dict)\\s+\\S
X-Plasma-Request-Actions-Once=true
X-Plasma-Runner-Syntaxes=define :q:,dict :q:
X-Plasma-Runner-Syntax-Descriptions=Look up a word,Look up a word
```

The two literal backslashes in the desktop file represent an escaped backslash after desktop-entry decoding. Verify the effective Qt regex on the actual Plasma build; if regex metadata is incompatible, use an equivalent whitespace class or remove it temporarily while debugging and retain the Rust-side guard. Do not enable unrestricted search as a workaround. The metadata is installed as `share/krunner/dbusplugins/io.github.example.Lexicon.Runner.desktop`, not as an ordinary application entry and not as a Plasma widget.

D-Bus activation service template (`share/dbus-1/services/io.github.example.Lexicon.Runner.service`):

```ini
[D-BUS Service]
Name=io.github.example.Lexicon.Runner
Exec=@FULL_BINDIR@/lexicon-runner
```

Substitute the actual absolute installed executable path using the packaging layer (not a shell expansion). Development prefix should be a path without whitespace, or test correct service-file quoting. The runner registers the same name, exports `/runner`, holds the connection for the process lifetime, and exits cleanly if it cannot own its name. No system bus, root, custom bus policy, or systemd unit required. Session bus activation should work with the graphical app closed. The installed application path used by `Run` must also be configured, not assumed to be on PATH in a graphical session.

### Wire contract

Interface: `org.kde.krunner1`. Consult KDE's interface XML [4] and current Frameworks implementation [5]. Method names are case-sensitive:

| Method | Inputs | Output | Behavior |
|---|---|---|---|
| `Match` | `s` | `a(sssida{sv})` | Return a list of result tuples |
| `Actions` | none | `a(sss)` | Return stable action ID, label, icon |
| `Run` | `ss` | none | Resolve match ID and execute selected action; empty action ID is default |
| `Teardown` | none | none | Clean transient session state; safe when called repeatedly |

The six fields of each match tuple, in wire order, are result ID, title, icon name, signed 32-bit category relevance, double within-category relevance, and a variant property dictionary. KDE Frameworks 6.32.0 expects the signed D-Bus type `i` and rejects the unsigned `u` shown in some provider examples. The category relevance values are 0, 30, 50, 70 and 100 [6]. Within-category score is 0.0–1.0.

Rust mapping sketch (verify with the pinned zbus release, not a drop-in compiled implementation):

```rust
use std::collections::HashMap;
use zbus::zvariant::OwnedValue;

type RemoteMatch = (String, String, String, i32, f64,
                    HashMap<String, OwnedValue>);
type RemoteAction = (String, String, String);

struct Runner { /* shared query executor, paths, limits */ }

#[zbus::interface(name = "org.kde.krunner1")]
impl Runner {
    #[zbus(name = "Match")]
    async fn match_query(&self, query: &str) -> Vec<RemoteMatch> {
        // Parse keyword + term, dispatch bounded read-only work,
        // convert owned results; return [] on empty/error/timeout.
        todo!()
    }
    #[zbus(name = "Actions")]
    fn actions(&self) -> Vec<RemoteAction> { vec![] }
    #[zbus(name = "Run")]
    async fn run(&self, match_id: &str, action_id: &str)
        -> zbus::fdo::Result<()> {
        // Validate match ID, verify existence, reject unknown action,
        // dispatch desktop app without shell; return a typed error.
        todo!()
    }
    #[zbus(name = "Teardown")]
    fn teardown(&self) { /* no-op if stateless */ }
}
```

Use zbus session connection builder with name and `serve_at` (or the version-appropriate equivalent), initialize shared state once, await termination. Use an owned tuple or derived struct with exactly the same serialization. Use explicit D-Bus names, including Match; don't rely on inferred case conversion. Verify introspection and on-wire variant types with integration tests. `OwnedValue` conversions depend on the pinned zvariant API; construct strings and lists according to that version. No `todo!()` may remain in released code.

### Match behavior

- Accept `define` or `dict` followed by whitespace and a nonempty term, case-insensitive on the keyword. Preserve the remainder for normalization. Do not treat `defineword` or bare `serendipity` as a v1 query. Reject control characters, oversized input, and missing term. `Match` may be called concurrently or out of order; use independent query state and stable IDs, not one mutable last-result slot.
- Return only useful definitions or clearly labeled suggestions. For an exact lemma with several senses, display up to three representative sense rows with one stable sense ID per row. If no exact/inflected match, show a small set of prefix suggestions with their own entry definitions; selecting one opens that entry. Empty result is appropriate for no match or missing DB (diagnose locally with rate-limited redacted logging).
- ID format: `v1:<encoded-entry-id>:<encoded-sense-id>` with delimiter-safe canonical encoding (e.g. base64url without padding) and strict maximum length. IDs are deterministic, not command strings, raw filesystem paths or untrusted URLs. Re-resolve IDs on Run and verify sense belongs to entry. Never rely solely on an ephemeral cache to launch a result; KRunner can call Run after a later Match or Teardown.
- Title: `serendipity — noun`, or an explicit suggestion label. `subtext`: concise source definition (truncate on Unicode boundaries, e.g. 140 characters, append ellipsis); `category`: `Dictionary`; `multiline`: false initially. Theme icon: installed app icon or a verified theme fallback. Use plain text; escape markup if a target KRunner path interprets rich text. Do not promise a custom card or arbitrary QML inside KRunner; KDE owns the layout. Try multiline only after verifying visual behavior on Plasma.
- Exact explicit query category relevance 70 (raise only after UX testing); inflected 50; prefix 30. Within category, rank by core score. KRunner may adjust final global ordering; do not claim the dictionary always appears first. If no actions are provided, `Actions` returns an empty correctly typed array and empty action ID remains default. Optional later `copy-definition` action requires a dedicated Wayland-compatible clipboard owner; do not introduce a shell pipe or transient clipboard writer that exits before the compositor can retrieve content. GUI copy is sufficient for v1.

Illustrative result (text wire values, not literal JSON message):

```text
Match("define serendipity") -> [
  ("v1:<entry>:<sense>", "serendipity — noun",
   "io.github.example.Lexicon", 70, 1.0,
   {"subtext": variant<string>("A fortunate discovery made by chance."),
    "category": variant<string>("Dictionary"),
    "multiline": variant<bool>(false)})
]
Run("v1:<entry>:<sense>", "") -> launch app with entry and sense IDs
```

Example definition is illustrative, not a claim about exact dataset wording. Never fabricate definitions at runtime. For optional action filtering, KRunner understands `actions` as a variant containing a string list [5]; omit unless necessary. `Teardown` may clear transient per-session scratch data, never persistent preferences and never invalidate stable IDs. Avoid writing history from Match, which receives partially typed queries.

### Bare-word search after MVP

A static keyword regex prevents bare queries from reaching the service. If adding a user setting, design metadata/API `DBus2` Config support with verified refresh semantics (or a separately selectable bare-word runner) instead of simply changing a hidden preference that metadata ignores. Only return exact single-word matches for unprefixed queries, exclude path/URL/command-like input, set category relevance lower, and never send bare-word input to remote providers. Benchmark activation and search clutter. Keep prefix mode default.

## 9. Native desktop UI

Use a `Kirigami.ApplicationWindow` with a search field, responsive list of results, and entry detail page (split view on wide windows, navigation stack when narrow). Use standard QtQuick Controls and Kirigami components rather than drawing custom widgets. Respect theme colors, layout units, icon sizing, accessibility names, focus order, scalable fonts and right-to-left layouts. Default launch focuses search; result launch focuses the entry and scrolls to the selected sense. Use plain-text or safely escaped selectable definitions. Provide loading, empty, no-match and database-error states. Settings offer history opt-in, clear history and data attribution. Favorites toggle is persisted locally. Add keyboard shortcuts Ctrl+F (search), Esc (navigate/clear according to context), Up/Down and Enter. Do not hijack Alt+Space (belongs to KRunner).

QML/Rust boundary (implement properties and invokables using actual CXX-Qt APIs):

| Controller API | Direction / purpose |
|---|---|
| `query: QString` | View reads/writes current query |
| `busy`, `errorMessage`, `status` | Read-only notifying state |
| `resultsModel` | Typed model: entryId, senseId, lemma, POS, preview, matchKind |
| `entryModel` | Selected entry and grouped sense rows |
| `search(query)` | Increment generation and dispatch work |
| `openEntry(entryId, senseId)` | Validate IDs and load details |
| `toggleFavorite(entryId)` | Persist only on explicit action |
| `copyDefinition(senseId)` | GUI-thread clipboard operation |
| `clearHistory()` | Explicit data deletion |

Use a QAbstractListModel-compatible implementation through supported bindings or a small targeted interoperability shim; a bounded QVariantList/structured DTO bridge can unblock the first smoke milestone. Do not expose raw database objects to QML or embed SQL in Javascript. Keep view state transitions on GUI thread. Use QML Timer debounce, bounded background jobs, generation tokens, and CXX-Qt's queued threading API to safely publish results [8]. If a newer query starts, ignore older responses even if they finish successfully. Do not create a thread per keystroke. On destruction/shutdown, stop accepting work and handle failed queue delivery gracefully. Make error recovery visible and do not freeze the UI while opening large data.

### Launch and single-instance behavior

Define a CLI contract:

```text
lexicon                       # installed binary; Cargo target remains lexicon-app; normal window, search focused
lexicon --lookup "take off"    # lookup text
lexicon --entry-id ID --sense-id ID  # exact entry/sense from KRunner
```

Validate arguments and mutual exclusions. First implement launching an app process from the runner via `Command::new(configured_absolute_app_path).args([...])`, with a nonblocking child-reaping mechanism (e.g. async child wait task). Never invoke `sh -c`, `bash -c`, eval or format user input into commands. A launch failure returns an error and is logged without raw queries. Do not launch on Match.

Before final MVP, implement a simple single-instance broker: own session name `io.github.example.Lexicon` and expose a private versioned interface `io.github.example.Lexicon.Application1` at `/io/github/example/Lexicon` with `Activate()`, `Lookup(s)`, and `OpenEntry(ss)`. A second invocation forwards validated arguments to the first via D-Bus and exits; handle first-instance acquisition races and application shutdown. Do not mark the desktop file `DBusActivatable=true` unless the separate standard `org.freedesktop.Application` contract is actually implemented. The broker must not block the GUI thread; marshal requests to the controller, queue early startup requests, and signal receipt. Under Wayland respect compositor activation policy: forward a legitimate activation token if available through the launch context; do not invent tokens or promise forced focus from a background runner. Document actual observed focus behavior and verify on a real Plasma Wayland session. At minimum the requested entry is shown; existing window activation may be subject to policy.

## 10. Build, installation and packaging

Use KDE's CXX-Qt tutorial for build.rs/QML module resource registration, Qt discovery and application startup [3]. Prefer Qt6 Quick Controls style integration rather than hard-coded colors. Use Cargo for the workspace; optional CMake/ECM wrapper configures prefix, full paths, resource checks, metadata installation, and invokes Cargo with the pinned lockfile. Verify the final build can work in a clean environment without source-relative paths. Do not have CMake silently download Rust toolchains or lexical data. A reproducible native release builds or fetches a separately versioned, verified dictionary artifact during explicit packaging steps.

Keep the Cargo binary target `lexicon-app` for RustRover. For the original native CLI contract in section 9, install the built `lexicon-app` artifact under the installed name `lexicon` (an explicit packaging rename, not a Cargo target rename). The runner's installed launch path and the application desktop entry must both point to that installed name. A development launch may instead target the built `lexicon-app` using an explicit validated development override. Test both paths; never hardcode a developer's absolute build directory in distributed files. Phase 0 local installation must be possible without the full lexical dataset; the synthetic spike is explicitly development-only, and production packaging requires the verified database.

Native layout (prefix `/usr` for distro packages, `$HOME/.local` for developer install):

```text
${bindir}/lexicon
${bindir}/lexicon-runner
${datadir}/lexicon/dictionary.sqlite
${datadir}/lexicon/licenses/...
${datadir}/applications/io.github.example.Lexicon.desktop
${datadir}/metainfo/io.github.example.Lexicon.metainfo.xml
${datadir}/icons/hicolor/scalable/apps/io.github.example.Lexicon.svg
${datadir}/krunner/dbusplugins/io.github.example.Lexicon.Runner.desktop
${datadir}/dbus-1/services/io.github.example.Lexicon.Runner.service
```

Installer should support explicit prefix, stage packaging via DESTDIR without embedding staging directory into runtime paths, and provide a manifest-driven uninstall that removes only owned files; never remove user favorites/history silently. No `sudo` required for local install. Ensure `$HOME/.local/share` is in the running session's XDG data search path. Compile or substitute actual installed paths into the runner; both GUI and runner resolve the same data. A distribution may instead use libexec for the helper, provided service and launch paths agree. Build scripts must be honest about unavailable Qt development modules and not claim distro package names are universal. Initial CI on a current KDE-compatible Linux distribution; document exact packages and versions after verification.

Application `.desktop` template:

```ini
[Desktop Entry]
Type=Application
Name=Lexicon
GenericName=Dictionary
Comment=Look up word definitions offline
Exec=@FULL_BINDIR@/lexicon
Icon=io.github.example.Lexicon
Terminal=false
Categories=Utility;Dictionary;
Keywords=dictionary;definition;words;thesaurus;
```

Validate freedesktop desktop entry and AppStream metadata. AppStream should have app ID, name/summary/description, actual project license, actual metadata license, launchable desktop ID and real release information. Add screenshots only when available, no made-up URLs. Native packages first; Flatpak later. Flatpak has explicit conventions for exported KRunner metadata and bus ownership [9]; validate actual host discovery, activation, and sandbox access before promising feature parity. Avoid copying host files from inside a sandbox.

## 11. Test plan and debugging

### Automated tests

| Layer | Required tests |
|---|---|
| Core | case/Unicode/whitespace normalization, punctuation, long and empty inputs, exact/inflected/prefix ranking, stable ties, multiple senses, zero results |
| Database/importer | fixture import, determinism, constraints, bad archive/schema, duplicate IDs, corrupt/missing/version mismatch, read-only packaged DB, query-plan index use |
| Runner parser/mapper | keyword boundary, multiword expressions, unrelated queries, maximum count, stable IDs, Unicode truncation, property types, unknown action and forged ID |
| Private session bus | introspection wire signatures, Match response including variants, overlapping requests, Run after later Match/Teardown, activation when feasible, no GUI launch on Match |
| GUI/controller | stale response ignored, selection/keyboard flows, async failure/recovery, CLI entry selection, second-instance handoff, settings/history privacy |
| Packaging | clean prefix install, valid metadata, service name/path consistency, absolute paths, uninstall preserves user data |

For Run tests inject a launcher that records executable and argv (no real GUI required); for production smoke tests use installed app. Use a tiny synthetic fixture with a polysemous word, multiword expression, inflection, non-ASCII spelling and no-match case. Full dataset benchmarks must be separate from fixture timings. Add unit tests for hostile strings including shell metacharacters, markup, malformed IDs, control characters, SQL quotes, and long inputs. Use `dbus-run-session` in CI for an isolated bus; a private bus does not verify host Plasma integration. Use a real/nested Plasma Wayland session for release validation; headless Qt tests do not replace it.

### Development diagnostics (run inside Plasma session, after installation)

```bash
# Verify versions and registration paths
plasmashell --version
krunner --version
ls "$HOME/.local/share/krunner/dbusplugins/"
ls "$HOME/.local/share/dbus-1/services/"

# Inspect runner (a call may trigger D-Bus activation)
gdbus introspect --session \
  --dest io.github.example.Lexicon.Runner --object-path /runner

# Verify direct calls and output; then test via Alt+Space
gdbus call --session --dest io.github.example.Lexicon.Runner \
  --object-path /runner --method org.kde.krunner1.Match 'define serendipity'
gdbus call --session --dest io.github.example.Lexicon.Runner \
  --object-path /runner --method org.kde.krunner1.Match 'unrelated query'
gdbus call --session --dest io.github.example.Lexicon.Runner \
  --object-path /runner --method org.kde.krunner1.Actions
```

If not discovered, check System Settings > Search > Plasma Search and enable Lexicon. Depending on the distro/version, close/restart KRunner (e.g. `kquitapp6 krunner` then reopen with Alt+Space; inspect the session's user units if systemd supervision restarts it) or log out/in. Do not kill plasmashell unnecessarily. For direct bus failures verify registered bus name, object path, exact interface, service `Exec`, executable permissions, activation logs, and environment. Inspect runner logs (terminal when launched manually or user journal where captured). Avoid raw query logging. Use `gdbus`/`busctl --user` introspection to compare type signatures, not just printed strings. A successful direct call alone does not prove discovery or real result rendering.

### Release acceptance checklist

- [ ] Clean local install; runner visible and enabled in Plasma Search settings.
- [ ] App closed, runner not running: Alt+Space → `define serendipity` → actual source definition appears without Internet or GUI startup.
- [ ] Enter opens selected entry and corresponding sense; another lookup forwards to already-open app without duplicate windows (activation policy documented).
- [ ] Prefix suggestions work; plain unrelated searches return no dictionary rows; aliases and multiword terms work.
- [ ] Rapid edits produce no stale UI results, crashes or unbounded background work; runner replies remain correctly typed under overlap.
- [ ] Missing data is handled gracefully; no network requests, raw query logs or history writes from Match.
- [ ] Theme switches, font scaling, keyboard navigation, screen-reader labels and Wayland clipboard tested.
- [ ] Native metadata valid, license attribution complete, reproducible import documented, clean uninstall preserves user data.
- [ ] Performance targets measured with environment recorded; deviations documented rather than hiding them.

## 12. Implementation milestones for Codex

Do these in order, with executable acceptance checks at each stage. The maintainer has already scaffolded the RustRover workspace, so begin at Phase 0A below, not by regenerating the project. Do not build a polished GUI before proving the actual KDE search integration.

### Phase 0 execution order on the existing workspace

1. **0A — Inspect baseline:** verify root and member manifests, package/bin names, local dependencies, Git state, installed Rust/Cargo, compiler, Qt 6, KDE Frameworks 6, Plasma and session bus. Run initial `cargo check --workspace` and `cargo test --workspace` where possible; report baseline errors and missing prerequisites. Do not install system dependencies or modify global configuration without approval.
2. **0B — Runner-first proof:** add compatible zbus/runtime dependencies to `lexicon-runner`, implement the case-sensitive interface with one clearly labeled synthetic `define serendipity` result and empty unrelated queries. Add isolated D-Bus tests, verify signatures and stable result ID; register discovery metadata and activation template in `packaging/`. Provide a reversible local installer/uninstaller. Smoke-test direct calls, then live Alt+Space if the maintainer's Plasma session is available.
3. **0C — Native GUI proof:** add matching CXX-Qt dependencies/build script to `lexicon-app` and a minimal Kirigami window under `src/qml/`. Prove the existing RustRover desktop configuration builds and opens it; wire a minimal spike launch path from runner to app and test it when possible. Do not use a web UI or a C++ runner as a silent fallback.
4. **0D — Validate and hand off:** document verified dependency versions, terminal and IDE commands, local registration paths, uninstall, test results and manual checks still needed. Run formatting, tests and Clippy for available targets. If live Plasma is unavailable, provide the maintainer exact commands and keep the live gate explicitly pending; do not claim the proof is complete or silently proceed to full implementation.


| Phase | Deliverables | Gate |
|---|---|---|
| 0: Compatibility spike | Verify and extend existing Cargo workspace and RustRover targets, pin compatible toolchain, minimal zbus runner with hardcoded synthetic result and actual metadata/service, minimal CXX-Qt Kirigami app | D-Bus introspection and live Alt+Space result on Plasma; Qt window builds. If unavailable locally, document commands and mark live gate unverified. |
| 1: Engine | Models, normalized indexed queries, SQLite fixture, importer, source manifest and attribution | Fixture tests pass; full dataset import and integrity checks run where data available |
| 2: Real runner | Wire mapper, keyword parser, stable IDs, activation, open-entry argv launch, private bus integration tests | Correct typed results, empty unrelated queries, stable Run semantics, actual definitions in KRunner |
| 3: GUI | Search, entry view, controller/worker, favorites/history, keyboard navigation, clipboard, single-instance broker | UI responsive, entry selected from runner, history opt-in verified |
| 4: Ship | Install/uninstall, AppStream, icons, native package, CI, benchmarks, Wayland test matrix, documentation | Clean native install and end-to-end acceptance checklist |
| 5: Optional features | Richer datasets, bare-word mode, typo tolerance, pronunciation, translations, Flatpak | Explicit maintainer approval, feature-specific tests and license review |

At each phase run relevant `cargo fmt --all -- --check`, `cargo clippy` with applicable targets, `cargo test` and `cargo build --locked` after the lockfile is present. Use `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` in the full Qt environment; use package selection for headless core/runner jobs. Document exact test commands and results. No dummy result in production after the spike; fixture data remains explicitly labeled test-only. Avoid premature async abstractions or multiple storage engines. Review changes and update architecture decisions when evidence conflicts with this plan.

## 13. Risks and verification limits

- The existing workspace and saved run configurations are inferred from the maintainer's setup steps and screenshot, not a filesystem audit. Actual crate contents, Git state and installed dependencies must be checked by Codex.
- KDE/KF6 versions, CXX-Qt binding availability, metadata parsing, activation and Wayland focus must be tested against the maintainer's actual installation. Upstream API docs and source were reviewed, but this specification has not been compiled or executed; code snippets are contracts/sketches, not a working app.
- WordNet is not a full commercial dictionary. Missing examples/pronunciations and absence of etymology are source limitations; dataset and GPL code license are proposed defaults, not user-imposed choices.
- D-Bus is a local interface accessible to applications on the user's session bus. Treat every message as untrusted; enforce input/queue limits and restrict operations to validated lookup/launch. Do not expose sensitive history through the runner or application activation interface.
- No copy action inside KRunner in the first release; Wayland clipboard ownership must be tested before adding it. Clipboard copying inside the full app is required.
- No guarantee of global top ranking or custom rendering; those are controlled by KRunner. Bare-word mode deferred to avoid flooding general search.
- Distribution, final product name, code license, and multilingual roadmap are decisions to confirm with the maintainer. No user distro was specified; do not pretend a package command is universally applicable.

## 14. Primary technical references

Checked 2026-12-10. Prefer pinned upstream releases and installed versions to moving `latest` documentation while implementing.

1. KDE stable release archive, Plasma 6.8.4 (2026-12-01): https://download.kde.org/stable/plasma/6.8.4/
2. KDE KRunner metadata (DBus/DBus2, regex, syntax, discovery): https://develop.kde.org/docs/plasma/krunner/metadata/
3. KDE Rust + Kirigami tutorial: https://develop.kde.org/docs/getting-started/rust/rust-app/ and https://develop.kde.org/docs/getting-started/kirigami/setup-rust/
4. KDE runner interface XML example: https://github.com/KDE/plasma-browser-integration/blob/master/dbus/org.kde.krunner1.xml
5. KDE KRunner source (KF6 result mapping, actions, variants): https://codebrowser.dev/kde/krunner/src/dbusrunner.cpp.html and https://codebrowser.dev/kde/krunner/src/dbusutils_p.h.html
6. KDE QueryMatch API (category relevance): https://api.kde.org/krunner-querymatch.html
7. Open English WordNet downloads/licensing: https://en-word.net/downloads and https://github.com/globalwordnet/english-wordnet
8. CXX-Qt thread-safe Qt updates: https://docs.rs/cxx-qt/latest/cxx_qt/struct.CxxQtThread.html and https://kdab.github.io/cxx-qt/book/index.html
9. Flatpak conventions (KRunner plugins): https://docs.flatpak.org/en/latest/conventions.html
10. zbus documentation: https://docs.rs/zbus/latest/zbus/ and https://docs.rs/zbus_macros/latest/zbus_macros/attr.interface.html
11. KDE Plasma KRunner user documentation: https://docs.kde.org/stable_kf6/en/plasma-desktop/plasma-desktop/krunner.html
