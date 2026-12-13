# Snapshot114c - fixed source and accepted runtime milestone

## Exact source

Parent: published source-only114b `fb26df11064fb54dd5f09937d897a77f15aa017e`.
The [fixed source manifest](snapshots/diagnostic114c-src.json), SHA256 `3150a7eb0f214615e4868ac848f9d42e9d6bdc8807c94910611b1e01027ecea5`, contains **1780 source/Cargo/vendor paths**, including **1214 Rust files**. Relative to114b: **5 added, 36 modified, 0 removed**.

This tree adds the actual **SpawnWave, SetRule and Cutscene** instruction/provider paths and the required darkness GPU, callback and service-order connections. It retains the integrated114b baseline. The [source scope](snapshots/snapshot114c-source-scope.md) and [merge record](snapshots/integration114c-result.json) identify seven exact correction layers, 64 file-layer applications, 41 changed paths and zero unresolved merges. Moving live source and complete115/116/117 batches are excluded.

## Recorded check, build and native results

The fixed workspace check and desktop build both passed with exit0/errors0: [check](snapshots/check114c-evidence.json), [build](snapshots/build114c-evidence.json). The game EXE SHA256 is `f91bc40dbf4258542c7ecaca2ac7d589ed06273c617b6a6571f2cf741d06fda8`.

Two separately dated actual runs passed on that exact EXE; their original commands, input events, raw runtime logs and acceptance records are retained:

- **Campaign entry**, PID51572, 580 frames, natural exit0, 2026-12-05T06:02:40Z-06:03:04Z: fresh Campaign -> Serpulo/GroundZero -> Research -> Launch -> actual first-sector player/core. Unpaused ticks progressed **230.409 -> 470.564 -> 770.725**; persisted Universe `utimei=11`. The actual initial MSAVv13 sector save is256x256 with groundZero/serpulo-170 metadata. **Saved tick0 is the launch-created save**, not a later campaign save roundtrip. [Result](snapshots/native114c-result.md), [acceptance](snapshots/native114c-acceptance.json), [profile metadata](snapshots/native114c-campaign-profile-state.json).
- **Existing build/save/reset/load baseline**, PID52100, 840 frames, natural exit0, 2026-12-05T06:09:44Z-06:10:16Z: copper165/Duo250HP/core1100HP -> demolition183 -> empty reset -> load165/Duo250 -> post-load demolition183. Actual save and backup decoded as MSAVv13. [Result](snapshots/native114c-save-result.md), [acceptance](snapshots/native114c-save-acceptance.json), [save metadata](snapshots/native114c-save-metadata.json).

Root viewed and accepted the actual Campaign landed/final and baseline loaded/final scenes. [Combined acceptance](snapshots/native114c-combined-acceptance.json) and [independent evidence review](snapshots/snapshot114c-evidence-review.md) bind the evidence hashes. These observations establish these scenarios; conditional SpawnWave/SetRule/Cutscene branches were not all exercised. Tutorial completion, every gameplay family, full campaign/combat, all original UI, multiplayer and cross-platform compatibility remain work in progress. Inventory mappings remain associations rather than functional-completion percentages.

## Original failures retained

- [113b](snapshots/native113b-result.md) displayed `Rules.bannedBlocks must be an array`; natural exit0 did not pass its failed route.
- [113c](snapshots/native113c-result.md) handled the original Arc ObjectSet `{values:[...]}` rules and reached Research, then Launch exited1 with `Instruction not yet ported: spawnwave`. Original map-processor extraction identified SpawnWave, SetRule and Cutscene. Those original failure reports/logs remain unchanged. The later114c corrections and successful route above supersede the missing-entry-path finding, without rewriting history.

## Installed artifacts and bundle timeline

Root `Mindustry.exe` was installed at **2026-12-05T06:16:35Z**, matching the accepted fixed114c EXE. [current-build.json](../current-build.json) and [installation record](snapshots/root-artifact-114c.json) retain the original native evidence dates. Older109/112 approvals keep their original dates and scopes.

The separately packaged bundle contains that same game. One isolated cold start, bootstrap PID27948 and game PID940, naturally exited0 at2026-12-05T06:31:42Z-06:31:48Z and displayed the Chinese OpenGL menu with no supplied external asset directory. All2923 payload entries,2881 assets and2874 official-manifest assets matched their hashes. [Bundled native result](snapshots/bundled114c-native-result.md), [acceptance](snapshots/bundled114c-native-acceptance.json).

After root's visual approval, **dist/Mindustry-Bundled.exe was installed at2026-12-05T06:43:19Z**: 73,457,152 bytes, SHA256 `78d107358a5ac17fec080d759b4673d59edbafd9d0ed07c2d659a1e53347949e`. Its corresponding-source ZIP is5,815,197 bytes, SHA256 `34ba072a3d3a4fc01376a1c92a0583e2ac207da2761b6d948481aa472b51c775`, with all1780 fixed game source paths, bootstrap, packing/recovery tools and licenses. [Delivery](snapshots/bundled114c/delivery.json), [manifest](snapshots/bundled114c/delivered-manifest.json), [package verification](snapshots/bundled114c/package-integrity.json).

The earlier scope/native/root-install records correctly observed Bundled112 at their own timestamps. The later delivery record establishes its114c replacement. Historical evidence is retained byte-for-byte. This Git milestone publishes source, progress documents and small text evidence, not EXEs, source ZIPs, generated assets, screenshots or user profiles. Original screenshot hashes are retained in acceptance records; full compiler stdout remains local and the compiler evidence reports its successful outcome.

## Publication

The exact source tree is assembled through a separate index over the114b parent. Non-source parent blobs inherit unchanged except the explicit progress/inventory/current-build/evidence delta. Publication uses a single-parent commit and non-forced remote update, followed by complete remote path/mode/blob verification and a compare-and-swap local main update. The moving worktree and default index are not staged or reset. No additional Cargo, tests or native runs were performed for publication.
