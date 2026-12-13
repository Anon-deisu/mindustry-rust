# Snapshot 117e

The fixed source contains **1856 paths**: **65 added and 413 modified** relative to published 115u, with no source removals. [Exact manifest](snapshots/diagnostic117e-src.json), SHA256 `3b0471bac877fa490286a75aea76a39d0efba1ec64eca60170e2c3e88e6251d2`. Workspace check, desktop build and server build completed with zero errors. No new test suite or repeated native run was used for this delivery.

The integrated source includes the completed 116/117 type and object-reference layers, tutorial hints and effect composites, TankComp, plan-configuration controls, ScrollPane, builder runtime, gameplay/UI connections, phase performance counters, ambient audio and underwater rendering. It retains the Join and wheel fixes and original conveyor item size, and adds the known RegionPart heat-origin correction. In-progress wave120/122 private layers are not included. This source inventory is not a complete-game completion percentage.

## Actual runtime acceptance

[Root acceptance](snapshots/root-native117e-acceptance.json) independently reviewed the existing [760-frame native run](snapshots/native117e-delivery/run.json), PID 40816, natural exit 0. The real menu route loaded official Maze in sandbox, built ItemSource (114,84) and Conveyor (115,84), and configured copper; actual building traces at frames 525 and 740 contained three copper items. Framebuffer captures showed the items, the full minimap, wheel-up terrain enlargement and return to the world. Enabling the actual developer setting displayed the original phase counters; settings readback persisted `showperformance=true`. Original user settings were unchanged.

The save readback contains only the initial core autosave, so source/conveyor save-load persistence was not established by this run. General turret fidelity remains open; conveyor pixel-size measurement is separate. Join and graphics-wheel runtime evidence retain their original 115t/115u versions. This is an incremental playable build.

## Subsequent core-inventory evidence

The [retrospective core-panel supplement](snapshots/user-core-anchor/accept122/acceptance.md) was recorded after the original 117e acceptance and artifact metadata, whose pending wording is preserved. Two existing **115t** real player-movement sequences contain six dynamic captures; measured core and inventory-panel translations match in every capture, with **(0,0) pixel relative displacement**. The final-camera projection repair is retained in 117e by source inspection. This supplement is not a new 117e native run and does not cover unrecorded zoom, shake or pixelator configurations. [Measurement](snapshots/user-core-anchor/accept122/existing-frame-measurement.json), [manifest](snapshots/user-core-anchor/accept122/manifest.json).

## Delivered artifacts

Root `Mindustry.exe` SHA256 `bcccec9ffa7df5751bc7d962f600cd5832dc8e147e2f5e424ee6964865ed0bcb`; [installation record](snapshots/root-artifact-117e.json). Embedded-asset EXE SHA256 `d5ed5d5077bd3fa76f1406b3ad6114f9c19c0c225993ca38a65bde399214ec82`; source ZIP SHA256 `f41370a952a49e879ab82ebf34a4bd2fec866b16c072ae9a2d784d058b8e6d45`. [Bundle delivery](snapshots/bundled117e/delivery.json) and [manifest](snapshots/bundled117e/delivered-manifest.json). The accepted child game is embedded with the existing asset/bootstrap composition; no new wrapper native run is claimed.

Publication carries source and textual records. It uses an independent index and a non-force remote update, with exact path/mode/blob readback. Historical records retain their original dates and scopes.
