# Native snapshot49 acceptance

Fixed binary: target/verification/snapshot49-bin/Mindustry.exe, SHA256 e2daf7ee643041838753dc613b504e199c12064326cdd16d6d77c8b50dc36abf. Source diagnostic49-src.json manifest SHA256 413fc385e29d245340df4abb676a0a17d5e8954a13504ff2d276c59b050727b0. All runs use separate isolated data and actual input routing; no state injection, compilation, source edits, Git or root executable replacement.

## Database route: passed (not visual fidelity)
- native49-database-run.json: PID59352, exit0, 140frames. Previous native47 opening panic no longer occurs.
- UiTrace frame50 database_shown=true/content_info=false.
- Frame70 after real Copper click: database=true/content_info=true/content=Some("copper").
- Frame85 Escape closes detail, leaves database=true; frame125 closes database and remains Menu.
- Central tab-region click completed, but tab identity is private/not traced. Search was not executed before the later save failure ended this acceptance task. Neither is claimed passed.

## Landing and physical build/deconstruction: passed
- native49-build-run.json: PID63012, exit0, 410frames.
- Frame60/tick121: player=None; frame90/tick181: Alpha150HP appeared. This is actual original landing delay, not the old missing-animation60tick path.
- Frame230: Duo at114,84/team1/250HP, core copper165 from200, no pending plans.
- Frame390: Duo removed, core remains, copper183, player150HP.
- Actual automatic saves/0.msav and save preview were created in native49-build-data before any manual save input. Save timing order follows the inspected canonical play_map path; no per-event runtime timestamp instrumentation is claimed.

## Save/reset/load roundtrip: FAILED, not accepted
- native49-save-run.json: PID57844, natural exit0, 840frames. Exit0 is NOT acceptance because the application catches and displays save failure.
- The real Save game dialog opened (frame255 save_shown=true), autosave child was clicked, then existing slot overwrite confirmed through physical Enter.
- Immediately afterwards native49-save.stderr.log line20 emits: encoded Java UTF string exceeds 65535 bytes.
- Save error modal consumed the first subsequent Escape, so frame350 still showed Paused/pause_dialog=true; planned demolition did not occur then. Later scripted quit/load clicks reached game input rather than expected menu. No canonical reset/reload occurred and the labels saved/reset/loaded are only planned labels, not outcomes.
- Existing slot file remains after the source backup restoration behavior. Its existence is not successful overwrite proof. No error was swallowed by this report and no serialization limit was weakened.
- Root was notified of the concrete failure and advised to assign serialization owner; no additional runs were started after identifying it.

Screenshots exist, but no rendered-image visual approval is claimed. Full campaign prebuild, cargo gameplay, search/tab identity, multiplayer and arbitrary save compatibility remain outside proven runtime scope.
