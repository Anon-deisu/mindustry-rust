# Snapshot49a: unfinished Rust port, verified Windows checkpoint

Date: 2026-12-03. Exact frozen source: docs/snapshots/snapshot49a-src.json.

## Build and runtime evidence
- diagnostic49 base workspace check and desktop build pass. snapshot49a changes only game/rules.rs; its desktop build passes. There was no separate snapshot49a workspace check, and later moving-worktree changes are excluded.
- Exact installed Windows executable SHA256: 2107a4603ec7af79bdf53766c8b59887a9c566c52ddd1369e72733c5502a382e. Executables are local deliverables and are not committed.
- Real snapshot49a physical-input acceptance: official Maze load; original landing delay and Alpha spawn; Duo construction with copper165; SaveDialog overwrite; demolition to183; Reset to Menu with empty live world; load restores copper165 and Duo250HP; post-load demolition returns183 with core and Alpha intact. Exit0, no panic or UTF overflow.
- Base diagnostic49 separately verified Database open -> Copper details -> return -> close through actual UiTrace. Those UI sources are unchanged in49a. This is functional-route evidence, not screenshot-based visual acceptance.
- Saved version13 metadata retains all256 initialized team entries. Rules use7303 modified-UTF bytes after original prototype-default omission; nondefault derelict fields remain. The Java65535-byte limit was not raised and data was not truncated.
- Earlier snapshot44b inventory/combat and snapshot44a independent Windows process-performance evidence remain separately dated; they are not relabeled as49a runtime runs.

## Included integration
This checkpoint includes Cargo AI/building/transfer/config/render paths, canonical retained-building and sector restoration work, original synchronous NewGame/landing and shared timed prebuild tasks, actual item-transfer effects, DatabaseDialog, WaveGraph and icon-selection components, LogicFx registry/instruction, Voronoi, additional effects/consumers/interception weapon, and native UI initialization. Presence or compilation of these paths does not constitute complete per-file approval or broad gameplay acceptance. Save serialization now follows original TeamRule prototype omission.

## Explicit unfinished scope
Full gameplay/UI fidelity is NOT accepted. The narrow Maze save roundtrip does not prove arbitrary save/content compatibility. Visual fidelity remains uninspected. Current source associations:729 partial and142 unported Mindustry Java files, zero current per-file approvals; six snapshot05a approvals remain historical. Arc associations:94 partial and503 unported Java files. These are file associations, not feature-completion percentages.

Later live work is excluded: original Tile identity/collection migration, Construct original-reference/config callbacks beyond this snapshot, same-size tile replacement, native text/scroll fixes, and later interceptor callback-order correction. Remaining source identity, mod construction/startup, UI/text/scene transport, platform/mobile hosting, content and runtime gaps remain. FreeType is a pinned native C dependency, not a Rust rewrite. Existing older checkpoint documentation is historical, not current status.

## Reproduce
Use Cargo.lock and pinned upstream inputs in docs/upstream-lock.json. Stage original assets with python tools/port_inventory.py --stage-assets target/assets; it generates basepartnames/locales. Run cargo build -p mindustry-desktop --locked. Build dependencies must be available; recorded local builds used --offline --locked. Play-Mindustry.cmd is the local installed-artifact launcher. No executable, asset dump, private user-data directory or credentials are committed. Source hashes, build evidence and exact native traces are under docs/snapshots.
