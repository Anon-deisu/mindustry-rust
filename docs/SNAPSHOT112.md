# Snapshot112 fixed-source checkpoint

## Identity and compiled source

- Parent: published109b commit `a2d85fdf19aa9f53f011a041f24a2fb2f90b3dfb`.
- Exact source is [diagnostic112-src.json](snapshots/diagnostic112-src.json), SHA256 `d21bd6ae92f55dc7c89e1b6e5242d3102f679e35b11822a87ae0de571e07670c`. The original manifest name is retained; no moving worktree or113 source is used.
- Exactly 1,752 source/Cargo/vendor paths; relative to109b,10 added /254 modified /0 deleted. Counts describe source paths, not approved functionality.
- The112 full offline/locked workspace check and desktop build both passed. Their original command, exit and build-evidence records are included.
- Installed local `Mindustry.exe`: SHA256 `2fd61ce60784c0d183456e0d21ae2f0909319b0fe040f0eb95c339033623f72f`. [Current build](../current-build.json) and [installation evidence](snapshots/root-artifact-112.json) identify the actual file. Executables, generated assets, captured PNGs and user profiles are excluded from this source tree.

The [fixed-source scope](snapshots/snapshot112-source-scope.md) records the original-reference UnitGroup, ConsumerRef, target/logic/weapon/payload, actual-frame effect, transport and placement/builder-plan/build-turret integrations in this manifest. These are compiled source paths, not separate runtime approvals for every newly connected family. The [source audit](snapshots/snapshot112-source-audit.json) records every changed path and exact frozen boundary. Later after112 and113 work is excluded even where its task name resembles an included feature.

## One necessary native integration run

The changed reset listener, UnitGroup membership, consumption/target/effect ownership and placement paths intersect the existing build/save/reset/load route. One replay of that same route was therefore performed, without adding a test suite or repeating unrelated editor/loading pages.

Actual executable112, PID6116, fresh profile,840 frames, natural exit0:

| Actual state | Copper | Building state |
|---|---:|---|
| Build and save |165|Duo at(114,84),team1,250HP; core-shard at(111,84),1100HP|
| Demolish |183|Duo removed, core retained|
| Reset |empty|tick0; no player, units, inventory or buildings|
| Load |165|Duo250HP and core1100HP restored|
| Post-load demolition |183|Duo removed again, core retained|

Root viewed the actual loaded and final captures and checked the recorded state. The four saved/reset/loaded/final PNG hashes, actual input/logs, complete profile-file set and real saved/backup MSAV files are linked in [run](snapshots/native112-save-run.json), [acceptance](snapshots/native112-acceptance.json), [result](snapshots/native112-result.md) and the [independent narrow evidence review](snapshots/snapshot112-native-evidence-review.md). The review checked61 files, four PNG CRC/header/hash chains, six original state traces and independently decoded MSAV v13 metadata. It did not claim a new visual inspection.

The input preserves the original109a route and timing, changing only capture prefixes. No direct state injection or retry was used. The original result's statement that root EXE remained109b describes the run interval; the later installation record separately records the authorized112 replacement.

This accepts that existing basic integration chain on112. Specialized campaign, logic, effects, Consumer and build-turret behavior not reached by the route remains outside its native acceptance.

## Preserved, separately dated UI and startup evidence

All eight accepted109b UI files remain byte-identical, as recorded in [native scope](snapshots/native112-scope.json) and the source audit. Historical109b EditorMaps/MapInfo/six empty Assets tabs and real saved metadata remain described in [SNAPSHOT109B](SNAPSHOT109B.md), with root's observed icon-centering approval. The lower MapInfo clipped row is still not full-layout approval.

Historical109a completed31 real startup tasks with11 loading captures; its heap-owner correction kept the1MiB stack reserve. Those captures and the retained107 failure remain original historical evidence.112 did not repeat or relabel the editor sequence or staged loading capture run.

## Publication inventory

All554 vendor entries and the five previously audited license records retain parent bytes. Non-source files inherit109b except explicit checkpoint documentation, source inventory and evidence updates. No full upstream/vendor re-audit was repeated. Mindustry source associations remain774 partial /97 unported; Arc94 partial /503 unported; current individually approved source files0. These are source associations, not completion percentages.

Publication uses only the fixed112 allowlist and a dedicated Git index. The moving worktree is neither staged nor reset. Full gameplay, original UI, every specialized engine family and compatibility remain unfinished.
