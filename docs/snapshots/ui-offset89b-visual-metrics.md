# UI icon offset: actual 89a / 89b screenshot measurements

Read-only measurement of already captured native frames. PNG files were CRC-checked and decoded losslessly with Python `struct`/`zlib`; no generated or edited image was used. No game source changes, Cargo, tests, game execution or Git occurred in this task.

## Coordinate and selection contract

- Screenshots are 1350 x 1050 physical pixels. PNG top-left is the origin; positive Y points downward.
- Every ROI uses exclusive right/bottom boundaries. Pixel bounding boxes are inclusive; reported center is `(minimum + maximum) / 2`, not a geometric actor center.
- Menu/settings foreground mask: each RGB channel >= 220, maximum-minus-minimum < 15. Exact ROIs, selected pixel counts, RGBA hashes and screenshot hashes are in the JSON.
- Four original run records have natural exit code 0, and all their recorded screenshot SHA256 values were independently checked. This does not turn this read-only task into a new native run.
- No whole-screen diff is used: the menu world backgrounds vary between original runs. Foreground sampling is confined to the same UI rows.

## Menu: six rows

| Row | 89a icon Y bbox | 89a label Y bbox | Before delta | 89b icon Y bbox | 89b label Y bbox | After delta |
|---|---|---|---:|---|---|---:|
| Play | 230..262 | 252..274 | -17.0 | 247..279 | 252..274 | +0.0 |
| Database | 329..373 | 357..379 | -17.0 | 346..390 | 357..379 | +0.0 |
| Editor | 435..478 | 462..484 | -16.5 | 451..494 | 462..484 | -0.5 |
| Mods | 539..583 | 567..588 | -16.5 | 556..600 | 567..588 | +0.5 |
| Settings | 644..688 | 672..694 | -17.0 | 660..704 | 672..694 | -1.0 |
| Exit | 749..792 | 777..799 | -17.5 | 765..808 | 777..799 | -1.5 |

The original roughly 17px upward displacement is removed for these six sampled rows. Residual foreground-boundary differences range from -1.5 to +0.5px; they are not evidence for a new global Y adjustment.

## Settings: seven categories

| Row | Before icon-minus-label Y | After icon-minus-label Y |
|---|---:|---:|
| Game | -16.0 | +0.0 |
| Graphics | -16.0 | +0.0 |
| Sound | -16.0 | +0.0 |
| Language | -16.0 | +0.0 |
| Controls | -15.5 | +0.5 |
| Data | -16.0 | +0.0 |
| Developer | -16.0 | +0.0 |

The original roughly 16px upward displacement is removed for all seven sampled categories.

## Copper detail title

- Copper colored image bbox is `[628,128]..[689,187]`, visible Y center 157.5, unchanged by 89b.
- Gold title bbox moves from `[704,123]..[726,145]` to `[704,148]..[726,170]`: visible Y center 134 -> 159.
- Icon-minus-title visible-center delta changes **+23.5 -> -1.5px**. The large top-alignment error is gone. The last 1.5px compares asymmetric visible image pixels with visible font pixels, not matching actor bounds.

## Database planet tabs: still unfixed in 89b

- All/eye visible Y center is 206.0 in both snapshots.
- Serpulo and Erekir visible Y centers are both 189.5 in both snapshots.
- Both planets remain **16.5px above** the eye. The dynamic-font icon text path is not covered by the first replacement set. This route remains a concrete open defect for the next candidate.

## Evidence

- `ui-offset89b-visual-metrics.json`: full menu/settings measurements, embedded independent detail/tab measurements and four original run-record hashes.
- `ui-offset89b-detail-tab-metrics.json/md`: independent color predicates/ROIs for database planets and copper/gold title.
- `ui_offset_png_metrics.py`, `measure_ui_offset89b.py`: measurement scripts; they only read existing PNGs and write verification reports.
- Source interpretation remains in `ui-offset-transform-audit.md`; this report adds direct 89a-to-89b pixel evidence, not full UI fidelity approval.
