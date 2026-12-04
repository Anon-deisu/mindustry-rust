# Snapshot89d native evidence review

Read-only review of root's existing fixed build and four native runs. No game run, Cargo, tests, source edit, candidate edit, Git index/ref operation or publication was performed. No full source audit was repeated; `snapshot89d-source-audit.json` is owned by the publication preparer. This reviewer hash-checked images but did not visually inspect or measure their pixels. Root's image inspection and the separate final pixel-metrics report establish the alignment result.

## Exact build identity

- Source manifest SHA256: `77716aeec463376419565710c57e1e61d8363d86046e65803fc08d1e43914495`.
- Fixed executable SHA256: `11d9855f4e5af157a38b0b8eb5cb245fdf012a7336d5cb99ca2c449f187524bd`.
- Both files were reread and match `build89d-evidence.json`.
- The recorded command builds `mindustry-desktop` from `snapshot89d-src/Cargo.toml`, offline and locked. `build89d-exit.txt` is 0, and the build stderr contains completion. No independent89d workspace check is claimed.

## Actual native records

Every run's executable path and hash resolve to that same fixed89d binary. All four completed with recorded exit0; raw stderr hashes match their run records and contain no panic. All14 recorded PNG files were reread, SHA256-checked and PNG-header/dimension-checked.

| Run | PID | Requested frames | Exit | Verified PNGs |
|---|---:|---:|---:|---:|
| `ui-offset89d` | 53680 | 5 | 0 | 1 |
| `ui-offset89d-pages` | 51668 | 180 | 0 | 4 |
| `ui-offset89d-duo` | 8168 | 430 | 0 | 5 |
| `native89d-save` | 35424 | 840 | 0 | 4 |

The three scripted runs use only real pointer/key/text/scroll and existing observation/capture commands. The final three scripted run records contain input SHA256 values that match the actual event files. The pages input hash and the menu/pages source-manifest fields were added to the records after execution; this review verifies their final bytes and preserves the earlier observation in its JSON metadata history. They are final metadata additions, not new runs or claimed pre-run measurements. The save map hash also matches the actual map. The menu run has no input script.

### Confirmed page states from original UiTrace

- Pages frame40: Settings shown.
- Pages frame110: Database shown, content-details hidden.
- Pages frame150: content-details shown for actual `copper`.
- Duo frame310/345/380: content-details shown for actual `duo` at the three original scroll observation points.
- Duo frame400: returned to Database, details hidden.
- Duo frame420: returned to Playing, Database/details hidden and ui_paused=false.

The five-frame menu record has its expected capture, command and normal exit; no page-state assertion is inferred from a filename. The actual screenshots are available for root's visual review.

## Actual save/reset/load state roundtrip

Parsed original InputTrace checks pass:

| Observation | Copper | Duo at (114,84) |
|---|---:|---|
| build-finish, frame230 |165|team1, HP250|
| saved, frame340 |165|team1, HP250|
| demolished, frame490 |183|absent|
| reset, frame550 |empty inventory|empty buildings/units/plans, tick0, Menu|
| loaded, frame670 |165|team1, HP250|
| post-load-demolished, frame820 |183|absent|

The original core remains at (111,84), team1, HP1100 in the non-reset observations, and the actual player unit retains HP150. The saved `.msav` files exist and their current byte sizes/hashes are recorded in the companion JSON. This review confirms the actual state roundtrip, not every historical save format or gameplay path.

## Evidence and publication boundary

`snapshot89d-native-evidence-review.json` records all original UI trace lines, the selected actual save trace lines, SHA256 values for each run/stdout/stderr/capture/input, requested frame counts, PIDs and timestamps. The final metadata refresh preserves which input hash was absent from the initial record; the final pages hash matches the same unchanged event bytes. All four final source-manifest fields match the frozen89d manifest. Final record hashes have been updated without changing the recorded PIDs, times, exits, raw logs or image hashes.

These are exact89d runtime records. Inherited89a Mod transport and earlier gameplay evidence must retain their own source/EXE dates. Later96/97 migration work is not certified by these runs. Pixel alignment, installed root-EXE replacement and remote publication are separate root decisions; none is claimed by this evidence review.

## Final metadata refresh

The native runner subsequently added exact source/input/map hashes to its run-record metadata. All four final record hashes now agree with `native89d-acceptance.json`. Its build/source/EXE hashes, original UI/save trace states, log/image hashes and saved-file hashes were checked against the same actual files. `native89d-result.md` names the same four PIDs, routes and fixed identities. No game was rerun for this refresh; no visual verdict was added.
