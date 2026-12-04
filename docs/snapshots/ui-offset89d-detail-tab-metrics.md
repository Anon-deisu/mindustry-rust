# UI offset89d: database tabs and copper header actual pixel acceptance

Only original screenshot pixels were analyzed. No game source edits, game runs, Cargo, Git, generated comparison image, or image-library installation were performed. The parser uses Python struct/zlib, verifies every PNG chunk CRC, reverses actual row filters, and measures RGBA8 bytes. The original89b report and JSON remain unchanged.

## Database tabs

| Version | Eye Y bbox / center | Serpulo Y bbox / center | Erekir Y bbox / center | Planet minus eye Y |
|---|---|---|---|---:|
|89a|193..219 /206.0|168..211 /189.5|168..211 /189.5|-16.5|
|89b|193..219 /206.0|168..211 /189.5|168..211 /189.5|-16.5|
|89d|191..217 /204.0|183..227 /205.0|183..227 /205.0|+1.0|

The large planet-tab offset is corrected in the final89d screenshot. Both colored drawings now share the same visible vertical bounds, and their visible-bounds centers differ from the differently shaped eye bitmap by1px. This is not evidence for adding a new constant correction to actor coordinates.

## Copper header

| Version | Copper bitmap bbox | Copper center Y | Gold title bbox | Title center Y | Bitmap minus title Y |
|---|---|---:|---|---:|---:|
|89a|[628,128]..[689,187]|157.5|[704,123]..[726,145]|134.0|+23.5|
|89b|[628,128]..[689,187]|157.5|[704,148]..[726,170]|159.0|-1.5|
|89d|[628,128]..[689,187]|157.5|[704,148]..[726,170]|159.0|-1.5|

The corrected header alignment remains unchanged in89d. The original image/text displacement was23.5px. The final1.5px difference compares visible copper ink with a font glyph, not actor bounds; those shapes have different internal visual edges.

## Detail dialog back arrow

| Version | Arrow bbox | Arrow center Y | Label bbox | Label center Y | Arrow minus label Y |
|---|---|---:|---|---:|---:|
|89a|[635,981]..[655,1002]|991.5|[668,979]..[715,1001]|990.0|+1.5|
|89b|[635,981]..[655,1002]|991.5|[668,979]..[715,1001]|990.0|+1.5|
|89d|[537,971]..[573,1008]|989.5|[672,979]..[719,1001]|990.0|-0.5|

The final arrow is now a larger separate drawing at the button's left, rather than the prior small inline glyph beside the text. The ROI is therefore explicitly different in89d. Its visible Y center is0.5px above the label center.

## Reproducibility and scope

- All pictures are1350x1050. Coordinates use PNG top-left physical pixels; positive delta means lower. Bounds are inclusive; ROI right/bottom are exclusive.
- The database and copper measurements reuse exactly the prior report's ROIs and RGB predicates. Bright foreground gates exclude darkened menu/database backgrounds; counts can vary slightly at antialiased edges over different scenery while bounds remain unchanged.
- The return-arrow ROI is `[625,968,663,1014]` for89a/b and `[530,960,590,1020]` for89d; return label ROI is `[666,968,730,1014]`. Both use `min(R,G,B)>=220 && max-min<15`.
- Full ROI, exact threshold, selected count, inclusive box, box center and pixel mean are recorded in `ui-offset89d-detail-tab-metrics.json`.
- Script: `ui-offset89d-detail-tab-metrics.py`. It reads existing image files and writes only its metrics JSON. It does not rerun the application.
-89d screenshot hashes were matched against the actual native run record. Its recorded exit is0; executable SHA256 is `11d9855f4e5af157a38b0b8eb5cb245fdf012a7336d5cb99ca2c449f187524bd`.

This acceptance covers the observed database tabs, copper title row and detail back button. It is not a claim that every screen, font, scaling factor or UI variant is visually identical to the original.

## Input hashes

- `target/verification/ui-offset89a-pages2-database.png`: `c34368f0b26e5c58a56542ba1502a4f18482d1efd9f00fb413892c7d1f126428`
- `target/verification/ui-offset89b-pages-database.png`: `40bb95d21d962ac36531adb6fb96c07dea3cfe4d5728763f8c52c6c81b0e92ad`
- `target/verification/ui-offset89d-pages-database.png`: `60cd63518801a565beba1d9de0a85dd9d3bce3898fd1907145d05b93beab0223`
- `target/verification/ui-offset89a-pages2-details.png`: `66beabde1fc5a777ed9c5c5ee76b30cf47375a76847bb4759110ff9b10b1b7a9`
- `target/verification/ui-offset89b-pages-details.png`: `a49c915c50cb39214280c6b9072d6e0eb104430271b3e9130bfff73c1a2e220a`
- `target/verification/ui-offset89d-pages-details.png`: `dd4a333208ad01e58625e38e9e9807565bb2bf8bb295ab3716d33836dedfacb6`
