# Native112 necessary gameplay integration: passed

## Why one native run was needed

Fixed diagnostic112 differs from109b in **10 added, 254 modified, 0 deleted source files**. All **1752** fixed files match manifest SHA256 `d21bd6ae92f55dc7c89e1b6e5242d3102f679e35b11822a87ae0de571e07670c`.

Changes include original-reference UnitGroup membership and reset clearing; shared ConsumerRef ownership; logic Building/weapon/payload references; actual-frame effect dispatch; transport initialization; placement/build-turret/builder-plan paths. In particular `io/save_runtime.rs` now fires ResetEvent through runtime services and `desktop/main.rs` registers the landing reset listener. These changes intersect the existing build/save/reset/load route, so one replay of that existing route was necessary.

All **8 accepted109b UI files are byte-identical** in112. The startup launcher also matches109b. This run did not repeat editor pages or loading-stage captures and did not add a test suite.

## Actual run and observed state

- Fixed EXE: `snapshot112-bin/Mindustry.exe`, SHA256 `2fd61ce60784c0d183456e0d21ae2f0909319b0fe040f0eb95c339033623f72f`.
- Build exit0, independent `build112-exit.txt` plus build evidence verified.
- One fresh `native112-save-profile`, original109a input actions with capture-prefix substitution only.
- PID **6116**, **840 frames**, natural **exit 0**.
- Started `2026-12-05T03:49:13.109958+00:00`, ended `2026-12-05T03:49:45.504972+00:00`.
- No logged panic, stack overflow or GL error.

Raw trace checks all passed:

| Actual state | Copper | Buildings |
| --- | --- | --- |
| build-finish / saved | 165 | core-shard (111,84), team1,1100HP; Duo (114,84), team1,250HP |
| demolished | 183 | core-shard only |
| reset | empty | no player, units, inventory or buildings; tick0 |
| loaded | 165 | core-shard1100HP and restored Duo250HP |
| post-load-demolished | 183 | core-shard only |

Real saves `native112-save-profile/saves/0.msav` and its backup exist and are hashed. Four existing-route captures (saved/reset/loaded/final) were produced; saved, loaded and final images were viewed. The reloaded Duo and its later removal are visible.

## Scope and preserved artifact

This accepts the **existing basic build/save/demolish/reset/load integration chain** on112. Specialized new campaign, logic, effects, consumer and build-turret behaviors not reached by this route remain outside its runtime result.

Root `Mindustry.exe` stayed at the installed109b hash `9e6fa0e6ec963cabf1cfcfb20a70cf736227dc38b671ad5edabe296fe5c2cbed`, verified before and after. No source edits, Cargo/tests, Git, root artifact replacement, direct state injection or retries occurred.

Evidence: `native112-scope.json` (complete fixed-source/UI delta), `native112-save-run.json` (exact args/hash/PID/natural exit), `native112-acceptance.json` (actual traces and log/image/save hashes), original input and stderr/stdout. Native slot is released.
