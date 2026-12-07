# Mindustry Rust port — development source 140b

**This wip/source-140b branch is a source-progress checkpoint, not a new game release.** The full original game and UI port remains in progress. The latest accepted executable delivery remains **136a**, displaying **release build 160 (Rust port)**.

This branch contains fixed **140b** source: 1959 source/Cargo files. Workspace check and desktop/server builds completed with exit code 0. Compilation does not establish full gameplay, visual fidelity or complete multiplayer compatibility. See [current scope and remaining acceptance](docs/CURRENT_PROGRESS.md).

## Included source progress

- 137: original editor tool-mode popup behavior and shared Load/Save text editing.
- 138: held-building range indicators, game Bloom and construction-beam rendering passes, and Java v160 BeginPlace/BeginBreak receivers.
- 139: payload loader/unloader progress bars, objective-canvas clipboard feedback, logic inspection layout and playtest processor access, and configured Research/PlanetMap shortcuts.
- 140b: CustomRules TextFields and their three native UI consumers, plus one compiler borrow correction.

The 141/142 mobile input, GLES and shared-client packages are **not included**.

## Build and assets

Use the checked-in workspace and lockfile. Desktop package: mindustry-desktop. Headless package: mindustry-server. Asset staging remains separate; follow [asset staging](docs/ASSETS.md). Executables, generated assets, build caches and local user profiles are not delivered by this WIP source update.

Build commands:

    cargo check --workspace --locked
    cargo build -p mindustry-desktop --locked
    cargo build -p mindustry-server --locked

Verified local builds used --offline with an existing dependency cache; a fresh machine must first obtain those locked dependencies. Keep the included vendor/boa_gc-0.20.0 and native FreeType workspace patches.

## Original source and licensing

Fixed Mindustry revision: 19a0f40d44514f4802a8b79770456e7e32e34da0. Arc: 7445105cd2683daf5b9ac7033ebb07265d3e814d. Displaying build 160 does **not** mean this source is identical to the v160 tag. Preserve [LICENSE](LICENSE), [NOTICE](NOTICE) and existing upstream/dependency license files.

Historical evidence remains versioned: [136a delivery](docs/SNAPSHOT136A.md), [source inventory](docs/PORT_STATUS.md), and [earlier functional matrix](docs/FEATURE_MATRIX.md). Their statistics and accepted scopes are not relabelled as 140b results.

General performance optimization begins only after the complete port is confirmed, with original UI, gameplay and server synchronization semantics preserved.
