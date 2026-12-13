# Native102: actual save and editor acceptance

Fixed EXE: `snapshot102-bin/Mindustry.exe`, SHA256 `90d86983cd6595611c4cb342c9ae5029c1c4de83684ae159c74d253a0f90393e`.
Source: `diagnostic102-src.json`, SHA256 `a202df45067efbf0cd6e833157caf83839520c66e60dc4111b31fd41729e71fc`.

## Actual runs

Both isolated processes naturally exited0 without panic. No source edits, Cargo, Git, direct game-state injection or root EXE replacement occurred. Exactly the two requested scenarios were executed.

1. **Save baseline passed**: PID25672,840frames. Duo at(114,84),team1,250HP and copper165 -> demolition183 -> reset empty units/inventory/buildings -> actual load restores165+Duo250 -> post-load demolition183. Core-shard1100HP remains in playing states. All values are parsed from actual InputTrace, not inferred from script labels.
2. **New editor route and metadata persistence passed**: PID49428,560frames. Main Editor -> actual EditorMaps library -> NewMap -> text `Native102Editor` -> Enter ->7tick delayed creation -> Editor menu -> MapInfo -> real description and author TextFields -> Assets six tabs -> Escape -> Editor menu Save. The real map file is `native102-editor-data/maps/Native102Editor.msav`, with name=Native102Editor, description=Native102Description, author=Native102Author, width=height=200. `native102-editor-metadata.json` records decoded compressed MSAV metadata and file hash. Screenshot520 visibly shows the actual saved notification.

## Editor tab evidence

The actual DataAssetType order is Patch,Content,Bundle,Image,Sound,Music. Six real clicks traversed this order. The prepared screenshot names for positions3/4 incorrectly assumed Image/Bundle; the preserved originals are therefore interpreted by visible titles: `native102-editor-assets-image.png` is **Bundle**, and `native102-editor-assets-bundle.png` is **Image**. No output was renamed to hide this label error. All six have real selected-tab frames and source-derived bounds.

Fixed102's UiTrace does not expose EditorMaps/MapInfo/Assets subdialog flags. Those generic traces alone are not used as proof; real captured UI and actual persisted metadata establish the editor route. Only empty-asset tab navigation was exercised, not importing or editing assets.

## Visual defect found: new editor UI icon offsets remain

Actual `native102-editor-metadata.png` shows the MapInfo button images above neighboring labels; the fixed source still submits them with `list.text(... FontKind::Icon)` in `editor/map_info_dialog.rs:447-456`. This is the same incorrect standalone-icon baseline contract already corrected in older89d UI paths.

MapAssets search zoom and checked-tab icon branches also use text rendering while their unchecked icon_button branch uses proper drawables. The selected Bundle/Image frames visibly move the checked icon upward. EditorMaps new/import footer also visibly retains an icon/text offset. These newly added UI paths were outside89d's older file set; preserved89d fixes were not reverted, but **the new editor visual alignment is not accepted**. Parent has been notified before artifact replacement.

## Evidence

- `native102-acceptance.json`: raw trace checks, exact source/EXE/run/log/capture hashes, actual editor metadata and explicit visual failure.
- `native102-save-run.json`, `native102-editor-run.json`: exact argv, PIDs, timestamps and exits.
- `native102-editor-route-source.md`: independent fixed-source route and original closing behavior.
- `native102-editor-metadata.json`: actual saved file metadata.

Native execution slot is released. No additional runs are scheduled until a concrete fix requires them.
