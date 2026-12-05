# Snapshot105 fixed-source checkpoint

## Identity and build scope

- Publication parent: `0cf9a4682be9f1269d2d2ae5d663231102dc4209` (snapshot89d).
- Frozen source manifest: [snapshot105-src.json](snapshots/snapshot105-src.json), SHA256 `4ae354c8716bcb762fe822205f34184a513b2321f113de166982aa35f4c96569`.
- Source/Cargo/vendor allowlist: 1,723 paths; relative to the parent, 58 added and 187 modified source paths, none removed. Counts describe source paths, not feature completion.
- Diagnostic102 passed its full offline/locked workspace check and desktop build. Snapshot105 passed its own offline/locked desktop build; no separate 105 workspace check is claimed.
- Snapshot105 differs from diagnostic102 only in eight existing new-UI icon source files; the broader implementation delta is against snapshot89d, not merely eight files.
- Installed local Windows executable: `Mindustry.exe`, SHA256 `28caadaabe81110e71ad051f2b241a7275dd47753df893f2dbeb6587b4555057`; [root artifact record](snapshots/root-artifact-105.json) and [current-build.json](../current-build.json) describe the actual installed artifact. EXEs, DLLs, generated assets and captured PNGs are not included in this source repository.

## Implemented source, separately from native acceptance

The checkpoint contains editor map-library and metadata/asset tools; Resize, Processors, SectorGenerate and Objective hosts; Mod browsing/content/reload paths; command target/selection/building/RPC paths; BoostAI; HeaterGenerator, LongPowerNode and RepairTurret leaves; placement hooks and building bars; mixed entity draw groups, Pixelator and environment renderers; and legacy-block handling.

The [fixed-source implementation review](snapshots/snapshot105-source-scope.md) identifies actual call paths, remaining gaps and the limited acceptance for each family. These implementations were compiled in the diagnostic102 base; the editor rerun does not constitute feature-by-feature runtime acceptance. Later moving-worktree BlockStore/Definition/Consumer identity migrations, automatic-target changes, game-in-editor lifecycle and NVX startup work are excluded from this fixed source set.

## Actual native acceptance

| Executable | Actual run | Verified result |
|---|---|---|
| diagnostic102 | Maze build/save/demolish/reset/load/demolish | Copper 165 and Duo 250 HP saved; demolition 183; reset empty; load restores 165 and Duo 250; post-load demolition 183. This remains a 102 run. |
| diagnostic102 | EditorMaps -> NewMap -> MapInfo -> six empty Assets tabs -> Save | Real name/description/author and 200 x 200 MSAV metadata persisted. This run exposed the new editor icon offset and was not visual approval. |
| snapshot105 | Same actual editor route after the eight-file icon correction | Native105Editor / Native105Description / Native105Author and 200 x 200 persisted in the actual MSAV. Natural exit 0. |

The [independent native-evidence review](snapshots/snapshot105-native-evidence-review.md) and [exact hash/trace records](snapshots/snapshot105-native-evidence-review.json) preserve all three run identities and 34 captured-PNG hashes. Original source reports: [102](snapshots/native102-result.md), [105](snapshots/native105-result.md); actual acceptance records: [102](snapshots/native102-acceptance.json), [105](snapshots/native105-acceptance.json). No historical run is relabelled as 105.

Only empty-tab navigation was exercised, in Patch, Content, Bundle, Image, Sound and Music order. The historical `assets-image.png` filename depicts Bundle, and `assets-bundle.png` depicts Image; that recorded naming error is retained. These runs do not establish asset import/edit/audio-preview, objective progression, online Mod download, multiplayer commands, power/repair-specific scenarios or graphics-setting behavior.

## Actual UI measurements

Root visually inspected the snapshot105 editor captures. Final measurements, completed after the native-evidence review, are recorded in [UI metrics](snapshots/native105-ui-metrics.md), [UI metric data](snapshots/native105-ui-metrics.json) and [Assets metric data](snapshots/native105-assets-metrics.json).

Six completely visible MapInfo action icons moved from approximately 15.5-18 px above their labels to within 0.5 px. Back moved from -14.5 px to -0.5 px. EditorMaps New Map and Import Map footers moved from -16 px to 0 px. The seventh Assets button intersects the original pane bottom in both runs: its clipped ink is not used to claim a complete glyph-center or full-layout acceptance. Remaining original top/padding rules and glyph-specific ink dimensions are preserved.

The accepted snapshot89d shared UI alignment remains separately dated in [SNAPSHOT89D](SNAPSHOT89D.md), as do earlier [89a Mod transport records](SNAPSHOT89A.md). Full original UI, gameplay, platforms and compatibility remain unfinished.

## Inventory and publication boundary

The [source audit](snapshots/snapshot105-source-audit.json) verifies the fixed manifest and parent delta. All 554 vendor files and five recorded licenses retain the audited parent bytes; this checkpoint does not repeat the prior upstream/vendor audit. Other repository files are inherited from the published parent except the explicit checkpoint documentation, inventory and evidence updates.

Mindustry source associations: 772 partial / 99 unported. Arc: 94 partial / 503 unported. Current individually approved source files: 0. These are association/review counts, not functionality-completion percentages.

Publication uses this candidate's exact source set, a dedicated `GIT_INDEX_FILE`, and the named single parent. The live working tree is not the publication source. Build, native, review and metric records retain their original timestamps and scope.
