# diagnostic102 editor route: source-only handoff

Fixed source: `target/verification/diagnostic102-src`. No live source was read, no game/test/build/Git was run, and no game source was changed. Coordinates below are physical 1350 x 1050, UI scale 1.5, event top-left origin. Native UI converts top-left y to bottom-left before hit testing.

## Exact minimal route

| Action | Physical point / input | Source derivation |
|---|---|---|
| Main Editor | (307.5,472.5) | Existing main menu third row |
| EditorMaps NewMap | (675,990) | map_list_dialog.rs::footer_button_bounds(1), 3 slots, middle 315 x 96 button, bottom y12 |
| Name | text `Native102Editor`; Enter | editor_maps_dialog.rs NewMap allocates empty TextField, focused=true; Enter calls accept_name; 32 UTF16 max |
| Wait for real new editor | at least 20 frames | editor_maps.rs::make_editor_map after schedule_editor_load 7-tick wall timer; new canonical200x200 map and name tag |
| Editor menu | (75.75,994.5) | map_editor_dialog.rs toolbar index0 bounds (0,12,151.5,87) |
| MapInfo | (817.5,240) | menu slot1 bounds (682.5,765,270,90) |
| Description | click (675,352.5), text `native102-description` | field_bounds: content top954, below241s, height140s; originally empty |
| Author | click (675,521.25), text `native102-author` | below311s, height55s; originally empty |
| Optional name edit | field center y183.75, x675 is inside | name below86s/height55s; keep original unique name to simplify persisted-file matching |
| Open Assets | (675,900) | last MapInfo full-width row; button upper portion remains inside pane despite vertical content overflow |
| Patch tab | (142.5,58.5) | first DataAssetType tab |
| Content tab | (229.5,58.5) | second tab |
| Bundle tab | (316.5,58.5) | third tab |
| Image tab | (403.5,58.5) | fourth tab |
| Sound tab | (490.5,58.5) | fifth tab |
| Music tab | (577.5,58.5) | sixth tab |
| Close Assets | Escape once | MapInfo.input explicitly hides MapInfo before Assets; Assets.back hides Assets and emits Closed; returns directly to editor |
| Editor menu again | (75.75,994.5) | same real toolbar button |
| Save | (532.5,240) | menu slot0 bounds (397.5,765,270,90) |
| Wait/capture | at least20 frames | save synchronous writer and fade UI; successful saved_map clears menu and marks saved |

The name prompt is already focused; clicking the field is unnecessary. Description and author start empty for a newly made map, so genuine text input can insert the sentinel without synthetic Ctrl+A. The x675 point stays inside both fields despite locale-measured label width.

## Important close-order correction

`map_info_editor.rs::MapInfoCommand::Assets` does not itself hide info, but `editor/map_info_dialog.rs::input`, Hit::Assets, **does hide it before emitting**. Therefore after Assets Escape there is only the editor. Sending a second Escape opens its menu; do not then assume the toolbar Menu point remains active.

## Assets coordinates / original behavior

`MapAssetsDialog::controls` creates type i at x=(70+58i)*s, y=H-64*s, width=height=50*s. Centers are x=(95+58i)*1.5 and PNG y39*1.5=58.5. `DataAssetType::ALL` is Patch, Content, Bundle, Image, Sound, Music. Each click assigns real current_type, resets scroll/focus, and emits StopAudio then SelectType(kind). Native host processes these true map-data callbacks; no content or asset should be inserted by the runner.

MapInfo content top is954 because pane y123,height831 and its content is taller. Name/description/author y centers above are unaffected by button padding. Button pad is loaded from actual button NinePatch. The Assets point y900 is inside its exposed portion for the actual top pad12; use its screenshot to confirm source-predicted geometry, not event labels.

## Evidence requirements

