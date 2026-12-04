# UI special image contracts in snapshot89b

Read-only source audit. Base: `target/verification/snapshot89b-src`. No source edits, Cargo, tests, game, or Git commands were run. This report distinguishes native glyph drawables from glyph-region images; font baseline rendering is not either contract.

## Common source contract

`reference/Mindustry/core/src/mindustry/ui/Fonts.java:315-355` returns a TextureRegionDrawable subclass. Its natural `draw(x,y,width,height)` computes `cx=x+width/2-g.width/2`, `cy=y+height/2-g.height/2`, truncates cx/cy toward zero, and draws the ORIGINAL glyph bitmap width/height. The requested cell size does not rescale the bitmap. Its `getRegion()` returns the glyph texture region, however; constructing a NORMAL TextureRegionDrawable from that region does not retain the custom natural draw method.

`reference/Mindustry/annotations/src/main/java/mindustry/annotations/impl/AssetsProcess.java:77-81` creates normal Icon names from Fonts.icon and Small names from Fonts.def. Therefore Small means a different canonical font rasterization, not simply scaling the normal font bitmap.

Arc Image.java:81-103 applies Scaling to drawable min size; centered imageX/imageY are Java integer truncations of LOCAL `(actor_size-image_size)/2`. Image.draw then adds the actor position and applies parent transforms. TextureRegionDrawable.java:40-44 renders that actual resized rectangle.

## Per-site audit

| Frozen Rust site | Original source | Required contract |
|---|---|---|
| ContentInfo info-table collapse arrows, content_info_dialog.rs:534-542 | StatValues.java:913,931,951 `button(Icon.downOpen).update(...upOpen...).size(8)` | Natural Icon font bitmap; do not multiply font scale by 8/30. Preserve Image/button center. |
| ContentInfo UnitFactory/Assembler banned/locked cell, :1516-1524 | UnitFactory.java:158,182 image(cancel/lock).size(40); UnitAssembler.java:218,271 image(cancel/lock).size(40).pad(10) | Natural Icon bitmap; 40 is layout size, not 40/30 text scale. Preserve source remove/darkerGray tint. |
| ContentInfo Reconstructor arrow, :1822-1828 | Reconstructor.java:113 image(Icon.right).size(40).pad(10) | Natural Icon bitmap. |
| Logic statement header, l_canvas.rs:791-800 | LCanvas.java:444-453 add/copy/cancel Icon image buttons, size24, padRight6 | Natural Icon bitmap; current 0.8 font scale is wrong. This source cell is 24, not 40. |
| Logic effect-color pencil, l_canvas.rs:962-964 | LStatements.java:1822-1838 EffectStatement.colpick -> LStatement.java:217-219 col(Table,...), b.image(Icon.pencilSmall) | Natural DEFAULT-font glyph bitmap; dynamic icon_font(pencilSmall) must be retained, not default Icon font. |
| Loadout mixed buttons, loadout_dialog.rs:366-382 | LoadoutDialog.java:91-102 creates '-' and '+' text buttons, then Icon.pencil image button, all size40 | ONLY index2 is natural Icon bitmap. Keep +/- as ordinary Text with Default font. |
| InfoTable info note, content_info_dialog.rs:690-694, rendered :428-434 | StatValues.java:967 image(Icon.info.getRegion()).size20.scaling(fit) | Glyph REGION fit to20-square, Icon font. Do not route through natural drawable. |
| InfoTable arrow note, :1234-1238, rendered :428-434 | StatValues.java:976 image(Icon.arrowNoteSmall.getRegion()).size15.scaling(fit) | Glyph REGION fit to15-square, DEFAULT font. Current InfoCell Glyph lacks a font field and incorrectly resolves all via Icon. |
| Research lock, research_dialog.rs:867-876 | ResearchDialog.java:456-459 creates regular ImageButton(content.uiIcon), resizeImage32 and Scaling.fit; :511 sets normal region to Icon.lock.getRegion() | Glyph REGION fit to32-square in unzoomed view-local coordinates, then parent View transform/zoom. Never text baseline and never natural-size glyph. |

## Research parent transformation

