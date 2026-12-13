# 89d UI icon alignment: actual screenshot acceptance

Final read-only pixel measurement of native screenshots from the same frozen89d executable. These are original rendered frames, not generated comparison images. All coordinates below are physical pixels with PNG top-left origin; positive delta means the image/percentage is lower.

## Result

| Sample | 89a / 89b before | 89d actual |
|---|---:|---:|
| Menu image vs label (6 rows) | 89a: -16.5 to -17.5 | -1.5 to +0.5 |
| Settings image vs label (7 rows) | 89a: -15.5 to -16 | 0 to +0.5 |
| Both database planet images vs eye | 89a/b: -16.5 | +1.0 |
| Copper image vs title | 89a: +23.5; 89b: -1.5 | -1.5 |
| Detail Back arrow vs text | 89b: +1.5 | -0.5 |
| Duo Water percentage vs two-line name/rate | 89b: -13.5 | +0.5 |
| Duo Cryofluid percentage vs two-line name/rate | 89b: -13.5 | +0.5 |
| Duo Water percentage vs liquid image | 89b: -18.5 | +0.5 |
| Duo Cryofluid percentage vs liquid image | 89b: -18.0 | +1.0 |

The previously observed large baseline/top-alignment offsets are removed in these sampled routes. Remaining small visible-ink deltas are not actor-layout deltas: fonts and irregular icons have different visible bounds. They do not justify a global fixed Y correction.

## Exact menu and settings deltas

Menu89a: `[-17,-17,-16.5,-16.5,-17,-17.5]`.
Menu89b: `[0,0,-0.5,+0.5,-1,-1.5]`.
Menu89d: `[-0.5,0,-0.5,+0.5,-1,-1.5]`.

Settings89a: `[-16,-16,-16,-16,-15.5,-16,-16]`.
Settings89b/89d: `[0,0,0,0,+0.5,0,0]`.

## Nested actual frame evidence

- Duo bottom screenshots are native89b/89d frames with real content=duo, following real scrolling. The native run records have exit0 and their capture SHA256 values match the files measured.
- Water: name/rate visible bbox `[372,715]..[433,766]` becomes `[372,724]..[433,775]`; percentage `[440,718]..[516,736]` becomes `[440,741]..[516,759]`.
- Cryofluid: name/rate visible bbox `[372,822]..[449,873]` becomes `[372,829]..[449,880]`; percentage `[456,825]..[531,843]` becomes `[456,846]..[531,864]`.
- Original ammo title cells explicitly top-align, and original tableInfo label bottom padding intentionally changes the relation to its image. They are not judged against a universal center-equality rule.

## Measurement and evidence contract

- CRC-checked lossless RGBA8 PNG decoding uses Python struct/zlib only; no Pillow, synthesized image or new native run.
- Menu/settings use the exact same prior ROIs and mask: min(RGB)>=220 and max-min<15. The JSON records every half-open ROI, selected pixel count and inclusive bbox.
- Database, copper and Back thresholds/ROIs are preserved in `ui-offset89d-detail-tab-metrics.json`; nested liquid, neutral label and gold-percentage masks are preserved in `ui-offset89d-nested-metrics.json`.
- Full report `ui-offset89d-visual-metrics.json` embeds these independent measurements and captures their hashes, alongside original89a/89b values,89d menu/settings PNG hashes and verified run records.
- Final executable SHA256 from both89d native records: `11d9855f4e5af157a38b0b8eb5cb245fdf012a7336d5cb99ca2c449f187524bd`.

No source files were edited and no Cargo, tests, game process or Git operations were performed by this measurement task. Acceptance covers the sampled icon/row defects, not all original-game UI fidelity.
