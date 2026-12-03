# Snapshot71: unfinished Rust port, verified Windows checkpoint

Date: 2026-12-03. Exact frozen source: [diagnostic71 manifest](snapshots/diagnostic71-src.json). Parent: snapshot64.

## Current build and actual runtime
- Frozen workspace check and desktop build pass with offline, locked dependencies. Manifest SHA256: 27c6a7c7019550b3b43efa74fd6f7dc83d16c2f3fe09a9b70b5a66d03639cc7e.
- Installed local executable SHA256: e7091c9a3f6e94f47ac981a15852c1ed8ab31f2a1bc25b5976532386274af26f. Binary is not committed.
- Real diagnostic71 no-mod Maze regression passes: landing/player spawn, Duo114,84 team1 HP250/copper165, save, demolition183, reset to Menu with empty units/buildings/inventory, load restores165/Duo250HP, post-load demolition183 with core/Alpha intact. Actual InputTrace/UiTrace and version13 file metadata establish the route, not merely exit0.
- Native save metadata retains all256 initialized team entries, rules7303 modified-UTF bytes and save-0-autosave=false.

## Separately dated snapshot64a evidence
These runs used the earlier snapshot64a executable and are NOT relabeled as snapshot71 execution. Its exact source manifest and reports are included under docs/snapshots.
- Live mod atlas observation reads the actual published CPU crop and resident texture/page association for port64-fixture-prism-token. All421 opaque RGBA pixels and all1024 alpha values match the source32x32 sprite;238 transparent RGB differences result from atlas bleed. This is published CPU data, NOT GPU framebuffer readback or visual approval.
- MapLocales add/apply/editor-save produced a real200x200 map with actual locale zh and localized initial-text prefixes plus typed suffixes. The source uses initial text, not placeholders; the evidence does not claim a bare-key result.
- WaveInfo clear/add/commit/save produced a real200x200 map whose rules.spawns is exactly one dagger group.
- MapLoad catalog selection/import/rename/save produced a real256x256 Maze-derived map with original core, author Anuke and renamed metadata.
- Earlier snapshot64 supported Item mod discovery/Chinese bundle/search/details and earlier performance/combat evidence remain separately dated. No full mod compatibility or snapshot71 reexecution of them is implied.

## Included source and unfinished scope
This checkpoint includes RepairTower, BeamNode, VariableReactor, ItemSource/ItemVoid and LiquidSource/LiquidVoid actual modules/dispatch, plus the live atlas observational inspection path. Compilation and the Maze regression do not approve healing, beam power, reactor instability, sandbox production/transport/void, carried-block behavior or all selector/bar/render paths individually. Source-shared identity/reentrant collections, arbitrary native mod classes/Java/Rhino bindings, complete UI/IME/platform hosting and full gameplay remain unfinished.

Current source associations: Mindustry743 partial /128 unported; Arc94 partial /503 unported. Zero current per-file approvals; six snapshot05a reviews remain historical. These counts are not feature completion. FreeType is pinned native C, not a Rust rewrite. Later live shared flow-panel changes are excluded by the immutable source manifest. Original framebuffer/UI visual fidelity remains unaccepted.

## Reproduce
Use Cargo.lock and pinned upstream inputs in docs/upstream-lock.json. Stage official assets with python tools/port_inventory.py --stage-assets target/assets, including generated basepartnames/locales, then cargo build -p mindustry-desktop --locked. Recorded local builds used --offline --locked with dependencies available. Play-Mindustry.cmd starts the separately installed local executable. No executable, runtime profile, asset dump or credentials are committed. Raw historical run commands retain original absolute paths; source and verification links use repository-relative locations.
