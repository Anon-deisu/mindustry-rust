# Snapshot115r - consecutive sprite batching and frame-cap deadlines

## Exact two-file increment

Parent115p: `1f99cecbebad61de169f58daab2f53af6963bef6`.
The [fixed manifest](snapshots/diagnostic115r-src.json), SHA256 `bbcc1744e4c06256a8a9d50c3ae032a92ac0a801fe90cb57d38cc67f3f2b9ca0`, contains **1791 source/Cargo/vendor paths**, including1225 Rust files. **Only desktop main.rs and renderer.rs change**;1789 paths remain byte-identical to115p, with no additions/deletions. [Exact scope](snapshots/snapshot115r-source-scope.json).

Consecutive equal-state sprite draws are batched while preserving draw order and non-sprite/composite/world barriers. Cap changes reset the real deadline and redraw respects it; caps1-240 use WaitUntil, while uncapped uses Poll. The115p performance overlay, successful-presentation FPS and runtime VSync remain. **115q diagnostic instrumentation and116+ batches are excluded.**

The immutable workspace [check](snapshots/check115r-evidence.json) and desktop [build](snapshots/build115r-evidence.json) passed with exit0/errors0. Game EXE SHA256: `b9e75957156ab0bd7b8aa5329397905054465a2d1c90c371f3be18e2c6e821b4`.

## Actual foreground native observations

One real visible, focused UI process, **PID24992**, ran from2026-12-05T08:16:42Z to08:20:28Z and naturally exited0. Real window activation, UI input, screenshots and exit are retained in the [run record](snapshots/native115r-visible-run.json) and [command stream](snapshots/native115r-visible-commands.jsonl). Root reviewed eight actual views covering the menu/settings observations and the final real world.

| Actual control | Observed presentation FPS |
| --- | ---: |
| Unlimited | 80.2 |
| Cap30 | 29.8 |
| Cap60 | 59.0 |
| Cap120 | 78.5 |
| VSync on | 30.0 |
| VSync off | 78.6 |

**Selecting120 did not achieve120FPS.** These are observations in this focused visible run, not a speedup ratio versus older unfocused diagnostic runs. The FPS overlay measures successful presentation frequency. No exact hardware-scanout rate or native draw-call count is asserted.

The same process reached an actual **Wasteland** world with visible Core, terrain and HUD, accepted by root. It was **not Maze**. The early maze-search/maze-world captures were menu captures and are excluded from world-PASS evidence. A later maze-world-confirmed filename showed Wasteland, not Maze; the accepted world image below supplies the explicit correct identity. The actual world image is `native115r-visible-world-observed-wasteland.png`; original capture hashes and explanations remain in the [final acceptance](snapshots/native115r-visible-acceptance.json) and [result](snapshots/native115r-visible-result.md).

## Actual installed artifacts

Root `Mindustry.exe` and [current-build.json](../current-build.json) now identify the accepted115r game above. [root-artifact-115r.json](snapshots/root-artifact-115r.json) retains actual installation time and final native evidence.

Delivered **Bundled115r** is **73591296 bytes**, SHA256 `943070bab69fae2eed6640322b596ad114b5196e8124e7c7a430bf45c50d4a7f`, containing the same game. Final-EXE payload verification covers2923 entries,2881 assets and2874 official assets. Its full corresponding-source ZIP contains1791 game paths plus bootstrap/packaging/recovery sources and licenses: **5855544 bytes**, SHA256 `1994e4ee73b483a936880f9d737d1f230c1527a26526f059e1669908e1d23265`. [Delivery](snapshots/bundled115r/delivery.json), [delivered manifest](snapshots/bundled115r/delivered-manifest.json), [composition verification](snapshots/bundled115r/composition-verification.json).

**No new wrapper native run occurred.** The unchanged historical bootstrap and unchanged assets are composed with the independently accepted115r game; final embedded bytes were verified. Prior reports identifying root/bundle115p retain their own timestamps.

## Preserved scope and publication

115p paused-FPS/drag/resize/persistence observations,115c build/save/cache/Planet observations and114c Campaign observations remain their original versions and dates.113b Rules,113c spawnwave and115b startup-panic failures remain unchanged. This frame-pacing milestone adds no fresh save-roundtrip, complete campaign or full-game approval. Inventory mappings are source associations, not whole-file functional-completion percentages.

Git contains fixed source, current progress and small text evidence, not executable binaries, ZIPs, screenshots, generated assets or user profiles. Full compiler stdout remains local. No Cargo, tests or native runs were repeated for publication.

An independent index builds the exact single-parent tree. Publication is non-forced, followed by complete remote path/mode/blob readback and compare-and-swap local main. The default index and moving worktree are not staged or reset; non-source parent blobs inherit unchanged except explicit progress/inventory/current-build/evidence updates.
