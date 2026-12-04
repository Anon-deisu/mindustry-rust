# Existing UI-fix evidence review

Read-only evidence review. No source or candidate edits, Cargo, game execution, tests, Git index/ref changes or publication were performed. This reviewer did not view the images; image files were hash-verified, and actual page state was checked in original UiTrace output. Root's separate visual review must retain its own attribution.

## Verified fixed identities

- Published parent: `19c040f78302e7d16ad8f69ce8cd0466967ae929`, tree `91b6ef1f6e80c0134422ee91b3d0d588b570d749`. The local commit tree agrees with `snapshot89a-published.json`, whose earlier remote full-tree verification remains dated 2026-12-03. This review did not requery the remote.
- Snapshot89b source manifest SHA256: `6550d0c5993fe3cdd33c5cd2776f1cb522ad3ee6a95cfaf3b9dc5e43ab6ca59d`.
- All 1,665 source/vendor/Cargo paths exist and match the manifest, with no extra files. Relative to frozen89a: 36 changed/new paths, all under `crates/mindustry/src/ui/`, no deletions. It therefore does not contain later96 Block/selection/editor/graphics work.
- Exact89b EXE SHA256: `d483a3bb065b4f6907f603767e685705cbb1e231a551815d2d04b159eccff7c5`.
- Its recorded command is `cargo build -p mindustry-desktop --offline --locked` against snapshot89b. Exit0 is verified. This is not a separately completed workspace check.

## Actual runs and page states

Both89b run records reference that same verified EXE and exit0 naturally:

| Run | PID | Frames | Actual evidence |
|---|---:|---:|---|
| ui-offset89b |10488|5|One captured menu PNG; file hash matches record.|
| ui-offset89b-pages |32712|180|Four captured PNGs; all hashes match record. Actual UiTrace frame40 has settings_shown=true; frame110 database_shown=true; frame150 content_info_shown=true with content=Some("copper").|

The exact two stderr hashes also match the run records. The input script is ordinary mouse/key/text/capture/trace input, not state injection. Its current file hash is recorded in the companion JSON; the original runner did not include an input hash inside the run record.

Baseline89a menu and corrected pages2 run records likewise reference their actual89a EXE, exit0, and match every recorded PNG/stderr hash. Corrected pages2 reaches the same Settings/Database/Copper states. The earlier `ui-offset89a-pages` run is excluded from detail-page comparisons: its script entered `?`, so its image called details is still Database rather than Copper details. Filenames alone are not page acceptance.

No hashes were inferred from the producer's intended output: all manifest files, EXEs, record files, stderr files and captured images were read from disk. Exact values and original trace lines are in `ui-fix-existing-evidence-review.json`.

## Correct publication scope

89b is an intermediate fix, not the final89c source. Existing implementation evidence covers standalone UI glyphs restored to their Drawable bitmap-centering path and ContentInfo's header-row vertical centering. Root's reviewed89b pictures still show the separate Database planet-tab alignment issue. Nested statistic rows and special natural-size versus fitted glyph paths are the active89c increment. Do not describe all requested UI-image alignment work as completed on89b.

89a's transport/save evidence is retained as separately dated inherited evidence. It is not an89b/89c native run and does not authorize claiming all UI, complete game fidelity, or the later96 features. The final89c page states, visual comparisons and source/build identities must be added only after root provides actual results. Installed artifact metadata must match root's final replacement decision, not the existence of a successful intermediate build.

## Minimal README wording proposal

After final89c has built and its requested pages have actually passed:

> **Unfinished full-port project: snapshot89c Windows source checkpoint.** This fixed checkpoint corrects UI-image alignment through the original glyph-drawable and table-row layout paths. The recorded native menu, Settings, Database and content-detail routes were checked on this exact executable; inherited89a gameplay evidence remains separately dated. Full gameplay and original-UI fidelity remain unfinished.

Use only the pages actually present in the final record. If a route or remaining special image path has not passed, name that limit in `docs/SNAPSHOT89C.md`; do not replace it with a generic all-UI assertion.

Recommended scope document sections: (1) exact89c source/build/EXE identity, (2) root's actual page/visual evidence and screenshot hashes, (3) the two root causes and final exact source changes, (4) separately dated89a inherited gameplay evidence, (5) explicitly excluded96 and moving-worktree changes, (6) remaining original-game/UI scope. No broad inventory/feature percentage or new per-file approval follows from this visual fix.
