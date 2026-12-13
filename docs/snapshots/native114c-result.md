# Native114c campaign route: passed

One unchanged original580-frame UI route ran on fixed diagnostic114c after the complete real script/darkness corrections. Only the output prefix and fresh profile changed from113c.

- Source manifest: `3150a7eb0f214615e4868ac848f9d42e9d6bdc8807c94910611b1e01027ecea5`; all **1780** source paths/hashes match.
- EXE: `diagnostic114c-bin/Mindustry.exe`, SHA256 `f91bc40dbf4258542c7ecaca2ac7d589ed06273c617b6a6571f2cf741d06fda8`; check/build **0**, errors empty.
- PID **51572**, natural **exit0**, start `2026-12-05T06:02:40.568769+00:00`, end `2026-12-05T06:03:04.405295+00:00`.
- Exactly one game process and **5** actual captures. No panic, stack overflow or GL error was logged.

## Actual route and state

Fresh Campaign choice -> Serpulo/GroundZero selection -> Research -> Launch -> actual GroundZero player/core and unpaused runtime. All five captures were viewed. Root separately viewed landed/final and accepted this narrow route.

| Frame | Tick | Player | Core |
| --- | --- | --- |
| 230 | 130.35405659675598 | None (landing) | core-shard at(129,55), team1,1100HP |
| 280 | 230.40930604934692 | 334, type35,150HP | same actual core |
| 400 | 470.5642683506012 | 334 | same actual core |
| 550 | 770.7253441810608 | 334 | same actual core |

All four runtime UiTrace records show Playing, no pause dialog and ui_paused=false. Settings persisted campaignselect=true, serpulo-last-sector=170, original sector-info, **utimei=11**, turn=0. This supplies actual Universe progression evidence rather than relying on a generic Playing label.

## Actual initial sector save

`native114c-campaign-profile/saves/sector-serpulo-170.msav`: **20039 bytes**, MSAV v13,256x256, sectorPreset=groundZero, rules.sector=serpulo-170. SHA256 `8045fb310ff116f40450ea8c5afb3d114ae4fd78b4decac695be0a5e0c6a36f3`. Existing read-only metadata/settings reader decoded it. Saved tick is0: this is the launch-created initial save, not a later-frame save or save/reload roundtrip.

## Scope

The prior Rules/ObjectSet and unported-spawnwave load blockers are passed on the unchanged real map and input route. All five original world processors load, but conditional SpawnWave/SetRule/Cutscene branches were not all exercised. No claim of tutorial completion, spending research, full combat/campaign, multiplayer or exact full visual fidelity is made.

113b/113c failures remain unchanged. Root EXE stayed at accepted112 SHA `2fd61ce60784c0d183456e0d21ae2f0909319b0fe040f0eb95c339033623f72f`. No source edits, Cargo/tests/Git, state injection, retry or root replacement ran. Root separately authorized one existing840-frame build/save/reset/load baseline next; this report does not pre-count it.

Evidence: `native114c-acceptance.json`, `native114c-campaign-run.json`, `native114c-campaign-profile-state.json`, original `.events`, stdout/stderr and five PNGs.
