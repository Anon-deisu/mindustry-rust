# Native109b editor acceptance: passed

Fixed EXE: `snapshot109b-bin/Mindustry.exe`, SHA256 `9e6fa0e6ec963cabf1cfcfb20a70cf736227dc38b671ad5edabe296fe5c2cbed`.  
Source manifest: `snapshot109b-src.json`, SHA256 `c4afb422f97a6c03cf8f6e9274241ed722ebdbc823dea858e8093a12c8d6f7a4`.  
All 1742 fixed source files match the manifest; exactly 8 UI files differ from109a. Build exit: **0**.

## Actual run

One fresh profile, one game process: PID **51312**, **560 frames**, natural **exit 0**. Start `2026-12-05T03:41:15.603213+00:00`, end `2026-12-05T03:41:56.543698+00:00`. No logged panic, stack overflow or GL error.

The successful105 input actions and timing were preserved, changing only output/trace prefix and the three typed Native109b metadata values. Actual route:

**Main Editor -> EditorMaps library -> NewMap/name/Enter -> editor -> MapInfo -> description/author typing -> six Assets tabs -> Escape to editor -> Menu -> Save.**

All **15** actual screenshots were produced. Exact argv, PID, natural exit, source/EXE/input hashes, stdout/stderr hashes and all screenshot/profile-file hashes are in `native109b-editor-run.json`.

## Real saved map

`native109b-editor-data/maps/Native109bEditor.msav`:

- Name: **Native109bEditor**
- Description: **Native109bDescription**
- Author: **Native109bAuthor**
- Dimensions: **200 x 200**
- MSAV version: **13**; file size: **5483 bytes**
- SHA256: `df4e2b438cd283562558a98315c8e7b2766fc581819014a5b23383cba1a6345a`

The existing independent parser read the actual zlib/MSAV payload and Java modified-UTF metadata. Full decoded output is in `native109b-editor-metadata.json`. The frame520 screenshot visibly shows the saved notification.

## Visible UI and six tabs

Viewed actual library, metadata, all six Assets tabs, return, and saved captures. EditorMaps footer icons, MapInfo image/label pairs, selected Assets images and search image retain the accepted correction rather than the previous upward offsets. MapInfo lower scroll-pane clipping remains its existing layout.

Original tab order is **Patch, Content, Bundle, Image, Sound, Music**. The reused filenames preserve the original105 label mixup: `assets-image.png` visibly contains **Bundle / 语言包**, while `assets-bundle.png` contains **Image / 图像**. All six selected-tab screenshots confirm the route. No asset import/edit was exercised.

Frame435 visibly returns to the editor canvas after one Escape, then frame520 displays saved. Created and returned PNG hashes differ in this run; no byte-identity claim is used. Generic UiTrace does not expose these child dialogs, so captures and persisted metadata provide the route evidence.

## Evidence and scope

- `native109b-acceptance.json`: metadata checks, raw trace lines, source verification, route contracts, tab naming and image/log hashes.
- `native109b-editor-run.json`: exact launch and natural exit.
- `native109b-editor-metadata.json`: independently decoded real map.
- `native109b-preparation.json`: fresh profile and original105 input provenance.

The already-passed109a startup/loading and gameplay build/save/demolish/reset/load runs were **not repeated or relabelled109b**. No source edits, Cargo/tests, Git, direct state injection or root EXE replacement occurred. No retry occurred. Native slot is released; root owns final visual acceptance and artifact replacement.
