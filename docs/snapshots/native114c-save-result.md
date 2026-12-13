# Native114c existing build/save/reset/load baseline: passed

Root separately authorized one replay of the existing112840-frame route after the successful114c campaign entry. This is not a repeat of the campaign, editor or loading-stage runs.

- Same fixed EXE: `diagnostic114c-bin/Mindustry.exe`, SHA256 `f91bc40dbf4258542c7ecaca2ac7d589ed06273c617b6a6571f2cf741d06fda8`.
- Same immutable1780-file source manifest `3150a7eb0f214615e4868ac848f9d42e9d6bdc8807c94910611b1e01027ecea5`; check/build0.
- One fresh `native114c-save-profile`, input actions/timings exactly112 with output prefix substitution only; original maze.msav unchanged.
- PID **52100**, **840 frames**, natural **exit0**, start `2026-12-05T06:09:44.251249+00:00`, end `2026-12-05T06:10:16.887618+00:00`.
- No logged panic, stack overflow or GL error. Four original-route screenshots exist; saved, loaded and final viewed.

## Actual source-state evidence

| Stage | Copper | Actual buildings |
| --- | --- | --- |
| Build finished / saved |165|core-shard(111,84),1100HP; Duo(114,84),250HP|
| Demolished |183|core only|
| Reset |empty|no player, units, inventory or buildings; tick0|
| Loaded |165|core1100HP plus restored Duo250HP|
| Post-load demolition |183|core only|

The actual `saves/0.msav` and backup exist (15358 and14533 bytes, respectively), both decode as MSAV v13 through the existing read-only parser. Raw trace strings and file/image hashes are recorded in `native114c-save-acceptance.json`; exact PID/argv and natural exit in `native114c-save-run.json`.

This establishes retention of the previously working basic building and save/reset/load chain across the114c integration. It does not certify every newly implemented engine family. The independent campaign result remains in `native114c-acceptance.json` with its own timestamps and PID.

Root EXE remained112 SHA `2fd61ce60784c0d183456e0d21ae2f0909319b0fe040f0eb95c339033623f72f` before and after. No source edits, Cargo/tests/Git, state injection, retry, root EXE replacement or Bundled112 change occurred. Native slot is released for root final acceptance/install decision.
