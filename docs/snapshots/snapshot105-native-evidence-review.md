# Snapshot105 native evidence and publication scope review

Read-only review. No Cargo, game process, test suite, Git command, source edit or candidate edit was run. Full-source hashing belongs to the publication owner and was not repeated. This reviewer checked actual file hashes, logs and compressed saved-map metadata; no image was visually inspected or numerically measured here.

## Fixed source and build identities

| Checkpoint | Source manifest SHA256 | EXE SHA256 | Actual build/check evidence |
|---|---|---|---|
| diagnostic102 | `a202df45067efbf0cd6e833157caf83839520c66e60dc4111b31fd41729e71fc` | `90d86983cd6595611c4cb342c9ae5029c1c4de83684ae159c74d253a0f90393e` | Full offline/locked workspace check0 and desktop build0 |
| snapshot105 | `4ae354c8716bcb762fe822205f34184a513b2321f113de166982aa35f4c96569` | `28caadaabe81110e71ad051f2b241a7275dd47753df893f2dbeb6587b4555057` | Own offline/locked desktop build0; no separate105 workspace check claimed |

Actual manifest and binary hashes agree with their build-evidence files and native records. Check102's JSON stream ends with build-finished success=true, has zero error diagnostics and includes mindustry, desktop, server, Android, iOS and native FreeType workspace artifacts. This is build coverage, not platform runtime acceptance.

## Source delta must be described accurately

Publication parent is the already-published89d checkpoint supplied by root (`0cf9a468...`). **Snapshot105 is not merely eight files newer than that published parent.** Manifest comparison shows diagnostic102 versus snapshot89d has **187 modified,58 added,0 deleted source paths**. Those earlier compiled implementations become newly published through102/105 and need their own implementation-scope description; the narrow native runs below do not approve each of them.

The final105 versus diagnostic102 delta is exactly8 existing UI source files, no added/deleted source paths. The eight file pairs were read and their hashes checked; the remainder was compared by fixed manifest, not re-audited:

- `crates/mindustry/src/editor/map_assets_dialog.rs`
- `crates/mindustry/src/editor/map_info_dialog.rs`
- `crates/mindustry/src/editor/map_objective_fields.rs`
- `crates/mindustry/src/editor/map_objectives_canvas.rs`
- `crates/mindustry/src/editor/sector_generate_dialog.rs`
- `crates/mindustry/src/ui/dialogs/editor_maps_dialog.rs`
- `crates/mindustry/src/ui/dialogs/map_generate_dialog.rs`
- `crates/mindustry/src/ui/dialogs/mod_browser_dialog.rs`

Thus native102-save is evidence for the unchanged gameplay base retained by105, but remains a102 run with its original EXE/date. It must not be renamed or described as a105 save run. The broader moving Block-identity migration or other later work is not accepted by the existence of these fixed sources.

## Actual native records

All three exact run records, inputs, executable identities, stderr/stdout hashes and **34 captured PNGs** were read and verified. Every process naturally completed with recorded exit0 and no panic in its original stderr.

| Run | PID | Frames | Verified PNGs | Exact scope |
|---|---:|---:|---:|---|
| native102-save |25672|840|4|Actual construction/save/demolish/reset/load/post-load demolish|
| native102-editor |49428|560|15|Actual editor route and persisted metadata; recorded icon defect remains a failure|
| native105-editor |56852|560|15|Same editor route with eight UI corrections and separately persisted metadata|

105 input bytes exactly equal102 editor input after replacing only the capture/profile prefix and unique Native102/Native105 strings. No extra state-setting command was introduced. All input hashes agree with their run records. The105 created-editor PNG and assets-return PNG are byte-identical, as recorded in the runner's report.

### Save baseline102

Original InputTrace confirms:

- build-finish/saved: copper165, Duo at(114,84),team1,HP250;
- demolition: copper183, Duo absent;
- reset: tick0, playerNone, empty units/inventory/buildings/plans;
- load: copper165 and Duo250 restored;
- post-load demolition: copper183 and Duo absent.

Core-shard at(111,84),team1,HP1100 is preserved in non-reset checkpoints. Selected original trace lines are retained in the companion JSON. These values are checked from actual logs, not the script labels.

### Editor persistence102 and105

Both actual `.msav` files were read, decompressed with zlib, checked for MSAV header/version13, and had their real metadata regions decoded independently. Their whole-file hashes, byte counts, metadata length3247 and complete tags-without-rules agree with the runner's metadata JSON and acceptance report. Rules strings parse as actual JSON.

| Field | Actual102 | Actual105 |
|---|---|---|
|name|Native102Editor|Native105Editor|
|description|Native102Description|Native105Description|
|author|Native102Author|Native105Author|
|width / height|200 / 200|200 / 200|
|map file SHA256|`454c1d8c7882cab5fb28bfcacfab1943bee7c71a4a5189235f90954906cfe46a`|`816e0f95082648d44aae979f0227bcfabbe757a32cde784e77a94f65293acd8c`|

This proves real input reached persistence. **The generic UiTrace in these builds does not contain EditorMaps/MapInfo/MapAssets subdialog state flags.** This review does not infer six-tab visibility from those generic traces. The native runner's separately attributed actual visual review and captured pages establish that route; pixel alignment still has its separate measurement owner.

Preserve the recorded filename correction: `assets-image.png` is the Bundle tab, and `assets-bundle.png` is the Image tab. Actual type order is Patch,Content,Bundle,Image,Sound,Music. Neither output should be renamed to hide the original prediction error. Only empty-asset tab navigation was exercised; asset import/edit, objectives, processors, resize and all other editor actions are not covered by this route.

## Reports and visual scope

`native102-result.md` correctly retains the new-editor icon offset as an observed failure rather than changing the102 run to success. `native105-result.md` attributes its actual visual observations to its runner and defers numerical alignment to ui_offset_metrics/root. This reviewer has not adopted those observations as its own visual inspection.

The final pixel-metrics path has been requested from root and will be added once available. No visual pass is inferred from exit0 or a metadata roundtrip. Existing MapInfo clipping/layout, unexercised dialogs, full gameplay, full original-UI fidelity and full-platform behavior remain outside the actual evidence here.

## Publication wording recommendation

Describe105 as a **larger compiled feature checkpoint based on102, followed by an eight-file new-UI icon correction**, not an eight-file-only patch against published89d. Separate three claims:

1. Fixed102 workspace check and compiled implementations (with their own implementation reports).
2. Actual102 save and editor persistence routes, including the identified visual defect.
3. Actual105 editor rerun and independently measured corrected icon paths.

Keep89d and older runtime evidence separately dated. Artifact replacement and final remote publication are root decisions, not outcomes claimed by this read-only review.

Companion: `snapshot105-native-evidence-review.json` contains exact hashes, original traces, changed-path lists, PNG sizes and independently decoded saved metadata.
