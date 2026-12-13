# Snapshot109a native evidence review

Read-only artifact review: hashes, original logs, loading metadata, PNG chunk CRCs, save-file metadata and PE headers were checked. No image was visually inspected by this reviewer. No game process, Cargo, tests, source edit, Git command or candidate/ref write was performed. Full source/vendor auditing was not repeated.

## Exact identities and runs

- Frozen109a source manifest SHA256: `a602313481b0a578a7e72243b3bc07b65e75d7a78d0a5f990d6eb65ad8ca6c8f` (1,742 source paths).
- Exact EXE SHA256: `6c45b14d08813ee0e83278211356f1b251e9fd588340ddba35267ce068d4a12e`.
- Own offline/locked desktop build exit0; build evidence, executable, manifest and both run records agree. This is not a separate109a workspace-check claim.
- Startup PID48948: natural exit0, five Application frames, 2026-12-05 03:34:01.713563 to03:34:06.757074 UTC.
- Save PID5948: natural exit0,840 Application frames, 03:34:11.981816 to03:34:44.344489 UTC.

The two isolated profiles began empty; their recorded final file sets and every recorded file hash agree. The two runs are sequential. The input equals native102-save.events after only the capture-prefix substitution. Original stderr contains no panic, stack overflow or GL-error line.

## Loading evidence

Eleven actual loading PNG/JSON pairs have matching hashes, valid PNG chunk CRCs and1350x1050 dimensions. The captured stage indices are0,2,7,14,15,16,23,25,29,30,31. Each metadata task-list count agrees with completed/remaining totals. The final complete record contains31 completed tasks and0 remaining. Final elapsed metadata is4549ms; the original runner reports4551ms total loading from stderr. The separate final menu capture is present.

Capture metadata identifies the real default framebuffer before swap. The existing source/runner review attributes draw->capture->swap to startup_launcher/load_renderer_gpu. This review verifies the actual artifact chain rather than claiming a new source-path or visual audit. Pixel fidelity and the runner/root's visual observations remain separately attributed.

## Actual save baseline

Six InputTrace records were independently located in the actual stderr; inventory and building tuples were parsed and matched against acceptance:

- Build and save: copper165; Duo at(114,84),team1,250HP; core-shard at(111,84),team1,1100HP.
- Demolition: copper183, Duo absent.
- Reset: tick0, no player/units/inventory/buildings.
- Load: copper165 and Duo250 restored, core intact.
- Post-load demolition: copper183 and Duo absent.

The selected Block trace records ContentRef id349/object identity446. This narrow route demonstrates retained build/save/reset/load behavior; it does not certify every BlockStore/Definition/IO path or object-identity scenario.

Actual save `0.msav` SHA256 `52c735d4683b023d51586dfa861b9b4c2c3438f3c8cc605c2c6049b99f6df962` and backup `6e6c01cc5bef7a4cdf8f8f5568e65deb33c3db070bd6b2da9e1e87fb830ec3b0` match both run and acceptance. Each was decompressed and independently checked for MSAV/version13, exact metadata length, complete tag decoding and valid rules JSON. Actual save metadata is retained in the companion JSON. Four save captures, one menu capture and eleven loading images were hash/CRC-verified (16 images total), not visually approved here.

## Historical107 failure and heap-owner correction

Original107 evidence remains a failed run: PID28264, exit3221225725 (`0xc00000fd`), stderr `overflowed its stack`, no final menu and no save scenario. Its acceptance and original stderr hashes remain intact; it is not relabelled as success.

Direct reads of both107 and109a PE headers confirm stack reserve1,048,576 bytes and commit4,096 bytes. There is no stack-size increase. Manifest comparison shows exactly main.rs and startup_launcher.rs changed between107 and109a, with no source-path additions/removals.

The separately produced machine-code/PDB readback is hash-linked to this exact109a executable/run. It reports four nested frames reduced from908,576 to187,408 bytes by heap ownership, not stack resizing. This reviewer verifies the record linkage and PE values; the disassembly/PDB measurements remain attributed to native109a-stack-owner-readback.json.

## Publication boundary

These are109a runs and retain that executable/date. The final109b checkpoint restores accepted105 UI icon changes and requires its own build/editor evidence. No109b native outcome, full gameplay/UI completion, file-count completion percentage, or later moving target/consumer/effect/campaign/build-turret migration is inferred here.

Companion: snapshot109a-native-evidence-review.json records exact verified hashes, stage metadata, PNG dimensions/CRCs, original traces, decoded save metadata and PE values.
