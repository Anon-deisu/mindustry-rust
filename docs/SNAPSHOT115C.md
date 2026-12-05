# Snapshot115c - fixed source, cached building and Planet navigation milestone

## Exact source and integration

Parent: published114c `f385ab7de5b2ea658ead3514c445ca0927fb423b`.
The [fixed manifest](snapshots/diagnostic115c-src.json), SHA256 `44d2badee7c4713972e0e227db4dfb547891a2c25f358e0485b914a7b1d373b9`, contains **1790 source/Cargo/vendor paths**, including **1224 Rust files**. Direct Git-blob comparison against114c gives **10 added, 64 modified, 0 removed, 1716 unchanged**. [Exact path scope](snapshots/snapshot115c-source-scope.json).

This includes wave115's nine implementation lanes: editor, planet graphics, world renderer, logic, unit chassis, network, world cache, logistics drawing and defense drawing. [Original integration report](snapshots/wave115-merge-result.md). Later fixed compile-lifetime/type corrections and the115c save-runtime render-resource scope correction are included. The115c-only correction short-reborrows the real DataAssetRuntime map resources for ResetEvent while retaining synchronous event order and the headless path. Moving live source and complete116/117/118 batches are excluded.

The immutable workspace [check](snapshots/check115c-evidence.json) and desktop [build](snapshots/build115c-evidence.json) both passed with exit0/errors0. The built and installed game EXE SHA256 is `e9bc5f00acb81b476475da9bc76613f779319fc5353b1422ce5bc767e2c5ef7b`.

## Two actual native scopes

1. **Original baseline plus cached CopperWall**, PID51552,1100frames, natural exit0, 2026-12-05T07:15:33Z-07:16:14Z. Original0-840 input actions were unchanged: build/save copper165+Duo250HP/core1100HP -> demolition183 -> empty reset -> load165+Duo250 -> post-load demolition183. The appended real CopperWall placement/removal at tile114,84 produced320HP and copper **183 -> 177 -> 180**. Root viewed the wall and final scene: wall present then absent, terrain restored, with no visible wall/shadow residue. Source Wall.init sets draw_cached=true/draw_dynamic=false. Actual saves/backups decoded as MSAVv13. [Acceptance](snapshots/native115c-cache-acceptance.json), [save metadata](snapshots/native115c-cache-metadata.json).
2. **Planet/Research and return**, PID35068,160frames, natural exit0, 2026-12-05T07:17:08Z-07:17:17Z. Actual Campaign choice, GroundZero selection, Research and Escape return were captured. Root viewed selected/research/final. **No Launch occurred.** This observes ordinary Planet GPU output and navigation; it does not exercise custom GPU listeners or asynchronous mesh-completion ordering. [Acceptance](snapshots/native115c-planet-acceptance.json), [profile state](snapshots/native115c-planet-profile-state.json).

[Combined acceptance](snapshots/native115c-combined-acceptance.json) and [native result](snapshots/native115c-result.md) retain original dates, raw traces, commands, input events and screenshot hashes. These runs establish the stated scenarios. Screenshot appearance does not count perfectly overlaid identical draw calls; other cached subtypes/chassis, every new feature, full gameplay and exact complete original UI remain work in progress. Inventory mappings are source associations, not whole-file functional-completion percentages.

## Original failures and historical Campaign evidence

[115b's original failure](snapshots/native115b-result.md) remains a failure: PID53412, natural exit101 before the first frame, `Option::unwrap()` at simulation_events.rs:321 while creating TileRenderContext without the minimap resource. No screenshots, traces or saves were reached. Its original manifest, acceptance, run, events and logs are preserved unchanged. Only save_runtime.rs changes between failed115b and successful115c; the115c startup correction supplies the actual resource scope rather than skipping the event.

The earlier113b Rules and113c spawnwave failures remain unchanged in history. The separately dated114c Campaign launch/first-sector/Universe progression evidence remains [114c evidence](SNAPSHOT114C.md), not a115c Campaign run. No115c full campaign/tutorial pass is claimed.

## Installed versions and publication

Root `Mindustry.exe` and [current-build.json](../current-build.json) now identify the accepted115c game; the exact installation timestamp and hashes are in [root-artifact-115c.json](snapshots/root-artifact-115c.json).

**dist/Mindustry-Bundled.exe remains the separately accepted Bundled114c**, SHA256 `78d107358a5ac17fec080d759b4673d59edbafd9d0ed07c2d659a1e53347949e`; its embedded game is114c `f91bc40dbf4258542c7ecaca2ac7d589ed06273c617b6a6571f2cf741d06fda8`, not115c. Its [delivery record](snapshots/bundled114c/delivery.json) and corresponding-source ZIP retain114c identity. A later package update is independent of this source publication.

This Git milestone publishes fixed source, current progress and small text evidence. No executables, source ZIPs, generated assets, screenshots or user profiles are uploaded. Full compiler stdout remains local; original command, exit/error and build records are retained. No new Cargo, tests or native runs were performed for publication.

Non-source parent blobs inherit unchanged except explicit progress/inventory/current-build/evidence updates. An independent Git index constructs the exact tree; one single-parent commit is published non-forcibly, all remote paths/modes/blobs are read back, then local main is compare-and-swapped. The moving worktree and default index are not staged or reset.
