# Snapshot114c evidence review

Status: **PASS for the two recorded114c native scopes**. This is not full campaign, all-feature, all-instruction-branch or exact complete UI acceptance.

## Frozen source and build

- Manifest SHA256 `3150a7eb0f214615e4868ac848f9d42e9d6bdc8807c94910611b1e01027ecea5`; all **1780** source paths and full hashes match, without extra files.
- Actual workspace check and desktop build target this fixed source, both exit **0**, errors **[]**, final compiler success=true.
- Built EXE, both actual runs and installed root EXE match `f91bc40dbf4258542c7ecaca2ac7d589ed06273c617b6a6571f2cf741d06fda8`.

## Actual campaign run

PID **51572**, **580 frames**, natural exit **0**. Start `2026-12-05T06:02:40.568769+00:00`, end `2026-12-05T06:03:04.405295+00:00`. Original113c input actions/timing match after output-prefix substitution.

Route: fresh Campaign choice -> Serpulo/GroundZero -> Research -> Launch -> actual first-sector player/core -> unpaused simulation. Raw traces show core-shard at129,55 with1100HP; player334 persists atframes280/400/550 and tick advances **230.40930604934692 -> 470.5642683506012 -> 770.7253441810608**. Actual settings hash binds campaignselect=true, last sector170, **utimei=11**, turn0.

Real initial `sector-serpulo-170.msav`: **20039 bytes**, version13,256x256, groundZero/serpulo-170; SHA256 `8045fb310ff116f40450ea8c5afb3d114ae4fd78b4decac695be0a5e0c6a36f3`. The existing independent metadata result matches actual bytes. **Saved tick0 is the launch save**, not a late-frame save or campaign roundtrip claim.

## Separate baseline run

PID **52100**, **840 frames**, natural exit **0**. Start `2026-12-05T06:09:44.251249+00:00`, end `2026-12-05T06:10:16.887618+00:00`. Original112 input actions/timing match after output-prefix substitution.

Actual raw state: build/save **copper165, Duo250HP, core1100HP** -> demolition183 -> empty reset -> load165+Duo250 -> post-load demolition183. Actual `0.msav` and backup hashes match the existing decoded version13/256x256/Maze metadata. No new metadata parser test was run.

## Images, artifact and preserved failures

All **9** PNG signatures, chunk CRCs and lengths match. Root's existing four-image visual approval is recorded; this reviewer did not claim a second visual approval.

`current-build.json` equals the actual `root-artifact-114c.json`; all referenced evidence hashes and root EXE bytes match. Installed UTC: `2026-12-05T06:16:35.184510+00:00`. Installation is inspected, not guessed from a planned copy.

Original113b Rules failure and113c spawnwave failure acceptance/run/log/image/profile bytes still match the prior114b audit; neither failure was rewritten as success.

Only the two new review reports were written. No source/candidate edits, Cargo, native, tests or Git operations occurred. Complete commands, timestamps, state checks, image dimensions and evidence hashes are in `snapshot114c-evidence-review.json`.
