# Snapshot89d: UI image alignment, fixed Windows source checkpoint

Date: 2026-12-04. Parent: published89a, commit `19c040f78302e7d16ad8f69ce8cd0466967ae929`.

## Exact source and build

- [Source manifest](snapshots/snapshot89d-src.json): SHA256 `77716aeec463376419565710c57e1e61d8363d86046e65803fc08d1e43914495`; 1,665 source/vendor/Cargo files.
- [Exact desktop build](snapshots/build89d-evidence.json) completed with exit0. This is not a separate completed89d full-workspace check.
- Exact89d EXE SHA256: `11d9855f4e5af157a38b0b8eb5cb245fdf012a7336d5cb99ca2c449f187524bd`.
- [Source integrity audit](snapshots/snapshot89d-source-audit.json): 45 modified and1 added source paths relative to published89a, no deletions. All554 vendor files and five license records keep parent bytes. The candidate never takes source from the moving worktree.
- 89b is the first36-file UI increment with its own successful build/native records. 89c is the subsequent13-file increment with a successful desktop build but no separate native run. 89d adds four narrow files; earlier checkpoint evidence retains its original identities and dates.

## Corrected source contracts

[Final implementation report](snapshots/ui-offset89d-fix.md) and [independent source review](snapshots/ui-offset89d-source-review.md) describe the exact scope:

- Standalone Icon images use the actual glyph bitmap centered in the original Image box, not a text cap-height/bearing baseline. Natural bitmap sizing and the original truncation rule are preserved.
- Dynamic Database planet icons, Small/default-font images, editor tools and the previously concatenated Back/ViewFields/Planet-search images use the same actual drawable contract. Genuine inline rich-text glyphs remain text.
- Glyph regions extracted by Icon.getRegion use Scaling.fit, actual source dimensions and local Image rounding before parent transforms. Research zoom is not replaced with a compensating position offset.
- ContentInfo title and nested statistic rows measure their children before positioning them. Original explicit top-aligned ammo/stat headings and label-only bottom padding remain intentional exceptions; the fix does not force all visible-ink bounding boxes to an identical center.
- Public GPU/DPI projection, atlas UV coordinates and correct NinePatch/checkbox geometry are not shifted globally. The original atlas and coordinate-chain audits are included.

## Exact89d native routes

[Actual native report](snapshots/native89d-result.md), [hashed acceptance](snapshots/native89d-acceptance.json) and [independent metadata/state review](snapshots/snapshot89d-native-evidence-review.md) retain the four actual processes, exact arguments, source/EXE/input/log/screenshot hashes and actual state observations. All four exited naturally0 without panic:

| Route | PID | Frames | Observed state |
|---|---:|---:|---|
| Menu |53680|5|Actual native menu capture|
| Settings / Database / Copper |51668|180|Settings frame40, Database110 and Copper content details150|
| Sandbox / Database / Duo |8168|430|Actual Sandbox, Duo details310/345/380, original scroll and return to Playing420|
| Maze build / save / reset / load |35424|840|Duo250HP/copper165, demolition183, empty reset, load165+Duo250, post-load demolition183|

The14 captured PNGs remain local evidence; their hashes are recorded in the included run/acceptance JSON. Capture filenames alone do not establish page state: the raw UiTrace/InputTrace records are retained. The earlier89a-pages script entered `?` and did not reach Copper details; comparisons use the corrected89a-pages2 run instead.

## Actual image-alignment result and installed artifact

Root visually inspected the actual89d Settings, Database, Copper and Duo detail top/bottom screenshots. The [pixel measurements](snapshots/ui-offset89d-visual-metrics.md) retain exact ROIs, thresholds, actual PNG hashes and per-image bounding boxes:

| Sample | Before | Exact89d |
|---|---:|---:|
| Menu image/text, six rows | -16.5..-17.5px | -1.5..+0.5px |
| Settings image/text, seven rows | -15.5..-16px | 0..+0.5px |
| Both Database planet images/eye | -16.5px | +1px |
| Copper image/title | +23.5px | -1.5px |
| Duo Water/Cryofluid percentage vs two-line label | -13.5px | +0.5px |

Positive values mean lower in the PNG. These are visible-ink bounds, not actor bounds; differently shaped images and text retain small rasterization differences. Original explicit top/padding exceptions are preserved rather than erased with a global offset.

After that actual acceptance and the save baseline, root replaced the local `Mindustry.exe` with the verified89d executable. [Artifact metadata](../current-build.json) and [root record](snapshots/root-artifact-89d.json) identify its exact hash. The Git source tree contains no executable, generated assets, screenshot PNGs or runtime profiles.

## Separately dated inherited evidence

[Snapshot89a](SNAPSHOT89A.md) retains its actual two Mod transport chains, seven real typed Mod definitions, forward requirements, source-clear residuals and published CPU-atlas samples. Those2026-12-03 runs are not relabelled as89d gameplay runs.

The [additional89a Router declaration report](snapshots/native89a-router-declarations-result.md) was completed after the previous publication and is now preserved with its original89a EXE/date: baseline447 Blocks/router speed8; no-type replacement447/same router speed11/no prefixed declaration; explicit-type448/original router speed8/new prefixed Router speed13. Its three raw runs all exit0. This is declaration-state evidence, not a repeated89d transport or visual test.

## Scope still open

This checkpoint addresses the reported shared image/row-alignment defects. It does not certify every original UI screen, every language/scale, complete gameplay, or all source-file equivalence. The later96/97 Block identity, command selection, objective, editor, power and renderer migrations are excluded. The inherited full-port gaps remain open; no current per-file approval or completion percentage is created by this fix.
