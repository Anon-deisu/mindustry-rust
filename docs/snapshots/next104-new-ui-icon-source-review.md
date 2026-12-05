# Next104 new UI icon source review

Read-only review of the diagnostic102 UI/editor changes layered after snapshot89d. No game source edit, Cargo, test, native game, or Git operation was performed. The implementation owner supplied `next104-ui-icons-overlay`; this report reviews its 14 icon submissions across 8 files.

## Verdict

The new standalone icon calls use the correct original image contract. One initially uniform conversion was corrected during this review: the Objectives content selector's air/none icon is `Icon.none.getRegion()` and therefore uses region fit, not a natural glyph drawable. The current overlay contains that exact fit correction. No remaining independent icon-as-Text submission was found in the reviewed combined diagnostic102 UI/editor source. Existing correct GlyphDrawable paths were not assigned for duplicate changes.

## Original source and actual paths

| Rust diagnostic102 path and original call line | Original Java contract | Required rendering |
| --- | --- | --- |
| ui/dialogs/editor_maps_dialog.rs:512 button helper | ui/dialogs/EditorMapsDialog.java:27,44,139,150 uses text+Icon buttons; inherited BaseDialog close button also uses Icon.left | Natural glyph drawable; keep button center and label separately |
| ui/dialogs/map_generate_dialog.rs:794,980 new footer/Edit menu | editor/MapGenerateDialog.java:77-139 uses Icon.left/ok/refresh/edit/copy/download/none/add in buttons | Natural glyph drawable |
| ui/dialogs/mod_browser_dialog.rs:673,1313 | ui/dialogs/ModBrowserDialog.java:43 `table.image(Icon.zoom)` and :337-356 text+Icon button rows | Natural glyph drawable |
| editor/map_assets_dialog.rs:1280,1326 | editor/data/MapAssetsDialog.java:73-97 menu/type/guide buttons and `search.image(Icon.zoom)`; view subclasses use Icon button controls | Natural glyph drawable |
| editor/map_assets_dialog.rs:1650 category heading | editor/data/MapContentView.java:28-34 stores Icon drawables; :53 `t.image(contentIcons.get(content.type)).color(...).size(iconSmall)` | Natural glyph bitmap: Cell.size does not resize Fonts.getGlyph; remove the old 0.8 font scaling |
| editor/map_info_dialog.rs:447 shared button helper | editor/MapInfoDialog.java:70,75,82,87,103,114,121 uses seven text+Icon buttons | Natural glyph drawable |
| editor/map_objectives_canvas.rs:800 | editor/MapObjectivesCanvas.java:369,384 uses Icon.pencilSmall/trashSmall | Natural glyph drawable with Fonts.def, retained by icon_font(name) |
| editor/map_objective_fields.rs:1379 common icon button and :1822 logic pencil | editor/MapObjectivesDialog.java:53 `b.image(Icon.pencil).size(iconSmall)`; :347-354,428-432,473-476 uses Icon trash/upOpen/downOpen/add button controls | Natural glyph drawable |
| editor/map_objective_fields.rs:1433 air/none content cell | editor/MapObjectivesDialog.java:647 `t.image(content == Blocks.air ? Icon.none.getRegion() : content.uiIcon).size(iconMed).pad(3).scaling(Scaling.fit)` | Region fit in the same 32*scale content-image box, not natural glyph |
| editor/sector_generate_dialog.rs:204 footer helper | editor/SectorGenerateDialog.java:79 `buttons.button("@editor.apply", Icon.ok, ...)`; inherited BaseDialog close button uses Icon.left | Natural glyph drawable |

The exact original Rust line inventory is preserved in `next104-ui-icon-calls.json`. It is an origin inventory: the air/none entry's implementation must be read from the final overlay, where its separate fit branch is present.

## Font, sizing and coordinate rules

`Fonts.getGlyph` centers the actual bitmap and truncates its absolute lower-left position. It does not use Text's cap height/baseline and does not resize the bitmap to a Cell's requested size. The old MapAssets category `s * 0.8` is therefore not preserved as a font scale. `icon_font(name)` retains Small names' default font and regular names' icon font.

The air/none branch uses the existing `DrawList::glyph_region_fit` and a box `[bounds.x+(bounds.width-size)/2, bounds.y+(bounds.height-size)/2, size, size]`, where `size=32*frame.scale`. This is the same Image box already used for ordinary content icons and the original iconMed. No global Y offset or substitute texture is added.

## Paths deliberately left alone

- New MapObjectivesDialog already uses glyph_drawable and actual glyph minimum sizes. New MapProcessorsDialog also already uses glyph_drawable. They are not regressions and were not rewritten.
- ModBrowser's listing stars remain true inline text. Original ModBrowserDialog.java:325 concatenates `"\n[lightgray]\uE809 " + mod.stars`; the corresponding Rust listing string is correctly text.
- MapGenerate's filter-name glyph prefixes and default-ores prefix are also true source text buttons (MapGenerateDialog.java:441,451), not standalone images.
- Existing 89d icon helpers, region-fit geometry, old header/nested-table fixes, numeric fields, hitboxes and action routing are outside this narrow source correction.

## Review record

The final combined-source search examined every icon_code / icon_font / FontKind::Icon reference in diagnostic102's changed or new UI/editor files and then reread those paths using the supplied overlay. The only text-near-icon matches left were unrelated neighboring Text calls and already-correct glyph helpers. No runtime claim follows from this source review; root owns fixed-source compilation and the actual MapInfo/MapAssets screenshot comparison.