The existing `[UiTrace]` in fixed102 does NOT print EditorMaps/MapInfo/Assets or current asset type. It cannot prove the selected child/tab by itself. Capture actual library/name prompt, editor, MapInfo sentinels, and each selected Assets tab (distinct checked tab and type-specific empty state). World InputTrace can show no unexpected entities but is not proof of a tab selection.

Persistent success requires the actual generated map under `<new-profile>/maps/`: zlib stream starts with MSAV, big-endian version13, metadata-region i32 length, then string-map i16 count and Java modified-UTF key/value strings. Read actual metadata and require `name=Native102Editor`, `description=native102-description`, `author=native102-author`, width200/height200. Do not assume a filename alone establishes saved content.

`save_editor_map` sets original rules for serialization, clears transient objectives/stats, validates only nonempty/non-overwriting builtin name, calls Maps.prepare_save and actual SaveRuntime.write. No core is required for editing-map save. `prepare_save` picks the existing exact-name file or `find_file`; fresh profile should produce the unique map path. The original map name remains stable and maps serialization embeds ordinary tags.

Relevant fixed files: ui/dialogs/editor_maps_dialog.rs; ui/dialogs/map_list_dialog.rs; ui/dialogs/map_editor_dialog.rs; editor/map_info_dialog.rs; editor/map_assets_dialog.rs; modding/data/data_asset_type.rs; desktop/editor_maps.rs; desktop/map_info_editor.rs; desktop/ui_actions.rs; maps/maps.rs; io/save_io.rs.


## Post-run evidence interpretation and new-icon source gap

The parent native runner subsequently reported that both native102 routes exited0 and the actual `maps/Native102Editor.msav` metadata roundtrip succeeded. This is the runner's direct evidence, not a new run by this read-only reviewer.

### Asset screenshot names are not selected-state proof

The fixed source `modding/data/data_asset_type.rs:24-31` defines ALL in exactly this order: **Patch, Content, Bundle, Image, Sound, Music**. The runner's expected Image/Bundle filename suffixes were transposed relative to this order. The actual `native102-editor-assets-image.png` shows the Bundle/language-pack page, while `native102-editor-assets-bundle.png` shows the Image page. Preserve those original filenames and explicitly map them to actual selected types; do not rename the observed state or label this as wrong UI ordering. The route coordinates in the table above already use the true order.

### New MapInfo / MapAssets standalone icons still use the wrong path

Exact lines in **diagnostic102**, not live source:

- `crates/mindustry/src/editor/map_info_dialog.rs:447-456`: every normal/Back image in the button loop calls `list.text(icon_code(icon).to_string(), center, s, 0, align::CENTER, FontKind::Icon)`. Its nearby text label is a separate Default-font text call at458-464. This restores the old font-baseline geometry for a drawable image.
- `crates/mindustry/src/editor/map_assets_dialog.rs:1280-1286`: the search zoom image also uses this Text Icon path.
- `map_assets_dialog.rs:1313` branches on checked Type/ContentType. Its checked icon at1326-1335 is Text Icon, while the same control's unchecked icon takes `self.frame.icon_button` at1338-1353.
- `crates/mindustry/src/ui/dialogs/network_widgets.rs:178-185`: that shared `DialogFrame::icon_button` now correctly calls `crate::ui::icon_draw::centered` at the same physical button center.
- `crates/mindustry/src/ui/icon_draw.rs`: centered forwards the actual character/font to `list.glyph_drawable`; the natural glyph bitmap is centered independently of its text baseline.

Thus a selected Assets type can visibly jump upward compared with the same unselected type, even though their control bounds are identical. It is not a new DPI/atlas shift or a failure of the accepted89d helper: these later-created editor dialogs have three local call sites that were not switched to the helper. Any repair should replace those image submission calls only, preserving bounds, labels, type ordering and hitboxes; the main/checked background remains the original style. This report has not modified those call sites.

The actual map/asset UI screenshot conclusion belongs to the parent runner/root. The source finding explains their reported residual graph-image offset; it does not claim a fix or a re-run has passed.
