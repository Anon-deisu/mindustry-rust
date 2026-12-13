# UI icon alignment fix: final 89d handoff

## Delivered checkpoints

- 89b: 36 changed/new files relative to 89a, including 58 standalone image calls restored from text baselines to the existing natural GlyphDrawable path and ContentInfo title Image/Label row centering. Root has already compiled and run this checkpoint; those runtime results are not relabelled as 89d.
- 89c: 13 additional changed files relative to 89b. Frozen overlay `ui-offset89c-overlay/`, manifest `ui-offset89c-overlay-manifest.json`, exact patch `ui-offset89c.patch`, syntax results `ui-offset89c-syntax.json`.
- 89d: 4 additional changed files relative to 89c. Frozen overlay `ui-offset89d-overlay/`, manifest `ui-offset89d-overlay-manifest.json`, exact patch `ui-offset89d.patch`, syntax results `ui-offset89d-syntax.json`.

Combined source scope relative to installed 89a: 46 files. Every checkpoint preserves its base manifest; no immutable snapshot directory was modified. The same exact UI hunks were applied to live source without overwriting Block identity migrations; `ui-offset89cd-live-sync.json` records the before/after hashes and per-file hunk counts for the final 16-file live integration.

## Confirmed causes and source-correct contracts

1. Standalone images had been submitted as Text, making icon glyph bearing/cap-height participate in positioning. Original `Fonts.getGlyph` draws the native bitmap centered in an Image allocation and truncates its absolute lower-left point. It does not resize the glyph because a Cell has `.size(8)` or `.size(40)`.
2. Database tabs used a dynamically selected font and were missed by a static FontKind::Icon search. Both the default eyeSmall glyph and colored planet icons now use the drawable path, retaining their actual font and color. The patched fileSmall badge also uses its natural default-font bitmap, not half text scale.
3. ContentInfo nested InfoTable cells had been drawn from a common top rather than measured and positioned using the complete row's height. Rows now measure first, then vertically center default cells, with label text centered inside each actual label actor. Link bounds and amount overlays follow the same adjusted Image/Label bounds.
4. Icons extracted with `Icon.getRegion()` use a different contract: ordinary TextureRegionDrawable + Scaling.fit. The new GlyphDrawable fit mode uses the actual source region dimensions, original Scl operation ordering, and Image.layout's local integer offsets. It retains the same texture, vertex path and parent transform; renderer and effect-preview bounds share one geometry helper.
5. Rust had concatenated a glyph with text for three more places that are not inline in the original source: ContentInfo Back, View Fields, and Planet search. These now have a natural Image separate from the label/search text. Real glyph minimum size and original background padding or explicit margin determine their horizontal allocation. The actual Renderer supplies MenuAssetSource; no guessed bitmap widths or surrogate assets were added.

## Covered final call sites

Natural drawable: database tabs and patch badge, ContentInfo expand buttons and disabled factory/assembler and reconstructor arrows, logic header buttons, logic effect-color pencilSmall, Loadout pencil, map import choice images, map-locales icon picker glyphs, the shared WaveInfo button helper, and the three previously concatenated Image+Label sites. Existing 89b menu/settings/search/back/tool icon conversions remain intact.

Region fit: ContentInfo info region (normal Icon font, 20-unit box), arrowNoteSmall region (default font, 15-unit box), and Research locked-node region (32-unit Image box, fitted before parent zoom). Research preserves the existing node center; its 14-unit inset is (60-32)/2, not a compensating offset.

Small generated icons explicitly retain Fonts.def. Natural regular icons retain Fonts.icon. Loadout '+' and '-' remain text. Genuine rich-text icon spans, stat-unit symbols, item/status glyphs, and ordinary text baselines remain text.

## Intentional source alignment exceptions

- `ContentInfoDialog.java` statistic heading uses `.left().top()` (around line 95), so it must not be forced to the center of taller value images. Its Label actor remains top-aligned; only the internal text now respects that actor's measured height and descent space.
- `StatValues.ammo` explicitly top-aligns its first icon and name. Only those cells use the new top-cell metadata; other cells retain default vertical centering.
- `StatValues.tableInfo` applies `padBottom(10)` only to the label. The new bottom-padding metadata preserves that actual allocation. Consequently that label can legitimately have a center 5*scale above its neighboring icon; no global dy adjustment erases this source behavior.
- Native bitmap visible-ink centers can differ by subpixel/one-pixel rasterization from text ink. The fix does not adjust global text baseline or texture coordinates to force every ink bbox center equal.

## Validation performed by this implementation branch

All 13 89c files, 4 89d files, and final 16 live-integration files passed rustfmt syntax parsing. Independent reviewers checked the upstream natural/fit semantics, nested row defaults and top exceptions, original bottom padding, complete enum/consumer changes, and the final standalone-icon inventory. This branch ran no Cargo command, test suite, native game, Git operation or executable replacement. Root owns compilation and actual screenshot/interaction acceptance.

Existing root measurements on 89b: six menu image/text offsets improved from roughly 17 physical pixels to 0..1.5, settings to 0..0.5, and the copper title difference from 23.5 to 1.5 pixels. Database planet tabs remained 16.5 pixels high in 89b; 89c specifically corrects those remaining dynamic paths. Final 89d runtime results must be read from root's new run records, not inferred from this source report.

## Evidence

- `ui-offset-atlas-audit.md`: actual loose PNG/offset-zero atlas and NinePatch check.
- `ui-offset-transform-audit.md`: logical/physical/GPU path and original screenshot math.
- `ui-offset89b-visual-metrics.json`, `ui-offset89b-detail-tab-metrics.json`: existing actual root-coordinated baseline pixel measurements.
- `ui-offset89c-special-icons-audit.md`: final source semantics inventory.
- `ui-offset89c-glyph-fit.md` and child review: natural vs fit geometry.
- `ui-offset89c-nested-rows.md`: row measurement/top/padding implementation and independent review.
- `ui-offset89d-source-review.md`: final three Image+Label path review when delivered.

The task fixes the described shared icon and row-alignment defects. It does not certify complete original-game UI fidelity, unrelated editor behavior, global typography localization, or the ongoing Block/Command identity migration.
