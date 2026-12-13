> Latest release build160 (Rust port), internal snapshot149a: fixed1973-file source; versioned desktop/Sound, Loadout and Surface acceptance. [SNAPSHOT149A](SNAPSHOT149A.md) records exact scope and matched delivery. Whole-game parity remains unfinished; visual approval is false.

> Latest release build160 (Rust port), internal snapshot136a: placement previews, representative liquid graphics, same-version local join/construction and bounded Fi operations have explicit acceptance. Snapshot136a is not the game build number. [SNAPSHOT136A](SNAPSHOT136A.md) records exact scope, limits and its own successful workspace/desktop/server builds.

> Latest134c: menu/Call, text editing, editor terrain and Chat observations retain their original130a?134c versions. Desktop134c and proven134a server/workspace reuse are separate evidence. [SNAPSHOT134C](SNAPSHOT134C.md) records exact scope and limits.

> Latest129a: production/defense and logic UI observations remain128a/128b; bounded GlobalVars API and startup are129a. [SNAPSHOT129A](SNAPSHOT129A.md) records exact scope, unverified branches and matched delivery.

> Latest126c: versioned GC/API/desktop evidence and actual command, Objective and mod-gate UI acceptance. [SNAPSHOT126C](SNAPSHOT126C.md). Full-game/all-mod parity remains incomplete.

> Latest125e: original ItemTurret ammo bar restored; actual Salvo empty/full/consumed states accepted. [SNAPSHOT125E](SNAPSHOT125E.md).

> Latest125d: campaign lifecycle UI and shared Console API increment; exact versioned native scope is in [SNAPSHOT125D](SNAPSHOT125D.md).

> Latest124b: six native Console read/mutation expressions accepted with changes restored; named-field scope and build reuse are documented in [SNAPSHOT124B](SNAPSHOT124B.md). Historical123g NOT_SENT remains unchanged.

> Latest123g: shared runtime objects and payload save/load work; exact current runtime acceptance and remaining scope are in [SNAPSHOT123G](SNAPSHOT123G.md). Console read/write was NOT_SENT.

> Latest 122c: Quasar transparent shields/hover and immediate Join opening accepted; HTTP server-list success, server connection, shield depletion and event/save semantics remain unverified. [SNAPSHOT122C](SNAPSHOT122C.md).

> Latest 117e: fixed desktop/server builds and actual Maze copper transport, minimap and developer phase counters accepted. Subsequent review of existing 115t captures measured zero core-panel drift; the repair is retained in 117e. General turret fidelity remains open. [SNAPSHOT117E](SNAPSHOT117E.md).

> Latest115u: actual Graphics-list wheel direction passed; conveyor source size corrected, carried-item visual acceptance pending. Hover/core/turret visuals remain unresolved. Root/bundle115u. [SNAPSHOT115U](SNAPSHOT115U.md).

> Latest115t: same-settings Join crash replay passed; core projection source fix included, visual acceptance pending; turret detail not fixed. Root/bundle115t. [SNAPSHOT115T](SNAPSHOT115T.md).

# 逐文件移植状态

由 `python tools/port_inventory.py` 生成；本表不是游戏功能验收报告。

- 上游：https://github.com/Anuken/Mindustry
- 固定提交：`19a0f40d44514f4802a8b79770456e7e32e34da0`
- 上游跟踪文件：4265
- 本地源码状态：{'matching': 4265}
- Java 源文件：871（包括平台入口、工具和上游测试源码）
- Rust 源文件：1225
- Rust 盘点范围：`explicit_snapshot`（`docs/snapshots/diagnostic115s-src.json`）
- 未移植：96；部分移植：775；逐文件验收通过：0

`partial` 仅表示 Rust 文件通过 `// Source: ...` 声明了对应实现，不代表完整功能或编译通过。
Rust 文件来源关联不等于被 Cargo 编译：未接入 `mod` 树的文件也只记录为 `partial`。
`ported` 必须有绑定上游及 Rust 文件 SHA256 的人工验收记录；不由文件存在、编译或映射数量推断。
非 Java 文件保留为 `reference_only`，不计入 Rust 源码完成率。
包级/通配来源说明：4 条，单列为 `non_file_source_references`，不展开为逐文件映射。

| 上游模块 | Java 文件 | 未移植 | 部分移植 | 验收通过 |
| --- | ---: | ---: | ---: | ---: |
| android | 2 | 0 | 2 | 0 |
| annotations | 18 | 10 | 8 | 0 |
| core/ai | 30 | 0 | 30 | 0 |
| core/async | 4 | 0 | 4 | 0 |
| core/audio | 5 | 0 | 5 | 0 |
| core/content | 15 | 1 | 14 | 0 |
| core/core | 13 | 0 | 13 | 0 |
| core/ctype | 4 | 0 | 4 | 0 |
| core/editor | 28 | 2 | 26 | 0 |
| core/entities | 139 | 18 | 121 | 0 |
| core/game | 21 | 0 | 21 | 0 |
| core/graphics | 40 | 4 | 36 | 0 |
| core/input | 6 | 1 | 5 | 0 |
| core/io | 28 | 2 | 26 | 0 |
| core/logic | 36 | 0 | 36 | 0 |
| core/maps | 34 | 1 | 33 | 0 |
| core/mod | 24 | 5 | 19 | 0 |
| core/net | 15 | 2 | 13 | 0 |
| core/root | 2 | 0 | 2 | 0 |
| core/service | 3 | 0 | 3 | 0 |
| core/type | 34 | 2 | 32 | 0 |
| core/ui | 84 | 14 | 70 | 0 |
| core/world | 258 | 13 | 245 | 0 |
| desktop | 7 | 6 | 1 | 0 |
| ios | 1 | 0 | 1 | 0 |
| server | 2 | 0 | 2 | 0 |
| tests | 10 | 10 | 0 | 0 |
| tools | 8 | 5 | 3 | 0 |

完整逐文件路径、内容哈希、建议目标与实际 Rust 关联见 `port-manifest.json`。
建议目标只是分工导航，实际关联以源码注释为准。

Latest milestone:115s. Fixed workspace check and desktop/server builds passed; actual loopback Maze construction, Evoke factory/release/continued runtime, two saved worlds and natural exits0/0 accepted. Complete AI behavior is not claimed. Active-Quit notice remains a known UI issue. Root/bundle are115s; no new wrapper native. See [SNAPSHOT115S](SNAPSHOT115S.md). Inventory mappings remain source associations.
