# Snapshot81c: unfinished Rust port, verified Windows checkpoint

Date: 2026-12-03. Exact frozen source: [snapshot81c manifest](snapshots/snapshot81c-src.json). Parent checkpoint: snapshot71.

## Build and actual runtime
- Base diagnostic81 workspace check passed. Snapshot81c is that base plus the two canonical production drawer/icon fixes and one read-only liquid-flow trace addition; its desktop build passed. No separate snapshot81c workspace check is claimed.
- Installed executable SHA256: dcdc6f0e971f7bff1eee9aeb8b33b1e776954984d54cb62f19178d0e8634438b. The binary remains a local deliverable, not a committed artifact.
- Actual snapshot81c Maze physical-input run passes construction/save165/demolition183/reset to empty world/load restores Duo250HP and165/post-load demolition183. Original core and Alpha remain present after load and post-load demolition; process exit0 and real state traces establish the route.
- Actual snapshot81c Liquid-category/source/conduit/void route passes without the old palette panic. Source selects Water, the original Void reports has-flow=true and approximately620 sampled units/second while retaining no inventory. Source clear and subsequent drainage are observed. This is the game's sampled flow value, not an independently benchmarked exact universal throughput.
- Snapshot77a separately passed physical ItemSource -> Conveyor -> ItemVoid with actual copper flow5.5items/second. Its first north-facing belt attempt was a script-orientation failure and was not counted as gameplay success. These records are separately dated, not relabeled81c.
- Base snapshot81 separately passed a genuine Router mod's Chinese Database/details route, actual published atlas crop and physical build at114,84 with declared health123. Its speed9/subtype timing and no-type/explicit-type replacement cases were not runtime-verified. The initial Item-style click coordinate did not open Block details; only the corrected source-derived route is accepted.
- Earlier81a source/conduit/no-outlet versus added-Void observation established drainage;81c adds actual flow observation. All these process records are preserved with their original source/EXE hashes.

Current run report: [actual native acceptance](snapshots/native81c-result.md), [hashed trace acceptance](snapshots/native81c-acceptance.json), [liquid flow semantics](snapshots/native81c-liquid-flow-source.md). Independent source verification: [source audit](snapshots/snapshot81c-source-audit.json).

## Included implementation
This frozen checkpoint includes the shared original item/liquid flow sampling and native hover panel, selection overlays, real wheel/physical-key inspection transport, PowerSource/PowerVoid, first canonical declarative Block constructors (Block,Router,Junction,Sorter,OverflowGate), source-ordered Block initialization, actual mod Block icon pipeline, and power-graph pickup lifetime correction. Production drawer loading now mutates the same canonical World.blocks object instead of writing an old embedded Block copy over loaded icons; live/carried/plan draw contexts read that canonical object.

The Liquid palette fix was validated at its actual failed entry. Full production embedded-base identity is not declared solved. Source association counts: Mindustry747 partial/124 unported; Arc94 partial/503 unported. Zero current file approvals; six snapshot05a reviews remain historical. File associations are not gameplay-completion percentages.

## Explicit unfinished scope
Full original gameplay/UI fidelity remains unfinished. Newly compiled block classes are not each gameplay-approved. Native images were not visibly inspected; published CPU atlas crop/resident-texture associations do not prove final GPU framebuffer or pixel-perfect layout. Arbitrary Java/Rhino/native script binding, full ClassMap and reflected fields, mutable content identity, active-editor patch unapply, broader graph/reentrant cases, complete scene/layout/focus/mobile behavior and additional content families remain outstanding. Later live Conveyor/Liquid mod-family expansion and DataPatcher lifecycle changes are excluded from this exact source tree. Native FreeType remains pinned C, not a Rust rewrite.

## Reproduce
Use Cargo.lock and pinned upstream inputs in docs/upstream-lock.json. Stage official assets with python tools/port_inventory.py --stage-assets target/assets, including generated basepartnames/locales. Build with cargo build -p mindustry-desktop --locked. Recorded local builds used offline locked dependencies already available. Play-Mindustry.cmd launches the separately installed local binary. No executable, generated assets, runtime user profiles or credentials are committed. Exact source, build and raw native evidence is under docs/snapshots; raw command records retain their actual historical absolute paths. Current-build evidence links are repository-relative.
