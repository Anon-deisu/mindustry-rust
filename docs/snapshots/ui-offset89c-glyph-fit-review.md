# 89c glyph-region fit: independent read-only review

## Result

The final four-file overlay was reread after two source-faithfulness corrections. No additional blocking defect was found in the reviewed native/fit bitmap geometry and its actual renderer/effect-bounds consumers. This is a source review, not a compiled or visual acceptance.

## Original contracts confirmed

- `Fonts.java::getGlyph` centers the original `Glyph.width/height` bitmap in the provided box, then truncates the absolute lower-left coordinate. The original `glyph_drawable` path still sets `fit=false` and preserves that behavior.
- `Icon.getRegion()` provides the actual texture-region dimensions. For generated content glyphs those dimensions can differ from `Glyph.width/height`, because `Fonts.registerIcon` scales a region to font line-height and truncates the glyph metrics. The final `fit=true` branch uses `region.width/height`; natural drawing keeps the original glyph metrics.
- A new ordinary `TextureRegionDrawable(region)` applies `Scl.scl` to its minimum width and height. Both final consumers now multiply the region dimensions by the same stored `Fonts.ui_scale()` before calling the common geometry helper. They do not recover UI scale by division or use a caller's zoomed font size.
- Locked Arc `Scaling.fit` computes `targetHeight/targetWidth` and `sourceHeight/sourceWidth`, chooses the limiting dimension by a strict greater-than comparison, and multiplies the source size by the resulting scale. The helper preserves that operation order.
- `Image.layout` truncates the centered LOCAL offsets, then `Image.draw` adds the actor x/y. Fit geometry follows this sequence, unlike the natural glyph absolute truncation. It is not a global Y correction.
- `Renderer::glyph_drawable` and `EffectPreviewGeometry` use the same `glyph_drawable_rect` helper and the same natural/fit dimension source. The GPU command dispatch passes the actual fit flag.
- Existing Camera projection matches `Primitive::GlyphDrawable { .. }`, leaves the local bounds unchanged and composes `C*M`; therefore the added flag does not need an additional Camera arm. Parent/group transforms act after local rounding.

## Integration requirements

- Research's parent zoom must remain in the captured DrawCommand transform. Rounding an already zoomed box is not the original Image layout contract.
- `glyph_region_fit` is for actual `Icon.getRegion` Image paths, not a replacement for normal `Fonts.getGlyph` drawables or inline glyph text.
- The new helper intentionally models the center-aligned fit case requested by those callers; it does not claim to add every Arc Image alignment mode.

## Source references

- `reference/Mindustry/core/src/mindustry/ui/Fonts.java`, getGlyph and registerIcon.
- `reference/Mindustry/core/src/mindustry/ui/dialogs/ResearchDialog.java`, ImageButton resizeImage(32), Scaling.fit, setRegion(Icon.lock.getRegion()).
- `reference/Mindustry/core/src/mindustry/world/meta/StatValues.java`, Icon.info and arrowNoteSmall region Images.
- `reference/Arc/arc-core/src/arc/scene/ui/Image.java`, layout/draw.
- `reference/Arc/arc-core/src/arc/scene/style/TextureRegionDrawable.java`, setRegion and draw.
- The missing local Scaling and Scl originals were read from the fixed Arc commit `7445105cd2683daf5b9ac7033ebb07265d3e814d` raw URLs and preserved only as `target/verification/ui-offset89c-Scaling.java` and `ui-offset89c-Scl.java`. No reference tree was changed.

No implementation source or overlay was edited by this reviewer. No Cargo, rustfmt, tests, game or Git command was run.
