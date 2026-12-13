# Snapshot115p - accepted performance FPS and movable/resizable overlay

## Exact small source increment

Parent115c: `a9a30348e2ec6225ed8a61978eec14b7ed8920bf`.
The [fixed manifest](snapshots/diagnostic115p-src.json), SHA256 `9a715c9d4f6dfe5588563574e8ff44acb6c95f77b29754d5f7e377d3f9293add`, contains **1791 source/Cargo/vendor paths**, including1225 Rust files. Direct parent comparison gives **1 added,4 modified,0 removed,1786 unchanged**.

Added `crates/desktop/src/frame_rate.rs`; modified desktop `main.rs`, `native_ui_scene.rs`, `performance_overlay.rs` and `crates/mindustry/src/ui/dialogs/settings_menu_dialog.rs`. This is the requested performance-FPS, title-drag, wheel/+/- resize and persistent-geometry increment over115c, not a116+ integration. [Exact scope](snapshots/snapshot115p-source-scope.json).

The immutable workspace [check](snapshots/check115p-evidence.json) and desktop [build](snapshots/build115p-evidence.json) both passed with exit0/errors0. Game EXE SHA256: `d00f58593a9ab2406b045132e8ef97ae009c23126cff2223ca105e99ca767f98`.

## Actual native acceptance

The primary **260-frame** run, PID34016, naturally exited0 at2026-12-05T07:48:15Z-07:48:29Z. It used a fresh profile with no preseeded settings: Maze -> Escape Pause -> Settings -> Developer -> actual process-statistics checkbox -> plus -> minus -> title drag -> wheel+3 -> wheel-2.

- Five raw state traces remain Paused at identical simulation tick **36.46864222432487**. Actual FPS text changes **Sampling ->29.9 ->30.1** while the simulation is paused. The fixed code samples successful `swap_buffers` presentations using a monotonic500ms window; this measures presentation frequency, not simulation ticks or hardware scanout.
- Plus/minus changes header width **525 ->577 ->525px**. Title dragging moves the header **(+300,+200)px**. Wheel scaling changes width **525 ->682 ->576px**, with whole-panel text scaling observed.
- Actual saved settings contain enabled=true, x=0.37735849618911743, y=0.319642037153244 and scale=1.0999999046325684.

The separately authorized **40-frame** no-input reopen, PID45748, naturally exited0 at2026-12-05T07:49:54Z-07:50:00Z. It reused that actual profile without editing settings. Header geometry exactly restored to **left296/top203/width576/height67px**; actual settings.bin SHA256 remained `b773d35788bb18982c7956fcb5e3d9f36b41062aaee2a8049f15fd96ec58a7c5` before/after reopen.

Root personally viewed seven actual screenshots: FPS-a/FPS-b/button-plus/dragged/enlarged/reduced/reopen-final. [Acceptance](snapshots/native115p-performance-acceptance.json), [native report](snapshots/native115p-performance-result.md), [geometry readback](snapshots/native115p-performance-geometry.json) and [settings](snapshots/native115p-performance-settings.json) bind original commands, events, dates, raw state traces and all capture hashes. No touch or multi-monitor edge-case validation is included.

## Installed root and bundle

Root `Mindustry.exe` and [current-build.json](../current-build.json) now identify115p and the exact accepted game hash above; [root-artifact-115p.json](snapshots/root-artifact-115p.json) records the installation timestamp and evidence.

The delivered **Bundled115p** EXE is **73,588,224 bytes**, SHA256 `f52de33a62e40c7f0b212d512da2ccac4be18dabe776426a7c1c31f4a271308e`, containing the same accepted game. Direct final-EXE extraction verified all2923 payload entries,2881 assets and2874 official assets. Complete corresponding source contains all1791 fixed game paths plus bootstrap/packing/recovery sources and licenses:5,854,750-byte ZIP, SHA256 `b1f08c59b999c843d14a189ab0964d40eb7bd10d52180bd70609dd1fc7beaf7a`. [Delivery](snapshots/bundled115p/delivery.json), [delivered manifest](snapshots/bundled115p/delivered-manifest.json), [package integrity](snapshots/bundled115p/package-integrity.json).

**No new wrapper native run occurred.** The bundle reuses unchanged historical bootstrap behavior and unchanged assets, composes the independently accepted115p game, and verifies final embedded bytes. The115c bundle was installed after its source checkpoint; its [delivery record](snapshots/bundled115c/delivery.json) retains that chronology. Earlier reports describing root/bundle115c remain original-time observations, not current115p identity.

## Preserved scope and publication

115c build/save/reset/load, cached CopperWall and Planet/Research-return evidence retains115c dates.114c Campaign launch/first-sector/Universe evidence remains114c. Original113b Rules,113c spawnwave and115b startup-panic failures are unchanged. This performance-UI milestone does not assert new115p campaign/combat/save regression runs or whole-game completion. Inventory mappings remain source associations.

This Git milestone publishes fixed source, progress and small text evidence, not EXEs, ZIPs, screenshots, generated assets or user profiles. Full compiler stdout remains local. No Cargo, tests or native runs were repeated for publication.

An independent index constructs the exact single-parent tree. Publication is non-forced, followed by complete remote path/mode/blob readback and compare-and-swap local main. The default index and moving worktree are not staged or reset. Non-source parent blobs inherit unchanged except explicit progress/inventory/current-build/evidence updates.
