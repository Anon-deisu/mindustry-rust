# Snapshot89d actual native acceptance

Fixed EXE: `snapshot89d-bin/Mindustry.exe`, SHA256 `11d9855f4e5af157a38b0b8eb5cb245fdf012a7336d5cb99ca2c449f187524bd`.
Source manifest: `snapshot89d-src.json`, SHA256 `77716aeec463376419565710c57e1e61d8363d86046e65803fc08d1e43914495`.

## Actual runs

All four processes completed naturally with exit 0 and no panic. Fresh isolated profiles were created for every run; no source, game state or original input was altered. Only capture/profile prefixes and the frozen executable path were changed.

| Route | PID | Frames | Actual outcome |
|---|---:|---:|---|
| Menu | 53680 | 5 | Native menu captured |
| Settings / Database / Copper | 51668 | 180 | Actual settings, database and `content=Some("copper")` shown |
| Sandbox / Database / Duo | 8168 | 430 | Actual Sandbox; `content=Some("duo")` at frames310/345/380; real scroll and return to Playing |
| Maze build / save / reset / load | 35424 | 840 | Actual Duo250HP and copper165, demolition183, empty reset, load165+Duo250, post-load demolition183 |

## Runtime state evidence

The UI route is established by original UiTrace lines, not by event labels or screenshot filenames. Settings frame40 reports settings_shown=true; Database frame110 reports database_shown=true; Copper frame150 reports content_info_shown=true and content=Some("copper").

The Duo route opens the real game toolbar Database after the ordinary Maze Sandbox menu flow. All three detail capture frames report the same Duo content. Frame400 returns to Database and frame420 restores Playing with database_shown=false. No unlock injection was used.

The save baseline uses real building, save dialog, dismantling, menu reset, load dialog and post-load dismantling input. Parsed InputTrace states prove the intended copper amounts and exact Duo tile/team/health. Reset has empty units, inventory and buildings. Core-shard1100HP persists in playing states. The actual saved0.msav and backup hashes are retained in the acceptance JSON.

## Evidence and scope

- `native89d-acceptance.json`: exact source/EXE/build/run/log/image/save hashes, parsed actual states and original selected trace lines.
- `ui-offset89d-run.json`, `ui-offset89d-pages-run.json`, `ui-offset89d-duo-run.json`, `native89d-save-run.json`: exact argv, process IDs/timestamps, natural exits and captures.
- Original stderr/stdout logs and PNGs use the same prefixes. The Duo script intentionally retains its original duplicated `duo-duo` screenshot prefix.
- All events were verified equal to their original proven input templates except output prefixes. No additional gameplay was synthesized.

Four route captures contain14 native PNGs. Actual visual/pixel alignment is independently inspected by ui_offset_metrics/root; successful process exits alone are not visual approval. This runner did not run Cargo/tests/Git, edit game source, replace root EXE, or publish. Native execution slot is released.
