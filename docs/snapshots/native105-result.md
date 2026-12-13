# Native105 editor icon correction acceptance

Fixed EXE `snapshot105-bin/Mindustry.exe`: `28caadaabe81110e71ad051f2b241a7275dd47753df893f2dbeb6587b4555057`.
Source manifest SHA256: `4ae354c8716bcb762fe822205f34184a513b2321f113de166982aa35f4c96569`.

## Actual run

PID56852 naturally exited0 after560frames, without panic. One fresh profile only; the successful102 input sequence was reused exactly except output/profile prefix and unique Native105 metadata strings. No source edits, Cargo, Git, direct state input or root EXE replacement.

Main menu Editor -> actual EditorMaps library -> NewMap/name/Enter -> delayed editor -> MapInfo -> real description/author typing -> six Assets tabs -> Escape back to original editor -> Menu -> Save all completed. Frame435's assets-return image is byte-identical to frame120's created-editor image, directly supporting the actual child-close transition. Frame520 shows the saved notification.

Actual saved file: `native105-editor-data/maps/Native105Editor.msav`. Independently decoded fields are `name=Native105Editor`, `description=Native105Description`, `author=Native105Author`, `width=200`, `height=200`. Raw metadata/version/file hash are in `native105-editor-metadata.json`.

## Visible correction and exact scope

The runner actually viewed `native105-editor-metadata.png`, `native105-editor-assets-content.png`, `native105-editor-library.png` and `native105-editor-saved.png`. MapInfo image/label pairs, the checked Assets content image and search image, and EditorMaps NewMap/import footer images are no longer visibly displaced upward as in102. Independent numerical image measurement is delegated to ui_offset_metrics; process success is not substituted for it.

The MapInfo scroll-pane's lower clipping/layout and all unexercised dialogs remain separate scope. The Assets action was reached and closed through real input; no asset import/edit was claimed. Screenshot names for positions3/4 intentionally preserve the102 naming error: `assets-image.png` visibly contains Bundle, and `assets-bundle.png` contains Image. Actual original tab order is Patch,Content,Bundle,Image,Sound,Music.

105 differs from fixed102 in exactly8 UI source files, recorded in the acceptance JSON. The full gameplay save/reset/load baseline remains the separately dated successful native102-save; it was not rerun unnecessarily or labeled105.

## Evidence

- `native105-editor-run.json`: exact argv, PID, timestamps, input/EXE/source hashes,15 captured PNG hashes.
- `native105-acceptance.json`: original trace lines, input preservation check, exact102-to105 source diff list and actual metadata evidence.
- `native105-editor-metadata.json`: parsed actual .msav tags.
- Original input, stdout/stderr and all15 PNGs use the native105-editor prefix.

Native execution slot is released. Root decides artifact replacement after independent image acceptance.
