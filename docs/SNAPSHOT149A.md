# Release build 160 (Rust port) - internal snapshot 149a

The displayed game version is **release build 160 (Rust port)**. `diagnostic149a` records internal source/build provenance. Fixed upstream is `19a0f40d44514f4802a8b79770456e7e32e34da0`; equivalence to the v160 tag has not been verified.

This delivery contains **1973 fixed source files**, with **18 additions**, **74 modifications** and **0 removals** from published136a. [Source manifest](snapshots/diagnostic149a-src.json), SHA256 `9313026477e047c53bcec00079e1c06ad26a29d0ba39e5961e7d52c5f576f279`. Later150 nullable Sound/lifecycle changes and151 mobile-controller work are excluded.

## Accepted observations and their versions

[Root delivery acceptance](snapshots/root-native149a-acceptance.json) authorizes this incremental delivery. The following observations retain their original runtime versions:

- 149a real desktop menu/world/planet/return/console normalized input chain and natural exit0
- 149a Sound native reference identity, registry roundtrip, Message click/Switch none defaults, assignment and restoration through real console
- 141b shared Loadout caret selection and canonical reopen132, retained source unchanged thereafter
- 148a real DesktopSurface startup and rendered world/planet return

- [149a runtime](snapshots/native149/runtime/acceptance.json): ordinary menu, saved-world, planet return and Console input; Sound native identity/registry/defaults, non-null assignments and canonical restoration; natural exit0. Audible output and nullable assignments were not exercised.
- [141b Loadout](snapshots/native141/loadout146/verified/acceptance.json): caret/selection editing produced132 and canonical reopen showed132. That source remains unchanged in149a. Campaign wrapper, clipboard and IME remain unverified.
- [148a DesktopSurface](snapshots/native148/surface/acceptance.json): actual startup and rendered world/planet return, natural exit0. Resize, detach/reattach and device hosts remain unverified.
- [138a Java160 chain](snapshots/root-java138a-acceptance.json): the historical targeted Rust-client/Java-server Duo construction and removal observation remains versioned138a evidence. It was not rerun on149a and does not establish complete protocol parity.

Recorded limits:

- Full original game and UI port remains incomplete
- No direct visual fidelity assertion: image output unavailable; retained OCR/pixel evidence scoped
- No audible UI-bus/spatial sound verification
- No real mobile hosts, GLES device, resize or surface reattachment runtime acceptance
- Previous140 screenshot overwrite recorded; historical images not reused as proof
- 149a excludes later nullable sound and lifecycle changes; no performance optimization

Direct visual approval remains **false**. OCR/pixel observations support only their recorded checks. [Historical capture contamination](snapshots/native141/basic/historical-capture-contamination.json) records the overwritten140 images; those images are not reused as proof. Whole-game parity and full multiplayer compatibility remain unfinished. Performance optimization starts after the complete port.

## Build, artifacts and licenses

[Workspace check](snapshots/check149a-evidence.json), [desktop build](snapshots/build149a-evidence.json) and [server build](snapshots/build149a-server-evidence.json) all completed with zero errors for this exact snapshot. [Handoff](snapshots/diagnostic149a-handoff.json) binds both binaries. Publication performs no additional game build or runtime test.

Root EXE SHA256 `8aed73b07139664ac16d9617b48d300795020e43b2b01e76917ee44954353aa0`; [installed record](snapshots/root-artifact-149a.json). Embedded-assets EXE SHA256 `6c76761a55c173e22983ee4b292c3d55a06f2c3bc527e11b2930f68da7e74853`; matching source ZIP SHA256 `dde0d8a07749a86410e7d57f4805f6656189e921f6ecc0c0cf3e97e0b96d0f0a`. [Bundle delivery](snapshots/bundled149a/delivery.json) and [manifest](snapshots/bundled149a/delivered-manifest.json) define the complete composition.

Existing vendored source, provenance, MIT/Unlicense texts, source lock and NOTICE remain included. The unchanged Boa GC dependency retains its [126c license review](snapshots/delivery126c/license-review/review.json). Publication uses an independent Git index, non-force update and complete remote path/mode/blob readback. Moving source files and user data receive zero writes from this publication.
