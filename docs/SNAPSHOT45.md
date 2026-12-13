# Snapshot45: unfinished Rust port, runnable Windows checkpoint

Frozen workspace check and desktop build pass. Native snapshot45 input verification passes: official Maze load, Alpha spawn, Duo construction and demolition, copper 200 -> 165 -> 183. Matching executable SHA256: 5a1d4e0f9dde67e45081671a97500e21c0fb9cc00368c68a06a4802f36800a40.

Snapshot44b separately passed real core withdrawal, turret deposit/ammo conversion and Duo combat killing a Dagger. That evidence is not relabeled as a snapshot45 combat run. Process statistics use independent Windows OS sampling under Settings / Developer. Shutdown and persisted toggling were verified on the unchanged earlier implementation. Native visual fidelity and the complete game/UI are NOT accepted.

Includes minimap/startup, detached-builder construction, generated asset indexes, damage/editor error propagation. Later live changes (new effects, consumers, DatabaseDialog, Cargo, retained ownership and callback-time announcement text) are excluded.

Inventory associations are not feature completion. Zero current per-file approvals; six snapshot05a approvals remain historical. WIP43 and snapshot05a documents are dated records, not current status. FreeType is vendored C. Mobile hosts and many game/content/UI paths remain incomplete.

## Reproduce
Use Cargo.lock and pinned references in docs/upstream-lock.json. Stage official assets with python tools/port_inventory.py --stage-assets target/assets; this generates basepartnames/locales. Run cargo build -p mindustry-desktop --locked. Build dependencies must be available; recorded local builds used --offline --locked. Play-Mindustry.cmd is the local installed-artifact launcher. Executables and asset dumps are not committed. Exact source and runtime evidence are under docs/snapshots.
