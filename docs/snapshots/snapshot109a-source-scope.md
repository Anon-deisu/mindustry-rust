# Snapshot109a fixed-source scope for the 109b publication preparation

Read-only source-scope review of `target/verification/snapshot109a-src`. Only the two report files were written. No source/candidate edits, Cargo, tests, native process or Git command were run. Existing source/build/native records were read; no full upstream/vendor audit or duplicate full native audit was performed.

## Fixed boundary

- Published parent: snapshot105, `0a6430576897bb6a5148391b75676f5fac619a7a`.
- Fixed109a manifest SHA256: `a602313481b0a578a7e72243b3bc07b65e75d7a78d0a5f990d6eb65ad8ca6c8f`; 1,742 source/Cargo/vendor paths.
- Manifest delta from fixed105: **19 added, 541 modified, 0 deleted paths**. These are source-path counts, not functionality-completion percentages.
- Compared with diagnostic106,109a changes only five startup/render files: desktop `desktop_launcher.rs`, `load_renderer_gpu.rs`, `main.rs`, `startup_launcher.rs`, and core `graphics/load_renderer.rs`.
- Compared with snapshot107,109a changes only `desktop/main.rs` and `desktop/startup_launcher.rs`: the controlled Application heap-owner correction.
- Diagnostic106 passed its offline/locked workspace check with zero error records. Snapshot109a passed its own offline/locked desktop build. No separate109a workspace check is claimed; the unrelated moving-source check108/check109 results are not evidence for this snapshot.

This is the **109a base**, not the final publication candidate. The accepted105 new-UI icon changes must be preserved onto this base as109b, then root supplies109b's own build/native/artifact evidence.

## Frozen source implementation present

The selected files below were read from fixed109a and their hashes matched that manifest. Existing implementation reports provide historical detail; their earlier in-progress wording is not silently converted into whole-game acceptance.

| Area | Actual fixed-source boundary | Runtime coverage |
|---|---|---|
| Canonical Block base and subtype ownership | `core/world.rs:51` owns `BlockStore`; `block_store.rs` owns active handles plus original bodies resolved by `ContentRef` identity. `block_definition.rs` shares subtype configurations. `content/blocks.rs` declares canonical bases with exact `BlockClass`, then creates matching `Definition` handles. | Actual109a startup instantiates the built-in content; the Duo save baseline exercises one construction family. It does not approve every definition or Mod replacement lifecycle. |
| Tile, Building and callers | `world/tile.rs:42` and `world/building.rs:21` store real Block `ContentRef`s. The broad106 integration includes placement/plans, editor/maps, graphics/stats, AI/logic callers and family runtime adapters. | Actual construction/save/load preserves the baseline world; specialized callbacks, inherited fields and every family require their own behavioral evidence. |
| IO and network boundaries | `io/type_io.rs` separates runtime `Object<ContentRef>` from unbound `WireObject = Object<ContentId>` and binds blocks through the actual store. `building_save.rs`, `map_io.rs` and associated save/configuration callers use the original resolved references. `net/tile_calls.rs` and desktop `native_network.rs:1898` contain the actual SetTile client receive branch. | The actual109a save roundtrip is evidence for its exercised data. Original external-save compatibility and multiplayer SetTile exchange are not established by it. |
| Patching, membership and retained objects | `DataManager.content_array_fix` and `reload_content_with_arrays` are present. Patcher uses original Block targets and `restore_membership`, not truncating copied bodies. `retained_objects.rs` scans shared Definition allocations and invokes `world.blocks.sweep_retired` with the live Block set. | Source integration/compiled baseline, not a dedicated Mod reload or collection-cycle runtime acceptance. |
| Requirement arrays and consumption display | Fixed109a includes `RequirementRef` / `RequirementArray`, `building_consumption.rs` and its dynamic provider. These earlier shared-array/display changes belong to the106 base. | No individual consumer display/booster/dynamic behavior scenario was recorded in the startup/save routes. This is not the later moving Consumer-reference migration. |
| Other already-frozen106 additions | `desktop/editor_in_game.rs`, `map_preview_textures.rs`, `nv_gpu_info.rs`, and core `net/tile_calls.rs` are among the19 new paths relative to105. Game-in-editor code is present here, unlike105. | The recorded109a runs do not exercise Edit In Game, loading-time resize/cancellation, every GPU probe, or a multiplayer exchange. |
| Real staged startup | `startup_launcher.rs` has the31-operation queue,50ms rendering budget and same-main-thread future. Actual GPU composition/readback precedes the same surface swap. Current-size/DPI/cancellation/settings ownership corrections are described in `next100-startup-contract-review.md`. | The actual109a startup captured11 naturally rendered stages and reached31/31 with zero tasks left. Skipped intermediate capture numbers are due to the render budget, not simulated completion. |
| Application heap owner | `main.rs:175` produces `Result<Box<Self>, _>` and constructs the same boxed Application; launcher success, retained application and error ownership all carry `Box<Application>`. | The109a startup and save processes exit0. PE/PDB readback records the stack reduction without increasing stack reserve. |

