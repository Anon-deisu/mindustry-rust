# Mindustry Rust port — development source 148a

This `wip/source-148a` branch records source progress. The complete original game and UI port remains in progress. The latest accepted executable delivery remains **136a**, displaying **release build 160 (Rust port)**; this source update leaves formal `main` and installed artifacts unchanged.

The immutable **148a** snapshot contains 1971 source/Cargo files. Workspace check and desktop/server builds completed with exit code 0. Its targeted desktop run completed menu → world Playing → Planet Map Paused → world Playing and exited naturally after 350 frames. The run establishes that desktop Surface path and those transitions; full gameplay, original visual fidelity and multiplayer parity remain unfinished. See [current scope and remaining work](docs/CURRENT_PROGRESS.md).

## Included source progress

- 141b: callable desktop client library, GLES shader dialect and precision paths, MobileInput core/shared command APIs, Loadout TextFields, and WeaponArray correction.
- 146a: explicit host framebuffer targets, GLES atlas readback, and canonical `configureSound` data/defaults.
- 147a: desktop/mobile configuration-sound commands and spatial native playback on the explicit UI bus; audible playback remains unverified.
- 148a: actual `DesktopSurface`, retained `ClientRuntime` loading future, real HWND provider, desktop events and Surface consumers.

Complete host input/frame extraction, ControlLifecycle background pause wiring, concrete Android/iOS hosts and target dependency partition are still required. Later 149 development packages are outside this snapshot.

## Build and assets

Use the checked-in workspace and lockfile. Follow [asset staging](docs/ASSETS.md); assets remain separate from this source branch. Executables, generated assets, build caches and local profiles are outside the WIP source update.

```text
cargo check --workspace --locked
cargo build -p mindustry-desktop --locked
cargo build -p mindustry-server --locked
```

Recorded local builds used `--offline` with an existing dependency cache. A fresh machine first needs the locked dependencies. Keep `vendor/boa_gc-0.20.0` and the native FreeType workspace patches.

## Original source and licensing

Fixed Mindustry revision: `19a0f40d44514f4802a8b79770456e7e32e34da0`. Arc: `7445105cd2683daf5b9ac7033ebb07265d3e814d`. Displaying build 160 does not mean the source equals the v160 tag. Preserve [LICENSE](LICENSE), [NOTICE](NOTICE), and upstream/dependency license files. Historical [source inventory](docs/PORT_STATUS.md) and [functional matrix](docs/FEATURE_MATRIX.md) retain their original snapshot scope.

General performance optimization starts only after complete-port parity is confirmed, preserving original UI, gameplay and server synchronization semantics.
