# 89c nested statistic-row alignment

Implemented only in the independent `ui-offset89c-rows-overlay/` file. Neither the frozen snapshot nor live source was changed. Parent integrates its separate glyph changes after this overlay.

## Corrected shared layout

- Measure every cell before drawing the row, then use the actual maximum row height. Default cells are centered using `(rowHeight - cellHeight) / 2`, matching Arc `Table.java:1257-1262`.
- Each label draws its real glyph layout centered in its measured actor. This is distinct from the cell alignment. Arc `Label.java:204-210` uses the same actor-center rule.
- Text preferred height comes from the font backend's real layout plus descent, not `singleLinePrefHeight * numberOfLines`. Existing `TextMetrics.wrapped_height` returns this measured label preferred height (`desktop/font.rs`).
- An explicit `top_cells` presentation list preserves original `StatValues.java:744/746` top alignment of the ammo-title icon and name. The optional rate label retains default centering. The weapon preview's explicitly top-aligned single-cell row has no spare row height and is unchanged.
- Item/liquid amount text remains at its image's bottom-left, as in original `StatValues.java:188-196` and `252-258`. Click/tooltip rectangles follow the same positioned original image or label.
- Nested tables and collapse content receive their positioned child top; collapse clipping and its links/toggles shift together. The row cursor still advances exactly once by the measured row height and gap.

`InfoCell::Glyph` rendering is intentionally unchanged here. The parent owns natural/fit glyph semantics. Its `cy` variable now refers to the already-aligned cell top within the inner loop.

## Scope and evidence

One source file; exact hashes and touched regions are in `ui-offset89c-nested-rows-manifest.json`. Patch: `ui-offset89c-nested-rows.patch`. rustfmt parse-only succeeded with exit 0. No Cargo, test suite, native game, Git, EXE replacement, or runtime acceptance was performed.

## Follow-up source corrections

- `tableInfo` now preserves original `label.padBottom(10)` (`StatValues.java:969`) as cell metadata. The row height includes that cell padding; its centered placement subtracts bottom padding from the available space. The former separate ten-unit spacer row moved both children together and could not reproduce the icon/label relationship.
- The unwrapped text height request uses width zero, which disables wrapping in the existing exact `Fonts::wrap_text` / original GlyphLayout rule. Using measured advance width could accidentally wrap a legal content glyph whose bitmap extent exceeds its advance. Explicit line breaks are preserved.
- `ui-offset89c-nested-rows-increment.patch` is the exact incremental patch against the first delivered overlay, for the parent's merged glyph work. `ui-offset89c-nested-rows.patch` remains the full cumulative patch against snapshot89b.
- Independent read-only review verified every InfoTable literal uses the default for new presentation fields, row cursor shadowing advances correctly, only original ammo title cells are top-aligned, and amount overlays remain attached to the image bottom.
