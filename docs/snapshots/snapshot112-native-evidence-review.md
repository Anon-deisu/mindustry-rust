# Snapshot112 native evidence review

Narrow read-only review of112 hashes, original logs, four PNG chunk/header chains and actual MSAV metadata. This reviewer did not visually inspect images, launch the game, run Cargo/tests/Git, or edit source/candidate files.109b history and complete source/vendor auditing were not repeated.

## Exact identities

- Fixed source: diagnostic112-src,1,752 paths; manifest SHA256 `d21bd6ae92f55dc7c89e1b6e5242d3102f679e35b11822a87ae0de571e07670c`.
- Fixed EXE SHA256: `2fd61ce60784c0d183456e0d21ae2f0909319b0fe040f0eb95c339033623f72f`.
- Own offline/locked desktop build exit0; manifest, build evidence, actual binary, run and acceptance identities agree.
- Exactly one recorded run: PID6116,840 frames, natural exit0,2026-12-05 03:49:13.109958 to03:49:45.504972 UTC.

The recorded profile began empty; its complete final path set and every recorded profile-file hash agree. Actual input equals native109a-save.events after only replacing the output capture prefix. Runner, input, original map, stdout/stderr and acceptance/run hashes agree. Original stderr has no panic, stack overflow or GL-error line.

## Real state and persistence

Six original InputTrace records were located independently, and inventory/building tuples were parsed:

| State | Copper | Actual buildings |
|---|---:|---|
| build-finish / saved |165|core-shard at(111,84),team1,1100HP; Duo at(114,84),team1,250HP|
| demolished |183|core-shard only|
| reset |empty|tick0, no player, units, inventory or buildings|
| loaded |165|core-shard1100HP and restored Duo250HP|
| post-load-demolished |183|core-shard only|

The actual save SHA256 is `d449c5f2debb4ac2077cdd970cf9a4f064d12bd6c1bf942321bf768d1cba1119`; backup is `8c4445ff96afafbb686d32fc61cc70ae350318e5fb31138f91588d3c64c18b8d`. Both agree with run/acceptance, decompress to MSAV/version13, contain an exactly consumed metadata region, and have valid rules JSON. Decoded metadata and byte counts are preserved in the companion JSON.

All four saved/reset/loaded/final captures have matching hashes, valid PNG chunk CRCs and1350x1050 dimensions. This establishes artifact integrity, not a new visual judgment; root's loaded/final inspection remains separate.

## Exact scope and historical evidence

The112 scope record's eight retained109b UI hashes agree with the112 source manifest; it also records an unchanged startup launcher. Those source facts retain prior evidence without inventing a112 editor replay or loading-stage run. This review did not repeat109b source/native history.112 accepts the one basic build/save/demolish/reset/load integration chain, not every specialized campaign, consumer, logic, effect or build-turret behavior.

The native runner's before/after root-EXE fields both record the prior109b hash `9e6fa0e6ec963cabf1cfcfb20a70cf736227dc38b671ad5edabe296fe5c2cbed`. They describe the run interval, not the later installation state. Final112 artifact installation is recorded separately by its owner.

Companion: snapshot112-native-evidence-review.json retains verified artifact hashes, four image records, six original traces, decoded save metadata and the precise run boundary.