Original View is a transformed Group (`ResearchDialog.java:535-536`) with origin center. Zoom calls `view.setScale`, e.g. :160 and :182. `Image.layout` local truncate is evaluated before the group scale. Computing the rectangle by centering/truncating after multiplying by zoom is not equivalent at noninteger zoom. A fit primitive should receive unzoomed local Image bounds plus the actual group transform, or an equivalent mathematically identical split. Node centers and existing parent projection must not be shifted globally.

## Row alignment

The above glyph modes solve graphic geometry, not row sizing. Arc Table default alignment vertically centers elements in a row. The frozen custom InfoTable loop calculates row maximum only after drawing each cell at `cy`, causing text/images/tables with different heights to share tops. Correct row layout precomputes the row max and centers each child in its allocated cell. Existing explicit top/padding contracts still matter (e.g. tableInfo label padBottom10 is attached to the label, not a new separate entire row).

## Scope boundary

This is source-contract evidence, not native image acceptance. Do not replace arbitrary FontKind::Icon text: ContentInfo back labels and inline status/content glyphs remain text by source. Static Icon-font searches also miss dynamic font branches such as database planet tabs and pencilSmall; those must be audited semantically.


## Additional dynamic/editor paths found in the complete FontKind audit

These are the same image-versus-text defect, not separate features:

- `database_dialog.rs:549-555`: patched-content `fileSmall` overlay. DatabaseDialog.java:182-189 creates `image(Icon.fileSmall).size(12f)`, aligned bottom-right with half-alpha white. It is natural DEFAULT-font bitmap; the existing `.5` font scale is not source behavior. Preserve the same 12-square image center.
- `editor/wave_info_dialog.rs:1166-1183`: shared `draw_icon` renders filter, copySmall, unitsSmall, cancel and logicSmall. The original WaveInfoDialog uses Icon ImageButton/Image drawables. The helper must retain dynamic `icon_font(name)` and use natural bitmap centering, not Text. This closes multiple wave-editor tool images in one change.
- `editor/map_locales_dialog.rs:1135-1143`: built-in icon choice. MapLocalesDialog.java:662-668 constructs `button(Icon.icons.get(icon.key), Styles.flati, iconMed, ...)`; values are one glyph, while content/team icons use the existing TextureRegion branch. Change only the glyph branch to natural Icon rendering; do not replace content regions.
- `editor/map_load_dialog.rs:230-236`: import choice images. Their source is MapEditorDialog.java:94-108 (download/file/fileImage passed to createDialog), and :457-481 uses `button.image(iconname).padLeft(10)`. They are natural Icon drawables despite being hosted by the Rust map-load dialog. Preserve the image center; no font scaling.

No additional standalone Text(FontKind::Icon) call remains in the snapshot89b ui/editor paths after the explicit sites above, the already identified fit sites, and dynamic database icons are accounted for. Styles and menu_builder references already submit/measure actual glyph drawables and must not be mass-rewritten.


## Final assembled-overlay search

At the time of the final read, the six original special files plus the three editor files and database overlay use natural glyph or glyph-region-fit submission as appropriate. Searching the assembled ui/editor files for Text calls containing FontKind::Icon or icon_font finds no remaining standalone instance. Existing Styles glyph_drawable and menu_builder size lookups remain correct and unchanged.

A separate search for Text containing icon_code identified three strings that LOOK inline in the Rust port but are NOT inline in upstream:

- ContentInfo `@back`: original BaseDialog.java:73-76 is `buttons.button("@back", Icon.left, ...)`.
- ContentInfo `@viewfields`: original ContentInfoDialog.java:114 is `table.button("@viewfields", Icon.link, ...)`.
- Planet sector-search: PlanetDialog.java:812-816 is `s.image(Icon.zoom).padRight(4)` next to a field.

The fix lead was notified immediately. These must not be declared source-correct inline glyphs merely because the current Rust implementation concatenates them into a Default-font string. True inline status/content/emojis and stat units remain ordinary text. This report does not claim those three additional source differences were fixed at the moment of this read.

The content statistics root label is explicitly top-aligned by the original StatValues/ContentInfo table construction. Preserve that exception while centering children of the nested default-alignment tables; a wholesale root-row vertical-center rewrite is not justified.
