# Snapshot52: unfinished Rust port, verified Windows checkpoint

Date: 2026-12-03. Exact immutable source: [diagnostic52 source manifest](snapshots/diagnostic52-src.json).

## Build and actual runtime
- Frozen workspace check and desktop build both pass (offline, locked); source manifest SHA256 a7e2ab9908404628bc0e3a1d964efec8bd3af120c599ebeb35e268ffb4c8b94b.
- Installed local executable SHA256: 87dcba725cee9313dd7cbe90eb0bc2a95bcaf3db0434446235940f1d9116374f. Executables are not committed.
- Real native physical-input Maze regression passes: landing and player spawn, Duo build with copper165, save, demolition183, reset to Menu with empty units/buildings/inventory, load restores Duo250HP and copper165, post-load demolition183 with core and Alpha150HP intact. This validates the specified flow, not arbitrary saves or all Tile/GC cases.
- Real Database route/search passes: open Copper details, return, focus the search field, input localized Sand through the actual text/IME commit path, click the same first position to open Sand details, return and close. Actual UiTrace reports the different content. Earlier Lead search did not open locked content and is not presented as passing search evidence.
- Saved version13 metadata retains all256 initialized team entries, rules7303 modified-UTF bytes and save-0-autosave=false. Original Java UTF limit is unchanged.
- Full text editing/clipboard/IME preedit, native visual fidelity, multiplayer and complete gameplay remain unaccepted. Screenshots exist locally but were not visually inspected. Earlier process-performance and combat evidence remains separately dated, not relabeled as52 runtime testing.

## Included implementation
Compared with49a: original TileRef/BuildingRef ownership, shared emptyTile bindings, source TilePreChange/Change references, joint retained Tile/Building/Unit/shared-container graph collection, Construct previous-object references and synchronous configured/overwrote calls, same-size map tile replacement, interceptor callback damage-read ordering, common native TextField transport and original wheel/scroll gates. Compilation and the narrow runs do not approve every implementation claim.

## Explicit remaining boundaries
Building.proximity still uses coordinate-valued neighbors and retained-sector final proximity is not fully reference-aware. Retired-tile mutation still crosses existing live-ID subclass/removal paths. Other floor/overlay/fire/puddle/logic reference models are not all strong identities. Arbitrary Rc-only logic-container cycles and other pooled families are outside the joint body collector scope. All joint-GC edge/reentrancy/lifetime cases require their own relevant acceptance. General scene focus/geometry, manual String widgets, IME candidate positioning, mobile hosts, mod startup/native scripting/JVM/class construction, asset repacking and many content/runtime paths remain unfinished.

Two final own-Tile caller changes made after this source freeze (changeTeam indexer/path inputs and core lifecycle same-Tile operations) and later mod startup/proximity work are excluded. Source association counts: Mindustry 729 partial / 142 unported; Arc 94 partial / 503 unported. Zero current file approvals; six snapshot05a reviews remain historical. These counts are not gameplay completion percentages. FreeType remains a pinned native C dependency.

## Reproduce
Use Cargo.lock and pinned upstream inputs in docs/upstream-lock.json. Stage official assets with python tools/port_inventory.py --stage-assets target/assets (includes generated basepartnames/locales). Run cargo build -p mindustry-desktop --locked; recorded local builds used --offline --locked with dependencies available. Play-Mindustry.cmd starts the separately installed local executable. No executable, asset dump, user data or credentials are included. Raw historical run records preserve original absolute command paths; candidate source and verification links are repository-relative.
