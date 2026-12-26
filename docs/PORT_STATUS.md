# 逐文件移植状态

由 `python tools/port_inventory.py` 生成；本表不是游戏功能验收报告。

- 上游：https://github.com/Anuken/Mindustry
- 固定提交：`19a0f40d44514f4802a8b79770456e7e32e34da0`
- 上游跟踪文件：4265
- 本地源码状态：{'matching': 4265}
- Java 源文件：871（包括平台入口、工具和上游测试源码）
- Rust 源文件：727
- Rust 盘点范围：`explicit_snapshot`（`target/verification/snapshot05a-src.json`）
- 未移植：316；部分移植：549；逐文件验收通过：6

`partial` 仅表示 Rust 文件通过 `// Source: ...` 声明了对应实现，不代表完整功能或编译通过。
Rust 文件来源关联不等于被 Cargo 编译：未接入 `mod` 树的文件也只记录为 `partial`。
`ported` 必须有绑定上游及 Rust 文件 SHA256 的人工验收记录；不由文件存在、编译或映射数量推断。
非 Java 文件保留为 `reference_only`，不计入 Rust 源码完成率。
包级/通配来源说明：3 条，单列为 `non_file_source_references`，不展开为逐文件映射。

| 上游模块 | Java 文件 | 未移植 | 部分移植 | 验收通过 |
| --- | ---: | ---: | ---: | ---: |
| android | 2 | 2 | 0 | 0 |
| annotations | 18 | 14 | 4 | 0 |
| core/ai | 30 | 4 | 26 | 0 |
| core/async | 4 | 0 | 4 | 0 |
| core/audio | 5 | 0 | 5 | 0 |
| core/content | 15 | 1 | 14 | 0 |
| core/core | 13 | 4 | 9 | 0 |
| core/ctype | 4 | 0 | 4 | 0 |
| core/editor | 28 | 23 | 5 | 0 |
| core/entities | 139 | 51 | 88 | 0 |
| core/game | 21 | 0 | 21 | 0 |
| core/graphics | 40 | 24 | 14 | 2 |
| core/input | 6 | 1 | 4 | 1 |
| core/io | 28 | 17 | 11 | 0 |
| core/logic | 36 | 4 | 32 | 0 |
| core/maps | 34 | 3 | 31 | 0 |
| core/mod | 24 | 11 | 13 | 0 |
| core/net | 15 | 8 | 7 | 0 |
| core/root | 2 | 1 | 1 | 0 |
| core/service | 3 | 0 | 3 | 0 |
| core/type | 34 | 4 | 28 | 2 |
| core/ui | 84 | 47 | 37 | 0 |
| core/world | 258 | 72 | 185 | 1 |
| desktop | 7 | 6 | 1 | 0 |
| ios | 1 | 1 | 0 | 0 |
| server | 2 | 2 | 0 | 0 |
| tests | 10 | 10 | 0 | 0 |
| tools | 8 | 6 | 2 | 0 |

完整逐文件路径、内容哈希、建议目标与实际 Rust 关联见 `port-manifest.json`。
建议目标只是分工导航，实际关联以源码注释为准。

## 后续集成已知缺口（check33，尚未根验收）

以下是第五快照发布后的工作树交接记录，不改变上方 `snapshot05a` 清单、六项 `ported` 审批或已发布运行证据。源码均对应固定上游；精确定位见 `FEATURE_MATRIX.md` 同编号条目，后续只逐项更新状态。

| 编号 | 源码要求与当前缺口 | Owner | 状态 |
| --- | --- | --- | --- |
| KG-01 | `TypeIO.readPlansQueueNet/readPlansQueue` 接受 null queue，`readPlan` 可返回 null entry。`Unit.plans` 尚不能表示这些状态，保存 / 同步路径仍报告 `Unsupported`；不能归一为空队列或删掉条目。 | world / io_net | 未关闭；canonical queue 表示与 IO 待接通。 |
| KG-02 | `TypeIO.readController` 返回真实 Player 对象；`UnitComp.controller` 保存对象引用并调用当前 controller。当前 PlayerController 仍仅存 ID；更新期间旧 controller 回插还可能覆盖同步回调设置的新 controller。 | architecture / upstream（identity 集成窗口） | 未关闭；对象身份与回调替换语义待接通。 |
| KG-03 | `UnitPayload.dump` 对同一 unit 执行 add / unloaded / unload event / spawn 通知，仍保留 payload 的 unit 引用；caller 随后才移除 parent 槽。当前缺回调期间 parent 槽与 World 中同一 Unit 的别名。 | command_ai / world | 未关闭；不能复制 Unit 或提前清槽。 |
| KG-04 | 非延迟 `Effect.create/add` 在满足创建条件的调用点立即创建 EffectState，共享实体 ID / group 顺序。当前 Combat effect 仍批量创建，未在原调用点取得身份并加入 group。 | graphics / entities | 未关闭；即时调用路径待接通。 |
| KG-05 | `Renderer` 使用 `Groups.draw.draw` 的真实混合 Seq 顺序和对象身份；当前强引用 `Groups.draw` 尚未接齐。按类型、按 ID 或扫描 `by_id` 均不等价。 | graphics，与强引用 group owner 协同 | 未关闭；完整绘制顺序未验收。 |
| KG-06 | 根 `diagnostic33-check.log` 曾报告 `exit_code=101`、81 errors / 78 warnings；更新的 `diagnostic34-check.log` 为 `exit_code=101`、46 core errors，详细分组见 `check34-diagnostics.json`。两者都是诊断轮，不是发布构建。 | architecture / root；按文件分给各 owner | diagnostic34 仍失败；本轮后续集成尚无新 native 验收。 |
| KG-07 | 原生成器的 freeQueue 是对象引用 Seq，可重复存放同一 allocation，Arc Pool.free 不去重。当前 Puddle remove → readd → remove / 同 handle 重复 free，与 retired body 独占移动模型不兼容。 | foundation 池 / 各实体 family；独立 canonical body / pool entry 集成窗口 | 未关闭；仅源码推导，尚无已复验场景，不记录为普通流程崩溃已证实。 |
| KG-08 | 原 DataPatcher 修改 ContentLoader 中原内容对象；现 UnitType 的 Arc::make_mut 在外部仍持有 Arc 时会 COW 克隆，旧引用观察不到新值。与 CombatDefinition 快照引用问题一起处理。 | architecture / world / types_content / platform_services；canonical mutable definition 集成窗口 | 未关闭；不在本窗口散加 Unsupported、get_mut / unwrap 替代对象模型。 |
| KG-09 | Space `Puddles.deposit` 用 source Tile 调 `source.team()`；当前 Tile.build 仅为 EntityId，Building 正从 World 借出期间该 lookup 看不到实体。直接查 detached building 也错误：回调可能已替换 tile 上的 occupant。 | world / building_identity / inventory：强 tile→当前 BuildingRef slot window | 未关闭；当前仍由 `world.build_at(source)` 查 team，detached/current-occupant 场景待身份槽接入。 |
