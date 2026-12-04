# UI offset89b: independent database/tab and copper-header pixel metrics

Only existing screenshot pixels were measured. No game source edits, game runs, Cargo, Git, generated comparison image, or image-library installation were performed. The decoder uses Python struct/zlib, verifies every PNG chunk CRC, reverses the actual row filters, and reads the resulting RGBA8 bytes. PNG coordinates are physical pixels with the origin at the top-left.

## Database tabs: still incorrect in89b

| Version | All/eye bitmap Y bbox | Eye center Y | Serpulo Y bbox / center | Erekir Y bbox / center | Planet minus eye Y |
|---|---|---:|---|---|---:|
|89a|193..219|206.0|168..211 /189.5|168..211 /189.5|-16.5|
|89b|193..219|206.0|168..211 /189.5|168..211 /189.5|-16.5|

The two colored planet drawings remain16.5px higher than the white eye drawing. This specific defect is not fixed by89b. Their bright foreground bounds are unchanged between the actual screenshots. Counts differ slightly because antialiased edge colors composite over changing menu scenery, but the measured bounds and centers do not.

The database source path identified by the parent fix owner uses a dynamic icon-font selection and was not among the initially converted standalone FontKind::Icon calls. This report supplies independent pixel evidence for that remaining path, not an inferred pass.

## Copper header: main row offset corrected

| Version | Copper bitmap bbox | Copper center Y | Gold title bbox | Title center Y | Bitmap minus title Y |
|---|---|---:|---|---:|---:|
|89a|[628,128]..[689,187]|157.5|[704,123]..[726,145]|134.0|+23.5|
|89b|[628,128]..[689,187]|157.5|[704,148]..[726,170]|159.0|-1.5|

The copper image did not move or change selected pixel count(2,560). The same214 selected gold title pixels moved down25px. The previous large image/label displacement is corrected. The remaining1.5px visible-bounds difference is not a measured actor-layout offset: the title font glyph and copper drawing have different internal visible shapes. No additional fixed compensation is justified by that visible-bound difference alone.

## Measurement definitions

All ROIs use exclusive right/bottom coordinates; output bounds include their extrema. The center is `(min+max)/2`, not a geometric actor center or alpha-weighted centroid. Selected-pixel means are also recorded in JSON but do not decide row alignment because different shapes naturally have different ink distributions.

- Eye ROI: `[577,178,626,232]`; `min(R,G,B)>=220 && max-min<15`. Excludes the yellow selected-tab frame.
- Serpulo ROI: `[645,164,705,231]`; `R>=180 &&80<=G<=205 &&45<=B<=170 &&R-G>=35 &&G-B>=15`.
- Erekir ROI: `[720,164,781,231]`; `B>=180 &&60<=R<=190 &&G<=155 &&B-R>=55 &&B-G>=75`.
- Copper bitmap ROI: `[620,116,698,201]`; `R>=120 &&G>=60 &&R-G>=15 &&G-B>=12`.
- Copper title ROI: `[700,115,742,190]`; `R>=200 &&G>=130 &&B<=180 &&R-G>=15 &&G-B>=35`.

The bright-color gates exclude the darkened database/menu background visible behind the modal. Complete pixel counts, bounds, means, dimensions and SHA256 values are in `ui-offset89b-detail-tab-metrics.json`. The reproducible read-only analysis is `ui-offset89b-detail-tab-metrics.py`.

## Input hashes

- `target/verification/ui-offset89a-pages2-database.png`: `c34368f0b26e5c58a56542ba1502a4f18482d1efd9f00fb413892c7d1f126428`
- `target/verification/ui-offset89b-pages-database.png`: `40bb95d21d962ac36531adb6fb96c07dea3cfe4d5728763f8c52c6c81b0e92ad`
- `target/verification/ui-offset89a-pages2-details.png`: `66beabde1fc5a777ed9c5c5ee76b30cf47375a76847bb4759110ff9b10b1b7a9`
- `target/verification/ui-offset89b-pages-details.png`: `a49c915c50cb39214280c6b9072d6e0eb104430271b3e9130bfff73c1a2e220a`
