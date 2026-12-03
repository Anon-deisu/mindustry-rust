# Snapshot64: unfinished Rust port, verified Windows checkpoint

Date: 2026-12-03. Exact frozen source: [diagnostic64 manifest](snapshots/diagnostic64-src.json). Parent checkpoint: snapshot52.

## Build and actual runtime
- Frozen workspace check and desktop build pass with offline, locked dependencies. Source manifest SHA256: 49cbde510942bd791ac3f17949aeec1390b481853552c206473c822927bb3e0f.
- Installed local EXE SHA256: 5af519aca30dc594332b9e2c31143dcc7d6f1362b8c1d915ea9c49efc7f7f219. The binary is maintained locally and is not committed.
- Real no-mod Maze run passes: landing/player spawn, Duo construction with copper165, save, demolition183, reset to Menu with empty live world, load restores copper165 and Duo250HP, post-load demolition183 with core and Alpha150HP intact. Exit0; actual InputTrace/UiTrace states, not just labels, establish the route.
- Real supported Item data mod run passes discovery, declaration, Chinese bundle merge, Database localized search, original mod-content details, return and close. The canonical content name observed is port64-fixture-prism-token. The five ordinary fixture input hashes are recorded; the isolated profile is not packaged.
- Mod sprite pixels/GL atlas fidelity were NOT visually accepted. No claim of Java/Rhino/native game API compatibility, arbitrary Block/Unit mod constructors, every editor window, multiplayer or full gameplay/UI acceptance follows from these two runs.
- Earlier process-performance and combat acceptance remains separately dated, not relabeled as snapshot64 runtime evidence.

## Included integration
The frozen source contains original-reference proximity and power membership updates, related collector edges, actual construction finish callbacks/events/RPC bridges, canonical liquid transport and generator paths, Mod startup/FileTree/audio/content phases and mod atlas publication code, weapon subtype parsing, additional consumer statistics, and WaveInfo/MapLocales/Effects/MapLoad editor UI paths. Presence or successful compilation of these modules is not complete per-file or visual acceptance.

## Explicit unfinished scope
Source association counts: Mindustry737 partial /134 unported; Arc94 partial /503 unported. Zero current file approvals; six historical snapshot05a reviews remain. These are source associations, not feature-completion percentages.

Full original gameplay and frontend fidelity remain unfinished. Residual scopes include source-shared scratch/reentrant collections, broader original-object lifetime cases, production/content definition state, all GUI/IME/mobile host behavior, Java/Rhino game bindings, missing typed mod constructors, full mod reload and original callback/asset behavior. Powered-payload save-read graph ownership changes are present in this frozen source; their specific powered-payload runtime behavior is not covered by the simple Maze run. Live edits after diagnostic64 freeze are excluded. FreeType remains pinned native C, not a Rust rewrite.

## Reproduce and evidence
Use Cargo.lock and pinned references in docs/upstream-lock.json. Stage official assets with python tools/port_inventory.py --stage-assets target/assets; generated basepartnames/locales are included by that step. Run cargo build -p mindustry-desktop --locked. Recorded builds used --offline --locked with dependencies already available. Play-Mindustry.cmd starts the separately installed local EXE.

Build records, source manifest, exact native commands/input/traces, metadata readback and fixture hash manifest are under docs/snapshots. Historical raw records preserve their original absolute paths. current-build.json uses repository-relative evidence links. No binary, asset dump, runtime user profile or credentials are committed.
