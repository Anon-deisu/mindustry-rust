# snapshot109b accepted UI preservation overlay

Base: `target/verification/snapshot109a-src`.

Overlay: `target/verification/next109b-ui-overlay`.

## Scope and merge

- Reapplies the accepted `next104-ui-icons.patch`: 8 files, 14 icon calls, exactly 13 `icon_draw::centered_font` calls plus the existing 32-unit `none` `glyph_region_fit` correction.
- The patch is replayed against its diagnostic102 ancestor and compared with the accepted overlay before transferring each exact edit span to snapshot109a. No old snapshot105 file was copied over a snapshot109a file.
- Thirteen original outer contexts match. The remaining `map_objective_fields.rs` none-icon context retains snapshot109a's `ContentValue::Block` reference comparison and `context.content_value(value)` branch; only its inner rendering call changes.
- All snapshot109a content/Block-reference changes in map_assets_dialog, map_objective_fields and map_generate_dialog remain. Reversing the fourteen UI edits reproduces all eight base files byte-for-byte, including their original line endings.
- Existing coordinates, helper behavior, inherited Small-font selection and the unique none-region fit are unchanged from the accepted fix. `pencilSmall` and `trashSmall` still resolve through the existing font selector.

The icon helper and font selector are byte-identical in diagnostic102, snapshot105 and snapshot109a:

| File | SHA256 |
| --- | --- |
| `crates/mindustry/src/ui/icon_draw.rs` | `a7877f27e7f5baf23bd46d17fb6e3c4cee1367ac644fb21f633e091d5f3b26be` |
| `crates/mindustry/src/ui/fonts.rs` | `37c69e9ce9b5866c126e593de400e77471a975d4741e4f725fd0cce502eaac26` |

## Artifacts

- `next109b-ui-overlay-manifest.json`: per-file base/overlay SHA256 and each exact original edit span; SHA256 `ba6185da105186d543c59a9acb258f2749e1668f350fe7d3db9ba5be2a954af3`.
- `next109b-ui.patch`: rebased patch against snapshot109a; SHA256 `fa68c17451683ab7133e821d24fe4a001e02c794cf182773d0aa15140cdb8436`.
- `next109b-ui-syntax.json`: all 8 read-only `rustfmt --edition 2024 --emit stdout --config skip_children=true` parses exit 0; overlay hashes unchanged by parsing.
- `prepare_next109b_ui.py`: exact-context preparation and verification procedure.

Only the verification overlay and its evidence were written. Live source and snapshot109a were not modified. No Cargo, tests, native process or Git operation was run. The overlay changes no save/startup implementation; root owns the frozen snapshot109b build, editor icon acceptance, and source-scope reuse of snapshot109a save evidence.
