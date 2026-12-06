# Snapshot 125d

This increment adds shared Console API behavior and campaign GameOver, Unlock/HUD and Pause routes. The fixed source contains **1902 paths**: **12 added**, **73 modified**, **0 removed** relative to published124b. [Exact manifest](snapshots/diagnostic125d-src.json), SHA256 `944205a453ccb421f2d1b5bf4d94df40c20b9ca5950a2144210fab17762aff7b`. Workspace check, desktop and server builds all completed with zero errors for125d. These counts are source inventory, not complete-game progress.

## Actual125d acceptance

[Root acceptance](snapshots/root-native125d-acceptance.json) binds this executable and its observed campaign/UI scope:

- FreshGroundZero real mining, Research dialog navigation, Pause Abandon confirmation, canonical core loss, save before lossUI, delayed loss dialog and Continue to actualPlanetDialog passed.
- Same actualsector save changes nocoresfalse/core-shard/sectorsLost0 to nocorestrue/air/sectorsLost1.
- Separate actual research purchase spends10copper(29to19), unlocks MechanicalDrill, displays original icon notification and persists unlock/requirements afterSaveAndQuit.
- 125a historical native Rules iterators/callbacks,ItemSeq Json roundtrip and realUI-created Schematic shared metadata/file-save passed.
- 125c historical native Sector public accessors, actualUniverse light,near/Info shared references and iterator passed.
- 125dworkspace/desktop/server build completed0errors.

The [campaign run](snapshots/native125-campaign/campaign125d/acceptance.json), PID8500,1800frames, followed freshGroundZero mining and Research navigation through Pause Abandon confirmation and real core destruction. The same sector save changed from core-shard/nocoresfalse/sectorsLost0 to air/nocorestrue/sectorsLost1 before the delayed loss dialog; Continue returned to PlanetDialog. The [separate research run](snapshots/native125-campaign/research125d-selected/acceptance.json), PID41568,800frames, spent10copper (29to19), unlocked MechanicalDrill, displayed the actual unlock icon notification and persisted unlock/requirement values afterSaveAndQuit. Both exited0. The earlier [research route partial](snapshots/native125-campaign/research125d/partial.json) remains a failed-to-load-sector observation, with no purchase acceptance inferred from its exit0.

Recorded limits:

- No zero-cost successor automatic unlock runtime pass.
- No exact synchronous observer ordering or timer numerical measurement.
- SavePlanetStats pending action remains in stderr;GameOver SaveWrite actually persisted sectorsLost1.
- Historical Console scopes retain their actual125a/125c versions; no fullAPI or whole-game completion claim.
- Multiple-unlock aggregation,available-sector toast,and fullcampaign progression remain unverified.

`SavePlanetStats` remains pending in stderr; the successful GameOver SaveWrite persisted the recorded loss counter. Zero-cost successor automatic unlock, exact observer/timer measurements and complete campaign progression are outside these runs.

## Separate earlier125-series observations

The [125a native record](snapshots/native125-prep/acceptance125a.json) covers actual Rules Set/Map iterator behavior, ItemSeq/Json roundtrip and a real UI schematic capture/save with a shared SchematicCreateEvent and file readback. Its unsuccessful earlier schematic attempt and unexercised Sector scope remain recorded. The [125c Sector record](snapshots/native125-prep/acceptance125c-sector.json) separately covers public Planet/Sector access, real Universe light, shared near/Info handles and the observed neighbor iteration. These results keep their original executable versions and do not become new125d runs.

Prior124b Console and123g save/load/Join records remain historical. The named API and campaign/UI paths do not establish full Java API compatibility or a complete campaign playthrough.

## Delivery

Root EXE SHA256 `eeb3fbd0a74eb61c980d18e4b605ef8a7224b5147afd5a437849bc3353fa4d63`; [installation](snapshots/root-artifact-125d.json). Embedded-assets EXE SHA256 `891cea07ee6775542bc89d5bf97c028f9bef75f285b304a04ee16966025cc76b`; matching source ZIP SHA256 `ec322a1d2c7e9f9ddc0859729daf3ec1681c6fb29205040a751d2ae68140b5cc`. [Bundle delivery](snapshots/bundled125d/delivery.json) and [manifest](snapshots/bundled125d/delivered-manifest.json) preserve exact launcher and acceptance scope.

Publication uses an independent index, a non-force remote update and full path/mode/blob readback. The default index and moving source worktree remain unchanged.
