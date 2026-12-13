# Snapshot 124b

The native Console now exposes the retained Unit object, shared Rules containers, public Content id and child object paths. This increment includes ordinary F8 input-script dispatch. The fixed source contains **1890 paths**: **6 added**, **110 modified**, **0 removed** relative to published123g. [Exact manifest](snapshots/diagnostic124b-src.json), SHA256 `98ffb2adc1ce4f35cd31d63df60287f3339daec72ed442e56e280abcf829efd7`. Source counts are not whole-game completion percentages.

## Actual Console acceptance

[Root acceptance](snapshots/root-native124b-acceptance.json) and [native evidence](snapshots/native124b-console/acceptance.json) bind two actual Console runs: read345frames/PID39604 and mutations720frames/PID50164, both exit0. F8 opened the actual ConsoleFragment, text entered the expressions, and Enter dispatched the persistent Scripts runtime. The six displayed results were:

- `READ wave=1 speed=1 player=0 unit=296 stack=0`
- `SCALAR seen=1.25 restored=1`
- `SET seen=true restored=true`
- `CONTENT seen=1000 restored=0 name=copper`
- `UNIT id=296 seen=1234 restored=true`
- `CHILD copper=200 type=alpha stackItem=copper`

- Live state/rules/player/unit/ItemStack read returned actual values.
- Rules buildSpeedMultiplier changed to1.25,read via newly fetched Rules,and restored to1.
- Mutating retained bannedBlocks set is visible via a newly fetched Rules.bannedBlocks handle; prior membership restored synchronously.
- Items.copper publicid changed0->1000,read through fresh builtin receiver,and restored0 before simulation continued.
- Constructed native ConfigEvent Object::Unit payload retains real playerUnit; modifying its flag is visible through Vars.player.unit and restores synchronously. The event was not fired.
- Core item-module read,Unit.type andItemStack.item child paths returned copper200,alpha,copper.

The Rules scalar, retained bannedBlocks set, public copper id and ConfigEvent Unit flag changes were observed through fresh handles and restored synchronously. The ConfigEvent was constructed but not fired. The temporary Content id was used only by getters, without calling transport/storage APIs while changed.

## Build evidence and scope

124a workspace check, desktop and server builds completed with zero errors. 124b changes only the ordinary F8 parser entry in `crates/desktop/src/inspection.rs` relative to124a and rebuilds the desktop. [Reuse proof](snapshots/build124b-reuse-proof.json) binds the byte-identical core/server sources and reused server binary; no repeated workspace check or server build is represented as124b execution.

- Only named methods/fields were exercised; full Java child API,all Rules collections,all public Content categories andevent listeners are not accepted by this run.
- Set.copy semantics were source-read only,not included in the executed set expression.
- Publicid mutation used only getters while temporarily changed; transport/storage APIs were not called with temporaryid.
- 123f Console remains NOT_SENT historical evidence;124b actual successes do not rewrite that history.
- 123g save-reset-load and Join regression remain historical evidence;124b loaded that real saved game for Console checks.
- Whole-game fidelity and all mod APIs remain incomplete.

The [123g save/load and Join evidence](SNAPSHOT123G.md) remains historical. The123f/123g Console NOT_SENT records remain unchanged; this124b delivery adds actual Console execution without relabeling those earlier attempts. Only the named fields and methods are accepted; event listeners, Set.copy execution, all Java child APIs and whole-game parity remain outside this scope.

## Delivery

Root EXE SHA256 `b8aa0bc80a366821f7d3cc25900d6de714f43ed4786003ee804fe39c2e510475`; [installation](snapshots/root-artifact-124b.json). Embedded-assets EXE SHA256 `e635445315b02b32180071cb96acd7b2d3ac76d74612272e6711bc2d72ad7309`; matching source ZIP SHA256 `19597b08f2b4915f2fc477c7480af6e7c104e235ad742d04c8c72f45714b6e23`. [Bundle delivery](snapshots/bundled124b/delivery.json) and [manifest](snapshots/bundled124b/delivered-manifest.json) state the exact launcher composition and execution scope.

Publication uses an independent index, non-force remote update and full path/mode/blob readback. The default index and moving source worktree remain unchanged.
