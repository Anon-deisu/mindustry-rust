# Snapshot114c fixed source scope

## Exact source and parent

- Fixed source: `diagnostic114c-src`; manifest SHA256 `3150a7eb0f214615e4868ac848f9d42e9d6bdc8807c94910611b1e01027ecea5`.
- **1780 source/Cargo/vendor paths**, including **1214 Rust files**. The complete physical path set and every file SHA256 match the manifest.
- Parent: published114b commit `fb26df11064fb54dd5f09937d897a77f15aa017e`, tree `b7e26e49136604394c78e91a0778dc0aef567abd`; its1775-path source-only checkpoint is unchanged.
- Relative to114b: **5 added, 36 modified, 0 removed, 1739 unchanged**. Exact changed paths are in `snapshot114c-source-scope.json`.

New source files:

- `crates/desktop/src/block_shadow_gpu.rs`
- `crates/mindustry/src/graphics/block_shadow.rs`
- `crates/mindustry/src/input/logic_cutscene.rs`
- `crates/mindustry/src/logic/set_rule.rs`
- `crates/mindustry/src/net/map_area_calls.rs`

## Included runtime correction layers

The accepted layers are `spawnwave114`, `darkness`, `cutscene`, `cutscene-after-darkness-main`, `setrule`, `setrule-after-cutscene`, `setrule-after-114-services`. Their recorded manifest and patch SHA256 values were checked.

These layers implement the actual SpawnWave, SetRule and Cutscene instruction/provider paths and their necessary real darkness GPU, callback and service-order connections. The source follows the114b baseline plus these explicit layers; it does not import complete wave115, wave116 or wave117 batches. Existing114b implementation remains included. No live changes after this freeze are part of this publication.

`integration114c-result.json` records **64 file-layer applications**, **41 distinct changed paths** and **0 unresolved merge conflicts**. Workspace check and desktop build both completed with **exit0, errors0**, with unchanged fixed source hashes. The actual fixed EXE SHA256 is `f91bc40dbf4258542c7ecaca2ac7d589ed06273c617b6a6571f2cf741d06fda8`.

## Existing native evidence: two separate accepted routes

### Campaign entry

`native114c-result.md` and `native114c-acceptance.json` record one unchanged580-frame real UI route, PID **51572**, natural exit0: Campaign choice -> Serpulo/GroundZero -> Research -> Launch -> actual first-sector player/core and unpaused simulation. The saved settings contain **utimei=11**, turn=0, and sector170 information. Actual runtime ticks progressed through230.409,470.564 and770.725.

The actual initial `sector-serpulo-170.msav` is20039 bytes, MSAVv13,256x256, with groundZero/serpulo-170 metadata. **Its saved tick is0:** it is the launch-created initial save, not a later-frame campaign save or roundtrip. The original five map processors now load, but the conditional SpawnWave/SetRule/Cutscene branches were not all exercised. Tutorial completion, full combat/campaign and exact complete visual fidelity were not established by this route. Prior113b/113c failure records stay unchanged.

### Existing build/save/reset/load baseline

`native114c-save-result.md` and its acceptance record describe one separately authorized840-frame run, PID **52100**, natural exit0, on the same EXE. Actual copper/Duo/core states were **165/250/1100 -> demolition183 -> empty reset -> load165/Duo250 -> post-load demolition183**. Actual saves and backup decoded as MSAVv13. This proves retention of that existing basic interaction chain, not every newly integrated engine family.

No new run was performed for this scope review. The report records those original, independently dated evidence scopes without broadening them.

## Installed artifacts observed

By the time of this review, `resume_native` had completed the separately authorized installation at `2026-12-05T06:16:35.184510+00:00`. Root `Mindustry.exe` physically matches the fixed114c EXE above, and `current-build.json` is identical to `root-artifact-114c.json`. The earlier run reports correctly retain their historical statement that root112 was unchanged during the runs; installation occurred afterward.

`dist/Mindustry-Bundled.exe` remains the separately accepted **Bundled112** package, SHA256 `f9470e0983af978b4725521f8f14bb0e0b3b2668569e975ef67e48f1fd2ffd71`. It is not relabelled114c. This review did not install or alter either artifact.

## Evidence and limits

The JSON scope report binds the source, parent publication, merge audit, check/build records, both native routes, combined acceptance and installation record to their current SHA256 values. It includes exact file deltas and seven accepted-layer manifests.

This is a fixed source/runtime milestone, **not whole-game completion**. Full gameplay, all original UI behavior, all instruction branches, multiplayer, platforms and later identity/rendering work remain separate requirements. The reviewer wrote only `snapshot114c-source-scope.md/.json`; no Git, Cargo, native process, tests, source/candidate modification or old-report rewrite occurred.
