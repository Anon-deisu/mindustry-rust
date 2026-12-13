# UI glyph region fitting: snapshot89c increment

Implemented exclusively in `ui-offset89c-glyph-overlay`, based on immutable `snapshot89b-src`. No live source or existing snapshot was changed.

## API and original behavior

- `DrawList::glyph_drawable(character, font, bounds)` keeps its original natural bitmap behavior.
- New `DrawList::glyph_region_fit(character, font, bounds)` represents `Icon.getRegion()` passed to an ordinary Image with `Scaling.fit` and center alignment.
- Both use the existing `Primitive::GlyphDrawable`; a `fit` field distinguishes layout contracts. No new glyph texture owner or alternate font rasterizer was added.
- Shared `graphics::draw::glyph_drawable_rect(bounds, min_size, fit)` computes the actual local quad for both Renderer and effect-preview geometry.

Natural `Fonts.getGlyph` centers glyph.width/height and truncates the absolute bitmap lower-left coordinate as before. Fit instead reads the actual TextureRegion width/height (not content-glyph line-height-scaled dimensions), applies the original `TextureRegionDrawable.setRegion` Scl scaling to its preferred size, computes `Scaling.fit` in the original comparison/operation order, and truncates only the Image-local centered offsets before adding the actor position.

`Fonts::ui_scale()` exposes the existing exact scale value; it does not recompute it by dividing rounded native font sizes. This preserves the original float computation sequence at noninteger UI scale. Natural drawing does not apply this extra preferred-size scaling.

The original `Camera::project` GlyphDrawable branch already preserves local geometry and composes `C * M`. Its wildcard field match remains correct with the new flag, so camera source was not changed. Research parent zoom must remain in the captured command transform rather than being included before Image-local truncation. The API itself does not impose a new world/UI transform.

## Exact files

1. `crates/mindustry/src/graphics/draw.rs`: fit flag, fit submission method, shared local geometry.
2. `crates/desktop/src/renderer.rs`: consumes the flag with real glyph/region texture data, then same existing quad submission.
3. `crates/desktop/src/effect_preview.rs`: consumes the same flag and shared geometry for bounds.
4. `crates/desktop/src/font.rs`: read-only getter for the existing UI scale.

All existing constructors and exact GlyphDrawable matches in snapshot89b were located; the only exact renderer/preview matches are updated. Other existing patterns use `{ .. }` and need no modification. Unrelated text glyphs and inline icon text retain their original baseline paths.

## Source review and delivery

- Original `Fonts.java::getGlyph`, `Image.java::layout`, `TextureRegionDrawable::setRegion`, fixed-revision `Scaling.java` and `Scl.java` were read.
- Independent read-only review: `ui-offset89c-glyph-fit-review.md` and its JSON evidence. It identified content-region versus scaled glyph-size and Scl calculation-order differences; both are implemented in the final overlay.
- Four files passed parse-only rustfmt with skip_children; no formatting of unrelated files, Cargo, tests, game runs, Git or root EXE operations.
- `ui-offset89c-glyph-manifest.json` lists exact base/final hashes; `ui-offset89c-glyph.patch` contains seven narrow unified hunks. Each source file retains its base line-ending convention.

Parent owns integration, live narrow-hunk application, immutable build and native image acceptance. This report does not claim that a rendered image or the full workspace has been verified.
