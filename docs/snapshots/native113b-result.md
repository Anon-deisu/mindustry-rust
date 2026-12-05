# Native113b campaign acceptance: FAILED

The final immutable113b build passed check/build, but the necessary campaign route failed at its first Campaign action.

## Exact actual run

- Source: `diagnostic113b-src`, manifest SHA256 `3f77c5d0e0e79d17d10d8149d3946915e89d2732bb58943f319ccebc4fd5ee02`.
- EXE: `diagnostic113b-bin/Mindustry.exe`, SHA256 `fac6941bf98a7c5c1849378a0fcce1d82bf6bfd33845983f057936f697a17318`.
- One game process, PID **4848**, fresh `native113b-campaign-profile`, **580 frames**.
- Start `2026-12-05T04:26:19.165577+00:00`, end `2026-12-05T04:26:42.592547+00:00`.
- Natural exit **0**, no forced termination. This is **not functional acceptance**: the application handled an error by showing a dialog.

## Actual failure evidence

The frame55 screenshot, taken after the real Play -> Campaign clicks, visibly shows:

```text
Rules.bannedBlocks must be an array
```

`native113b-campaign-choice.png`, `-sector-selected.png` (frame95) and `-research.png` (frame130) all show the real error dialog. Their planned names do not mean those screens were reached. Escape145 closes the error, and `-landed.png` / `-final.png` show the ordinary main menu, not a landed sector.

All six InputTrace records remain **tick0, player=None, no units/buildings/inventory**; every UiTrace remains **Menu**. The profile has **no .msav saves**, no `campaignselect`, no `serpulo-last-sector`, no `serpulo-s-170-info`, and no `utimei` campaign progress. No Serpulo choice, research screen, sector load or new Universe campaign-frame behavior was accepted.

The original stderr contains startup/runtime trace lines but does not log the dialog's Rules error. The captured UI is the direct error evidence. The source Campaign action calls `prepare_loadouts` before `PlanetDialog.show`; error localization has been handed to the campaign owner and root, not replaced with a guessed workaround.

## Preserved evidence and stop

- `native113b-campaign-run.json`: exact argv, immutable hashes, PID, timestamps, natural exit, all captures/log/profile hashes.
- `native113b-campaign-profile-state.json`: decoded actual settings and empty save listing, read using the existing metadata reader.
- `native113b-acceptance.json`: explicit failure, raw traces, capture hashes and unreached scope.
- Original input, preparation, stdout/stderr and all five screenshots retained.

Root EXE remains verified112 (`2fd61ce60784c0d183456e0d21ae2f0909319b0fe040f0eb95c339033623f72f`), checked before and after. No source edit, Cargo/tests, Git, state injection or root replacement occurred. Exactly one attempt; no same-script retry. Native slot is released pending an actual correction and new authorization.
