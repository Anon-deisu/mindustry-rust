# 89d pseudo-inline image split: final source review

Scope: read-only review of `target/verification/ui-offset89d-overlay` (4 files), layered over frozen 89b plus 89c. No source edits, Cargo, tests, game, or Git operations. All four overlay SHA256 values were matched against the 89d manifest.

## Verdict

No concrete source-contract or caller/API defect found in this narrow 89d change. The three formerly concatenated icons now follow their original separate Image contracts. This is source review, not a compiler result or native acceptance.

## Original Image + growing Label contract

- `Arc/arc-core/src/arc/scene/ui/layout/Table.java:536-553` delegates a text+drawable button to its drawable imageSize, creates a TextButton, adds a separate Image of that size and reverses the cells. `TextButton.java:27-31` gives the original Label center alignment and `grow().wrap()`. Therefore the image occupies its natural square on the left; the Label consumes the remaining inner row and centers inside that remainder, not inside the whole button.
- `Fonts.java:344-355` defines glyph imageSize as max(bitmapWidth,bitmapHeight)/Scl and min size as the same natural physical bitmap dimension. The existing renderer MenuAssetSource::glyph_min_size returns that actual rasterized maximum. No text cap-height/bitmap-bearing arithmetic is used for the image.
- Glyph rendering remains `icon_draw::centered -> glyph_drawable`: actual bitmap centered and integer truncated by the original helper, not an arbitrary vertical displacement.

## Three exact sites

1. ContentInfo `viewfields`: `ContentInfoDialog.java:114-119` is `button("@viewfields", Icon.link, Styles.grayt, ...).margin(8f).size(300f,50f)`. 89d uses the natural Icon-font min size, explicit 8*scale left/right margin, original row center, and Label center `(innerLeft+imageSize+innerRight)/2`. The original control bounds, color, press routing and URI action remain unchanged.
2. ContentInfo back: `ContentInfoDialog.java:26` invokes BaseDialog.addCloseButton; `BaseDialog.java:73-76` creates `button("@back", Icon.left, ...)`. `Table.java:139-142` derives unset margins from the background. 89d reads actual `button` drawable left/right padding from the renderer and preserves the existing original bounds and vertical center. For the actual source button PNG, top/bottom padding is symmetric, so this center is unchanged. The Label occupies the remaining inner row just as Table does.
3. Planet search: `PlanetDialog.java:812-816` adds `s.image(Icon.zoom).padRight(4)` before the search field. 89d splits only the former concatenation: the zoom glyph uses natural Icon bitmap, search text starts after actual image size plus 4*scale, and the existing search-panel center/clip remains. It does not invent an input widget, alter the search action or change true inline content text.

## API/call-chain closure

- `ContentInfoDialog::draw` now requires MenuAssetSource, which inherits RegionSource, preserving all pre-existing region access.
- `Ui::draw_content_dialog` propagates the same bound. Its sole native caller already passes `&native.renderer`; Renderer has an existing MenuAssetSource impl, so no synthetic atlas adapter is introduced.
- `PlanetDialog::draw` takes the real atlas argument; `Ui::draw_campaign` propagates it to this call.
- The sole `draw_campaign` caller, desktop/native_ui_scene.rs, passes the same native Renderer beside its immutable font metrics reference. Both borrows are immutable. No additional baseline crate caller was found by complete source search.
- 89d native_ui_scene is changed only at that argument. Renderer, font metrics, GPU, DPI projection, Objective/Block migration and the world rendering path are not modified.

## Scope kept separate

Original stat-unit/status/content rich-text glyphs remain text; they are not image controls and were not mass-replaced. The existing Planet search input-field model itself is not rewritten by this image-alignment fix. Native screenshot comparison and compilation remain the root's acceptance work.