Historical implementation sources consulted include `next96-block-identity-progress.md`, `next96-block-store-result.md`, `next100-display-consumption-result.md`, `next100-settile-rpc-result.md`, `next100-startup-contract-review.md`, and `next-startup-heap-owner-result.md`. This report does not re-audit every changed file or promote these source-level records into per-feature native acceptance.

## Actual109a evidence, distinct from implementation

`native109a-result.md` and its recorded acceptance/run data identify EXE SHA256 `6c45b14d08813ee0e83278211356f1b251e9fd588340ddba35267ce068d4a12e`.

- Startup PID48948: fresh profile,5 Application frames, natural exit0;11 captured loading stages; final31/31 and0 remaining; logged loading time4551ms. The captures are actual pre-swap framebuffer reads at1350x1050, window scale1.5/UI scale1.
- Save PID5948: separate fresh profile,840 Application frames, natural exit0. Real construction saves copper165 and Duo250HP at(114,84); demolition returns183; reset empties state; real load restores165/Duo250; post-load demolition returns183. Core-shard remains(111,84),1100HP outside reset.
- The selected-block trace records `ContentRef` Block id349, object identity446. This is concrete baseline behavior, not proof of all identity-retention/reload scenarios.
- `native109a-stack-owner-readback.md` records the four nested compiled frames shrinking from908,576 to187,408 bytes. The main-stack reservation remains1,048,576 bytes, commit4096 bytes; no larger-stack workaround was used.

The original107 stack-overflow run and its failure records remain historical failures. Its same1MiB stack reserve and larger compiled ownership frames explain the narrow correction; nothing relabels107 as a successful native run. No109a editor/metadata/UI acceptance is claimed here.

## Accepted105 icon changes are absent from109a

All eight105 UI-fix paths differ from105 in the fixed109a manifest. Five files are byte-identical to the pre-fix diagnostic102 version: MapInfo, ObjectivesCanvas, SectorGenerate, EditorMaps and ModBrowser. The other three (MapAssets, ObjectiveFields, MapGenerate) contain additional canonical-Block-era changes, so copying whole105 files would discard newer implementation.

Across these exact eight files,105 contains13 `icon_draw::centered_font` calls plus the ObjectiveFields `glyph_region_fit` selector path;109a contains none of those calls. The accepted icon-draw transformations were not retained when the broader106 base was frozen. This is a fixed-source regression finding, not a newly observed109a screenshot failure.

109b should transplant the original14 drawing-site transformations onto the109a files while retaining their Block/reference changes. Its editor rerun and measurements belong to109b. The105 evidence keeps its original date and executable, including the clipped seventh MapInfo button's exclusion from complete-layout acceptance.

## Moving work explicitly excluded

The frozen manifest, not the current worktree, determines scope. The later target/Consumer/effect/logic-building/unit-group integration batches and next109 campaign/build-turret work are not imported into109a merely because their reports or current source exist. Concrete frozen examples:

- `entities/units/weapon_mount.rs:115` still stores `Option<WeaponTargetId>`, not the later original-target reference shape.
- `world/block.rs:50` still stores `Vec<Consumer>`; the already-frozen requirement arrays are not a claim that every Consumer object has migrated to the newer shared-reference model.
-109a differs from106 only in the five listed startup files. It contains none of the subsequent diagnostic108/diagnostic109 overlay source delta.

Retain these distinctions when describing109b: the106 canonical Block implementation plus real startup/heap correction, followed by the narrowly restored105 icon drawing. Final build/native installation and publication are root decisions recorded against the exact109b manifest.

Companion `snapshot109a-source-scope.json` records the manifest comparisons, exact eight UI findings, inspected-source hashes and consulted evidence hashes.
