# Native105 editor UI icon alignment measurements

Read-only measurements of original native102/native105 screenshots. Python struct/zlib lossless RGBA8 decoding with PNG CRC checks; no source change, native run, Cargo, test or Git operation.

## MapInfo buttons

| Button | 102 icon-minus-label Y | 105 icon-minus-label Y |
|---|---:|---:|
| rules | -16.5 | -0.5 |
| waves | -16.0 | +0.0 |
| objectives | -18.0 | +0.0 |
| generator | -15.5 | +0.5 |
| locales | -16.0 | +0.0 |
| processors | -16.5 | -0.5 |
| Back | -14.5 | -0.5 |

Six completely visible MapInfo action images remove the original15.5..18px upward baseline displacement. The independent Back arrow removes its14.5px displacement.

The seventh Assets button intersects the pane bottom at y926 in both original runs. Its image top moves880->896 (+16px), while its lower visible portion is clipped. This clipped sample is not used to assert a complete glyph-center result; it does not justify moving the image back upward.

## EditorMaps footer

| Button | 102 icon-minus-label Y | 105 icon-minus-label Y |
|---|---:|---:|
| new_map | -16.0 | +0.0 |
| import_map | -16.0 | +0.0 |

Both New Map and Import Map footer images now share the visible label center in the captured frame.

## Contract

- Coordinates are physical PNG pixels, top-left origin; positive delta means the image is lower.
- ROIs are half-open; bbox endpoints are inclusive. The measurement is visible-ink bbox center, not actor bounds.
- Neutral white mask: min(RGB)>=220 and max(RGB)-min(RGB)<15. Every ROI, selected pixel count, bbox, image hash and raw RGBA hash is recorded in native105-ui-metrics.json.
- Native102/native105 editor run records both report natural exit0; every capture hash in both records was rechecked against the actual file.
- Different glyph bitmap dimensions and original top-aligned cells are not normalized into one guessed height. Tiny remaining ink-center differences are preserved.
