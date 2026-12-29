# Mindustry Rust 逐文件交接

**2026-12-29 · 移植中。** 先看[分区进度](#分区进度)，再按目录跳到文件；搜索类名也能直接定位。**没有整体验收的项目按未完成处理。**

- **基准**：`mindustry-yuanban/core/src/mindustry/` 全部 823 个 Java 文件优先；平台、服务端、注解处理器、工具、上游测试从 `reference/Mindustry/` 补 48 个，共 **871 个、不重复计数**。Δ 表示本地核心源码与较早参考版内容有变化（37 个），按本地版核。资源和 Arc 依赖不混入 Java 数。测试源码只作行为参考。
- **路径**：各表标题 + 第一列是原版相对路径。Rust 列相对 `crates/mindustry/src/`；`@desktop/` 等代表 `crates/desktop/src/` 等。只列主要切入点；拆分实现可继续搜索完整 Java 路径的 `Source:` 注释。
- **状态**：待定位＝未找到可靠对应；未实现＝已确认所述功能缺失；仅映射＝有代码线索，待核行为；已核部分＝已看所列原版与实现，可能仍有缺口；已补待验＝已改、待合入或验收；已验局部＝仅所列范围通过注明门槛；整体验收＝文件全部行为及实际调用链已验。每行只占一个状态，有新改动时优先标待验。待核方法是阅读入口，不表示同名方法缺失。
- **接力**：先查 `git status --short`、`git log origin/main --oneline`，避免重复改现有分支。优先续验改动中的游戏路径，再查缺失和 Δ，最后逐目录清理其余项。按原版入口跟到 Rust 的调用者、状态、绘制或网络落点。**直接更新对应行**的切入点、所核行为和下一步，同步调整小计/合计、下方发布记录；新增源码按目录补行，勿据编译、路径或推送直接勾整体验收。

## 已推送范围与下一步

以下批次均经隔离源码 `cargo check --workspace --locked` 并推送到 `origin/main`。这项验收只覆盖代码接入和编译；实际联机互通、存档往返和交互画面需按场景另记结果。

| 批次 | 已推送的范围 | 下一步验收 |
| :-- | :-- | :-- |
| 01 | 波次伤害与事件；地图上限、资源分块读取与设置恢复；管理请求、交互过滤与标记 | 对照波次清场、历史地图载入、桌面开房与专服同一操作 |
| 02 | 本地单位插值、逻辑全局文档、PNG 解码、力场及反弹归属 | 核现场控制权切换、地图目标脚本、资源图标与护盾交互 |
| 03 | 模组星球初始蓝图、控制器及波次；百科、像素化和语言设置事件 | 核两端载入结果、旧波次及设置触发时机 |
| 04 | 逻辑物品与载荷取放、移动射击预测、基地及 RTS 决策 | 核搬运同步、第一人称瞄准及波次派遣 |
| 05 | 消费者补丁、同步对象读写、激光钻头、处理器链接、死亡生成 | 核补丁撤销、迟到包、钻头预热及旧蓝图 |

本轮前已推送的天气同 ID 对象身份、队友建造预览、单位读档、失焦暂停与聊天等保留在对应行。旧版 `docs/PORT_STATUS.md` 属历史快照，不能据其统计当前进度。

## 分区进度

| 目录 | 文件 | 待定位 | 未实现 | 仅映射 | 已核部分 | 已补待验 | 已验局部 | 整体验收 |
| :-- | --: | --: | --: | --: | --: | --: | --: | --: |
| [core/root](#core-root) | 2 | 0 | 0 | 2 | 0 | 0 | 0 | 0 |
| [core/ai](#core-ai) | 30 | 0 | 0 | 21 | 5 | 1 | 3 | 0 |
| [core/async](#core-async) | 4 | 0 | 0 | 4 | 0 | 0 | 0 | 0 |
| [core/audio](#core-audio) | 5 | 0 | 0 | 5 | 0 | 0 | 0 | 0 |
| [core/content](#core-content) | 15 | 0 | 0 | 5 | 10 | 0 | 0 | 0 |
| [core/core](#core-core) | 13 | 0 | 0 | 8 | 1 | 4 | 0 | 0 |
| [core/ctype](#core-ctype) | 4 | 0 | 0 | 0 | 4 | 0 | 0 | 0 |
| [core/editor](#core-editor) | 28 | 1 | 0 | 21 | 2 | 3 | 1 | 0 |
| [core/entities](#core-entities) | 139 | 11 | 0 | 86 | 29 | 4 | 9 | 0 |
| [core/game](#core-game) | 21 | 0 | 0 | 13 | 4 | 2 | 2 | 0 |
| [core/graphics](#core-graphics) | 40 | 2 | 0 | 38 | 0 | 0 | 0 | 0 |
| [core/input](#core-input) | 6 | 0 | 0 | 3 | 0 | 2 | 1 | 0 |
| [core/io](#core-io) | 28 | 1 | 0 | 20 | 0 | 0 | 7 | 0 |
| [core/logic](#core-logic) | 36 | 0 | 0 | 25 | 5 | 0 | 6 | 0 |
| [core/maps](#core-maps) | 34 | 0 | 0 | 34 | 0 | 0 | 0 | 0 |
| [core/mod](#core-mod) | 24 | 2 | 3 | 12 | 0 | 0 | 7 | 0 |
| [core/net](#core-net) | 15 | 0 | 2 | 10 | 1 | 0 | 2 | 0 |
| [core/service](#core-service) | 3 | 0 | 0 | 3 | 0 | 0 | 0 | 0 |
| [core/type](#core-type) | 34 | 0 | 0 | 16 | 16 | 0 | 2 | 0 |
| [core/ui](#core-ui) | 84 | 3 | 1 | 69 | 2 | 6 | 3 | 0 |
| [core/world](#core-world) | 258 | 3 | 0 | 207 | 34 | 12 | 2 | 0 |
| [android](#android) | 2 | 0 | 0 | 2 | 0 | 0 | 0 | 0 |
| [desktop](#desktop) | 7 | 1 | 5 | 1 | 0 | 0 | 0 | 0 |
| [ios](#ios) | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 0 |
| [server](#server) | 2 | 0 | 0 | 2 | 0 | 0 | 0 | 0 |
| [annotations](#annotations) | 18 | 10 | 0 | 7 | 0 | 0 | 1 | 0 |
| [tests](#tests) | 10 | 10 | 0 | 0 | 0 | 0 | 0 | 0 |
| [tools](#tools) | 8 | 5 | 0 | 3 | 0 | 0 | 0 | 0 |
| **合计** | 871 | 49 | 11 | 618 | 113 | 34 | 46 | 0 |

## 逐文件记录

### core-root

#### `core/src/mindustry/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ClientLauncher.java` | 仅映射 | `@desktop/main.rs`<br>`@desktop/startup_launcher.rs` | 待核异步加载、启动完成与拖入文件 |
| `Vars.java` | 仅映射 | `@desktop/main.rs`<br>`@ios/startup.rs` | 待核启动设置和平台状态读入 |

### core-ai

#### `core/src/mindustry/ai/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Astar.java` | 仅映射 | `ai/astar.rs` | 待核 `pathfind`、`cost` |
| `BaseBuilderAI.java` | 已验局部 | `ai/base_builder_ai.rs`<br>`ai/team_runtime.rs` | 04：随机序列与核心类型判定 |
| `BaseRegistry.java` | 已核部分 | `ai/base_registry.rs` | 资源分组与排序 |
| `BlockIndexer.java` | 已补待验 | `ai/block_indexer.rs` | 子弹索敌接入空队伍及脱表建筑查询 |
| `ControlPathfinder.java` | 仅映射 | `ai/control_pathfinder.rs` | 待核 `updateTile`、`run` |
| `ItemUnitStance.java` | 仅映射 | `ai/item_unit_stance.rs` | 待核 `ItemUnitStance`、`all` |
| `PathfindQueue.java` | 仅映射 | `ai/pathfind_queue.rs` | 待核 `PathfindQueue`、`empty` |
| `Pathfinder.java` | 仅映射 | `ai/pathfinder.rs`<br>`ai/world_adapter.rs` | 待核 `updateTile`、`run` |
| `RtsAI.java` | 已验局部 | `ai/rts_ai.rs` | 04：随机序列、海军判定、战力及非头段不派令 |
| `UnitCommand.java` | 仅映射 | `ai/unit_command.rs` | 待核 `UnitCommand`、`localized` |
| `UnitGroup.java` | 仅映射 | `ai/unit_group.rs` | 待核 `calculateFormation`、`updateRaycast` |
| `UnitStance.java` | 仅映射 | `ai/unit_stance.rs` | 待核 `init`、`UnitStance` |
| `WaveSpawner.java` | 已验局部 | `ai/unit_wave_spawn_host.rs`<br>`ai/wave_spawner.rs` | 01：出生冲击统一范围伤害、死亡事件与建筑结算 |

#### `core/src/mindustry/ai/types/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AssemblerAI.java` | 仅映射 | `ai/types/assembler_ai.rs` | 待核 `updateMovement`、`inPosition` |
| `BoostAI.java` | 仅映射 | `ai/types/boost_ai.rs` | 待核 `updateUnit` |
| `BuilderAI.java` | 已核部分 | `ai/types/builder_ai.rs` | 已看目标路径；待核敌方炮塔索引及维修目标 |
| `CargoAI.java` | 仅映射 | `ai/types/cargo_ai.rs` | 待核 `updateMovement`、`findDropTarget` |
| `CommandAI.java` | 已核部分 | `ai/types/command_ai.rs`<br>`ai/types/command_runtime.rs` | 跟进指令与对象恢复；待核脱表炮塔反击目标 |
| `DefenderAI.java` Δ | 已核部分 | `ai/types/defender_ai.rs` | 跟随目标筛选、间距及无目标处理 |
| `FlyingAI.java` | 仅映射 | `ai/types/flying_ai.rs` | 待核 `updateMovement`、`findTarget` |
| `FlyingFollowAI.java` | 已核部分 | `ai/types/flying_follow_ai.rs` | 跟随目标筛选、间距及无目标处理 |
| `GroundAI.java` | 仅映射 | `ai/types/ground_ai.rs` | 待核 `updateMovement` |
| `HugAI.java` | 仅映射 | `ai/types/hug_ai.rs` | 待核 `updateMovement` |
| `LogicAI.java` | 仅映射 | `ai/types/logic_ai.rs` | 待核 `updateMovement`、`keepState` |
| `MinerAI.java` | 仅映射 | `ai/types/miner_ai.rs` | 待核 `updateMovement`、`stanceChanged` |
| `MissileAI.java` | 仅映射 | `ai/types/missile_ai.rs` | 待核 `updateMovement`、`resetTimers` |
| `NoAI.java` | 仅映射 | `ai/types/no_ai.rs` | 待核 `unit`、`isValidController` |
| `PrebuildAI.java` | 仅映射 | `ai/types/prebuild_ai.rs` | 待核 `updateMovement`、`sortPlans` |
| `RepairAI.java` | 仅映射 | `ai/types/repair_ai.rs` | 待核 `updateMovement`、`updateTargeting` |
| `SuicideAI.java` | 仅映射 | `ai/types/suicide_ai.rs` | 待核 `updateUnit`、`target` |

### core-async

#### `core/src/mindustry/async/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AsyncCore.java` | 仅映射 | `asyncs/async_core.rs`<br>`asyncs/avoidance_process.rs` | 待核 `AsyncCore`、`begin` |
| `AsyncProcess.java` | 仅映射 | `asyncs/async_process.rs` | 待核 `init`、`reset` |
| `AvoidanceProcess.java` | 仅映射 | `asyncs/avoidance_process.rs` | 待核 `init`、`reset` |
| `PhysicsProcess.java` | 仅映射 | `asyncs/physics_process.rs`<br>`asyncs/unit_physics.rs` | 待核 `update`、`init` |

### core-audio

#### `core/src/mindustry/audio/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AmbientSource.java` | 仅映射 | `audio/ambient_source.rs` | 待核 `isValid`、`shouldAmbientSound` |
| `MusicContainer.java` | 仅映射 | `audio/music_container.rs` | 待核 `get`、`MusicContainer` |
| `SoundControl.java` | 仅映射 | `audio/sound_control.rs`<br>`@desktop/effects.rs` | 待核 `update`、`run` |
| `SoundLoop.java` | 仅映射 | `audio/sound_loop.rs` | 待核 `update`、`SoundLoop` |
| `SoundPriority.java` | 仅映射 | `audio/sound_priority.rs` | 待核 `init`、`max` |

### core-content

#### `core/src/mindustry/content/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Blocks.java` Δ | 仅映射 | `content/blocks.rs`<br>`content/block_defenses.rs` | 待核 `load`、`LiquidBulletType` |
| `Bullets.java` | 已核部分 | `content/bullets.rs` | 6 种内置弹和闪电碰撞 |
| `ErekirTechTree.java` | 仅映射 | `content/erekir_tech_tree.rs`<br>`content/runtime_context.rs` | 待核 `load`、`rebalanceBullet` |
| `Fx.java` | 仅映射 | `content/fx.rs`<br>`@desktop/effect_assets.rs` | 待核定义、默认值和调用处 |
| `Items.java` | 已核部分 | `content/items.rs` | 22 项顺序、数值、两星球列表与差集 |
| `Liquids.java` | 已核部分 | `content/liquids.rs` | 11 项、共存和细胞液 |
| `Loadouts.java` | 已核部分 | `content/loadouts.rs` | 4 张蓝图及读入 |
| `Planets.java` | 已核部分 | `content/planets.rs`<br>`graphics/g3d/planet_mesh.rs` | 7 个星球、规则、网格与小行星参数 |
| `SectorPresets.java` | 仅映射 | `content/sector_presets.rs` | 待核 `load` |
| `SerpuloTechTree.java` | 仅映射 | `content/serpulo_tech_tree.rs` | 待核 `load` |
| `StatusEffects.java` | 已核部分 | `content/status_effects.rs` | 23 项数值及延迟亲和、相反注册 |
| `TeamEntries.java` | 已核部分 | `content/registry.rs`<br>`ui/dialogs/database_context.rs` | 原版 load 无内置项，内容表初始为空，数据库使用该表 |
| `TechTree.java` | 已核部分 | `content/tech_tree.rs`<br>`content/runtime_context.rs` | 节点、目标及进度保存 |
| `UnitTypes.java` | 已核部分 | `content/unit_types.rs`<br>`content/unit_types_naval.rs` | 原版无 Segmentc 的 EntityDef，未给同步包追加 parentId |
| `Weathers.java` | 已核部分 | `content/weathers.rs` | 6 项属性、风、声音与时长 |

### core-core

#### `core/src/mindustry/core/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ContentLoader.java` | 仅映射 | `core/content_loader.rs`<br>`content/registry.rs` | 待核 `init`、`load` |
| `Control.java` | 已核部分 | `@desktop/native_control.rs`<br>`@desktop/native_campaign.rs` | 待核桌面单机和房主 GameOver 消息、本地延迟重启、失败战役存档 |
| `FileTree.java` | 仅映射 | `core/file_tree.rs` | 待核 `get`、`addFile` |
| `GameState.java` | 仅映射 | `game/game_state.rs` | 待核 `boss`、`set` |
| `Logic.java` | 仅映射 | `core/logic.rs`<br>`core/campaign_runtime.rs` | 待核 `update`、`Logic` |
| `NetClient.java` | 已补待验 | `core/net_client.rs`<br>`@desktop/native_network.rs` | 状态包波次事件、聊天与连接生命周期，待验双端 |
| `NetServer.java` Δ | 已补待验 | `core/net_server.rs`<br>`modding/script_host.rs` | 01 已验管理请求；新增贴图增删、连接及管理脚本事件、聊天二次格式化 |
| `PerfCounter.java` | 仅映射 | `core/perf_counter.rs` | 待核 `add`、`begin` |
| `Platform.java` | 仅映射 | `core/net_client.rs`<br>`@desktop/native_network.rs` | 待核 `write`、`loadJar` |
| `Renderer.java` | 已补待验 | `@desktop/launch_render.rs`<br>`@desktop/renderer.rs` | 发射时隐藏计划配置；待核白色过场及规则背景纹理、星球背景 |
| `UI.java` | 已补待验 | `ui/mod.rs`<br>`ui/notifications.rs` | 提示、错误、对齐小窗、异常详情和启动遮罩，待验键盘及布局 |
| `Version.java` | 仅映射 | `core/version.rs` | 待核 `init`、`isAtLeast` |
| `World.java` | 仅映射 | `core/world.rs`<br>`core/sector_loader.rs` | 待核 `create`、`World` |

### core-ctype

#### `core/src/mindustry/ctype/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Content.java` | 已核部分 | `ctype/content.rs`<br>`ctype/content_value.rs` | ID 比较、来源、错误状态 |
| `ContentType.java` | 已核部分 | `ctype/content_type.rs` | 18 个序号、目录和映射 |
| `MappableContent.java` | 已核部分 | `ctype/mappable_content.rs` | 内容内部名 |
| `UnlockableContent.java` | 已核部分 | `ctype/unlockable_content.rs`<br>`graphics/unit_icons.rs` | 图标候选、本地与主机解锁判定、数据库页 |

### core-editor

#### `core/src/mindustry/editor/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BannedContentDialog.java` | 仅映射 | `ui/dialogs/banned_content_dialog.rs` | 待核 `show`、`build` |
| `DrawOperation.java` | 仅映射 | `editor/draw_operation.rs`<br>`editor/world_operation_target.rs` | 待核 `updateTile`、`isEmpty` |
| `EditorRenderer.java` | 已补待验 | `editor/editor_renderer.rs`<br>`editor/editor_sprite_cache.rs` | 复用地形渲染，60 格分块、旋转与层次、线性阴影和隔帧刷新 |
| `EditorSpriteCache.java` | 已补待验 | `editor/editor_renderer.rs`<br>`editor/editor_sprite_cache.rs` | 复用地形渲染，60 格分块、旋转与层次、线性阴影和隔帧刷新 |
| `EditorTile.java` | 仅映射 | `editor/editor_tile.rs` | 待核 `EditorTile`、`setFloor` |
| `EditorTool.java` | 仅映射 | `editor/editor_tool.rs` | 待核 `touched`、`touchedLine` |
| `MapEditor.java` | 仅映射 | `editor/map_editor.rs`<br>`editor/map_editor_renderer.rs` | 待核 `load`、`create` |
| `MapEditorDialog.java` | 仅映射 | `ui/dialogs/map_editor_dialog.rs`<br>`editor/map_load_dialog.rs` | 待核 `show`、`build` |
| `MapGenerateDialog.java` | 仅映射 | `ui/dialogs/map_generate_dialog.rs` | 待核 `update`、`apply` |
| `MapInfoDialog.java` | 仅映射 | `editor/map_info_dialog.rs`<br>`@desktop/map_info_editor.rs` | 待核 `setup`、`MapInfoDialog` |
| `MapLoadDialog.java` | 仅映射 | `editor/map_load_dialog.rs` | 待核 `MapLoadDialog`、`rebuild` |
| `MapLocalesDialog.java` | 仅映射 | `editor/map_locales_dialog.rs`<br>`editor/map_locales_model.rs` | 待核 `show`、`setup` |
| `MapObjectivesCanvas.java` | 仅映射 | `editor/map_objectives_canvas.rs` | 待核 `draw`、`MapObjectivesCanvas` |
| `MapObjectivesDialog.java` | 已验局部 | `@desktop/map_objectives_editor.rs`<br>`editor/map_objectives_dialog.rs` | 02：首次打开脚本即接全局变量及特效库 |
| `MapProcessorsDialog.java` | 仅映射 | `editor/map_processors_dialog.rs`<br>`editor/map_processors_context.rs` | 待核 `setup`、`MapProcessorsDialog` |
| `MapResizeDialog.java` | 仅映射 | `editor/map_resize_dialog.rs`<br>`@desktop/editor_image_import.rs` | 待核 `get`、`MapResizeDialog` |
| `MapView.java` | 已补待验 | `ui/dialogs/map_editor_dialog/map_view.rs`<br>`ui/dialogs/map_editor_dialog.rs` | 网格、笔刷、直线预览与中键移动 |
| `OperationStack.java` | 仅映射 | `editor/operation_stack.rs` | 待核 `OperationStack`、`clear` |
| `SectorGenerateDialog.java` | 仅映射 | `editor/sector_generate_dialog.rs`<br>`@desktop/sector_generate.rs` | 待核 `apply`、`setup` |
| `WaveGraph.java` | 已核部分 | `editor/wave_graph.rs` | 待补水平图例与双指缩放 |
| `WaveInfoDialog.java` | 仅映射 | `editor/wave_info_dialog.rs` | 待核 `setup`、`WaveInfoDialog` |

#### `core/src/mindustry/editor/data/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AssetView.java` | 待定位 | — | 待核 `build`、`buildButtons` |
| `MapAssetsDialog.java` | 仅映射 | `editor/map_assets_dialog.rs`<br>`@desktop/map_assets_editor.rs` | 待核 `MapAssetsDialog`、`changeType` |
| `MapAudioView.java` | 仅映射 | `@desktop/map_asset_audio.rs`<br>`editor/map_assets_dialog.rs` | 待核 `build`、`MapAudioView` |
| `MapBundlesView.java` | 仅映射 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 待核 `build`、`buildButtons` |
| `MapContentView.java` | 仅映射 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 待核 `build`、`buildButtons` |
| `MapImagesView.java` | 已核部分 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 图片重命名已复用资源路径规则 |
| `MapPatchesView.java` | 仅映射 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 待核 `build`、`buildButtons` |

### core-entities

#### `core/src/mindustry/entities/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Damage.java` | 已补待验 | `entities/combat_world.rs`<br>`entities/damage.rs` | 01 已验波次调用；新增溅射建筑结算先于状态，贯通排除区死亡事件 |
| `Effect.java` | 仅映射 | `entities/effect.rs`<br>`entities/decals.rs` | 待核 `init`、`create` |
| `EntityCollisions.java` | 仅映射 | `entities/entity_collisions.rs` | 待核 `moveCheck`、`move` |
| `EntityGroup.java` | 仅映射 | `entities/entity_group.rs`<br>`entities/all_group.rs` | 待核 `update`、`draw` |
| `EntityIndexer.java` | 待定位 | — | 待核 `change` |
| `Fires.java` | 仅映射 | `entities/fires.rs` | 待核 `create`、`set` |
| `GroupDefs.java` | 仅映射 | `entities/all_group.rs`<br>`entities/draw_group.rs` | 待核定义、默认值和调用处 |
| `Leg.java` | 仅映射 | `entities/comp/legs_comp.rs` | 候选；待核定义、默认值和调用处 |
| `LegDestroyData.java` | 仅映射 | `entities/effect.rs` | 候选；待核 `LegDestroyData` |
| `Lightning.java` Δ | 已核部分 | `entities/combat_world/context.rs`<br>`entities/lightning.rs` | 已核分支伤害倍率 |
| `Mover.java` | 仅映射 | `entities/mover.rs` | 待核 `move` |
| `Predict.java` Δ | 已核部分 | `entities/predict.rs`<br>`type_/weapon.rs` | 速度小于 0.01 或跟随瞄准时不计算提前量 |
| `Puddles.java` | 已核部分 | `entities/puddles.rs` | 既有太空液体弹按来源地块现占用对象取队伍 |
| `Sized.java` | 待定位 | — | 待核 `hitSize` |
| `TargetPriority.java` | 仅映射 | `entities/target_priority.rs` | 待核定义、默认值和调用处 |
| `UnitSorts.java` | 仅映射 | `entities/unit_sorts.rs` | 待核 `grouped` |
| `Units.java` | 已补待验 | `entities/combat_world/context.rs`<br>`entities/unit_creation.rs` | 追踪按阵营视野、大单位八点、建筑边沿及优先级选择 |

#### `core/src/mindustry/entities/abilities/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Ability.java` | 已核部分 | `entities/abilities/ability.rs`<br>`entities/unit_abilities.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `ArmorPlateAbility.java` | 已核部分 | `entities/abilities/armor_plate_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `EmptyDataAbility.java` | 已核部分 | `entities/abilities/empty_data_ability.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `EnergyFieldAbility.java` | 已核部分 | `entities/abilities/energy_field_ability.rs`<br>`entities/unit_ability_adapters.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `ForceFieldAbility.java` Δ | 已验局部 | `entities/abilities/force_field_ability.rs`<br>`entities/unit_abilities.rs` | 02：盾值上限、普通破盾与自爆特效参数类型 |
| `LiquidExplodeAbility.java` | 已核部分 | `entities/abilities/liquid_explode_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `LiquidRegenAbility.java` | 已核部分 | `entities/abilities/liquid_regen_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `MoveEffectAbility.java` | 已核部分 | `entities/abilities/move_effect_ability.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `MoveLightningAbility.java` | 已核部分 | `entities/abilities/move_lightning_ability.rs`<br>`entities/unit_ability_adapters.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `RegenAbility.java` | 已核部分 | `entities/abilities/regen_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `RepairFieldAbility.java` | 已核部分 | `entities/abilities/repair_field_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `ShieldArcAbility.java` | 已验局部 | `entities/unit_ability_adapters.rs`<br>`entities/unit_abilities.rs` | 02：反弹后转移单位归属、倍率，保留原始射手 |
| `ShieldRegenFieldAbility.java` | 已核部分 | `entities/abilities/shield_regen_field_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `SpawnDeathAbility.java` | 已验局部 | `entities/abilities/spawn_death_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 05：按实际对象设置出生朝向 |
| `StatusFieldAbility.java` | 已核部分 | `entities/abilities/status_field_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `SuppressionFieldAbility.java` | 已核部分 | `entities/abilities/suppression_field_ability.rs`<br>`entities/unit_ability_adapters.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `UnitSpawnAbility.java` | 已核部分 | `entities/abilities/unit_spawn_ability.rs`<br>`core/simulation_events.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |

#### `core/src/mindustry/entities/bullet/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ArtilleryBulletType.java` | 仅映射 | `entities/bullet/artillery_bullet_type.rs` | 待核 `update`、`ArtilleryBulletType` |
| `BasicBulletType.java` | 仅映射 | `entities/bullet/basic_bullet_type.rs` | 待核 `draw`、`load` |
| `BombBulletType.java` | 仅映射 | `entities/bullet/bomb_bullet_type.rs` | 待核 `BombBulletType` |
| `BulletType.java` Δ | 已补待验 | `entities/combat_world/context.rs`<br>`entities/bullet/bullet_type.rs` | 已核间接激光治疗；补追踪、穿透溅射、对己方受损建筑的治疗 |
| `ContinuousBulletType.java` | 仅映射 | `entities/bullet/continuous_bullet_type.rs` | 待核 `update`、`init` |
| `ContinuousFlameBulletType.java` | 仅映射 | `entities/bullet/continuous_flame_bullet_type.rs` | 待核 `draw`、`ContinuousFlameBulletType` |
| `ContinuousLaserBulletType.java` | 仅映射 | `entities/bullet/continuous_laser_bullet_type.rs` | 待核 `draw`、`ContinuousLaserBulletType` |
| `EmpBulletType.java` | 仅映射 | `entities/bullet/emp_bullet_type.rs` | 待核 `hit` |
| `EmptyBulletType.java` | 仅映射 | `entities/bullet/empty_bullet_type.rs` | 待核 `EmptyBulletType` |
| `ExplosionBulletType.java` | 仅映射 | `entities/bullet/explosion_bullet_type.rs` | 待核 `ExplosionBulletType` |
| `FireBulletType.java` | 仅映射 | `entities/bullet/fire_bullet_type.rs` | 待核 `update`、`draw` |
| `FlakBulletType.java` | 仅映射 | `entities/bullet/flak_bullet_type.rs` | 待核 `update`、`FlakBulletType` |
| `InterceptorBulletType.java` | 仅映射 | `entities/bullet/interceptor_bullet_type.rs` | 待核 `update`、`InterceptorBulletType` |
| `LaserBoltBulletType.java` | 仅映射 | `entities/bullet/laser_bolt_bullet_type.rs` | 待核 `draw`、`LaserBoltBulletType` |
| `LaserBulletType.java` | 仅映射 | `entities/bullet/laser_bullet_type.rs` | 待核 `draw`、`init` |
| `LightningBulletType.java` | 仅映射 | `entities/bullet/lightning_bullet_type.rs` | 待核 `init`、`LightningBulletType` |
| `LiquidBulletType.java` | 仅映射 | `entities/bullet/liquid_bullet_type.rs` | 待核 `update`、`draw` |
| `MassDriverBolt.java` | 仅映射 | `entities/bullet/mass_driver_bolt.rs`<br>`entities/combat_world/mass_driver.rs` | 待核 `update`、`MassDriverBolt` |
| `MissileBulletType.java` | 仅映射 | `entities/bullet/missile_bullet_type.rs` | 待核 `MissileBulletType` |
| `MultiBulletType.java` | 仅映射 | `entities/bullet/multi_bullet_type.rs` | 待核 `MultiBulletType`、`estimateDPS` |
| `PointBulletType.java` | 已核部分 | `entities/bullet/point_bullet_type.rs` | 创建即命中，最近合规单位筛选 |
| `PointLaserBulletType.java` | 仅映射 | `entities/bullet/point_laser_bullet_type.rs` | 待核 `update`、`draw` |
| `RailBulletType.java` | 仅映射 | `entities/bullet/rail_bullet_type.rs` | 待核 `init`、`RailBulletType` |
| `SapBulletType.java` | 仅映射 | `entities/bullet/sap_bullet_type.rs` | 待核 `draw`、`init` |
| `ShrapnelBulletType.java` | 仅映射 | `entities/bullet/shrapnel_bullet_type.rs` | 待核 `draw`、`init` |
| `SpaceLiquidBulletType.java` | 仅映射 | `entities/bullet/space_liquid_bullet_type.rs` | 待核 `draw`、`SpaceLiquidBulletType` |

#### `core/src/mindustry/entities/comp/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockUnitComp.java` | 仅映射 | `entities/comp/block_unit_comp.rs`<br>`world/blocks/defense/block_unit_world.rs` | 待核 `update`、`tile` |
| `BuilderComp.java` | 仅映射 | `entities/comp/builder_comp.rs`<br>`@desktop/native_builder_plan.rs` | 待核 `update`、`canBuild` |
| `BuildingComp.java` | 仅映射 | `@desktop/native_building_config.rs`<br>`core/runtime_context.rs` | 待核 `updateTile`、`update` |
| `BuildingTetherComp.java` | 仅映射 | `entities/comp/building_tether_comp.rs` | 待核 `update` |
| `BulletComp.java` | 仅映射 | `entities/comp/bullet_comp.rs`<br>`entities/combat_world.rs` | 待核 `update`、`draw` |
| `ChildComp.java` | 仅映射 | `entities/comp/child_comp.rs`<br>`world/blocks/units/repair_turret_parent.rs` | 待核 `update`、`add` |
| `CrawlComp.java` | 仅映射 | `entities/comp/crawl_comp.rs`<br>`entities/unit_creation.rs` | 待核 `update`、`solidity` |
| `DamageComp.java` | 仅映射 | `entities/comp/damage_comp.rs` | 待核定义、默认值和调用处 |
| `DecalComp.java` | 仅映射 | `entities/comp/decal_comp.rs`<br>`entities/decals.rs` | 待核 `draw`、`clipSize` |
| `DrawComp.java` | 待定位 | — | 待核 `draw`、`clipSize` |
| `EffectStateComp.java` | 仅映射 | `@desktop/effects.rs`<br>`entities/effect/effect_state.rs` | 待核 `draw`、`clipSize` |
| `ElevationMoveComp.java` | 仅映射 | `entities/comp/vel_comp.rs` | 待核 `solidity` |
| `EntityComp.java` | 仅映射 | `entities/unit_creation.rs`<br>`entities/unit_ref.rs` | 待核 `update`、`read` |
| `FireComp.java` | 已验局部 | `io/world_entity_sync.rs`<br>`io/world_entity_save.rs` | 05：同步组对象读写快照与存档，保留同 ID 引用及迟到包移除语义 |
| `HealthComp.java` | 仅映射 | `entities/comp/health_comp.rs`<br>`world/blocks/defense/block_unit_world.rs` | 待核 `update`、`isValid` |
| `HitboxComp.java` | 仅映射 | `entities/comp/hitbox_comp.rs`<br>`entities/unit_creation.rs` | 待核 `update`、`add` |
| `ItemsComp.java` | 仅映射 | `entities/comp/unit_comp.rs` | 待核 `update`、`itemCapacity` |
| `LaunchCoreComp.java` | 待定位 | — | 待核 `update`、`draw` |
| `LegsComp.java` | 已核部分 | `entities/unit_world.rs`<br>`entities/comp/legs_comp.rs` | 待补摧毁时的腿部特效 |
| `MechComp.java` | 已验局部 | `io/entity_sync.rs`<br>`entities/comp/mech_comp.rs` | 02：本地单位消费同步值但保持本地位姿，插值两端归当前值 |
| `MinerComp.java` | 仅映射 | `entities/comp/miner_comp.rs` | 待核 `update`、`canMine` |
| `OwnerComp.java` | 仅映射 | `entities/comp/owner_comp.rs` | 待核定义、默认值和调用处 |
| `PayloadComp.java` | 已核部分 | `entities/unit_world.rs`<br>`entities/comp/payload_comp.rs` | 待核死亡载荷爆炸规则接入 |
| `PhysicsComp.java` | 仅映射 | `entities/comp/physics_comp.rs` | 待核 `mass`、`impulse` |
| `PlayerComp.java` | 已补待验 | `net/call.rs`<br>`@desktop/native_placement.rs` | 01 已验交互反馈；另补 MOTD；既有队友预览与悬停 |
| `PosComp.java` | 已验局部 | `io/entity_sync.rs`<br>`io/player_serialization.rs` | 02：本地单位消费同步值但保持本地位姿，插值两端归当前值 |
| `PosTeamDef.java` | 待定位 | — | 待核定义、默认值和调用处 |
| `PowerGraphUpdaterComp.java` | 待定位 | — | 待核 `update` |
| `PuddleComp.java` | 已验局部 | `io/world_entity_sync.rs`<br>`io/world_entity_save.rs` | 05：同步组对象读写快照与存档，保留同 ID 引用及迟到包移除语义 |
| `RotComp.java` | 已验局部 | `io/entity_sync.rs`<br>`entities/comp/rot_comp.rs` | 02：本地单位消费同步值但保持本地位姿，插值两端归当前值 |
| `SegmentComp.java` | 仅映射 | `entities/comp/segment_comp.rs`<br>`entities/unit_world.rs` | 待核 `update`、`isHead` |
| `ShieldComp.java` | 仅映射 | `entities/comp/shield_comp.rs`<br>`entities/unit_combat_access.rs` | 待核 `update`、`damage` |
| `ShielderComp.java` | 待定位 | — | 待核 `absorb` |
| `StatusComp.java` | 仅映射 | `entities/comp/status_comp.rs`<br>`entities/unit_combat_access.rs` | 待核 `update`、`apply` |
| `SyncComp.java` | 仅映射 | `entities/world_labels.rs`<br>`io/entity_sync.rs` | 待核 `update`、`readSync` |
| `TankComp.java` | 仅映射 | `entities/comp/tank_comp.rs`<br>`entities/comp/unit_comp.rs` | 待核 `update`、`floorSpeedMultiplier` |
| `TargetDummyComp.java` | 仅映射 | `entities/comp/target_dummy_comp.rs` | 待核 `update`、`rawDamage` |
| `TeamComp.java` | 仅映射 | `entities/comp/team_comp.rs` | 待核 `cheating`、`inFogTo` |
| `TimedComp.java` | 仅映射 | `entities/comp/timed_comp.rs`<br>`entities/comp/fire_comp.rs` | 待核 `update`、`fin` |
| `TimedKillComp.java` | 待定位 | — | 待核 `update`、`fin` |
| `TimerComp.java` | 仅映射 | `entities/comp/timer_comp.rs` | 待核 `timer` |
| `UnderwaterMoveComp.java` | 仅映射 | `entities/comp/underwater_move_comp.rs` | 待核 `draw`、`collisionLayer` |
| `UnitComp.java` | 已核部分 | `entities/comp/unit_comp.rs`<br>`io/entity_save.rs` | 既有读档按实体恢复移动和指令；已核感知状态时长与 hasEffect |
| `UnitTetherComp.java` | 待定位 | — | 待核 `update`、`afterRead` |
| `VelComp.java` | 仅映射 | `entities/comp/vel_comp.rs` | 待核 `update`、`solidity` |
| `WaterCrawlComp.java` | 待定位 | — | 待核 `solidity`、`onSolid` |
| `WaterMoveComp.java` | 仅映射 | `entities/comp/water_move_comp.rs`<br>`entities/unit_creation.rs` | 待核 `update`、`draw` |
| `WeaponsComp.java` | 仅映射 | `entities/comp/unit_comp.rs` | 待核 `update`、`setWeaponRotation` |
| `WorldLabelComp.java` | 已验局部 | `io/world_entity_sync.rs`<br>`io/world_entity_save.rs` | 05：同步组对象读写快照与存档，保留同 ID 引用及迟到包移除语义 |

#### `core/src/mindustry/entities/effect/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ExplosionEffect.java` | 仅映射 | `entities/effect/explosion_effect.rs`<br>`content/unit_types/effects.rs` | 待核 `ExplosionEffect` |
| `MultiEffect.java` | 仅映射 | `entities/effect.rs` | 待核 `create`、`MultiEffect` |
| `NoiseEffect.java` | 仅映射 | `entities/effect/noise_effect.rs`<br>`graphics/env_renderers.rs` | 待核 `render`、`drawNoiseLayers` |
| `ParticleEffect.java` | 仅映射 | `entities/effect/particle_effect.rs` | 待核 `init`、`render` |
| `RadialEffect.java` | 仅映射 | `entities/effect.rs` | 待核 `create`、`RadialEffect` |
| `SeqEffect.java` | 仅映射 | `entities/effect/seq_effect.rs` | 待核 `init`、`SeqEffect` |
| `SoundEffect.java` | 待定位 | — | 待核 `init`、`create` |
| `TriangleEffect.java` | 仅映射 | `entities/effect/triangle_effect.rs` | 待核 `init`、`render` |
| `WaveEffect.java` | 仅映射 | `entities/effect/wave_effect.rs`<br>`content/unit_types.rs` | 待核 `init`、`render` |
| `WrapEffect.java` | 仅映射 | `entities/effect.rs` | 待核 `init`、`create` |

#### `core/src/mindustry/entities/part/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `DrawPart.java` | 仅映射 | `entities/part/draw_part.rs` | 待核 `apply`、`draw` |
| `EffectSpawnerPart.java` | 仅映射 | `entities/part/effect_spawner_part.rs` | 待核 `draw` |
| `FlarePart.java` | 仅映射 | `entities/part/flare_part.rs` | 待核 `draw`、`load` |
| `HaloPart.java` | 仅映射 | `entities/part/halo_part.rs` | 待核 `draw`、`load` |
| `HoverPart.java` | 仅映射 | `entities/part/hover_part.rs` | 待核 `draw`、`load` |
| `RegionPart.java` | 仅映射 | `entities/part/region_part.rs` | 待核 `draw`、`load` |
| `ShapePart.java` | 仅映射 | `entities/part/shape_part.rs` | 待核 `draw`、`load` |

#### `core/src/mindustry/entities/pattern/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ShootAlternate.java` | 已核部分 | `entities/pattern/shoot_alternate.rs` | 已核射击变换、延迟和回调顺序；调用见武器与炮塔 |
| `ShootBarrel.java` | 已核部分 | `entities/pattern/shoot_barrel.rs` | 已核射击变换、延迟和回调顺序；调用见武器与炮塔 |
| `ShootHelix.java` | 已核部分 | `entities/pattern/shoot_helix.rs` | 已核射击变换、延迟和回调顺序；调用见武器与炮塔 |
| `ShootMulti.java` | 已核部分 | `entities/pattern/shoot_multi.rs` | 已核射击变换、延迟和回调顺序；调用见武器与炮塔 |
| `ShootPattern.java` | 已核部分 | `entities/pattern/shoot_pattern.rs` | 已核射击变换、延迟和回调顺序；调用见武器与炮塔 |
| `ShootSine.java` | 已核部分 | `entities/pattern/shoot_sine.rs` | 已核射击变换、延迟和回调顺序；调用见武器与炮塔 |
| `ShootSpread.java` | 已核部分 | `entities/pattern/shoot_spread.rs` | 已核射击变换、延迟和回调顺序；调用见武器与炮塔 |
| `ShootSummon.java` | 已核部分 | `entities/pattern/shoot_summon.rs` | 已核射击变换、延迟和回调顺序；调用见武器与炮塔 |

#### `core/src/mindustry/entities/units/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AIController.java` | 仅映射 | `entities/units/ai_controller.rs`<br>`io/entity_sync.rs` | 待核 `updateMovement`、`init` |
| `BuildPlan.java` | 仅映射 | `entities/units/build_plan.rs` | 待核 `BuildPlan`、`placeable` |
| `StatusEntry.java` | 仅映射 | `entities/units/status_entry.rs` | 待核 `set` |
| `UnitController.java` | 仅映射 | `entities/units/unit_controller.rs` | 待核 `unit`、`hit` |
| `WeaponMount.java` | 仅映射 | `entities/units/weapon_mount.rs` | 待核 `WeaponMount` |

### core-game

#### `core/src/mindustry/game/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AttackIndicators.java` | 已核部分 | `game/attack_indicators.rs` | 已核攻击指示更新 |
| `CampaignRules.java` | 仅映射 | `game/campaign_rules.rs`<br>`core/campaign_runtime.rs` | 待核 `apply` |
| `CampaignStats.java` | 仅映射 | `game/campaign_stats.rs`<br>`game/stats_json.rs` | 待核定义、默认值和调用处 |
| `Difficulty.java` | 仅映射 | `game/difficulty.rs` | 待核 `info`、`localized` |
| `EventType.java` | 仅映射 | `game/event_type.rs`<br>`core/simulation_events.rs` | 待核 `AtlasPackEvent`、`DataPatchLoadEvent` |
| `FogControl.java` | 已核部分 | `game/fog_control.rs` | 已核主体；待核无头服运行路径 |
| `GameStats.java` | 仅映射 | `game/game_stats.rs`<br>`game/stats_json.rs` | 待核 `getPlaced`、`getDestroyed` |
| `Gamemode.java` | 仅映射 | `game/gamemode.rs` | 待核 `apply`、`valid` |
| `MapMarkers.java` | 仅映射 | `game/map_markers.rs` | 待核 `read`、`write` |
| `MapObjectives.java` | 已补待验 | `game/map_objectives.rs`<br>`@desktop/logic_gpu.rs` | 已核更新、文字及 JSON；调整画布和显示器纹理更新 |
| `Objectives.java` | 仅映射 | `game/objectives.rs` | 待核 `display`、`build` |
| `Rules.java` | 已补待验 | `game/rules_json.rs`<br>`game/rules.rs` | 已核队伍规则默认值及倍率，开放原地读取供专服调用 |
| `Saves.java` | 仅映射 | `game/saves.rs`<br>`@desktop/capture_save.rs` | 待核 `update`、`load` |
| `Schematic.java` | 仅映射 | `game/schematic.rs` | 待核 `Schematic`、`powerProduction` |
| `Schematics.java` | 仅映射 | `game/schematics.rs`<br>`game/schematics_generation.rs` | 待核 `read`、`write` |
| `SectorInfo.java` | 仅映射 | `game/sector_info.rs` | 待核 `update`、`write` |
| `SpawnGroup.java` | 已验局部 | `game/spawn_group.rs`<br>`ai/unit_wave_spawn_host.rs` | 03：旧单位映射、内部过滤、大小写、字符串数值及旧首领效果 |
| `Team.java` | 已核部分 | `game/team.rs` | 已核队伍主体；待核切换及清理边界 |
| `Teams.java` | 已核部分 | `game/teams.rs`<br>`game/team_cleanup.rs` | 已核队伍主体；待核切换及清理边界 |
| `Universe.java` | 仅映射 | `game/universe.rs`<br>`core/campaign_runtime.rs` | 待核 `update`、`load` |
| `Waves.java` | 已验局部 | `game/waves.rs` | 03：模组批量录入；另核默认编组和过程式波次 |

### core-graphics

#### `core/src/mindustry/graphics/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockRenderer.java` | 仅映射 | `graphics/block_renderer.rs`<br>`@desktop/darkness_gpu.rs` | 待核 `BlockRenderer`、`recacheBuilding` |
| `BuildingCacheLayer.java` | 仅映射 | `graphics/building_cache_layer.rs` | 待核枚举值、顺序和使用处 |
| `CacheLayer.java` | 仅映射 | `graphics/cache_layer.rs` | 待核 `init`、`add` |
| `CubemapMesh.java` | 仅映射 | `@desktop/planet_gpu.rs` | 待核 `CubemapMesh`、`setCubemap` |
| `DebugCollisionRenderer.java` | 仅映射 | `graphics/debug_collision_renderer.rs` | 待核 `draw` |
| `Drawf.java` | 仅映射 | `graphics/drawf.rs` | 待核 `text`、`checkBleed` |
| `EnvRenderers.java` | 仅映射 | `graphics/env_renderers.rs`<br>`@desktop/env_renderers_gpu.rs` | 待核 `init` |
| `FloorRenderer.java` Δ | 仅映射 | `graphics/floor_renderer.rs` | 待核 `draw`、`FloorRenderer` |
| `FogRenderer.java` | 仅映射 | `graphics/fog_renderer.rs`<br>`@desktop/fog_gpu.rs` | 待核 `FogRenderer`、`handleEvent` |
| `IntelGpuCheck.java` | 仅映射 | `@desktop/intel_gpu_check.rs` | 待核 `init`、`wasIntel` |
| `InverseKinematics.java` | 仅映射 | `graphics/inverse_kinematics.rs` | 待核 `solve` |
| `Layer.java` | 仅映射 | `graphics/layer.rs` | 待核定义、默认值和调用处 |
| `LightRenderer.java` | 仅映射 | `graphics/light_renderer.rs`<br>`@desktop/light_gpu.rs` | 待核 `draw`、`add` |
| `LoadRenderer.java` | 仅映射 | `graphics/load_renderer.rs`<br>`@desktop/load_renderer_gpu.rs` | 待核 `draw`、`dispose` |
| `Lod.java` | 仅映射 | `graphics/lod.rs` | 待核 `update` |
| `MenuRenderer.java` | 仅映射 | `graphics/menu_renderer.rs` | 待核 `MenuRenderer`、`generate` |
| `MinimapRenderer.java` | 仅映射 | `graphics/minimap_renderer.rs`<br>`@desktop/fog_gpu.rs` | 待核 `update`、`MinimapRenderer` |
| `MultiPacker.java` | 仅映射 | `@desktop/mod_atlas.rs` | 待核 `get`、`MultiPacker` |
| `NvGpuInfo.java` | 仅映射 | `@desktop/nv_gpu_info.rs` | 待核 `getMaxMemoryKB`、`getAvailableMemoryKB` |
| `OverlayRenderer.java` | 仅映射 | `graphics/building_selection.rs`<br>`@desktop/native_building_selection.rs` | 待核 `OverlayRenderer`、`updateCoreEdges` |
| `Pal.java` | 仅映射 | `graphics/pal.rs` | 待核定义、默认值和调用处 |
| `ParticleRenderer.java` | 待定位 | — | 待核 `update`、`count` |
| `Pixelator.java` | 仅映射 | `graphics/pixelator.rs`<br>`@desktop/pixelator_gpu.rs` | 待核 `drawPixelate`、`register` |
| `Shaders.java` | 仅映射 | `@desktop/construct_gpu.rs`<br>`@desktop/env_renderers_gpu.rs` | 待核 `apply`、`init` |
| `Trail.java` | 仅映射 | `graphics/trail.rs` | 待核 `update`、`draw` |
| `Voronoi.java` | 仅映射 | `graphics/voronoi.rs` | 待核 `generate`、`generateVoronoi` |

#### `core/src/mindustry/graphics/g3d/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `GenericMesh.java` | 待定位 | — | 待核 `render` |
| `HexMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `HexMesh`、`preRender` |
| `HexMesher.java` | 仅映射 | `graphics/g3d/mesh_builder.rs` | 候选；待核 `getHeight`、`getColor` |
| `HexSkyMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `HexSkyMesh`、`getHeight` |
| `MatMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `MatMesh`、`render` |
| `MeshBuilder.java` | 仅映射 | `graphics/g3d/mesh_builder.rs` | 待核 `buildIcosphere`、`buildPlanetGrid` |
| `MultiMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `MultiMesh`、`render` |
| `NoiseMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `NoiseMesh`、`getHeight` |
| `PlanetGrid.java` | 仅映射 | `graphics/g3d/planet_grid.rs` | 待核 `create`、`PlanetGrid` |
| `PlanetMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `PlanetMesh`、`preRender` |
| `PlanetParams.java` | 仅映射 | `graphics/g3d/planet_params.rs` | 待核定义、默认值和调用处 |
| `PlanetRenderer.java` | 仅映射 | `graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 待核 `PlanetRenderer`、`render` |
| `ShaderSphereMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `ShaderSphereMesh` |
| `SunMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `SunMesh`、`getHeight` |

### core-input

#### `core/src/mindustry/input/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Binding.java` | 仅映射 | `input/binding.rs` | 待核 `init` |
| `DesktopInput.java` | 已补待验 | `input/desktop_input.rs`<br>`input/command_selection_keyboard.rs` | 既有失焦暂停及传送带寻路；新增 Ctrl/Cmd 结束未开工拖放时配置计划 |
| `InputHandler.java` Δ | 已补待验 | `input/input_handler.rs`<br>`core/net_server.rs` | 01 已验位置标记过滤；另补点地块时关闭计划配置 |
| `MobileInput.java` | 已验局部 | `input/mobile_input/movement.rs`<br>`input/mobile_input.rs` | 04：辅助瞄准采用实际子弹预测规则 |
| `PlaceMode.java` | 仅映射 | `input/place_mode.rs` | 待核枚举值、顺序和使用处 |
| `Placement.java` | 仅映射 | `input/placement.rs` | 待核 `unlockedNow`、`positionsValid` |

### core-io

#### `core/src/mindustry/io/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `JsonIO.java` | 仅映射 | `io/json_io.rs`<br>`io/ubjson.rs` | 待核 `read`、`write` |
| `MapIO.java` | 仅映射 | `io/map_io.rs`<br>`editor/map_editor.rs` | 待核 `create`、`isImage` |
| `SaveFileReader.java` | 仅映射 | `io/save_file_reader.rs` | 待核 `read`、`write` |
| `SaveIO.java` | 仅映射 | `io/save_io.rs`<br>`io/save_runtime.rs` | 待核 `write`、`load` |
| `SaveMeta.java` | 仅映射 | `io/save_meta.rs` | 待核 `SaveMeta`、`isMap` |
| `SaveOptions.java` | 仅映射 | `io/save_options.rs` | 待核定义、默认值和调用处 |
| `SavePreviewLoader.java` | 仅映射 | `@desktop/minimap_gpu.rs` | 待核 `SavePreviewLoader`、`loadAsync` |
| `SaveReadState.java` | 仅映射 | `io/save_runtime_meta.rs` | 待核 `SaveReadState` |
| `SaveVersion.java` Δ | 已验局部 | `io/save_version.rs`<br>`io/building_save.rs` | 01：尺寸限制 8192，分块消费后筛选资产路径；已有 name 优先 |
| `TypeIO.java` Δ | 已验局部 | `io/type_io.rs`<br>`io/entity_sync.rs` | 01：管理请求对象读取；02：受控单位同步。已核有符号旋转与计划空槽 |

#### `core/src/mindustry/io/versions/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `LegacyIO.java` | 已验局部 | `game/spawn_group.rs` | 03：12 个旧单位名映射接入规则，续核旧服列表 |
| `LegacyRegionSaveVersion.java` | 待定位 | — | 待核 `read`、`LegacyRegionSaveVersion` |
| `LegacySaveVersion.java` Δ | 已验局部 | `io/save_version.rs`<br>`io/save_legacy.rs` | 01：旧地图共享尺寸限制 8192 |
| `LegacySaveVersion2.java` | 仅映射 | `io/save_legacy.rs`<br>`io/world_entity_io.rs` | 待核 `LegacySaveVersion2`、`readWorldEntities` |
| `Save1.java` | 仅映射 | `io/save_legacy.rs` | 待核 `Save1`、`readEntities` |
| `Save10.java` | 仅映射 | `io/save_legacy.rs` | 待核 `Save10` |
| `Save11.java` Δ | 已验局部 | `io/data_patches.rs`<br>`io/save_legacy.rs` | 01：旧补丁和图片按实际读出量分块读取 |
| `Save12.java` Δ | 已验局部 | `io/data_patches.rs`<br>`io/save_legacy.rs` | 01：补丁图片分块读，完整消费后筛除无效路径 |
| `Save13.java` | 仅映射 | `io/save_legacy.rs` | 待核 `Save13` |
| `Save2.java` | 仅映射 | `io/save_legacy.rs` | 待核 `Save2`、`readEntities` |
| `Save3.java` | 仅映射 | `io/save_legacy.rs` | 待核 `Save3`、`readEntities` |
| `Save4.java` | 仅映射 | `io/save_legacy.rs` | 待核 `Save4`、`readEntities` |
| `Save5.java` | 仅映射 | `io/save_legacy.rs` | 待核 `Save5` |
| `Save6.java` | 仅映射 | `io/save_legacy.rs` | 待核 `Save6` |
| `Save7.java` | 仅映射 | `io/save_legacy.rs` | 待核 `Save7` |
| `Save8.java` | 仅映射 | `io/save_legacy.rs` | 待核 `Save8` |
| `Save9.java` | 仅映射 | `io/save_legacy.rs` | 待核 `Save9` |
| `ShortChunkSaveVersion.java` Δ | 已验局部 | `io/save_version.rs`<br>`io/save_legacy.rs` | 01：旧地图共享尺寸限制 8192 |

### core-logic

#### `core/src/mindustry/logic/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ConditionOp.java` | 已核部分 | `logic/condition_op.rs` | 运算与严格比较分支 |
| `Controllable.java` | 仅映射 | `logic/controllable.rs` | 待核 `control`、`team` |
| `CutsceneAction.java` | 仅映射 | `logic/cutscene_action.rs` | 待核枚举值、顺序和使用处 |
| `FetchType.java` | 仅映射 | `logic/fetch_type.rs` | 待核枚举值、顺序和使用处 |
| `GlobalVars.java` | 已验局部 | `logic/global_vars.rs` | 02：实时有序注册、隐藏与特权、重复项、按引用移除 |
| `GlobalVarsDialog.java` | 已验局部 | `ui/dialogs/logic_dialog.rs`<br>`ui/logic/global_entries.rs` | 02：处理器和地图目标共用实时全局文档及状态别名 |
| `LAccess.java` | 仅映射 | `logic/l_access.rs` | 待核枚举值、顺序和使用处 |
| `LAssembler.java` | 已验局部 | `logic/l_assembler.rs` | 02：共用状态别名解析 |
| `LCanvas.java` | 仅映射 | `ui/logic/l_canvas.rs`<br>`ui/logic/mod.rs` | 待核 `draw`、`load` |
| `LCategory.java` | 仅映射 | `logic/l_category.rs` | 待核 `LCategory`、`localized` |
| `LDrawable.java` | 仅映射 | `logic/l_drawable.rs` | 待核 `draw`、`drawable` |
| `LExecutor.java` | 已验局部 | `logic/unit_control.rs`<br>`logic/payload_control.rs` | 04：物品转移、取放载荷保留原对象、读取状态持续时间 |
| `LLocate.java` | 仅映射 | `logic/l_locate.rs` | 待核枚举值、顺序和使用处 |
| `LMarkerControl.java` | 仅映射 | `logic/l_marker_control.rs` | 待核枚举值、顺序和使用处 |
| `LParser.java` Δ | 已验局部 | `logic/l_parser.rs` | 02：共用状态别名解析 |
| `LPrintable.java` | 仅映射 | `logic/l_printable.rs` | 待核 `printable`、`print` |
| `LReadable.java` | 仅映射 | `logic/l_readable.rs` | 待核 `read`、`readable` |
| `LStatement.java` | 仅映射 | `logic/l_statement.rs`<br>`ui/logic/statement_editor.rs` | 待核 `write`、`build` |
| `LStatements.java` | 仅映射 | `logic/l_statements.rs`<br>`ui/logic/statement_editor.rs` | 待核 `build`、`category` |
| `LUnitControl.java` | 仅映射 | `logic/l_unit_control.rs` | 待核枚举值、顺序和使用处 |
| `LVar.java` | 已核部分 | `logic/l_var.rs` | 读取、赋值和常量规则 |
| `LWritable.java` | 仅映射 | `logic/l_writable.rs` | 待核 `write`、`writable` |
| `LogicDialog.java` | 已验局部 | `ui/dialogs/logic_dialog.rs`<br>`ui/logic/global_entries.rs` | 02：处理器和地图目标共用实时全局文档及状态别名 |
| `LogicFx.java` | 仅映射 | `logic/logic_fx.rs` | 待核 `entries`、`add` |
| `LogicOp.java` | 已核部分 | `logic/logic_op.rs` | 运算与严格比较分支 |
| `LogicRule.java` | 仅映射 | `logic/logic_rule.rs` | 待核枚举值、顺序和使用处 |
| `LogicScript.java` | 仅映射 | `logic/logic_script.rs` | 待核 `run`、`LogicScript` |
| `MessageType.java` | 仅映射 | `logic/message_type.rs` | 待核枚举值、顺序和使用处 |
| `QueryShape.java` | 仅映射 | `logic/query_shape.rs` | 待核枚举值、顺序和使用处 |
| `QueryType.java` | 仅映射 | `logic/query_type.rs` | 待核枚举值、顺序和使用处 |
| `RadarSort.java` | 已核部分 | `logic/radar_sort.rs` | 雷达排序和目标筛选 |
| `RadarTarget.java` | 已核部分 | `logic/radar_target.rs` | 雷达排序和目标筛选 |
| `Ranged.java` | 仅映射 | `logic/ranged.rs` | 待核 `range` |
| `Senseable.java` | 仅映射 | `logic/senseable.rs` | 待核 `sense`、`senseObject` |
| `Settable.java` | 仅映射 | `logic/settable.rs` | 待核 `setProp` |
| `TileLayer.java` | 仅映射 | `logic/tile_layer.rs` | 待核枚举值、顺序和使用处 |

### core-maps

#### `core/src/mindustry/maps/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Map.java` | 仅映射 | `maps/map.rs` | 待核 `Map`、`getHighScore` |
| `MapException.java` | 仅映射 | `maps/map_exception.rs` | 待核 `MapException` |
| `MapPreviewLoader.java` | 仅映射 | `@desktop/map_preview_gpu.rs`<br>`@desktop/map_preview_textures.rs` | 候选；待核 `MapPreviewLoader`、`loadAsync` |
| `Maps.java` Δ | 仅映射 | `maps/maps.rs`<br>`@server/maps.rs` | 待核 `load`、`getShuffleMode` |
| `SectorDamage.java` | 仅映射 | `maps/sector_damage.rs` | 待核 `apply`、`cost` |
| `SectorSubmissions.java` | 仅映射 | `maps/sector_submissions.rs` | 待核 `registerSectors`、`register` |

#### `core/src/mindustry/maps/filters/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlendFilter.java` | 仅映射 | `maps/filters/blend_filter.rs` | 待核 `apply`、`options` |
| `ClearFilter.java` | 仅映射 | `maps/filters/clear_filter.rs` | 待核 `apply`、`options` |
| `CoreSpawnFilter.java` | 仅映射 | `maps/filters/core_spawn_filter.rs` | 待核 `apply`、`options` |
| `DistortFilter.java` | 仅映射 | `maps/filters/distort_filter.rs` | 待核 `apply`、`options` |
| `EnemySpawnFilter.java` | 仅映射 | `maps/filters/enemy_spawn_filter.rs` | 待核 `apply`、`options` |
| `FilterOption.java` | 仅映射 | `maps/filters/filter_option.rs` | 待核 `display`、`build` |
| `GenerateFilter.java` | 仅映射 | `maps/filters/generate_filter.rs` | 待核 `apply`、`draw` |
| `LogicFilter.java` | 仅映射 | `maps/filters/logic_filter.rs` | 待核 `apply`、`build` |
| `MedianFilter.java` | 仅映射 | `maps/filters/median_filter.rs` | 待核 `apply`、`options` |
| `MirrorFilter.java` | 仅映射 | `maps/filters/mirror_filter.rs` | 待核 `apply`、`draw` |
| `NoiseFilter.java` | 仅映射 | `maps/filters/noise_filter.rs` | 待核 `apply`、`options` |
| `OreFilter.java` | 仅映射 | `maps/filters/ore_filter.rs` | 待核 `apply`、`options` |
| `OreMedianFilter.java` | 仅映射 | `maps/filters/ore_median_filter.rs` | 待核 `apply`、`options` |
| `RandomItemFilter.java` | 仅映射 | `maps/filters/random_item_filter.rs` | 待核 `apply`、`options` |
| `RiverNoiseFilter.java` | 仅映射 | `maps/filters/river_noise_filter.rs` | 待核 `apply`、`options` |
| `ScatterFilter.java` | 仅映射 | `maps/filters/scatter_filter.rs` | 待核 `apply`、`options` |
| `SpawnPathFilter.java` | 仅映射 | `maps/filters/spawn_path_filter.rs` | 待核 `apply`、`options` |
| `TerrainFilter.java` | 仅映射 | `maps/filters/terrain_filter.rs` | 待核 `apply`、`options` |

#### `core/src/mindustry/maps/generators/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BaseGenerator.java` | 仅映射 | `maps/generators/base_generator.rs` | 待核 `getDifficultyWall`、`generate` |
| `BasicGenerator.java` | 仅映射 | `maps/generators/basic_generator.rs` | 待核 `generate`、`median` |
| `BlankPlanetGenerator.java` | 仅映射 | `maps/planet/asteroid_generator.rs` | 待核 `addWeather`、`generate` |
| `FileMapGenerator.java` | 仅映射 | `maps/generators/file_map_generator.rs` | 待核 `FileMapGenerator`、`generate` |
| `PlanetGenerator.java` | 仅映射 | `maps/generators/planet_generator.rs` | 待核 `generateSector`、`onSectorCaptured` |
| `WorldGenerator.java` | 仅映射 | `maps/generators/world_generator.rs` | 待核 `generate`、`postGenerate` |

#### `core/src/mindustry/maps/planet/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AsteroidGenerator.java` | 仅映射 | `maps/planet/asteroid_generator.rs` | 待核 `asteroid`、`generate` |
| `ErekirPlanetGenerator.java` | 仅映射 | `maps/planet/erekir_planet_generator.rs` | 待核 `getHeight`、`getColor` |
| `SerpuloPlanetGenerator.java` | 仅映射 | `maps/planet/serpulo_planet_generator.rs`<br>`@desktop/campaign_context.rs` | 待核 `rawHeight`、`onSectorCaptured` |
| `TantrosPlanetGenerator.java` | 仅映射 | `maps/planet/tantros_planet_generator.rs` | 待核 `getHeight`、`getColor` |

### core-mod

#### `core/src/mindustry/mod/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ClassLoaderCloser.java` | 待定位 | — | 待核 `close` |
| `ClassMap.java` | 仅映射 | `modding/block_class_map.rs` | 待核定义、默认值和调用处 |
| `ContentParser.java` Δ | 已验局部 | `modding/content_parser.rs`<br>`modding/block_content.rs` | 03：默认着陆蓝图、单位控制器和波次；续核模板及武器 |
| `DataAssetCache.java` | 仅映射 | `modding/data_asset_cache.rs` | 待核 `load`、`addOverride` |
| `DataAudioLoader.java` | 仅映射 | `@desktop/asset_runtime.rs`<br>`@desktop/audio_backend.rs` | 待核 `load`、`unload` |
| `DataBundleLoader.java` | 仅映射 | `modding/data_bundle_loader.rs`<br>`@desktop/asset_runtime.rs` | 待核 `load`、`unload` |
| `DataImagePacker.java` Δ | 已验局部 | `@desktop/asset_runtime.rs`<br>`@desktop/renderer.rs` | 02：依据 PNG 头读取尺寸并限制解码 |
| `DataManager.java` Δ | 已验局部 | `@desktop/map_assets_icons.rs`<br>`modding/data_manager.rs` | 02：地图图标缓存输入复用 PNG 校验 |
| `DataPatcher.java` Δ | 已验局部 | `modding/data_patcher.rs`<br>`modding/patch_consumers.rs` | 05：共享消费者嵌套字段、引用追踪与撤销；既有指令姿态和射程修复 |
| `Mod.java` | 未实现 | `modding/mods.rs` | 缺 Java 字节码加载与入口；脚本支持与此分开核 |
| `ModClassLoader.java` | 未实现 | `modding/mods.rs` | 缺 Java 字节码加载与入口；脚本支持与此分开核 |
| `ModListing.java` | 仅映射 | `modding/mod_listing.rs` | 待核定义、默认值和调用处 |
| `Mods.java` | 已验局部 | `modding/mods.rs`<br>`modding/mod_source.rs` | 03：天气错误标记及内部单位同步；续核卸载 |
| `NoPatch.java` | 待定位 | — | 待核接口约定与实现方 |
| `Plugin.java` | 未实现 | `modding/mods.rs` | 缺 Java 字节码加载与入口；脚本支持与此分开核 |
| `Scripts.java` | 仅映射 | `modding/scripts.rs` | 待核 `run`、`Scripts` |

#### `core/src/mindustry/mod/data/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BundleAsset.java` | 仅映射 | `modding/data/bundle_asset.rs` | 待核 `tryLoadCache`、`updateData` |
| `ContentAsset.java` | 仅映射 | `modding/data/content_asset.rs` | 待核 `read`、`write` |
| `DataAsset.java` Δ | 已验局部 | `modding/data/data_asset.rs` | 01：路径规则及分块读取，每次至多 1 MiB |
| `DataAssetType.java` | 仅映射 | `modding/data/data_asset_type.rs` | 待核 `create`、`localized` |
| `ImageAsset.java` Δ | 已验局部 | `modding/data/image_asset.rs`<br>`@desktop/asset_runtime.rs` | 02：服务端推图边长上限 2000，地图和生成缓存 4000 |
| `MusicAsset.java` | 仅映射 | `modding/data/music_asset.rs` | 待核 `getType` |
| `PatchAsset.java` | 仅映射 | `modding/data/patch_asset.rs`<br>`service/random_uuid.rs` | 待核 `read`、`write` |
| `SoundAsset.java` | 仅映射 | `modding/data/sound_asset.rs` | 待核 `getType` |

### core-net

#### `core/src/mindustry/net/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Administration.java` Δ | 已验局部 | `net/administration.rs`<br>`@server/config.rs` | 01：交互过滤与拒绝提示节流；续核历史名称上限 |
| `ArcNetProvider.java` Δ | 已核部分 | `net/transport.rs`<br>`net/arc_net_provider.rs` | 待补发现应答共享时间窗 |
| `BeControl.java` | 未实现 | — | 缺抢先版更新流程 |
| `CrashHandler.java` | 仅映射 | `@server/crash_handler.rs` | 待核 `createReport`、`log` |
| `Host.java` | 仅映射 | `net/host.rs` | 待核 `Host` |
| `Net.java` | 仅映射 | `net/net.rs`<br>`net/rpc_schema.rs` | 待核 `send`、`registerPacket` |
| `NetConnection.java` | 已验局部 | `net/administration.rs`<br>`net/net_connection.rs` | 01：拒绝、踢出与保存时序 |
| `NetworkIO.java` | 仅映射 | `net/network_io.rs`<br>`io/network_io.rs` | 待核 `writeWorld`、`loadWorld` |
| `Packet.java` | 仅映射 | `net/packet.rs`<br>`net/rpc.rs` | 待核 `read`、`write` |
| `Packets.java` | 仅映射 | `net/packets.rs` | 待核 `read`、`write` |
| `ServerGroup.java` | 仅映射 | `net/server_group.rs` | 待核 `ServerGroup`、`hidden` |
| `SteamAdmin.java` | 未实现 | — | 缺 Steam 管理入口 |
| `Streamable.java` | 仅映射 | `net/streamable.rs` | 待核 `read`、`build` |
| `ValidateException.java` | 仅映射 | `net/validate_exception.rs` | 待核 `ValidateException` |
| `WorldReloader.java` | 仅映射 | `net/world_reloader.rs` | 待核 `begin`、`end` |

### core-service

#### `core/src/mindustry/service/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Achievement.java` | 仅映射 | `service/achievement.rs` | 待核 `complete`、`uncomplete` |
| `GameService.java` | 仅映射 | `service/game_service.rs`<br>`service/event_registration.rs` | 待核 `init`、`trigger` |
| `SStat.java` | 仅映射 | `service/s_stat.rs` | 待核 `get`、`max` |

### core-type

#### `core/src/mindustry/type/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Category.java` | 仅映射 | `type_/category.rs` | 待核 `prev`、`next` |
| `CellLiquid.java` | 仅映射 | `type_/cell_liquid.rs`<br>`entities/comp/puddle_comp.rs` | 待核 `update`、`CellLiquid` |
| `ErrorContent.java` | 仅映射 | `type_/error_content.rs` | 待核 `getContentType` |
| `Item.java` | 仅映射 | `type_/item.rs` | 待核 `setStats`、`Item` |
| `ItemSeq.java` | 仅映射 | `type_/item_seq.rs` | 待核 `read`、`write` |
| `ItemStack.java` | 仅映射 | `type_/item_stack.rs` | 待核 `ItemStack`、`set` |
| `Liquid.java` | 仅映射 | `type_/liquid.rs`<br>`entities/comp/puddle_comp.rs` | 待核 `update`、`init` |
| `LiquidStack.java` | 仅映射 | `type_/liquid_stack.rs` | 待核 `LiquidStack`、`set` |
| `MapLocales.java` | 仅映射 | `type_/map_locales.rs` | 待核 `read`、`write` |
| `PayloadSeq.java` | 仅映射 | `type_/payload_seq.rs` | 待核 `read`、`write` |
| `PayloadStack.java` | 仅映射 | `type_/payload_stack.rs` | 待核 `PayloadStack`、`with` |
| `Planet.java` | 已验局部 | `type_/planet.rs`<br>`core/sector_loader.rs` | 03：自定义生成器 defaultLoadout 贯通星区加载 |
| `Publishable.java` | 仅映射 | `type_/publishable.rs` | 待核 `getSteamID`、`addSteamID` |
| `Sector.java` | 仅映射 | `type_/sector.rs`<br>`type_/sector_model.rs` | 待核 `Sector`、`near` |
| `SectorDifficulty.java` | 仅映射 | `type_/sector_difficulty.rs` | 待核定义、默认值和调用处 |
| `SectorPreset.java` | 仅映射 | `type_/sector_preset.rs`<br>`modding/patch_campaign.rs` | 待核 `init`、`SectorPreset` |
| `StatusEffect.java` | 已核部分 | `type_/status_effect.rs` | 周期伤害和治疗、转换叠加、统计 |
| `TeamEntry.java` | 仅映射 | `type_/team_entry.rs`<br>`ui/dialogs/content_info_dialog.rs` | 待核 `TeamEntry`、`displayExtra` |
| `UnitType.java` | 已核部分 | `type_/unit_type.rs`<br>`content/runtime_context.rs` | 镜像、指令、研究材料、传感器及载入；待接履带特效与声音 |
| `Weapon.java` | 已核部分 | `type_/weapon.rs`<br>`graphics/unit_renderer.rs` | 自动瞄准、预判、交替连射及延迟子弹摘取 |
| `Weather.java` | 已验局部 | `entities/weather_world.rs`<br>`io/world_entity_sync.rs` | 05：快照及存档沿用组内天气对象；已核粒子和噪声 |

#### `core/src/mindustry/type/unit/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ErekirUnitType.java` | 已核部分 | `type_/unit/erekir_unit_type.rs` | 构造属性及初始能力 |
| `MissileUnitType.java` | 已核部分 | `type_/unit/missile_unit_type.rs` | 构造属性及初始能力 |
| `NeoplasmUnitType.java` | 已核部分 | `type_/unit/neoplasm_unit_type.rs` | 构造属性及初始能力 |
| `TankUnitType.java` | 已核部分 | `type_/unit/tank_unit_type.rs` | 构造属性及初始能力 |

#### `core/src/mindustry/type/weapons/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BuildWeapon.java` | 已核部分 | `type_/weapons/build_weapon.rs` | 光束瞄准与前向空闲 |
| `MineWeapon.java` | 已核部分 | `type_/weapons/mine_weapon.rs` | 光束瞄准与前向空闲 |
| `PointDefenseBulletWeapon.java` | 已核部分 | `type_/weapons/point_defense_bullet_weapon.rs` | 子弹评分、同分后者及中继目标 |
| `PointDefenseWeapon.java` | 已核部分 | `type_/weapons/point_defense_weapon.rs`<br>`ui/dialogs/content_info_dialog.rs` | 子弹评分、同分后者及中继目标 |
| `RepairBeamWeapon.java` | 已核部分 | `type_/weapons/repair_beam_weapon.rs`<br>`ui/dialogs/content_info_dialog.rs` | 主动与被动搜索、治疗叠加 |

#### `core/src/mindustry/type/weather/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `MagneticStorm.java` | 已核部分 | `type_/weather/magnetic_storm.rs` | 原版本身只调用父类构造 |
| `ParticleWeather.java` | 已核部分 | `type_/weather/particle_weather.rs`<br>`@desktop/map_assets_icons.rs` | 粒子几何、噪声、雨滴及飞溅条件 |
| `RainWeather.java` | 已核部分 | `type_/weather/rain_weather.rs`<br>`@desktop/map_assets_icons.rs` | 粒子几何、噪声、雨滴及飞溅条件 |
| `SolarFlare.java` | 已核部分 | `type_/weather/solar_flare.rs` | 原版本身只调用父类构造 |

### core-ui

#### `core/src/mindustry/ui/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Bar.java` | 仅映射 | `ui/bar.rs` | 待核 `draw`、`Bar` |
| `BorderImage.java` | 待定位 | — | 待核 `draw`、`BorderImage` |
| `CoreItemsDisplay.java` | 仅映射 | `ui/core_items_display.rs` | 待核 `CoreItemsDisplay`、`resetUsed` |
| `Displayable.java` | 待定位 | — | 待核 `display`、`displayable` |
| `Elems.java` | 仅映射 | `ui/dialogs/settings_menu_dialog.rs` | 待核 `check` |
| `FileChooser.java` | 仅映射 | `ui/file_chooser.rs`<br>`@ios/ios_launcher.rs` | 待核 `export`、`open` |
| `Fonts.java` | 仅映射 | `ui/fonts.rs`<br>`ui/icon_draw.rs` | 待核 `draw`、`getUnicode` |
| `GridImage.java` | 仅映射 | `ui/grid_image.rs` | 待核 `draw`、`GridImage` |
| `IntFormat.java` | 仅映射 | `ui/int_format.rs` | 待核 `get`、`IntFormat` |
| `ItemsDisplay.java` | 仅映射 | `ui/items_display.rs` | 待核 `ItemsDisplay`、`rebuild` |
| `Links.java` | 仅映射 | `ui/links.rs` | 待核 `createLinks`、`getLinks` |
| `Menus.java` Δ | 仅映射 | `ui/menus.rs`<br>`@desktop/native_network.rs` | 待核 `get`、`registerMenu` |
| `Minimap.java` | 仅映射 | `ui/minimap.rs`<br>`@desktop/native_minimap.rs` | 待核 `draw`、`Minimap` |
| `MobileButton.java` | 仅映射 | `@desktop/native_mobile_ui.rs` | 候选；待核 `MobileButton` |
| `MultiReqImage.java` | 仅映射 | `ui/multi_req_image.rs`<br>`ui/fragments/building_consumption.rs` | 待核 `add`、`act` |
| `ReqImage.java` | 仅映射 | `ui/req_image.rs`<br>`ui/fragments/building_consumption.rs` | 待核 `draw`、`ReqImage` |
| `Styles.java` | 仅映射 | `ui/styles.rs` | 待核 `load`、`createFlatDown` |
| `WarningBar.java` | 仅映射 | `ui/warning_bar.rs` | 待核 `draw` |

#### `core/src/mindustry/ui/builder/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `MenuBuilder.java` | 仅映射 | `ui/menu_builder.rs` | 待核 `update`、`show` |
| `MenuResult.java` | 仅映射 | `ui/menu_builder.rs` | 待核 `MenuResult`、`wasCancelled` |
| `UiBuilder.java` | 仅映射 | `ui/menu_builder.rs` | 待核 `read`、`write` |
| `UiDslParser.java` | 仅映射 | `ui/menu_builder.rs` | 待核 `UiDslParser`、`parse` |
| `UiDslWriter.java` | 仅映射 | `ui/menu_builder.rs` | 待核 `write`、`writeEntries` |
| `UiHotReload.java` | 待定位 | — | 待核 `show`、`reload` |
| `UiKey.java` | 仅映射 | `ui/menu_builder.rs` | 待核枚举值、顺序和使用处 |
| `UiStyleLookup.java` | 仅映射 | `ui/menu_builder.rs` | 待核 `init` |
| `UiTreeBuilder.java` | 仅映射 | `ui/menu_builder.rs` | 待核 `build`、`buildInto` |

#### `core/src/mindustry/ui/dialogs/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AboutDialog.java` | 已验局部 | `ui/dialogs/about_dialog.rs` | 03：打开百科触发 OpenWiki |
| `AdminsDialog.java` | 仅映射 | `ui/dialogs/admins_dialog.rs` | 待核 `setup`、`AdminsDialog` |
| `BansDialog.java` | 仅映射 | `ui/dialogs/bans_dialog.rs` | 待核 `setup`、`BansDialog` |
| `BaseDialog.java` | 仅映射 | `ui/dialogs/campaign_complete_dialog.rs`<br>`ui/dialogs/full_text_dialog.rs` | 待核 `BaseDialog`、`setTitleColor` |
| `CampaignCompleteDialog.java` | 仅映射 | `ui/dialogs/campaign_complete_dialog.rs`<br>`@desktop/ui_actions.rs` | 待核 `show`、`CampaignCompleteDialog` |
| `CampaignRulesDialog.java` | 仅映射 | `ui/dialogs/campaign_rules_dialog.rs` | 待核 `show`、`CampaignRulesDialog` |
| `CanvasEditDialog.java` | 仅映射 | `ui/dialogs/canvas_edit_dialog.rs`<br>`@desktop/native_building_config.rs` | 待核 `draw`、`CanvasEditDialog` |
| `ColorPicker.java` | 仅映射 | `ui/dialogs/color_picker.rs`<br>`@desktop/renderer.rs` | 待核 `draw`、`show` |
| `ContentInfoDialog.java` | 仅映射 | `ui/dialogs/content_info_dialog.rs`<br>`@desktop/native_building_config.rs` | 待核 `show`、`ContentInfoDialog` |
| `CustomGameDialog.java` | 仅映射 | `ui/dialogs/custom_game_dialog.rs` | 待核 `CustomGameDialog`、`showMap` |
| `CustomRulesDialog.java` | 仅映射 | `ui/dialogs/custom_rules_dialog.rs`<br>`ui/dialogs/weather_dialog.rs` | 待核 `show`、`setup` |
| `DatabaseDialog.java` | 仅映射 | `ui/dialogs/database_dialog.rs`<br>`ui/dialogs/database_context.rs` | 待核 `DatabaseDialog`、`checkTabList` |
| `DiscordDialog.java` | 仅映射 | `ui/dialogs/discord_dialog.rs` | 待核 `DiscordDialog` |
| `EditorMapsDialog.java` | 仅映射 | `ui/dialogs/editor_maps_dialog.rs`<br>`@desktop/editor_maps.rs` | 待核 `EditorMapsDialog`、`buildButtons` |
| `EffectsDialog.java` | 仅映射 | `ui/dialogs/effects_dialog.rs`<br>`@desktop/effect_preview.rs` | 待核 `draw`、`show` |
| `FileChooserDialog.java` | 仅映射 | `ui/dialogs/file_chooser_dialog.rs` | 待核 `FileChooserDialog`、`setupWidgets` |
| `FullTextDialog.java` | 仅映射 | `ui/dialogs/full_text_dialog.rs` | 待核 `show`、`FullTextDialog` |
| `GameOverDialog.java` | 仅映射 | `@desktop/ui_actions.rs`<br>`ui/dialogs/restart_dialog.rs` | 待核 `show`、`GameOverDialog` |
| `HostDialog.java` | 仅映射 | `ui/dialogs/host_dialog.rs`<br>`@desktop/native_network.rs` | 待核 `HostDialog`、`runHost` |
| `IconSelectDialog.java` | 仅映射 | `ui/dialogs/icon_select_dialog.rs` | 待核 `show`、`IconSelectDialog` |
| `JoinDialog.java` | 仅映射 | `ui/dialogs/join_dialog.rs`<br>`@desktop/native_network.rs` | 待核 `setup`、`JoinDialog` |
| `KeybindDialog.java` | 仅映射 | `ui/dialogs/controls_dialog.rs` | 待核 `KeybindDialog`、`addCloseButton` |
| `LanguageDialog.java` | 已验局部 | `@desktop/main.rs`<br>`ui/dialogs/language_dialog.rs` | 03：语言切换同步本地玩家 locale |
| `LaunchLoadoutDialog.java` | 仅映射 | `ui/dialogs/launch_loadout_dialog.rs`<br>`@desktop/native_campaign.rs` | 待核 `show`、`LaunchLoadoutDialog` |
| `LoadDialog.java` | 仅映射 | `ui/dialogs/load_dialog.rs`<br>`@desktop/native_ui_scene.rs` | 待核 `show`、`setup` |
| `LoadoutDialog.java` | 仅映射 | `ui/dialogs/loadout_dialog.rs` | 待核 `show`、`setup` |
| `MapListDialog.java` | 仅映射 | `ui/dialogs/map_list_dialog.rs`<br>`ui/dialogs/map_filters_dialog.rs` | 待核 `show`、`setup` |
| `MapPlayDialog.java` | 仅映射 | `ui/dialogs/map_play_dialog.rs` | 待核 `show`、`MapPlayDialog` |
| `ModBrowserDialog.java` | 仅映射 | `ui/dialogs/mod_browser_dialog.rs`<br>`@desktop/mod_catalog.rs` | 待核 `draw`、`ModBrowserDialog` |
| `ModsDialog.java` Δ | 仅映射 | `ui/dialogs/mods_dialog.rs`<br>`@desktop/mod_catalog.rs` | 待核 `setup`、`ModsDialog` |
| `PaletteDialog.java` | 仅映射 | `ui/dialogs/palette_dialog.rs` | 待核 `show`、`build` |
| `PausedDialog.java` | 仅映射 | `ui/dialogs/paused_dialog.rs`<br>`@desktop/native_building_config.rs` | 待核 `PausedDialog`、`rebuild` |
| `PlanetDialog.java` | 仅映射 | `ui/dialogs/planet_dialog.rs`<br>`@desktop/native_campaign.rs` | 待核 `draw`、`show` |
| `ResearchDialog.java` | 仅映射 | `ui/dialogs/research_dialog.rs`<br>`@desktop/native_campaign.rs` | 待核 `ResearchDialog`、`scrolled` |
| `SaveDialog.java` | 仅映射 | `ui/dialogs/save_dialog.rs`<br>`@desktop/native_ui_scene.rs` | 待核 `SaveDialog`、`addSetup` |
| `SchematicsDialog.java` | 仅映射 | `ui/dialogs/schematics_dialog.rs`<br>`@desktop/native_ui_scene.rs` | 待核 `draw`、`show` |
| `SectorSelectDialog.java` | 仅映射 | `ui/dialogs/sector_select_dialog.rs` | 待核 `show`、`SectorSelectDialog` |
| `SettingsMenuDialog.java` Δ | 已验局部 | `ui/dialogs/settings_menu_dialog.rs`<br>`@desktop/native_mobile_input.rs` | 01：设置归档恢复；03：启用像素化事件 |
| `TraceDialog.java` | 仅映射 | `ui/dialogs/trace_dialog.rs` | 待核 `show`、`TraceDialog` |

#### `core/src/mindustry/ui/fragments/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockConfigFragment.java` | 已补待验 | `ui/fragments/block_config_fragment.rs` | 集成计划配置面板，点击、取消、重置和发射时隐藏 |
| `BlockInventoryFragment.java` | 仅映射 | `ui/fragments/block_inventory_fragment.rs` | 待核 `build`、`showFor` |
| `ChatFragment.java` | 已核部分 | `ui/fragments/chat_fragment.rs`<br>`@desktop/ui_actions.rs` | 既有透明度、淡出、草稿、输入与重绑；待核实际布局 |
| `ConsoleFragment.java` | 已补待验 | `ui/fragments/console_fragment.rs`<br>`@desktop/native_console.rs` | 重绑、历史草稿、滚动、日志、八个宿主变量和成就触发；待验移动入口 |
| `FadeInFragment.java` | 已补待验 | `ui/mod.rs` | 启动黑色遮罩按 40 次 UI act 淡出 |
| `HintsFragment.java` | 已补待验 | `ui/fragments/hints_fragment.rs`<br>`@desktop/native_hints.rs` | 提示条件与实况输入已接，待验完成标记、移动跳过与 HUD 门控 |
| `HudFragment.java` Δ | 已核部分 | `@desktop/native_ui_scene.rs`<br>`ui/fragments/hud_fragment.rs` | 护盾百分比已在现场 HUD 接入 |
| `LoadingFragment.java` | 仅映射 | `ui/fragments/loading_fragment.rs` | 待核 `show`、`build` |
| `MenuFragment.java` | 已补待验 | `@desktop/native_mobile_ui.rs`<br>`ui/fragments/menu_fragment.rs` | 移动主菜单终端入口及脚本文件执行 |
| `MinimapFragment.java` | 仅映射 | `ui/fragments/minimap_fragment.rs`<br>`@desktop/native_minimap.rs` | 待核 `build`、`getRectBounds` |
| `PerformanceFragment.java` | 未实现 | `core/perf_counter.rs` | 原版计时与面板未接；独立进程面板另计 |
| `PlacementFragment.java` | 仅映射 | `ui/fragments/placement_fragment.rs`<br>`@desktop/native_mobile_ui.rs` | 待核 `draw`、`build` |
| `PlanConfigFragment.java` | 已补待验 | `ui/fragments/plan_config_fragment.rs` | Ctrl/Cmd 松开配置原计划，筛选、搜索、滚动及悬停提示 |
| `PlayerListFragment.java` | 仅映射 | `ui/fragments/player_list_fragment.rs`<br>`@desktop/ui_actions.rs` | 待核 `draw`、`build` |

#### `core/src/mindustry/ui/layout/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BranchTreeLayout.java` | 仅映射 | `ui/layout/branch_tree_layout.rs` | 待核 `layout`、`getWidthOrHeightOfNode` |
| `RadialTreeLayout.java` | 仅映射 | `ui/layout/radial_tree_layout.rs` | 待核 `layout`、`radialize` |
| `RowTreeLayout.java` | 仅映射 | `ui/layout/row_tree_layout.rs` | 待核 `layout` |
| `TreeLayout.java` | 仅映射 | `ui/layout/tree_layout.rs` | 待核 `layout`、`isLeaf` |

### core-world

#### `core/src/mindustry/world/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Block.java` | 已补待验 | `ui/fragments/plan_config_fragment.rs`<br>`world/block.rs` | 已接计划配置选项筛选及写回，非全部方块行为 |
| `Build.java` Δ | 已核部分 | `world/build.rs`<br>`net/construction_calls.rs` | 已定位荒废建筑修复旋转需模 4 |
| `CachedTile.java` | 仅映射 | `world/cached_tile.rs` | 待核 `CachedTile`、`preChanged` |
| `ColorMapper.java` | 仅映射 | `world/color_mapper.rs` | 待核 `load`、`get` |
| `DirectionalItemBuffer.java` | 仅映射 | `world/directional_item_buffer.rs` | 待核 `read`、`write` |
| `Edges.java` | 仅映射 | `world/edges.rs` | 待核 `getFacingEdge`、`getPixelPolygon` |
| `ItemBuffer.java` | 仅映射 | `world/item_buffer.rs` | 待核 `read`、`write` |
| `Tile.java` | 仅映射 | `world/tile.rs`<br>`world/retained_objects.rs` | 待核 `display`、`Tile` |
| `TileGen.java` | 仅映射 | `world/tile_gen.rs` | 待核 `reset` |
| `Tiles.java` | 仅映射 | `world/tiles.rs` | 待核 `get`、`Tiles` |
| `WorldContext.java` | 待定位 | — | 待核 `create`、`tile` |
| `WorldParams.java` | 仅映射 | `world/world_params.rs` | 待核定义、默认值和调用处 |

#### `core/src/mindustry/world/blocks/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Attributes.java` | 仅映射 | `world/blocks/attributes.rs` | 待核 `read`、`write` |
| `Autotiler.java` | 仅映射 | `world/blocks/autotiler.rs`<br>`world/blocks/plan_autotiler.rs` | 待核 `sliced`、`topHalf` |
| `ConstructBlock.java` | 仅映射 | `world/blocks/construct_block.rs`<br>`input/schematic_input.rs` | 待核 `updateTile`、`read` |
| `ControlBlock.java` | 仅映射 | `world/blocks/control_block.rs`<br>`world/blocks/defense/build_turret_context.rs` | 待核 `unit`、`isControlled` |
| `ExplosionShield.java` | 仅映射 | `world/blocks/explosion_shield.rs` | 待核 `absorbExplosion` |
| `ItemSelection.java` | 已补待验 | `ui/item_selection.rs`<br>`@desktop/native_tooltips.rs` | 沿用真实筛选按钮，按动画与滚动裁剪悬停区域 |
| `LaunchAnimator.java` | 仅映射 | `@desktop/launch_render.rs`<br>`graphics/launch_renderer.rs` | 待核 `drawLaunch`、`drawLaunchGlobalZ` |
| `RotBlock.java` | 仅映射 | `world/blocks/rot_block.rs` | 待核 `buildRotation` |
| `TileBitmask.java` | 仅映射 | `world/blocks/tile_bitmask.rs` | 待核 `load`、`loadVariants` |
| `UnitTetherBlock.java` | 待定位 | — | 待核 `spawned` |

#### `core/src/mindustry/world/blocks/campaign/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Accelerator.java` | 仅映射 | `world/blocks/campaign/accelerator.rs`<br>`world/blocks/campaign/accelerator_runtime.rs` | 待核 `updateTile`、`read` |
| `LandingPad.java` | 仅映射 | `world/blocks/campaign/landing_pad.rs`<br>`world/consumers/landing_pad_liquid.rs` | 待核 `updateTile`、`read` |
| `LaunchPad.java` | 仅映射 | `world/blocks/campaign/launch_pad.rs`<br>`io/world_entity_save.rs` | 待核 `updateTile`、`update` |

#### `core/src/mindustry/world/blocks/defense/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AutoDoor.java` | 仅映射 | `world/blocks/defense/auto_door.rs`<br>`net/call.rs` | 待核 `updateTile`、`read` |
| `BaseShield.java` | 仅映射 | `world/blocks/defense/base_shield.rs`<br>`world/blocks/defense/leaf_context.rs` | 待核 `updateTile`、`read` |
| `BuildTurret.java` | 仅映射 | `world/blocks/defense/build_turret.rs`<br>`world/blocks/defense/build_turret_context.rs` | 待核 `updateTile`、`read` |
| `Door.java` | 仅映射 | `world/blocks/defense/door.rs`<br>`world/blocks/defense/door_context.rs` | 待核 `read`、`write` |
| `ForceProjector.java` | 仅映射 | `world/blocks/defense/force_projector.rs`<br>`modding/patch_defense.rs` | 待核 `updateTile`、`read` |
| `MendProjector.java` | 仅映射 | `world/blocks/defense/mend_projector.rs`<br>`modding/patch_defense.rs` | 待核 `updateTile`、`read` |
| `OverdriveProjector.java` | 仅映射 | `world/blocks/defense/overdrive_projector.rs`<br>`modding/patch_defense.rs` | 待核 `updateTile`、`read` |
| `Radar.java` | 仅映射 | `world/blocks/defense/radar.rs`<br>`world/blocks/defense/leaf_context.rs` | 待核 `updateTile`、`read` |
| `RegenProjector.java` | 仅映射 | `world/blocks/defense/regen_projector.rs`<br>`world/blocks/defense/leaf_context.rs` | 待核 `updateTile`、`draw` |
| `ShieldWall.java` | 已核部分 | `world/blocks/defense/shield_wall.rs`<br>`modding/patch_defense.rs` | 盾值、破盾、恢复和读写 |
| `ShockMine.java` | 仅映射 | `world/blocks/defense/shock_mine.rs`<br>`world/blocks/defense/leaf_context.rs` | 待核 `draw`、`setStats` |
| `ShockwaveTower.java` | 仅映射 | `world/blocks/defense/shockwave_tower.rs`<br>`world/blocks/defense/leaf_context.rs` | 待核 `updateTile`、`draw` |
| `TargetDummy.java` | 已核部分 | `world/blocks/defense/target_dummy.rs`<br>`ui/fragments/block_config_fragment.rs` | 配置、牵引与 DPS 显示 |
| `Thruster.java` | 仅映射 | `world/blocks/defense/thruster.rs` | 待核 `Thruster`、`drawPlanRegion` |
| `Wall.java` | 仅映射 | `world/blocks/defense/wall.rs`<br>`modding/patch_defense.rs` | 待核 `draw`、`init` |

#### `core/src/mindustry/world/blocks/defense/turrets/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BaseTurret.java` | 已核部分 | `world/blocks/defense/turrets/base_turret.rs`<br>`modding/patch_turrets.rs` | 初始化、激活及射程 |
| `ContinuousLiquidTurret.java` | 已核部分 | `world/blocks/defense/turrets/continuous_liquid_turret.rs` | 液体类型与四帧门限 |
| `ContinuousTurret.java` | 已核部分 | `world/blocks/defense/turrets/continuous_turret.rs` | 光束定位、持续及长度序列化 |
| `ItemTurret.java` | 仅映射 | `world/blocks/defense/turrets/item_turret.rs`<br>`modding/patch_turrets.rs` | 待核 `read`、`write` |
| `LaserTurret.java` | 仅映射 | `world/blocks/defense/turrets/laser_turret.rs` | 待核 `updateTile`、`init` |
| `LiquidTurret.java` | 已补待验 | `world/blocks/defense/turrets/runtime.rs`<br>`world/blocks/defense/turrets/liquid_turret.rs` | 火焰目标按对象保留至重选，已核射击队列、冷却及快照角度装填 |
| `PayloadAmmoTurret.java` | 仅映射 | `world/blocks/defense/turrets/payload_ammo_turret.rs` | 待核 `updateTile`、`read` |
| `PointDefenseTurret.java` | 已核部分 | `world/blocks/defense/turrets/point_defense_turret.rs`<br>`modding/patch_turrets.rs` | 子弹拦截、耗电和绘制 |
| `PowerTurret.java` | 仅映射 | `world/blocks/defense/turrets/power_turret.rs`<br>`modding/patch_turrets.rs` | 待核 `setStats`、`PowerTurret` |
| `ReloadTurret.java` | 已核部分 | `world/blocks/defense/turrets/reload_turret.rs`<br>`modding/patch_turrets.rs` | 冷却液热容和倍率 |
| `TractorBeamTurret.java` | 已核部分 | `world/blocks/defense/turrets/tractor_beam_turret.rs` | 目标筛选、持续穿甲与牵引 |
| `Turret.java` Δ | 已补待验 | `world/blocks/defense/turrets/runtime.rs`<br>`world/blocks/defense/turrets/turret.rs` | 火焰目标按对象保留至重选，已核射击队列、冷却及快照角度装填 |

#### `core/src/mindustry/world/blocks/distribution/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ArmoredConveyor.java` | 仅映射 | `world/blocks/distribution/armored_conveyor.rs`<br>`modding/conveyor_content.rs` | 待核 `ArmoredConveyor`、`blends` |
| `BufferedItemBridge.java` | 仅映射 | `world/blocks/distribution/buffered_item_bridge.rs`<br>`world/blocks/distribution/transport_update_refs.rs` | 待核 `read`、`write` |
| `ChainedBuilding.java` | 仅映射 | `world/blocks/distribution/chained_building.rs` | 待核 `next` |
| `Conveyor.java` | 仅映射 | `world/blocks/distribution/conveyor.rs`<br>`modding/conveyor_content.rs` | 待核 `updateTile`、`read` |
| `DirectionBridge.java` | 仅映射 | `world/blocks/distribution/direction_bridge.rs`<br>`graphics/building_selection.rs` | 待核 `draw`、`init` |
| `DirectionLiquidBridge.java` | 已核部分 | `world/blocks/distribution/direction_liquid_bridge.rs`<br>`world/blocks/liquid/update_refs.rs` | 定向桥占用和输出端 |
| `DirectionalUnloader.java` | 仅映射 | `world/blocks/distribution/directional_unloader.rs`<br>`ui/fragments/block_config_fragment.rs` | 待核 `updateTile`、`read` |
| `Duct.java` | 仅映射 | `world/blocks/distribution/duct.rs`<br>`world/blocks/plan_autotiler.rs` | 待核 `updateTile`、`read` |
| `DuctBridge.java` | 仅映射 | `world/blocks/distribution/duct_bridge.rs`<br>`world/blocks/distribution/transport_update_refs.rs` | 待核 `updateTile`、`setStats` |
| `DuctJunction.java` | 仅映射 | `world/blocks/distribution/duct_junction.rs`<br>`world/blocks/distribution/render.rs` | 待核 `updateTile`、`read` |
| `DuctRouter.java` | 仅映射 | `world/blocks/distribution/duct_router.rs`<br>`ui/fragments/block_config_fragment.rs` | 待核 `updateTile`、`read` |
| `ItemBridge.java` | 仅映射 | `world/blocks/distribution/item_bridge.rs`<br>`graphics/building_selection.rs` | 待核 `updateTile`、`read` |
| `Junction.java` | 仅映射 | `world/blocks/distribution/junction.rs`<br>`world/blocks/distribution/metadata.rs` | 待核 `updateTile`、`read` |
| `MassDriver.java` | 仅映射 | `entities/combat_world/mass_driver.rs`<br>`world/blocks/distribution/mass_driver.rs` | 待核 `updateTile`、`read` |
| `OverflowDuct.java` | 仅映射 | `world/blocks/distribution/overflow_duct.rs`<br>`world/blocks/distribution/plan_render.rs` | 待核 `updateTile`、`draw` |
| `OverflowGate.java` | 仅映射 | `world/blocks/distribution/overflow_gate.rs`<br>`world/blocks/distribution/transfer_refs.rs` | 待核 `read`、`OverflowGate` |
| `Router.java` | 仅映射 | `world/blocks/distribution/router.rs`<br>`world/blocks/distribution/router_control.rs` | 待核 `updateTile`、`Router` |
| `Sorter.java` | 仅映射 | `world/blocks/distribution/sorter.rs`<br>`ui/fragments/block_config_fragment.rs` | 待核 `read`、`write` |
| `StackConveyor.java` | 仅映射 | `world/blocks/distribution/stack_conveyor.rs`<br>`world/blocks/construct_overwrite.rs` | 待核 `updateTile`、`read` |
| `StackRouter.java` | 仅映射 | `world/blocks/distribution/stack_router.rs`<br>`world/blocks/distribution/transport_update_refs.rs` | 待核 `updateTile`、`draw` |

#### `core/src/mindustry/world/blocks/environment/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AirBlock.java` | 仅映射 | `world/blocks/environment/air_block.rs` | 待核 `init`、`load` |
| `CharacterOverlay.java` | 仅映射 | `world/blocks/environment/character_overlay.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 待核 `CharacterOverlay`、`drawBase` |
| `Cliff.java` | 仅映射 | `world/blocks/environment/cliff.rs` | 待核 `Cliff`、`drawBase` |
| `ColoredFloor.java` | 仅映射 | `world/blocks/environment/colored_floor.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 待核 `init`、`ColoredFloor` |
| `ColoredWall.java` | 仅映射 | `world/blocks/environment/colored_wall.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 待核 `init`、`ColoredWall` |
| `EmptyFloor.java` | 仅映射 | `world/blocks/environment/empty_floor.rs`<br>`graphics/floor_renderer.rs` | 待核 `EmptyFloor`、`drawBase` |
| `Floor.java` | 仅映射 | `world/blocks/environment/floor.rs`<br>`graphics/floor_renderer.rs` | 待核 `init`、`load` |
| `OreBlock.java` | 仅映射 | `world/blocks/environment/ore_block.rs` | 待核 `init`、`setup` |
| `OverlayFloor.java` | 仅映射 | `world/blocks/environment/overlay_floor.rs` | 待核 `OverlayFloor`、`canPlaceOn` |
| `Prop.java` | 仅映射 | `world/blocks/environment/prop.rs` | 待核 `Prop`、`drawBase` |
| `RemoveOre.java` | 仅映射 | `world/blocks/environment/remove_ore.rs`<br>`world/blocks/environment/plan_render.rs` | 待核 `RemoveOre`、`drawPlan` |
| `RemoveWall.java` | 仅映射 | `world/blocks/environment/remove_wall.rs`<br>`world/blocks/environment/plan_render.rs` | 待核 `RemoveWall`、`drawPlan` |
| `RuneOverlay.java` | 仅映射 | `world/blocks/environment/rune_overlay.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 待核 `RuneOverlay`、`bytesToString` |
| `SeaBush.java` | 仅映射 | `world/blocks/environment/sea_bush.rs` | 待核 `SeaBush`、`drawBase` |
| `Seaweed.java` | 仅映射 | `world/blocks/environment/seaweed.rs` | 待核 `Seaweed`、`drawBase` |
| `ShallowLiquid.java` | 仅映射 | `world/blocks/environment/shallow_liquid.rs`<br>`world/blocks/environment/icons.rs` | 待核 `ShallowLiquid`、`set` |
| `SpawnBlock.java` | 仅映射 | `world/blocks/environment/spawn_block.rs`<br>`graphics/floor_renderer.rs` | 待核 `SpawnBlock`、`drawBase` |
| `StaticProp.java` | 仅映射 | `world/blocks/environment/static_prop.rs` | 待核 `StaticProp` |
| `StaticTree.java` | 仅映射 | `world/blocks/environment/static_tree.rs` | 待核 `StaticTree`、`drawBase` |
| `StaticWall.java` | 仅映射 | `world/blocks/environment/static_wall.rs`<br>`graphics/block_renderer.rs` | 待核 `load`、`StaticWall` |
| `SteamVent.java` | 仅映射 | `world/blocks/environment/steam_vent.rs`<br>`world/blocks/environment/runtime.rs` | 待核 `SteamVent`、`drawMain` |
| `TallBlock.java` | 仅映射 | `world/blocks/environment/tall_block.rs` | 待核 `init`、`TallBlock` |
| `TiledFloor.java` | 仅映射 | `world/blocks/environment/tiled_floor.rs` | 待核 `load`、`TiledFloor` |
| `TiledWall.java` | 仅映射 | `world/blocks/environment/tiled_wall.rs` | 待核 `load`、`TiledWall` |
| `TreeBlock.java` | 仅映射 | `world/blocks/environment/tree_block.rs` | 待核 `TreeBlock`、`drawBase` |
| `WobbleProp.java` | 仅映射 | `world/blocks/environment/wobble_prop.rs` | 待核 `WobbleProp`、`drawBase` |

#### `core/src/mindustry/world/blocks/heat/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `HeatBlock.java` | 已核部分 | `world/blocks/heat/heat_block.rs` | 接口与运行态热传递 |
| `HeatConductor.java` | 已核部分 | `world/blocks/heat/heat_conductor.rs`<br>`ui/fragments/building_bars/heat.rs` | 循环隔离、接触面积、分流、预热、感知和绘制 |
| `HeatConsumer.java` | 已核部分 | `world/blocks/heat/heat_consumer.rs` | 接口与运行态热传递 |
| `HeatProducer.java` | 已补待验 | `world/blocks/heat/heat_producer.rs`<br>`world/blocks/production/runtime.rs` | 热量渐变同步应用全局及局部 delta |

#### `core/src/mindustry/world/blocks/legacy/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `LegacyBlock.java` | 已核部分 | `world/blocks/legacy.rs`<br>`core/world.rs` | 地图结束载入时默认移除 |
| `LegacyCommandCenter.java` | 已核部分 | `world/blocks/legacy.rs`<br>`io/building_save.rs` | 单字节读写 |
| `LegacyMechPad.java` | 已核部分 | `world/blocks/legacy.rs`<br>`io/building_save.rs` | 旧格式三浮点读取 |
| `LegacyUnitFactory.java` | 已核部分 | `world/blocks/legacy.rs`<br>`io/building_save.rs` | 旧计数和替换时保留队伍、朝向 |

#### `core/src/mindustry/world/blocks/liquid/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ArmoredConduit.java` | 已核部分 | `world/blocks/liquid/armored_conduit.rs`<br>`modding/liquid_content.rs` | 侧面准入和非贴邻例外 |
| `Conduit.java` | 已核部分 | `world/blocks/liquid/conduit.rs`<br>`modding/liquid_content.rs` | 休眠、朝向、流速与转角绘制 |
| `LiquidBlock.java` | 已核部分 | `world/blocks/liquid/liquid_block.rs`<br>`modding/liquid_content.rs` | 分片和裁剪 |
| `LiquidBridge.java` | 已核部分 | `world/blocks/liquid/liquid_bridge.rs`<br>`world/blocks/distribution/transport_update_refs.rs` | 暖机转运及断链排液 |
| `LiquidJunction.java` | 已核部分 | `world/blocks/liquid/liquid_junction.rs`<br>`modding/liquid_content.rs` | 递归出口和停用 |
| `LiquidRouter.java` | 已核部分 | `world/blocks/liquid/liquid_router.rs`<br>`modding/liquid_content.rs` | 混液阈值与倾倒 |

#### `core/src/mindustry/world/blocks/logic/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `CanvasBlock.java` | 仅映射 | `world/blocks/logic/canvas_block.rs`<br>`@desktop/logic_gpu.rs` | 待核 `read`、`write` |
| `LogicBlock.java` Δ | 已验局部 | `world/blocks/logic/logic_block.rs`<br>`world/blocks/logic/config.rs` | 05：读档、蓝图变换与配置按 64 字节上限读链接名，长项跳过 |
| `LogicDisplay.java` Δ | 已补待验 | `world/blocks/logic/logic_display.rs`<br>`@desktop/logic_payload_gpu.rs` | 显示器来源上限 32 层，按渲染帧去重和实际标记更新离屏纹理 |
| `MemoryBlock.java` | 仅映射 | `world/blocks/logic/memory_block.rs`<br>`logic/value_io.rs` | 待核 `read`、`write` |
| `MessageBlock.java` | 仅映射 | `world/blocks/logic/message_block.rs`<br>`@desktop/native_building_config.rs` | 待核 `read`、`write` |
| `SwitchBlock.java` | 仅映射 | `world/blocks/logic/switch_block.rs`<br>`ui/fragments/block_config_fragment.rs` | 待核 `read`、`write` |
| `TileableLogicDisplay.java` | 已补待验 | `world/blocks/logic/logic_display.rs`<br>`@desktop/logic_payload_gpu.rs` | 显示器来源上限 32 层，按渲染帧去重和实际标记更新离屏纹理 |

#### `core/src/mindustry/world/blocks/payloads/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockProducer.java` | 仅映射 | `world/blocks/payloads/block_producer.rs`<br>`world/blocks/payloads/plan_render.rs` | 待核 `updateTile`、`read` |
| `BuildPayload.java` | 仅映射 | `world/blocks/payloads/build_payload.rs`<br>`graphics/payload_renderer.rs` | 待核 `update`、`write` |
| `Constructor.java` | 已补待验 | `ui/fragments/plan_config_fragment.rs`<br>`world/blocks/payloads/constructor.rs` | 已接计划配置选项筛选及写回，非全部方块行为 |
| `Payload.java` | 仅映射 | `world/blocks/payloads/payload.rs`<br>`@desktop/native_payload_draw.rs` | 待核 `update`、`read` |
| `PayloadBlock.java` | 仅映射 | `world/blocks/payloads/payload_block.rs`<br>`world/blocks/payloads/payload_lifecycle.rs` | 待核 `updateTile`、`read` |
| `PayloadConveyor.java` | 仅映射 | `world/blocks/payloads/payload_conveyor.rs`<br>`world/blocks/payloads/payload_lifecycle.rs` | 待核 `updateTile`、`read` |
| `PayloadDeconstructor.java` | 仅映射 | `world/blocks/payloads/payload_deconstructor.rs`<br>`world/blocks/payloads/extra_runtime.rs` | 待核 `updateTile`、`read` |
| `PayloadLoader.java` | 仅映射 | `world/blocks/payloads/payload_loader.rs`<br>`world/blocks/distribution/payload_transfer.rs` | 待核 `updateTile`、`read` |
| `PayloadMassDriver.java` | 仅映射 | `world/blocks/payloads/payload_mass_driver.rs`<br>`@desktop/native_payload_draw.rs` | 待核 `updateTile`、`read` |
| `PayloadRouter.java` | 已补待验 | `ui/fragments/plan_config_fragment.rs`<br>`world/blocks/payloads/payload_router.rs` | 已接计划配置选项筛选及写回，非全部方块行为 |
| `PayloadSource.java` | 已补待验 | `ui/fragments/plan_config_fragment.rs`<br>`world/blocks/payloads/payload_source.rs` | 已接计划配置选项筛选及写回，非全部方块行为 |
| `PayloadUnloader.java` | 仅映射 | `world/blocks/payloads/payload_unloader.rs`<br>`world/blocks/payloads/update_ref.rs` | 待核 `updateTile`、`PayloadUnloader` |
| `PayloadVoid.java` | 仅映射 | `world/blocks/payloads/payload_void.rs`<br>`world/blocks/payloads/render.rs` | 待核 `updateTile`、`draw` |
| `UnitPayload.java` | 仅映射 | `world/blocks/payloads/unit_payload.rs`<br>`graphics/payload_renderer.rs` | 待核 `update`、`write` |

#### `core/src/mindustry/world/blocks/power/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Battery.java` | 仅映射 | `world/blocks/power/battery.rs`<br>`world/blocks/construct_overwrite.rs` | 待核 `draw`、`init` |
| `BeamNode.java` | 仅映射 | `world/blocks/power/beam_node.rs`<br>`ui/fragments/building_bars/power.rs` | 待核 `updateTile`、`draw` |
| `ConsumeGenerator.java` | 仅映射 | `world/blocks/power/consume_generator.rs`<br>`ui/fragments/building_bars/power.rs` | 待核 `updateTile`、`init` |
| `HeaterGenerator.java` | 已核部分 | `world/blocks/power/heater_generator.rs`<br>`ui/fragments/building_bars/power.rs` | 热量增减及读写 |
| `ImpactReactor.java` | 仅映射 | `world/blocks/power/impact_reactor.rs`<br>`ui/fragments/building_bars/power.rs` | 待核 `updateTile`、`read` |
| `LightBlock.java` | 仅映射 | `world/blocks/power/light_block.rs`<br>`@desktop/logic_gpu.rs` | 待核 `updateTile`、`read` |
| `LongPowerNode.java` | 仅映射 | `world/blocks/power/long_power_node.rs`<br>`world/blocks/distribution/plan_render.rs` | 待核 `updateTile`、`draw` |
| `NuclearReactor.java` | 仅映射 | `world/blocks/power/nuclear_reactor.rs`<br>`ui/fragments/building_bars/power.rs` | 待核 `updateTile`、`read` |
| `PowerBlock.java` | 仅映射 | `world/blocks/power/power_block.rs` | 待核 `PowerBlock` |
| `PowerDiode.java` | 仅映射 | `world/blocks/power/power_diode.rs`<br>`ui/fragments/building_bars/diode.rs` | 待核 `updateTile`、`draw` |
| `PowerDistributor.java` | 仅映射 | `world/blocks/power/power_distributor.rs` | 待核 `PowerDistributor` |
| `PowerGenerator.java` | 仅映射 | `world/blocks/power/power_generator.rs`<br>`@desktop/map_assets_icons.rs` | 待核 `read`、`write` |
| `PowerGraph.java` | 仅映射 | `world/blocks/power/power_graph.rs` | 待核 `update`、`PowerGraph` |
| `PowerNode.java` | 仅映射 | `world/blocks/power/power_node.rs`<br>`graphics/building_selection.rs` | 待核 `draw`、`init` |
| `SolarGenerator.java` | 仅映射 | `world/blocks/power/solar_generator.rs`<br>`world/blocks/power/payload.rs` | 待核 `updateTile`、`setStats` |
| `ThermalGenerator.java` | 仅映射 | `world/blocks/power/thermal_generator.rs`<br>`world/blocks/distribution/metadata.rs` | 待核 `updateTile`、`init` |
| `VariableReactor.java` | 仅映射 | `world/blocks/power/variable_reactor.rs`<br>`ui/fragments/building_bars/power.rs` | 待核 `updateTile`、`read` |

#### `core/src/mindustry/world/blocks/production/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AttributeCrafter.java` | 仅映射 | `world/blocks/production/attribute_crafter.rs`<br>`ui/fragments/building_bars/crafters.rs` | 待核 `setStats`、`AttributeCrafter` |
| `BeamDrill.java` Δ | 已验局部 | `world/blocks/production/beam_drill.rs`<br>`world/blocks/production/render.rs` | 05：两束光端点及一次 0.3 × warmup 光照；已核扫描及读写 |
| `BurstDrill.java` | 仅映射 | `world/blocks/production/burst_drill.rs`<br>`ui/fragments/building_bars/mining.rs` | 待核 `updateTile`、`draw` |
| `Drill.java` | 仅映射 | `world/blocks/production/drill.rs`<br>`ui/fragments/building_bars/mining.rs` | 待核 `updateTile`、`read` |
| `Fracker.java` | 仅映射 | `world/blocks/production/fracker.rs`<br>`ui/fragments/building_bars/mining.rs` | 待核 `updateTile`、`setStats` |
| `GenericCrafter.java` | 仅映射 | `world/blocks/production/generic_crafter.rs`<br>`ui/fragments/building_bars/crafters.rs` | 待核 `updateTile`、`read` |
| `HeatCrafter.java` | 已核部分 | `world/blocks/production/heat_crafter.rs`<br>`ui/fragments/building_bars/heat.rs` | 热量、过热效率上限、状态提示和热源消费条件 |
| `Incinerator.java` | 仅映射 | `world/blocks/production/incinerator.rs`<br>`world/blocks/production/render.rs` | 待核 `updateTile`、`draw` |
| `ItemIncinerator.java` | 仅映射 | `world/blocks/production/item_incinerator.rs`<br>`world/blocks/production/render.rs` | 待核 `updateTile`、`draw` |
| `Pump.java` | 仅映射 | `world/blocks/production/pump.rs`<br>`ui/fragments/building_bars/mining.rs` | 待核 `updateTile`、`draw` |
| `Separator.java` | 仅映射 | `world/blocks/production/separator.rs`<br>`ui/fragments/building_bars/crafters.rs` | 待核 `updateTile`、`read` |
| `SingleBlockProducer.java` | 仅映射 | `world/blocks/production/single_block_producer.rs` | 待核 `SingleBlockProducer`、`recipe` |
| `SolidPump.java` | 仅映射 | `world/blocks/production/solid_pump.rs`<br>`ui/fragments/building_bars/mining.rs` | 待核 `updateTile`、`draw` |
| `WallCrafter.java` | 仅映射 | `world/blocks/production/wall_crafter.rs`<br>`ui/fragments/building_bars/mining.rs` | 待核 `updateTile`、`draw` |

#### `core/src/mindustry/world/blocks/sandbox/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ItemSource.java` | 已核部分 | `world/blocks/sandbox/item_source.rs`<br>`graphics/building_selection.rs` | 产出回调与跨配置缓存 |
| `ItemVoid.java` | 已核部分 | `world/blocks/sandbox/item_void.rs`<br>`modding/block_content/logistics.rs` | 独立吞吐统计不入存档 |
| `LiquidSource.java` | 已核部分 | `world/blocks/sandbox/liquid_source.rs`<br>`graphics/building_selection.rs` | 满容输出和新旧格式读取宽度 |
| `LiquidVoid.java` | 已核部分 | `world/blocks/sandbox/liquid_void.rs`<br>`modding/block_content/logistics.rs` | 放置清液与吞吐统计 |
| `PowerSource.java` | 已核部分 | `world/blocks/sandbox/power_source.rs`<br>`modding/block_content/power.rs` | 邻居更新许可及断电归零 |
| `PowerVoid.java` | 已核部分 | `world/blocks/sandbox/power_void.rs`<br>`modding/block_content/power.rs` | 电能消耗与统计移除 |

#### `core/src/mindustry/world/blocks/storage/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `CoreBlock.java` Δ | 已补待验 | `world/blocks/storage/core_block.rs`<br>`world/blocks/distribution/runtime.rs` | 已核物资分摊、重生；新增受损对象及事件，续核即时升级和换队 |
| `StorageBlock.java` | 已核部分 | `world/blocks/storage/storage_block.rs`<br>`modding/block_content/storage.rs` | 共享仓储、容量、堆栈及取出 |
| `Unloader.java` | 已核部分 | `world/blocks/storage/unloader.rs`<br>`modding/block_content/storage.rs` | 过滤、轮询、积累卸载和版本读写 |

#### `core/src/mindustry/world/blocks/units/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Reconstructor.java` | 仅映射 | `world/blocks/units/reconstructor.rs`<br>`world/build_context.rs` | 待核 `updateTile`、`read` |
| `RepairTower.java` | 仅映射 | `world/blocks/units/repair_tower.rs`<br>`world/blocks/units/repair_tower_render.rs` | 待核 `updateTile`、`draw` |
| `RepairTurret.java` | 仅映射 | `world/blocks/units/repair_turret.rs`<br>`world/blocks/units/repair_turret_content.rs` | 待核 `updateTile`、`read` |
| `UnitAssembler.java` Δ | 已核部分 | `world/blocks/units/sense.rs`<br>`world/blocks/units/unit_assembler.rs` | 本地版 sense 分支、既有快照读回 |
| `UnitAssemblerModule.java` | 仅映射 | `world/blocks/units/unit_assembler_module.rs`<br>`world/blocks/units/assembler_update.rs` | 待核 `updateTile`、`draw` |
| `UnitBlock.java` | 仅映射 | `world/blocks/units/unit_block.rs`<br>`net/call.rs` | 待核 `UnitBlock`、`unitBlockSpawn` |
| `UnitCargoLoader.java` | 仅映射 | `world/blocks/units/unit_cargo_loader.rs`<br>`net/call.rs` | 待核 `updateTile`、`read` |
| `UnitCargoUnloadPoint.java` | 仅映射 | `world/blocks/units/unit_cargo_unload_point.rs`<br>`graphics/building_selection.rs` | 待核 `updateTile`、`read` |
| `UnitFactory.java` | 已补待验 | `ui/fragments/plan_config_fragment.rs`<br>`world/blocks/units/unit_factory.rs` | 已接计划配置选项筛选及写回，非全部方块行为 |

#### `core/src/mindustry/world/consumers/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Consume.java` | 仅映射 | `world/consumers/consume.rs` | 待核 `update`、`apply` |
| `ConsumeCoolant.java` | 仅映射 | `world/consumers/consume_coolant.rs` | 待核 `ConsumeCoolant` |
| `ConsumeItemCharged.java` | 仅映射 | `world/consumers/consume_item_charged.rs` | 待核 `ConsumeItemCharged`、`itemEfficiencyMultiplier` |
| `ConsumeItemDynamic.java` | 仅映射 | `world/consumers/consume_dynamic.rs`<br>`world/consumers/consumption_inputs.rs` | 待核 `apply`、`trigger` |
| `ConsumeItemEfficiency.java` | 仅映射 | `world/consumers/consume_item_efficiency.rs` | 待核 `display`、`ConsumeItemEfficiency` |
| `ConsumeItemExplode.java` | 仅映射 | `world/consumers/consume_item_explode.rs`<br>`world/consumers/consumption_pass.rs` | 待核 `update`、`apply` |
| `ConsumeItemExplosive.java` | 仅映射 | `world/consumers/consume_item_explosive.rs` | 待核 `ConsumeItemExplosive`、`itemEfficiencyMultiplier` |
| `ConsumeItemFilter.java` | 仅映射 | `world/consumers/consume_item_filter.rs` | 待核 `update`、`apply` |
| `ConsumeItemFlammable.java` | 仅映射 | `world/consumers/consume_item_flammable.rs` | 待核 `ConsumeItemFlammable`、`itemEfficiencyMultiplier` |
| `ConsumeItemList.java` | 仅映射 | `world/consumers/consume_item_list.rs` | 待核 `ConsumeItemList`、`setMultipliers` |
| `ConsumeItemRadioactive.java` | 仅映射 | `world/consumers/consume_item_radioactive.rs` | 待核 `ConsumeItemRadioactive`、`itemEfficiencyMultiplier` |
| `ConsumeItems.java` | 仅映射 | `world/consumers/consume_items.rs` | 待核 `apply`、`display` |
| `ConsumeLiquid.java` | 仅映射 | `world/consumers/consume_liquid.rs` | 待核 `update`、`apply` |
| `ConsumeLiquidBase.java` | 待定位 | — | 待核 `apply`、`ConsumeLiquidBase` |
| `ConsumeLiquidFilter.java` | 仅映射 | `world/consumers/consume_liquid_filter.rs` | 待核 `update`、`apply` |
| `ConsumeLiquidFlammable.java` | 仅映射 | `world/consumers/consume_liquid_flammable.rs` | 待核 `display`、`ConsumeLiquidFlammable` |
| `ConsumeLiquids.java` | 仅映射 | `world/consumers/consume_liquids.rs` | 待核 `update`、`apply` |
| `ConsumeLiquidsDynamic.java` | 仅映射 | `world/consumers/consume_dynamic.rs`<br>`world/consumers/consumption_inputs.rs` | 待核 `update`、`apply` |
| `ConsumePayloadDynamic.java` | 仅映射 | `world/consumers/consume_dynamic.rs` | 候选；待核 `display`、`trigger` |
| `ConsumePayloadFilter.java` | 仅映射 | `world/consumers/consume_dynamic.rs` | 候选；待核 `display`、`trigger` |
| `ConsumePayloads.java` Δ | 仅映射 | `world/consumers/consume_dynamic.rs` | 候选；待核 `display`、`trigger` |
| `ConsumePower.java` | 仅映射 | `world/consumers/consume_power.rs` | 待核 `apply`、`display` |
| `ConsumePowerCondition.java` | 仅映射 | `world/consumers/consume_power.rs` | 待核 `ConsumePowerCondition`、`requestedPower` |
| `ConsumePowerDynamic.java` | 仅映射 | `world/consumers/consume_power.rs`<br>`world/blocks/payloads/stats.rs` | 待核 `display`、`ConsumePowerDynamic` |

#### `core/src/mindustry/world/draw/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `DrawArcSmelt.java` | 仅映射 | `world/draw/draw_arc_smelt.rs` | 待核 `draw` |
| `DrawBlock.java` | 仅映射 | `world/draw/draw_block.rs` | 待核 `draw`、`load` |
| `DrawBlockParts.java` | 仅映射 | `world/draw/draw_block_parts.rs` | 待核 `draw`、`load` |
| `DrawBlurSpin.java` | 仅映射 | `world/draw/draw_blur_spin.rs` | 待核 `draw`、`load` |
| `DrawBubbles.java` | 仅映射 | `world/draw/draw_bubbles.rs` | 待核 `draw`、`DrawBubbles` |
| `DrawCells.java` | 仅映射 | `world/draw/draw_cells.rs` | 待核 `draw`、`load` |
| `DrawCircles.java` | 仅映射 | `world/draw/draw_circles.rs` | 待核 `draw`、`DrawCircles` |
| `DrawCrucibleFlame.java` | 仅映射 | `world/draw/draw_crucible_flame.rs` | 待核 `draw` |
| `DrawCultivator.java` | 仅映射 | `world/draw/draw_cultivator.rs` | 待核 `draw`、`load` |
| `DrawDefault.java` | 仅映射 | `world/draw/draw_default.rs` | 待核 `draw`、`drawPlan` |
| `DrawFade.java` | 仅映射 | `world/draw/draw_fade.rs` | 待核 `draw`、`load` |
| `DrawFlame.java` | 仅映射 | `world/draw/draw_flame.rs` | 待核 `draw`、`load` |
| `DrawFrames.java` | 仅映射 | `world/draw/draw_frames.rs` | 待核 `draw`、`load` |
| `DrawGlowRegion.java` | 仅映射 | `world/draw/draw_glow_region.rs` | 待核 `draw`、`load` |
| `DrawHeatInput.java` | 仅映射 | `world/draw/draw_heat_input.rs` | 待核 `draw`、`load` |
| `DrawHeatOutput.java` | 仅映射 | `world/draw/draw_heat_output.rs` | 待核 `draw`、`load` |
| `DrawHeatRegion.java` | 仅映射 | `world/draw/draw_heat_region.rs` | 待核 `draw`、`load` |
| `DrawLiquidOutputs.java` | 仅映射 | `world/draw/draw_liquid_outputs.rs` | 待核 `draw`、`load` |
| `DrawLiquidRegion.java` | 仅映射 | `world/draw/draw_liquid_region.rs` | 待核 `draw`、`load` |
| `DrawLiquidTile.java` | 仅映射 | `world/draw/draw_liquid_tile.rs` | 待核 `draw`、`load` |
| `DrawMulti.java` | 仅映射 | `world/draw/draw_multi.rs` | 待核 `draw`、`load` |
| `DrawMultiWeave.java` | 仅映射 | `world/draw/draw_multi_weave.rs` | 待核 `draw`、`load` |
| `DrawParticles.java` | 仅映射 | `world/draw/draw_particles.rs` | 待核 `draw` |
| `DrawPistons.java` | 仅映射 | `world/draw/draw_pistons.rs` | 待核 `draw`、`load` |
| `DrawPlasma.java` | 仅映射 | `world/draw/draw_plasma.rs` | 待核 `draw`、`load` |
| `DrawPower.java` | 仅映射 | `world/draw/draw_power.rs` | 待核 `draw`、`load` |
| `DrawPulseShape.java` | 仅映射 | `world/draw/draw_pulse_shape.rs` | 待核 `draw`、`DrawPulseShape` |
| `DrawPumpLiquid.java` | 仅映射 | `world/draw/draw_pump_liquid.rs` | 待核 `draw`、`load` |
| `DrawRegion.java` | 仅映射 | `world/draw/draw_region.rs` | 待核 `draw`、`load` |
| `DrawShape.java` | 仅映射 | `world/draw/draw_shape.rs` | 待核 `draw` |
| `DrawSideRegion.java` | 仅映射 | `world/draw/draw_side_region.rs` | 待核 `draw`、`load` |
| `DrawSoftParticles.java` | 仅映射 | `world/draw/draw_soft_particles.rs` | 待核 `draw`、`load` |
| `DrawSpikes.java` | 仅映射 | `world/draw/draw_spikes.rs` | 待核 `draw`、`DrawSpikes` |
| `DrawTurret.java` | 仅映射 | `world/draw/draw_turret.rs` | 待核 `draw`、`load` |
| `DrawWarmupRegion.java` | 仅映射 | `world/draw/draw_warmup_region.rs` | 待核 `draw`、`load` |
| `DrawWeave.java` | 仅映射 | `world/draw/draw_weave.rs` | 待核 `draw`、`load` |

#### `core/src/mindustry/world/meta/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Attribute.java` | 仅映射 | `world/meta/attribute.rs` | 待核 `get`、`env` |
| `BlockFlag.java` | 仅映射 | `world/meta/block_flag.rs` | 待核枚举值、顺序和使用处 |
| `BlockGroup.java` | 仅映射 | `world/meta/block_group.rs` | 待核枚举值、顺序和使用处 |
| `BlockStatus.java` | 仅映射 | `world/meta/block_status.rs` | 待核枚举值、顺序和使用处 |
| `BuildVisibility.java` | 仅映射 | `world/meta/build_visibility.rs` | 待核 `visible`、`BuildVisibility` |
| `Env.java` | 仅映射 | `world/meta/env.rs` | 待核定义、默认值和调用处 |
| `Stat.java` | 仅映射 | `world/meta/stat.rs` | 待核 `Stat`、`localized` |
| `StatCat.java` | 仅映射 | `world/meta/stat_cat.rs` | 待核 `StatCat`、`localized` |
| `StatUnit.java` | 仅映射 | `world/meta/stat_unit.rs` | 待核 `StatUnit`、`localized` |
| `StatValue.java` | 仅映射 | `world/meta/stat_value.rs` | 待核 `display` |
| `StatValues.java` | 仅映射 | `world/meta/stat_values.rs`<br>`ui/dialogs/content_info_dialog.rs` | 待核 `string`、`bool` |
| `Stats.java` | 仅映射 | `world/meta/stats.rs`<br>`ui/dialogs/content_info_dialog.rs` | 待核 `add`、`addPercent` |

#### `core/src/mindustry/world/modules/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockModule.java` | 仅映射 | `world/modules/block_module.rs` | 待核 `read`、`write` |
| `ItemModule.java` | 仅映射 | `world/modules/item_module.rs`<br>`world/modules/flow.rs` | 待核 `read`、`write` |
| `LiquidModule.java` | 仅映射 | `world/modules/liquid_module.rs`<br>`world/modules/flow.rs` | 待核 `read`、`write` |
| `PowerModule.java` | 仅映射 | `world/modules/power_module.rs` | 待核 `read`、`write` |

### android

#### `android/src/mindustry/android/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AndroidLauncher.java` | 仅映射 | `@android/android_launcher.rs`<br>`@android/jni_host.rs` | 待核 `read`、`write` |
| `AndroidRhinoContext.java` | 仅映射 | `@android/android_rhino_context.rs` | 待核 `enter`、`AndroidContextFactory` |

### desktop

#### `desktop/src/mindustry/desktop/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `DesktopLauncher.java` | 仅映射 | `@desktop/desktop_launcher.rs`<br>`@desktop/native_file_dialog.rs` | 待核 `update`、`main` |
| `ErrorDialog.java` | 待定位 | — | 待核 `show` |

#### `desktop/src/mindustry/desktop/steam/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `SNet.java` | 未实现 | `@desktop/main.rs` | Steam 后端未接；待核启动开关与实际调用 |
| `SStats.java` | 未实现 | `@desktop/main.rs` | Steam 后端未接；待核启动开关与实际调用 |
| `SUser.java` | 未实现 | `@desktop/main.rs` | Steam 后端未接；待核启动开关与实际调用 |
| `SVars.java` | 未实现 | `@desktop/main.rs` | Steam 后端未接；待核启动开关与实际调用 |
| `SWorkshop.java` | 未实现 | `@desktop/main.rs` | Steam 后端未接；待核启动开关与实际调用 |

### ios

#### `ios/src/mindustry/ios/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `IOSLauncher.java` | 仅映射 | `@ios/ios_launcher.rs`<br>`@ios/lib.rs` | 待核 `createApplication`、`showFileChooser` |

### server

#### `server/src/mindustry/server/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ServerControl.java` | 仅映射 | `@server/server_control.rs`<br>`@server/commands.rs` | 待核 `setup`、`ServerControl` |
| `ServerLauncher.java` | 仅映射 | `@server/server_launcher.rs`<br>`@server/crash_handler.rs` | 待核 `init`、`main` |

### annotations

#### `annotations/src/main/java/mindustry/annotations/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Annotations.java` | 仅映射 | `entities/comp/world_label_comp.rs` | 待核 `value` |
| `BaseProcessor.java` | 仅映射 | `entities/unit_creation.rs` | 待核 `write`、`init` |

#### `annotations/src/main/java/mindustry/annotations/entity/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `EntityIO.java` | 已验局部 | `io/entity_sync.rs`<br>`io/entity_save.rs` | 02：本地单位消费同步值但保持本地位姿，插值两端归当前值 |
| `EntityProcess.java` | 仅映射 | `entities/all_group.rs`<br>`entities/decals.rs` | 待核 `process`、`getImports` |

#### `annotations/src/main/java/mindustry/annotations/impl/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AssetsProcess.java` | 仅映射 | `@desktop/audio_backend.rs`<br>`@desktop/font.rs` | 待核 `process`、`processUI` |
| `StructProcess.java` | 待定位 | — | 待核 `process`、`bitString` |

#### `annotations/src/main/java/mindustry/annotations/misc/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `LoadRegionProcessor.java` | 待定位 | — | 待核 `process`、`count` |
| `LogicStatementProcessor.java` | 仅映射 | `logic/l_statements.rs` | 待核 `process` |

#### `annotations/src/main/java/mindustry/annotations/remote/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `CallGenerator.java` | 仅映射 | `input/remote_control.rs`<br>`net/call.rs` | 待核 `generate`、`makeWriter` |
| `MethodEntry.java` | 待定位 | — | 待核 `MethodEntry` |
| `RemoteProcess.java` | 仅映射 | `net/rpc_schema.rs` | 待核 `process` |
| `SerializerResolver.java` | 待定位 | — | 待核 `locate`、`isEntity` |

#### `annotations/src/main/java/mindustry/annotations/util/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AnnotationProxyMaker.java` | 待定位 | — | 待核 `AnnotationProxyMaker`、`generateAnnotation` |
| `Selement.java` | 待定位 | — | 待核 `Selement`、`doc` |
| `Smethod.java` | 待定位 | — | 待核 `Smethod`、`isAny` |
| `Stype.java` | 待定位 | — | 待核 `Stype`、`of` |
| `Svar.java` | 待定位 | — | 待核 `Svar`、`descString` |
| `TypeIOResolver.java` | 待定位 | — | 待核 `resolve`、`fix` |

### tests

#### `tests/src/test/java/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ApplicationTests.java` | 待定位 | — | 待核 `init`、`setup` |
| `DataAssetTests.java` | 待定位 | — | 待核 `init`、`resetAfter` |
| `GenericModTest.java` | 待定位 | — | 待核 `grabMod`、`checkExistence` |
| `LogicTests.java` | 待定位 | — | 待核 `init`、`load` |
| `ModTestAllure.java` | 待定位 | — | 待核 `begin` |
| `PatcherTests.java` | 待定位 | — | 待核 `apply`、`init` |

#### `tests/src/test/java/power/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ConsumeGeneratorTests.java` | 待定位 | — | 待核 `createGenerator`、`generatorWorksProperlyWithLiquidInput` |
| `DirectConsumerTests.java` | 待定位 | — | 待核 `noPowerRequestedWithNoItems`、`noPowerRequestedWithInsufficientItems` |
| `PowerTestFixture.java` | 待定位 | — | 待核 `initializeDependencies`、`createFakeProducerBlock` |
| `PowerTests.java` | 待定位 | — | 待核 `init`、`directConsumerSatisfactionIsAsExpected` |

### tools

#### `tools/src/mindustry/tools/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Generators.java` | 仅映射 | `@desktop/renderer.rs`<br>`graphics/block_icons.rs` | 待核 `run`、`fluid` |
| `HeadlessSetup.java` | 待定位 | — | 待核 `setup`、`initialize` |
| `IconConverter.java` | 待定位 | — | 待核 `main`、`convert` |
| `ImagePacker.java` | 仅映射 | `graphics/block_icons.rs`<br>`graphics/content_icons.rs` | 待核 `get`、`main` |
| `ImageTileGenerator.java` | 仅映射 | `world/blocks/environment/tiles_generator.rs` | 待核 `generate` |
| `MapFixer.java` | 待定位 | — | 待核 `main`、`fixMapNames` |
| `SchemaGenerator.java` | 待定位 | — | 待核 `writeDefaultContent`、`writeSchema` |
| `ScriptMainGenerator.java` | 待定位 | — | 待核 `main`、`getClasses` |
