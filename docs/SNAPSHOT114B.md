# Snapshot114b — source progress checkpoint

**This commit is source-only.** The fixed offline/locked workspace check passed; no114b desktop build or native run is claimed. The installed executable and embedded-assets package remain the separately verified112 versions.

## Exact source

- Parent: published112 `b8d2b27bde7351db123da55ae6df44966b6d7af0`.
- [Source manifest](snapshots/diagnostic114b-src.json), SHA256 `a5e7332c6dd44699ba6f863925d881c253616d48e981393c75be1a524902910d`.
- 1775 Rust/Cargo/vendor paths, including1209 Rust files. Relative to112:23 added,236 modified,0 deleted.
- Only the frozen114b source is published. Moving113d repairs and isolated115/116/117 work are excluded.
- The ten integrated implementation lanes cover actual campaign/event/save, unit/weapon/effects, logic, production/payload, logistics, network, editor/research UI, Mod lifecycle, audio and tile lifecycle connections. This is an implementation scope, not per-feature runtime approval.

The [scope report](snapshots/snapshot114b-source-scope.md) and [independent evidence review](snapshots/snapshot114b-evidence-review.md) bind exact source and evidence hashes.

The source inventory separately records one unrecognized source comment in `net/building_control_calls.rs`: `annotations/src/main/java/mindustry/annotations/remote/RemoteReadGenerator.java` does not exist in the pinned upstream tree. It is not counted as a ported upstream file; the fixed source is published unchanged.

## Check and actual runtime findings

[check114b evidence](snapshots/check114b-evidence.json), [command](snapshots/check114b-command.json), [exit](snapshots/check114b-exit.txt), and [empty errors](snapshots/check114b-errors.json) establish successful workspace typechecking. The initial114 and114a compile failures and original-owner narrow fixes remain in [integration history](snapshots/integration114-check-result.json). No tests were added or run for this publication.

- 113b Campaign displayed `Rules.bannedBlocks must be an array`. Its natural exit0 did not make the route pass; no sector was reached. [Original failure](snapshots/native113b-result.md).
- 113c corrected the real Arc ObjectSet `{values:[...]}` rule format. The same real UI route reached campaign choice, GroundZero and Research, then Launch exited1 with `Instruction not yet ported: spawnwave`. No landing or sector save was accepted. [Original failure/partial progress](snapshots/native113c-result.md).
- Read-only extraction of the original GroundZero map's five world processors identifies all three still-absent opcodes: **spawnwave, setrule, cutscene**. [Exact original-code evidence](snapshots/native113c-groundzero-mlog/result.md). They remain absent from114b;113d implementation work is not included.

## Retained artifacts

[current-build.json](../current-build.json) and [112 installation evidence](snapshots/root-artifact-112.json) retain the actual112 build/save/reset/load acceptance. They are not relabelled114b. Local `Mindustry.exe` SHA256 remains `2fd61ce60784c0d183456e0d21ae2f0909319b0fe040f0eb95c339033623f72f`.

Local `dist/Mindustry-Bundled.exe` remains Bundled112, SHA256 `f9470e0983af978b4725521f8f14bb0e0b3b2668569e975ef67e48f1fd2ffd71`. Its [one isolated startup](snapshots/bundled112-native-result.md) verified the original112 child and2881 embedded assets without an external assets directory. No executable, generated asset tree or user profile is added to this source commit.

## Publication and remaining work

Non-source history and license blobs inherit the published112 parent except the explicitly added checkpoint reports, evidence and inventory updates. Source inventory mappings are associations, not functional completion percentages; no new whole-file acceptance is granted here. Full gameplay, all original UI, campaign scripting and compatibility remain work in progress.

The source tree is built through a separate Git index and an explicit parent-tree delta, followed by complete remote path/mode/blob readback. The moving worktree and default Git index are not staged or reset.
