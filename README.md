# Mindustry Rust port — development source 141b

**This wip/source-141b branch is a source-progress checkpoint, not a new game release.** The full original game and UI port remains in progress. The latest accepted executable delivery remains **136a**, displaying **release build 160 (Rust port)**.

This branch contains fixed **141b** source: 1968 source/Cargo files. Workspace check and desktop/server builds completed with exit code 0. Compilation does not establish full gameplay, visual fidelity or complete multiplayer compatibility.

## Included source progress

- 137–140b: editor, text editing, range/effect routes, Java v160 construction, payload/logic/campaign and CustomRules improvements.
- 141b: callable desktop client library boundary, GLES shader dialect/precision paths, MobileInput core and shared payload/command APIs, Loadout TextFields, and WeaponArray correction.

Native Android/iOS hosts, complete shared runtime lifecycle, actual GLES device execution and full game parity remain incomplete.

Executables, generated assets, build caches and local user profiles are not delivered by this WIP source update.

General performance optimization begins only after the complete port is confirmed, with original UI, gameplay and server synchronization semantics preserved.
