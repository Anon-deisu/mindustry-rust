# Mindustry Rust 逐文件交接

**2026-12-29 · 移植中**　[分区进度](#分区进度) · [接力说明](#接力说明) · [推送记录](#已推送范围与下一步) · [运行记录](#实际运行记录) · [逐文件清单](#逐文件记录)

## 核对总览

每个文件只计一次。状态以该行最新进展为准，新增改动优先计入「已补待验」。

| 状态 | 文件数 | 含义与下一步 |
| :-- | --: | :-- |
| 待定位 | **13 个** | 尚未找到对应实现，先查合并实现和调用处。 |
| 未实现 | **13 个** | 已确认所列功能缺失，需要补齐。 |
| 仅映射 | **329 个** | 已有代码位置，尚未对照行为。 |
| 已核部分 | **254 个** | 已对照部分行为，继续查其余分支。 |
| 已补待验 | **133 个** | 本机已修改，等待统一构建或合入。 |
| 编译已过 | **107 个** | 所列改动通过工作区检查并推送，待运行验证。 |
| 已验局部 | **12 个** | 所列场景已实际运行，其余场景仍待验。 |
| 整体验收 | **0 个** | 该文件的全部行为及调用链均已验收。 |
| 仅参考 | **10 个** | 上游测试源码，只作行为参考。 |
| **合计** | **871 个** | 全部原版 Java 源文件 |

## 分区进度

点击目录跳到对应清单。只列出该目录中数量非零的状态。

| 目录 | 共计 | 状态与文件数 |
| :-- | --: | :-- |
| [core/root](#core-root) | **2 个** | 已补待验 2 个 |
| [core/ai](#core-ai) | **30 个** | 已核部分 20 个 · 已补待验 1 个 · 编译已过 9 个 |
| [core/async](#core-async) | **4 个** | 仅映射 1 个 · 已核部分 3 个 |
| [core/audio](#core-audio) | **5 个** | 仅映射 5 个 |
| [core/content](#core-content) | **15 个** | 仅映射 1 个 · 已核部分 13 个 · 已补待验 1 个 |
| [core/core](#core-core) | **13 个** | 仅映射 3 个 · 已补待验 7 个 · 编译已过 2 个<br>已验局部 1 个 |
| [core/ctype](#core-ctype) | **4 个** | 已核部分 4 个 |
| [core/editor](#core-editor) | **28 个** | 仅映射 16 个 · 已核部分 1 个 · 已补待验 5 个<br>编译已过 3 个 · 已验局部 3 个 |
| [core/entities](#core-entities) | **139 个** | 待定位 2 个 · 仅映射 56 个 · 已核部分 41 个<br>已补待验 16 个 · 编译已过 24 个 |
| [core/game](#core-game) | **21 个** | 仅映射 9 个 · 已核部分 1 个 · 已补待验 5 个<br>编译已过 6 个 |
| [core/graphics](#core-graphics) | **40 个** | 待定位 1 个 · 仅映射 29 个 · 已核部分 3 个<br>已补待验 6 个 · 编译已过 1 个 |
| [core/input](#core-input) | **6 个** | 仅映射 2 个 · 已核部分 1 个 · 已补待验 3 个 |
| [core/io](#core-io) | **28 个** | 仅映射 2 个 · 已核部分 11 个 · 已补待验 8 个<br>编译已过 7 个 |
| [core/logic](#core-logic) | **36 个** | 仅映射 21 个 · 已核部分 4 个 · 已补待验 5 个<br>编译已过 6 个 |
| [core/maps](#core-maps) | **34 个** | 仅映射 9 个 · 已核部分 17 个 · 已补待验 4 个<br>编译已过 4 个 |
| [core/mod](#core-mod) | **24 个** | 未实现 4 个 · 仅映射 8 个 · 已核部分 4 个<br>已补待验 4 个 · 编译已过 4 个 |
| [core/net](#core-net) | **15 个** | 未实现 2 个 · 仅映射 1 个 · 已核部分 8 个<br>已补待验 1 个 · 编译已过 3 个 |
| [core/service](#core-service) | **3 个** | 仅映射 3 个 |
| [core/type](#core-type) | **34 个** | 已核部分 23 个 · 已补待验 6 个 · 编译已过 5 个 |
| [core/ui](#core-ui) | **84 个** | 未实现 1 个 · 仅映射 53 个 · 已核部分 3 个<br>已补待验 15 个 · 编译已过 8 个 · 已验局部 4 个 |
| [core/world](#core-world) | **258 个** | 仅映射 95 个 · 已核部分 95 个 · 已补待验 43 个<br>编译已过 23 个 · 已验局部 2 个 |
| [android](#android) | **2 个** | 仅映射 2 个 |
| [desktop](#desktop) | **7 个** | 未实现 6 个 · 仅映射 1 个 |
| [ios](#ios) | **1 个** | 仅映射 1 个 |
| [server](#server) | **2 个** | 已验局部 2 个 |
| [annotations](#annotations) | **18 个** | 待定位 7 个 · 仅映射 6 个 · 已核部分 2 个<br>已补待验 1 个 · 编译已过 2 个 |
| [tests](#tests) | **10 个** | 仅参考 10 个 |
| [tools](#tools) | **8 个** | 待定位 3 个 · 仅映射 5 个 |

## 接力说明

- **基准**：`mindustry-yuanban/core/src/mindustry/` 全部 823 个 Java 文件优先；平台、服务端、注解处理器、工具、上游测试从 `reference/Mindustry/` 补 48 个，共 **871 个、不重复计数**。Δ 表示本地核心源码与较早参考版内容有变化（37 个），按本地版核。资源和 Arc 依赖不混入 Java 数。测试源码只作行为参考。
- **路径**：各表标题 + 第一列是原版相对路径。Rust 列相对 `crates/mindustry/src/`；`@desktop/` 等代表 `crates/desktop/src/` 等。只列主要切入点；拆分实现可继续搜索完整 Java 路径的 `Source:` 注释。已补待验项包括本机在做的改动，新增文件可能还不在远端。
- **接力**：先查 `git status --short`、`git log origin/main --oneline`，避免重复改动。优先续验改动中的游戏路径，再查缺失和 Δ，最后逐目录清理其余项。按原版入口跟到 Rust 的调用者、状态、绘制或网络落点。**直接更新对应行**的切入点、所核行为和下一步，补发布记录；新增源码按目录补行。文末给出[检查遗漏与刷新统计](#检查遗漏与刷新统计)的方法。待核方法是阅读入口，不表示同名方法缺失。

## 已推送范围与下一步

以下批次均经隔离源码 `cargo check --workspace --locked` 并推送到 `origin/main`。这项验收只覆盖代码接入和编译；实际联机互通、存档往返和交互画面需按场景另记结果。

| 批次 | 已推送的范围 | 下一步验收 |
| :-- | :-- | :-- |
| 01 | 波次伤害与事件；地图上限、资源分块读取与设置恢复；管理请求、交互过滤与标记 | 对照波次清场、历史地图载入、桌面开房与专服同一操作 |
| 02 | 本地单位插值、逻辑全局文档、PNG 解码、力场及反弹归属 | 核现场控制权切换、地图目标脚本、资源图标与护盾交互 |
| 03 | 模组星球初始蓝图、控制器及波次；百科、像素化和语言设置事件 | 核两端载入结果、旧波次及设置触发时机 |
| 04 | 逻辑物品与载荷取放、移动射击预测、基地及 RTS 决策 | 核搬运同步、移动端辅助瞄准及波次派遣 |
| 05 | 消费者补丁、同步对象读写、激光钻头、处理器链接、死亡生成 | 核补丁撤销、迟到包、钻头预热及旧蓝图 |
| 06 | 热能生产升温、启动淡入、错误与消息弹窗、输入拦截 | 核局部时间倍率、长错误详情和对话框焦点 |
| 07 | 追踪目标与溅射顺序、同队核心受伤事件、脚本持有游戏对象 | 核雾区、脱表建筑、伤害归属及脚本事件 |
| 08 | 施工反馈与废墟、运输、逻辑屏纹理、灭火与破盾、离线损伤 | 核施工中断、载荷出口、多级显示器及离线战损 |
| 09 | 导弹及电磁弹、单位模板与能力、队伍补丁、地形面板、建筑感知、核心换队 | 核发射者切换、模组撤销、核心资源合并与拆分 |
| 10 | 队伍边界、雾区取整、旧版实体、编队、地图脚本、核心升级、逻辑拆除、弹体绘制及履带 | 核旧存档、换队、脚本失败、核心库存、履带压伤与画面层次 |
| 11 | 规则、滤镜、联机、战役结算、专服与脚本事件、编辑器、控制台、建造配置和战役提示 | 桌面及服务端已构建；运行范围见下表，续核对端操作与战役全流程 |

本轮前已推送的天气同 ID 对象身份、队友建造预览、单位读档、失焦暂停与聊天等保留在对应行。旧版 `docs/PORT_STATUS.md` 属历史快照，不能据其统计当前进度。

## 实际运行记录

以下为对应构建实际运行过的路径。证据目录均相对本机 `target/verification/`，未随源码推送；可按操作复查。

| 构建与场景 | 实际操作与观察 | 本机记录 |
| :-- | :-- | :-- |
| 10+11 Rust 专服 | `host Maze` → `runwave`：第 1 波 0 敌人变为第 2 波 1 敌人；`save roundtrip` → `stop` → `load roundtrip` 后地图、波次、1 个敌人保留；`nextmap Fork` → `gameover` 后进入 Fork 第 1 波；停服退出码 0。未接玩家。 | `runtime-server/rust11/` |
| 10+11 存档双向 | 原版专服 8-release 160.8（Java 17.0.8）读取 Rust 的 `roundtrip.msav`，再由 Rust 读取原版的 `from_java.msav`，两向恢复 Maze 第 2 波、1 单位和 1 敌人，且倒计时继续。 | `runtime-server/java11/`、`runtime-server/java11-rust/` |
| 10+11 中文桌面 | 第 90 帧淡入后见背景、标志及 6 项主菜单；Maze 可见波次、小地图和 WASD 提示。快捷键与鼠标建 Duo：第 219 帧进度 0.3143，第 330 帧建成并扣 35 铜，取 30 后核心 135，再投 15 后玩家余 15、炮塔 30 发。 | `runtime-ui/batch11/zh-menu.png`、`maze-ready-*.png` |
| 10+11 编辑器 | 从主菜单进入列表、新建命名，画布、图层工具栏及平移已见。该次 `editor-brush.png` 记录的是平移，不计画笔操作。 | `runtime-ui/batch11/editor-*.png` |
| 10+11 桌面控制台 | Maze 中文界面，F8 打开，脚本可读 sharded、库存 200 和玩家；↑/↓ 切换历史并还原草稿，`17+25` 得 42，滚轮移动一条，`clear` 清空，F8 隐藏未提交内容。 | `console-20261229/` |

## 逐文件记录

### core-root

#### `core/src/mindustry/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ClientLauncher.java` | 已补待验 | `@desktop/main.rs`<br>`@desktop/startup_launcher.rs` | 11 已编译初始化；另补加载日志、GL 信息、控制台及 last_log.txt |
| `Vars.java` | 已补待验 | `@desktop/main.rs`<br>`@desktop/native_console.rs` | 11 已编译初始化；另补加载日志、GL 信息、控制台及 last_log.txt |

### core-ai

#### `core/src/mindustry/ai/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Astar.java` | 已核部分 | `ai/astar.rs` | 寻路队列和路径回溯 |
| `BaseBuilderAI.java` | 编译已过 | `ai/base_builder_ai.rs`<br>`ai/team_runtime.rs` | 04：随机序列与核心类型判定 |
| `BaseRegistry.java` | 已核部分 | `ai/base_registry.rs` | 资源分组与排序 |
| `BlockIndexer.java` | 编译已过 | `ai/block_indexer.rs` | 07：子弹索敌接入空队伍及脱表建筑查询 |
| `ControlPathfinder.java` | 已补待验 | `ai/control_pathfinder.rs` | 两级寻路、流场、射线及费用；补簇失效、周期清理与目标更新，线程及调试绘制待核 |
| `ItemUnitStance.java` | 已核部分 | `ai/item_unit_stance.rs` | 8 个姿态、物品姿态与互斥注册 |
| `PathfindQueue.java` | 已核部分 | `ai/pathfind_queue.rs` | 寻路队列和路径回溯 |
| `Pathfinder.java` | 编译已过 | `ai/pathfinder.rs`<br>`ai/world_adapter.rs` | 11：流场预载、门与在建实体；后台队列及 PositionTarget 待核 |
| `RtsAI.java` | 编译已过 | `ai/rts_ai.rs` | 04：随机序列、海军判定、战力及非头段不派令 |
| `UnitCommand.java` | 已核部分 | `ai/unit_command.rs` | 10 个内置指令及注册顺序 |
| `UnitGroup.java` | 编译已过 | `ai/unit_group.rs` | 10：编队中心直接除人数；另核四叉树插入及碰撞，续核释放 |
| `UnitStance.java` | 已核部分 | `ai/unit_stance.rs` | 8 个姿态、物品姿态与互斥注册 |
| `WaveSpawner.java` | 编译已过 | `ai/unit_wave_spawn_host.rs`<br>`ai/wave_spawner.rs` | 01：出生冲击统一范围伤害、死亡事件与建筑结算 |

#### `core/src/mindustry/ai/types/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AssemblerAI.java` | 已核部分 | `ai/types/assembler_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `BoostAI.java` | 已核部分 | `ai/types/boost_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `BuilderAI.java` | 已核部分 | `ai/types/builder_ai.rs` | nearEnemy 以敌塔范围扫描判定；原版查炮塔树 |
| `CargoAI.java` | 已核部分 | `ai/types/cargo_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `CommandAI.java` | 编译已过 | `ai/types/command_ai.rs`<br>`ai/types/command_runtime.rs` | 09：发射者与命令控制单位保持真实引用 |
| `DefenderAI.java` Δ | 已核部分 | `ai/types/defender_ai.rs` | 跟随目标筛选、间距及无目标处理 |
| `FlyingAI.java` | 已核部分 | `ai/types/flying_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `FlyingFollowAI.java` | 已核部分 | `ai/types/flying_follow_ai.rs` | 跟随目标筛选、间距及无目标处理 |
| `GroundAI.java` | 已核部分 | `ai/types/ground_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `HugAI.java` | 已核部分 | `ai/types/hug_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `LogicAI.java` | 编译已过 | `ai/types/logic_ai.rs` | 10：过期检查后寻路，检查武器，飞行卸载失败恢复控制器 |
| `MinerAI.java` | 已核部分 | `ai/types/miner_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `MissileAI.java` | 编译已过 | `ai/types/missile_ai.rs` | 09：建筑碰撞同步击杀，保留导弹射手与控制单位 |
| `NoAI.java` | 已核部分 | `ai/types/no_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `PrebuildAI.java` | 已核部分 | `ai/types/prebuild_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `RepairAI.java` | 已核部分 | `ai/types/repair_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `SuicideAI.java` | 已核部分 | `ai/types/suicide_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |

### core-async

#### `core/src/mindustry/async/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AsyncCore.java` | 已核部分 | `asyncs/async_core.rs`<br>`asyncs/avoidance_process.rs` | 更新顺序、分层碰撞及双缓冲；待核单帧实际前后关系 |
| `AsyncProcess.java` | 仅映射 | `asyncs/async_process.rs` | 待核 `init`、`reset` |
| `AvoidanceProcess.java` | 已核部分 | `asyncs/avoidance_process.rs` | 更新顺序、分层碰撞及双缓冲；待核单帧实际前后关系 |
| `PhysicsProcess.java` | 已核部分 | `asyncs/physics_process.rs`<br>`asyncs/unit_physics.rs` | 更新顺序、分层碰撞及双缓冲；待核单帧实际前后关系 |

### core-audio

#### `core/src/mindustry/audio/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AmbientSource.java` | 仅映射 | `audio/ambient_source.rs` | 待核 `isValid`、`shouldAmbientSound` |
| `MusicContainer.java` | 仅映射 | `audio/music_container.rs` | 待核 `get` |
| `SoundControl.java` | 仅映射 | `audio/sound_control.rs`<br>`@desktop/effects.rs` | 待核 `update`、`run` |
| `SoundLoop.java` | 仅映射 | `audio/sound_loop.rs` | 待核 `update`、`stop` |
| `SoundPriority.java` | 仅映射 | `audio/sound_priority.rs` | 待核 `init`、`max` |

### core-content

#### `core/src/mindustry/content/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Blocks.java` Δ | 已补待验 | `content/blocks.rs`<br>`content/block_defenses.rs` | 08 已编译装甲带速度；另补 Afflict 共用弹种、路由及来源逻辑配置 |
| `Bullets.java` | 已核部分 | `content/bullets.rs` | 6 种内置弹和闪电碰撞 |
| `ErekirTechTree.java` | 已核部分 | `content/erekir_tech_tree.rs`<br>`content/runtime_context.rs` | 152 节点及目标数量；另核弹种再平衡和 4 项倍率 |
| `Fx.java` | 仅映射 | `content/fx.rs`<br>`@desktop/effect_assets.rs` | 待核定义、默认值和调用处 |
| `Items.java` | 已核部分 | `content/items.rs` | 22 项顺序、数值、两星球列表与差集 |
| `Liquids.java` | 已核部分 | `content/liquids.rs` | 11 项、共存和细胞液 |
| `Loadouts.java` | 已核部分 | `content/loadouts.rs` | 4 张蓝图及读入 |
| `Planets.java` | 已核部分 | `content/planets.rs`<br>`graphics/g3d/planet_mesh.rs` | 7 个星球、规则、网格与小行星参数 |
| `SectorPresets.java` | 已核部分 | `content/sector_presets.rs` | 45 个预设的顺序、星球、编号和字段；续核资源接线 |
| `SerpuloTechTree.java` | 已核部分 | `content/serpulo_tech_tree.rs` | 223 节点顺序、类型和目标数量 |
| `StatusEffects.java` | 已核部分 | `content/status_effects.rs` | 23 项数值及延迟亲和、相反注册 |
| `TeamEntries.java` | 已核部分 | `content/registry.rs`<br>`ui/dialogs/database_context.rs` | 原版 load 无内置项，内容表初始为空，数据库使用该表 |
| `TechTree.java` | 已核部分 | `content/tech_tree.rs`<br>`content/runtime_context.rs` | 节点、目标及进度保存 |
| `UnitTypes.java` | 已核部分 | `content/unit_types.rs`<br>`content/unit_types_naval.rs` | 原版无 Segmentc 的 EntityDef，未给同步包追加 parentId |
| `Weathers.java` | 已核部分 | `content/weathers.rs` | 6 项属性、风、声音与时长 |

### core-core

#### `core/src/mindustry/core/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ContentLoader.java` | 编译已过 | `core/content_loader.rs`<br>`content/registry.rs` | 11：模组内容载入、初始化和客户端加载事件分派 |
| `Control.java` | 已补待验 | `@desktop/native_campaign.rs`<br>`@desktop/capture_save.rs` | 11 已编译战役解锁、重载、失守存档和缩放确认；续核全地图截图 |
| `FileTree.java` | 仅映射 | `core/file_tree.rs` | 待核 `get`、`addFile` |
| `GameState.java` | 已补待验 | `game/game_state.rs`<br>`core/logic.rs` | 10、11 已编译雾区、队伍及状态；首领栏改持有真实单位引用 |
| `Logic.java` | 已验局部 | `core/logic.rs`<br>`core/simulation_events.rs` | 11：专服波次及轮换；战役存档、重建、死队清理与脚本分派已编译，续核脚本时序 |
| `NetClient.java` | 已补待验 | `core/net_client.rs`<br>`@desktop/native_network.rs` | 01、11 已编译管理、聊天、连接及胜负；新增 8 种文本和二进制自定义包 |
| `NetServer.java` Δ | 已补待验 | `core/net_server.rs`<br>`modding/script_host.rs` | 01、11 已编译管理、聊天、连接及胜负；新增 8 种文本和二进制自定义包 |
| `PerfCounter.java` | 已补待验 | `ui/fragments/performance_fragment.rs`<br>`core/perf_counter.rs` | 原版 14 项计时与 9 项分时条，120 帧平均、100ms 刷新；独立进程面板另计 |
| `Platform.java` | 仅映射 | `core/net_client.rs`<br>`@desktop/native_network.rs` | 待核 `write`、`loadJar` |
| `Renderer.java` | 已补待验 | `@desktop/renderer.rs`<br>`@desktop/background_gpu.rs` | 地图和行星背景、世界泛光层、设置；待验过场、全图截图及回调 |
| `UI.java` | 编译已过 | `ui/mod.rs`<br>`ui/notifications.rs` | 06、11：启动遮罩、异常消息、UTF-16 输入、链接及复制确认 |
| `Version.java` | 仅映射 | `core/version.rs` | 待核 `init`、`isAtLeast` |
| `World.java` | 已补待验 | `core/world.rs`<br>`core/sector_loader.rs` | 已核载入及施工实体，补碰撞前后顺序和寻路预载 |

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
| `DrawOperation.java` | 已补待验 | `editor/draw_operation.rs`<br>`editor/world_operation_target.rs` | 地板和覆盖层修改的事件错误向上返回 |
| `EditorRenderer.java` | 已验局部 | `editor/editor_renderer.rs`<br>`editor/editor_sprite_cache.rs` | 11：新建石头画布及平移；分块、旋转和阴影细节待核 |
| `EditorSpriteCache.java` | 编译已过 | `editor/editor_renderer.rs`<br>`editor/editor_sprite_cache.rs` | 11：地形复用、60 格分块、旋转和层序、线性阴影及隔帧刷新 |
| `EditorTile.java` | 已补待验 | `editor/editor_tile.rs` | 地板与覆盖层事件中断后停止后续修改和发包 |
| `EditorTool.java` | 已补待验 | `editor/editor_tool.rs` | 地板和覆盖层修改的事件错误向上返回 |
| `MapEditor.java` | 已补待验 | `editor/map_editor.rs`<br>`editor/map_editor_renderer.rs` | 地板和覆盖层修改的事件错误向上返回 |
| `MapEditorDialog.java` | 已验局部 | `ui/dialogs/map_editor_dialog.rs`<br>`editor/map_load_dialog.rs` | 11：桌面从主菜单进入列表、新建命名，画布和工具出现 |
| `MapGenerateDialog.java` | 已补待验 | `ui/dialogs/map_generate_dialog.rs`<br>`maps/filters/filter.rs` | 11 已编译过滤器回调，编辑器选项及提交顺序待验 |
| `MapInfoDialog.java` | 仅映射 | `editor/map_info_dialog.rs`<br>`@desktop/map_info_editor.rs` | 待核 `setup` |
| `MapLoadDialog.java` | 仅映射 | `editor/map_load_dialog.rs` | 待核 `rebuild` |
| `MapLocalesDialog.java` | 仅映射 | `editor/map_locales_dialog.rs`<br>`editor/map_locales_model.rs` | 待核 `show`、`setup` |
| `MapObjectivesCanvas.java` | 仅映射 | `editor/map_objectives_canvas.rs` | 待核 `draw`、`touchDown` |
| `MapObjectivesDialog.java` | 编译已过 | `@desktop/map_objectives_editor.rs`<br>`editor/map_objectives_dialog.rs` | 02：首次打开脚本即接全局变量及特效库 |
| `MapProcessorsDialog.java` | 仅映射 | `editor/map_processors_dialog.rs`<br>`editor/map_processors_context.rs` | 待核 `setup`、`rebuild` |
| `MapResizeDialog.java` | 仅映射 | `editor/map_resize_dialog.rs`<br>`@desktop/editor_image_import.rs` | 待核 `get` |
| `MapView.java` | 已验局部 | `editor/editor_gestures.rs`<br>`ui/dialogs/map_editor_dialog/map_view.rs` | 11：编辑器平移；图例滚动和双指缩放已编译，画笔待操作 |
| `OperationStack.java` | 仅映射 | `editor/operation_stack.rs` | 待核 `clear`、`add` |
| `SectorGenerateDialog.java` | 仅映射 | `editor/sector_generate_dialog.rs`<br>`@desktop/sector_generate.rs` | 待核 `apply`、`setup` |
| `WaveGraph.java` | 编译已过 | `editor/editor_gestures.rs`<br>`editor/wave_graph.rs` | 11：双指缩放、图例横向滚动、地图网格与笔刷预览 |
| `WaveInfoDialog.java` | 仅映射 | `editor/wave_info_dialog.rs` | 待核 `setup`、`buildGroups` |

#### `core/src/mindustry/editor/data/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AssetView.java` | 仅映射 | `editor/map_assets_dialog.rs` | 页面和按钮并入资产对话框，待核分栏与响应 |
| `MapAssetsDialog.java` | 仅映射 | `editor/map_assets_dialog.rs`<br>`@desktop/map_assets_editor.rs` | 待核 `changeType`、`rebuild` |
| `MapAudioView.java` | 仅映射 | `@desktop/map_asset_audio.rs`<br>`editor/map_assets_dialog.rs` | 待核 `build`、`remove` |
| `MapBundlesView.java` | 仅映射 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 待核 `build`、`buildButtons` |
| `MapContentView.java` | 仅映射 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 待核 `build`、`buildButtons` |
| `MapImagesView.java` | 已核部分 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 图片重命名已复用资源路径规则 |
| `MapPatchesView.java` | 仅映射 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 待核 `build`、`buildButtons` |

### core-entities

#### `core/src/mindustry/entities/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Damage.java` | 编译已过 | `entities/combat_world.rs`<br>`entities/damage.rs` | 01、07：出生冲击、穿透溅射、建筑先于状态、排除区死亡事件 |
| `Effect.java` | 仅映射 | `entities/effect.rs`<br>`entities/decals.rs` | 待核 `init`、`create` |
| `EntityCollisions.java` | 仅映射 | `entities/entity_collisions.rs` | 待核 `moveCheck`、`move` |
| `EntityGroup.java` | 编译已过 | `entities/player_world.rs`<br>`entities/entity_group.rs` | 11：重载迭代按当前槽取得玩家引用 |
| `EntityIndexer.java` | 已核部分 | `entities/sync_group.rs` | 交换移除末项时按组内对象回写索引，未另建回调类 |
| `Fires.java` | 已补待验 | `entities/fires.rs`<br>`core/logic.rs` | 保留原地块引用，火球联机创建，火焰和液池移除及创建事件 |
| `GroupDefs.java` | 仅映射 | `entities/all_group.rs`<br>`entities/draw_group.rs` | 待核定义、默认值和调用处 |
| `Leg.java` | 已核部分 | `entities/comp/legs_comp.rs` | joint、base、group、moving、stage 字段 |
| `LegDestroyData.java` | 已核部分 | `entities/effect.rs`<br>`content/fx/data.rs` | 腿段数据与 leg_destroy 绘制；触发见 LegsComp |
| `Lightning.java` Δ | 已核部分 | `entities/combat_world/context.rs`<br>`entities/lightning.rs` | 已核分支伤害倍率 |
| `Mover.java` | 仅映射 | `entities/mover.rs` | 待核 `move` |
| `Predict.java` Δ | 已核部分 | `entities/predict.rs`<br>`type_/weapon.rs` | 速度小于 0.01 或跟随瞄准时不计算提前量 |
| `Puddles.java` | 已补待验 | `entities/puddles.rs` | 保留原地块引用，火球联机创建，火焰和液池移除及创建事件 |
| `Sized.java` | 已核部分 | `entities/unit_abilities.rs`<br>`entities/abilities/ability.rs` | 接口按具体对象内联 hit_size；续核各碰撞调用 |
| `TargetPriority.java` | 仅映射 | `entities/target_priority.rs` | 待核定义、默认值和调用处 |
| `UnitSorts.java` | 仅映射 | `entities/unit_sorts.rs` | 待核 `grouped` |
| `Units.java` | 编译已过 | `entities/combat_world/context.rs`<br>`entities/unit_creation.rs` | 07：阵营视野、大单位八点、建筑边沿及优先级；脚本最近敌人 |

#### `core/src/mindustry/entities/abilities/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Ability.java` | 已核部分 | `entities/abilities/ability.rs`<br>`entities/unit_abilities.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `ArmorPlateAbility.java` | 编译已过 | `entities/abilities/armor_plate_ability.rs`<br>`modding/patch_abilities.rs` | 09：模组护甲能力解析及内嵌补丁 |
| `EmptyDataAbility.java` | 已核部分 | `entities/abilities/empty_data_ability.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `EnergyFieldAbility.java` | 已核部分 | `entities/abilities/energy_field_ability.rs`<br>`entities/unit_ability_adapters.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `ForceFieldAbility.java` Δ | 已补待验 | `entities/abilities/force_field_ability.rs`<br>`entities/unit_abilities.rs` | 02 已编译护盾及反弹；新增同 ID 弹按真实对象吸收和回读 |
| `LiquidExplodeAbility.java` | 已核部分 | `entities/abilities/liquid_explode_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `LiquidRegenAbility.java` | 已核部分 | `entities/abilities/liquid_regen_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `MoveEffectAbility.java` | 已核部分 | `entities/abilities/move_effect_ability.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `MoveLightningAbility.java` | 已核部分 | `entities/abilities/move_lightning_ability.rs`<br>`entities/unit_ability_adapters.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `RegenAbility.java` | 已核部分 | `entities/abilities/regen_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `RepairFieldAbility.java` | 已核部分 | `entities/abilities/repair_field_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `ShieldArcAbility.java` | 已补待验 | `entities/unit_ability_adapters.rs`<br>`entities/unit_abilities.rs` | 02 已编译护盾及反弹；新增同 ID 弹按真实对象吸收和回读 |
| `ShieldRegenFieldAbility.java` | 已核部分 | `entities/abilities/shield_regen_field_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `SpawnDeathAbility.java` | 编译已过 | `entities/abilities/spawn_death_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 05：按实际对象设置出生朝向 |
| `StatusFieldAbility.java` | 已核部分 | `entities/abilities/status_field_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `SuppressionFieldAbility.java` | 已核部分 | `entities/abilities/suppression_field_ability.rs`<br>`entities/unit_ability_adapters.rs` | 默认值与主要生命周期；调度见 entities/unit_abilities.rs |
| `UnitSpawnAbility.java` | 编译已过 | `graphics/unit_renderer.rs`<br>`entities/abilities/unit_spawn_ability.rs` | 11：队伍未超上限且不在载荷中时绘制产出投影 |

#### `core/src/mindustry/entities/bullet/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ArtilleryBulletType.java` | 仅映射 | `entities/bullet/artillery_bullet_type.rs` | 待核 `update` |
| `BasicBulletType.java` | 编译已过 | `entities/bullet/basic_bullet_type.rs` | 10：按父类及各自顺序绘制部件、拖尾和水下层次 |
| `BombBulletType.java` | 仅映射 | `entities/bullet/bomb_bullet_type.rs` | 待核定义、默认值和调用处 |
| `BulletType.java` Δ | 编译已过 | `entities/bullet/bullet_type.rs`<br>`entities/combat_world/context.rs` | 07、09、10：追踪和溅射、二次导弹射手、零件加载及拖尾后绘制 |
| `ContinuousBulletType.java` | 仅映射 | `entities/bullet/continuous_bullet_type.rs` | 待核 `update`、`init` |
| `ContinuousFlameBulletType.java` | 已核部分 | `entities/bullet/continuous_flame_bullet_type.rs` | 核对自定义绘制，不套用普通弹头绘制 |
| `ContinuousLaserBulletType.java` | 已核部分 | `entities/bullet/continuous_laser_bullet_type.rs` | 核对自定义绘制，不套用普通弹头绘制 |
| `EmpBulletType.java` | 编译已过 | `entities/combat_world/context.rs`<br>`ai/block_indexer.rs` | 09：范围建筑查询使用同帧炮塔索引 |
| `EmptyBulletType.java` | 仅映射 | `entities/bullet/empty_bullet_type.rs` | 待核定义、默认值和调用处 |
| `ExplosionBulletType.java` | 仅映射 | `entities/bullet/explosion_bullet_type.rs` | 待核定义、默认值和调用处 |
| `FireBulletType.java` | 已补待验 | `entities/bullet/fire_bullet_type.rs` | 保留原地块引用，火球联机创建，火焰和液池移除及创建事件 |
| `FlakBulletType.java` | 仅映射 | `entities/bullet/flak_bullet_type.rs` | 待核 `update` |
| `InterceptorBulletType.java` | 仅映射 | `entities/bullet/interceptor_bullet_type.rs` | 待核 `update` |
| `LaserBoltBulletType.java` | 编译已过 | `entities/bullet/laser_bolt_bullet_type.rs` | 10：按父类及各自顺序绘制部件、拖尾和水下层次 |
| `LaserBulletType.java` | 已核部分 | `entities/bullet/laser_bullet_type.rs` | 核对自定义绘制，不套用普通弹头绘制 |
| `LightningBulletType.java` | 仅映射 | `entities/bullet/lightning_bullet_type.rs` | 待核 `init`、`calculateRange` |
| `LiquidBulletType.java` | 编译已过 | `entities/bullet/liquid_bullet_type.rs` | 10：按父类及各自顺序绘制部件、拖尾和水下层次 |
| `MassDriverBolt.java` | 仅映射 | `entities/bullet/mass_driver_bolt.rs`<br>`entities/combat_world/mass_driver.rs` | 待核 `update`、`despawned` |
| `MissileBulletType.java` | 仅映射 | `entities/bullet/missile_bullet_type.rs` | 待核定义、默认值和调用处 |
| `MultiBulletType.java` | 已核部分 | `entities/bullet/multi_bullet_type.rs` | 分发次数、最后返回值及 DPS 不乘重复数 |
| `PointBulletType.java` | 已核部分 | `entities/bullet/point_bullet_type.rs` | 创建即命中，最近合规单位筛选 |
| `PointLaserBulletType.java` | 编译已过 | `entities/bullet/point_laser_bullet_type.rs` | 10：按父类及各自顺序绘制部件、拖尾和水下层次 |
| `RailBulletType.java` | 仅映射 | `entities/bullet/rail_bullet_type.rs` | 待核 `init`、`calculateRange` |
| `SapBulletType.java` | 已核部分 | `entities/bullet/sap_bullet_type.rs` | 核对自定义绘制，不套用普通弹头绘制 |
| `ShrapnelBulletType.java` | 已核部分 | `entities/bullet/shrapnel_bullet_type.rs` | 核对自定义绘制，不套用普通弹头绘制 |
| `SpaceLiquidBulletType.java` | 编译已过 | `entities/bullet/space_liquid_bullet_type.rs` | 10：按父类及各自顺序绘制部件、拖尾和水下层次 |

#### `core/src/mindustry/entities/comp/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockUnitComp.java` | 仅映射 | `entities/comp/block_unit_comp.rs`<br>`world/blocks/defense/block_unit_world.rs` | 待核 `update`、`tile` |
| `BuilderComp.java` | 已核部分 | `entities/comp/builder_comp.rs`<br>`@desktop/native_builder_plan.rs` | 已核施工读取原计划配置；待核循环声及选择事件 |
| `BuildingComp.java` | 已补待验 | `world/build.rs`<br>`world/blocks/logic/runtime.rs` | 08、09、11 已编译施工、感知和配置；另补多格四方向与 nearby 寻址 |
| `BuildingTetherComp.java` | 仅映射 | `entities/comp/building_tether_comp.rs` | 待核 `update` |
| `BulletComp.java` | 编译已过 | `entities/comp/bullet_comp.rs`<br>`entities/combat_world.rs` | 11：逻辑 targetp 支持子弹 |
| `ChildComp.java` | 仅映射 | `entities/comp/child_comp.rs`<br>`world/blocks/units/repair_turret_parent.rs` | 待核 `update`、`add` |
| `CrawlComp.java` | 仅映射 | `entities/comp/crawl_comp.rs`<br>`entities/unit_creation.rs` | 待核 `update`、`solidity` |
| `DamageComp.java` | 仅映射 | `entities/comp/damage_comp.rs` | 待核定义、默认值和调用处 |
| `DecalComp.java` | 仅映射 | `entities/comp/decal_comp.rs`<br>`entities/decals.rs` | 待核 `draw`、`clipSize` |
| `DrawComp.java` | 已核部分 | `entities/draw_group.rs`<br>`@desktop/native_draw_group.rs` | 按绘制组分派 draw 与 clipSize；续核原版缺省裁剪范围 |
| `EffectStateComp.java` | 仅映射 | `@desktop/effects.rs`<br>`entities/effect/effect_state.rs` | 待核 `draw`、`clipSize` |
| `ElevationMoveComp.java` | 仅映射 | `entities/comp/vel_comp.rs` | 待核 `solidity` |
| `EntityComp.java` | 仅映射 | `entities/unit_creation.rs`<br>`entities/unit_ref.rs` | 待核 `update`、`read` |
| `FireComp.java` | 已补待验 | `io/world_entity_sync.rs`<br>`io/world_entity_save.rs` | 05 已编译组内对象读写；改按同一地块引用的当前位置保存和同步 |
| `HealthComp.java` | 仅映射 | `entities/comp/health_comp.rs`<br>`world/blocks/defense/block_unit_world.rs` | 待核 `update`、`isValid` |
| `HitboxComp.java` | 仅映射 | `entities/comp/hitbox_comp.rs`<br>`entities/unit_creation.rs` | 待核 `update`、`add` |
| `ItemsComp.java` | 仅映射 | `entities/comp/unit_comp.rs` | 待核 `update`、`itemCapacity` |
| `LaunchCoreComp.java` | 待定位 | — | 核心升空、阴影和烟雾；未见上游主动创建，与发射过场分开 |
| `LegsComp.java` | 编译已过 | `entities/comp/legs_comp.rs`<br>`entities/unit_world.rs` | 11：死亡三次动态爆炸、腿段及延长段碎片 |
| `MechComp.java` | 编译已过 | `io/entity_sync.rs`<br>`entities/comp/mech_comp.rs` | 02：本地单位消费同步值但保持本地位姿，插值两端归当前值 |
| `MinerComp.java` | 已补待验 | `entities/comp/miner_comp.rs`<br>`entities/unit_world.rs` | 循环音效按当前单位和坐标派发，产量仍只记一次 |
| `OwnerComp.java` | 仅映射 | `entities/comp/owner_comp.rs` | 待核定义、默认值和调用处 |
| `PayloadComp.java` | 编译已过 | `entities/comp/payload_comp.rs`<br>`entities/application_tasks.rs` | 11：按规则给原对象派发销毁和销毁后回调，单位载荷无回调 |
| `PhysicsComp.java` | 仅映射 | `entities/comp/physics_comp.rs` | 待核 `mass`、`impulse` |
| `PlayerComp.java` | 编译已过 | `io/player_serialization.rs`<br>`entities/player_world.rs` | 01、11：交互反馈、换控事件后重读瞄准、MOTD |
| `PosComp.java` | 编译已过 | `io/entity_sync.rs`<br>`io/player_serialization.rs` | 02：本地单位消费同步值但保持本地位姿，插值两端归当前值 |
| `PosTeamDef.java` | 已核部分 | `ai/types/logic_ai.rs` | 原版为空目标定义，逻辑坐标目标用 WeaponTargetRef::Position |
| `PowerGraphUpdaterComp.java` | 已核部分 | `core/logic.rs`<br>`world/blocks/power/runtime.rs` | 图更新已并入模拟循环，续核组内时序 |
| `PuddleComp.java` | 已补待验 | `io/world_entity_sync.rs`<br>`io/world_entity_save.rs` | 05 已编译组内对象读写；改按同一地块引用的当前位置保存和同步 |
| `RotComp.java` | 编译已过 | `io/entity_sync.rs`<br>`entities/comp/rot_comp.rs` | 02：本地单位消费同步值但保持本地位姿，插值两端归当前值 |
| `SegmentComp.java` | 仅映射 | `entities/comp/segment_comp.rs`<br>`entities/unit_world.rs` | 待核 `update`、`isHead` |
| `ShieldComp.java` | 仅映射 | `entities/comp/shield_comp.rs`<br>`entities/unit_combat_access.rs` | 待核 `update`、`damage` |
| `ShielderComp.java` | 已核部分 | `entities/comp/bullet_comp.rs`<br>`entities/bullet/defense_adapter.rs` | 空接口的实际吸收行为在子弹与防御适配层 |
| `StatusComp.java` | 仅映射 | `entities/comp/status_comp.rs`<br>`entities/unit_combat_access.rs` | 待核 `update`、`apply` |
| `SyncComp.java` | 编译已过 | `entities/unit_world.rs`<br>`entities/world_labels.rs` | 11：客户端移除单位登记 removed |
| `TankComp.java` | 编译已过 | `entities/comp/tank_comp.rs`<br>`entities/comp/unit_comp.rs` | 10：履带扬尘和声音、可见性、逐格碾压 |
| `TargetDummyComp.java` | 仅映射 | `entities/comp/target_dummy_comp.rs` | 待核 `update`、`rawDamage` |
| `TeamComp.java` | 仅映射 | `entities/comp/team_comp.rs` | 待核 `cheating`、`inFogTo` |
| `TimedComp.java` | 仅映射 | `entities/comp/timed_comp.rs`<br>`entities/comp/fire_comp.rs` | 待核 `update`、`fin` |
| `TimedKillComp.java` | 已核部分 | `entities/unit_world.rs` | 单位更新末端限时钳制和 kill_ref；续核 fin |
| `TimerComp.java` | 仅映射 | `entities/comp/timer_comp.rs` | 待核 `timer` |
| `UnderwaterMoveComp.java` | 仅映射 | `entities/comp/underwater_move_comp.rs` | 待核 `draw`、`collisionLayer` |
| `UnitComp.java` | 编译已过 | `entities/comp/unit_comp.rs`<br>`entities/unit_world.rs` | 11：换控、施工者记录及移除尾迹宽度和颜色 |
| `UnitTetherComp.java` | 待定位 | — | 未见内置 UnitTetherc 实体；待核生成者还原与失联后移除 |
| `VelComp.java` | 仅映射 | `entities/comp/vel_comp.rs` | 待核 `update`、`solidity` |
| `WaterCrawlComp.java` | 已核部分 | `entities/comp/unit_comp.rs`<br>`entities/comp/vel_comp.rs` | 水域碰撞、浅水与深水速率 1 和 1.3 |
| `WaterMoveComp.java` | 仅映射 | `entities/comp/water_move_comp.rs`<br>`entities/unit_creation.rs` | 待核 `update`、`draw` |
| `WeaponsComp.java` | 仅映射 | `entities/comp/unit_comp.rs` | 待核 `update`、`setWeaponRotation` |
| `WorldLabelComp.java` | 编译已过 | `io/world_entity_sync.rs`<br>`io/world_entity_save.rs` | 05：同步组对象读写快照与存档，保留同 ID 引用及迟到包移除语义 |

#### `core/src/mindustry/entities/effect/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ExplosionEffect.java` | 仅映射 | `entities/effect/explosion_effect.rs`<br>`content/unit_types/effects.rs` | 待核定义、默认值和调用处 |
| `MultiEffect.java` | 仅映射 | `entities/effect.rs` | 待核 `create` |
| `NoiseEffect.java` | 仅映射 | `entities/effect/noise_effect.rs`<br>`graphics/env_renderers.rs` | 待核 `render`、`drawNoiseLayers` |
| `ParticleEffect.java` | 仅映射 | `entities/effect/particle_effect.rs` | 待核 `init`、`render` |
| `RadialEffect.java` | 仅映射 | `entities/effect.rs` | 待核 `create` |
| `SeqEffect.java` | 仅映射 | `entities/effect/seq_effect.rs` | 待核 `init`、`render` |
| `SoundEffect.java` | 已核部分 | `entities/effect.rs`<br>`modding/patch_fields.rs` | 继承子特效延迟，调度音效并调用子特效创建 |
| `TriangleEffect.java` | 仅映射 | `entities/effect/triangle_effect.rs` | 待核 `init`、`render` |
| `WaveEffect.java` | 仅映射 | `entities/effect/wave_effect.rs`<br>`content/unit_types.rs` | 待核 `init`、`render` |
| `WrapEffect.java` | 仅映射 | `entities/effect.rs` | 待核 `init`、`create` |

#### `core/src/mindustry/entities/part/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `DrawPart.java` | 已补待验 | `modding/patch_draw.rs`<br>`entities/part/draw_part.rs` | 运行时构造与编辑、进度插值、颜色及动作、追加撤销 |
| `EffectSpawnerPart.java` | 已补待验 | `modding/patch_draw.rs`<br>`entities/part/effect_spawner_part.rs` | 运行时构造与编辑、进度插值、颜色及动作、追加撤销 |
| `FlarePart.java` | 已补待验 | `modding/patch_draw.rs`<br>`entities/part/flare_part.rs` | 运行时构造与编辑、进度插值、颜色及动作、追加撤销 |
| `HaloPart.java` | 已补待验 | `modding/patch_draw.rs`<br>`entities/part/halo_part.rs` | 运行时构造与编辑、进度插值、颜色及动作、追加撤销 |
| `HoverPart.java` | 已补待验 | `modding/patch_draw.rs`<br>`entities/part/hover_part.rs` | 运行时构造与编辑、进度插值、颜色及动作、追加撤销 |
| `RegionPart.java` | 已补待验 | `modding/patch_draw.rs`<br>`entities/part/region_part.rs` | 运行时构造与编辑、进度插值、颜色及动作、追加撤销 |
| `ShapePart.java` | 已补待验 | `modding/patch_draw.rs`<br>`entities/part/shape_part.rs` | 运行时构造与编辑、进度插值、颜色及动作、追加撤销 |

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
| `BuildPlan.java` | 仅映射 | `entities/units/build_plan.rs` | 待核 `placeable`、`isRotation` |
| `StatusEntry.java` | 仅映射 | `entities/units/status_entry.rs` | 待核 `set` |
| `UnitController.java` | 仅映射 | `entities/units/unit_controller.rs` | 待核 `unit`、`hit` |
| `WeaponMount.java` | 仅映射 | `entities/units/weapon_mount.rs` | 待核定义、默认值和调用处 |

### core-game

#### `core/src/mindustry/game/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AttackIndicators.java` | 已核部分 | `game/attack_indicators.rs` | 已核攻击指示更新 |
| `CampaignRules.java` | 仅映射 | `game/campaign_rules.rs`<br>`core/campaign_runtime.rs` | 待核 `apply` |
| `CampaignStats.java` | 仅映射 | `game/campaign_stats.rs`<br>`game/stats_json.rs` | 待核定义、默认值和调用处 |
| `Difficulty.java` | 仅映射 | `game/difficulty.rs` | 待核 `info`、`localized` |
| `EventType.java` | 编译已过 | `game/event_type.rs`<br>`core/simulation_events.rs` | 11：出生、销毁保留单位句柄；音乐注册和退出仍待核 |
| `FogControl.java` | 编译已过 | `game/fog_control.rs` | 10：半径和炮击分组取整；待核无头服建筑可见 |
| `GameStats.java` | 仅映射 | `game/game_stats.rs`<br>`game/stats_json.rs` | 待核 `getPlaced`、`getDestroyed` |
| `Gamemode.java` | 仅映射 | `game/gamemode.rs` | 待核 `apply`、`valid` |
| `MapMarkers.java` | 已补待验 | `game/objective_markers.rs`<br>`@desktop/native_draw_group.rs` | 世界、光照、小地图统一标记，补字体、渐变、扇形和纹理尺寸；续核 UV |
| `MapObjectives.java` | 已补待验 | `game/objective_markers.rs`<br>`@desktop/native_draw_group.rs` | 世界、光照、小地图统一标记，补字体、渐变、扇形和纹理尺寸；续核 UV |
| `Objectives.java` | 仅映射 | `game/objectives.rs` | 待核 `display`、`build` |
| `Rules.java` | 编译已过 | `game/rules_json.rs`<br>`game/rules.rs` | 11：专服开局原地读取；另核默认值和队伍倍率 |
| `Saves.java` | 仅映射 | `game/saves.rs`<br>`@desktop/capture_save.rs` | 待核 `update`、`load` |
| `Schematic.java` | 已补待验 | `game/schematic.rs` | 排序、消耗、需求及元数据已核，补真实核心判定 |
| `Schematics.java` | 已补待验 | `game/schematics.rs`<br>`game/schematics_generation.rs` | 选区、解锁、初始配置、旋转已核；配置后向实际队伍注册核心 |
| `SectorInfo.java` | 仅映射 | `game/sector_info.rs`<br>`content/runtime_context.rs` | 待核 `update`、`write` |
| `SpawnGroup.java` | 编译已过 | `game/spawn_group.rs`<br>`ai/unit_wave_spawn_host.rs` | 03：旧单位映射、内部过滤、大小写、字符串数值及旧首领效果 |
| `Team.java` | 编译已过 | `game/team.rs`<br>`modding/script_host/game_objects.rs` | 07：脚本读取核心、资源、AI 和队伍状态 |
| `Teams.java` | 已补待验 | `game/teams.rs`<br>`game/team_cleanup.rs` | 10、11 已编译雾区、队伍及状态；首领栏改持有真实单位引用 |
| `Universe.java` | 仅映射 | `game/universe.rs`<br>`core/campaign_runtime.rs` | 待核 `update`、`load` |
| `Waves.java` | 编译已过 | `game/waves.rs` | 03：模组批量录入；另核默认编组和过程式波次 |

### core-graphics

#### `core/src/mindustry/graphics/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockRenderer.java` | 已补待验 | `graphics/block_renderer.rs`<br>`@desktop/native_overlay.rs` | 按重建计划、输入状态、设置绘制被毁方块预览，含旋转和淡出 |
| `BuildingCacheLayer.java` | 仅映射 | `graphics/building_cache_layer.rs` | 待核枚举值、顺序和使用处 |
| `CacheLayer.java` | 仅映射 | `graphics/cache_layer.rs` | 待核 `init`、`add` |
| `CubemapMesh.java` | 仅映射 | `@desktop/planet_gpu.rs` | 待核 `setCubemap`、`render` |
| `DebugCollisionRenderer.java` | 仅映射 | `graphics/debug_collision_renderer.rs` | 待核 `draw` |
| `Drawf.java` | 仅映射 | `graphics/drawf.rs` | 待核 `text`、`checkBleed` |
| `EnvRenderers.java` | 仅映射 | `graphics/env_renderers.rs`<br>`@desktop/env_renderers_gpu.rs` | 待核 `init` |
| `FloorRenderer.java` Δ | 已核部分 | `graphics/floor_renderer.rs`<br>`@desktop/renderer.rs` | Δ 为片元着色器精度：桌面使用 GLSL 330，移动端 lowp 与 highp 待核 |
| `FogRenderer.java` | 编译已过 | `@desktop/native_network.rs`<br>`graphics/fog_renderer.rs` | 11：按相机和放置面板时序刷新 |
| `IntelGpuCheck.java` | 仅映射 | `@desktop/intel_gpu_check.rs` | 待核 `init`、`wasIntel` |
| `InverseKinematics.java` | 仅映射 | `graphics/inverse_kinematics.rs` | 待核 `solve` |
| `Layer.java` | 已补待验 | `ui/logic/statement_editor.rs`<br>`graphics/layer.rs` | 逻辑绘图字段接入真实层和颜色选择 |
| `LightRenderer.java` | 仅映射 | `graphics/light_renderer.rs`<br>`@desktop/light_gpu.rs` | 待核 `draw`、`add` |
| `LoadRenderer.java` | 仅映射 | `graphics/load_renderer.rs`<br>`@desktop/load_renderer_gpu.rs` | 待核 `draw`、`dispose` |
| `Lod.java` | 仅映射 | `graphics/lod.rs` | 待核 `update` |
| `MenuRenderer.java` | 仅映射 | `graphics/menu_renderer.rs` | 待核 `generate`、`cache` |
| `MinimapRenderer.java` | 已补待验 | `@desktop/native_minimap.rs`<br>`@desktop/minimap_gpu.rs` | 接入目标标记，小地图取本地化文字和实际图标 |
| `MultiPacker.java` | 仅映射 | `@desktop/mod_atlas.rs` | 待核 `get`、`printStats` |
| `NvGpuInfo.java` | 仅映射 | `@desktop/nv_gpu_info.rs` | 待核 `getMaxMemoryKB`、`getAvailableMemoryKB` |
| `OverlayRenderer.java` | 已补待验 | `@desktop/native_overlay.rs`<br>`graphics/building_selection.rs` | 90% 镜头矩形外按阵营绘制指示，接入设置及迷雾门控 |
| `Pal.java` | 仅映射 | `graphics/pal.rs` | 待核定义、默认值和调用处 |
| `ParticleRenderer.java` | 待定位 | — | 上游实验性点精灵；先确认游戏中是否实际创建 |
| `Pixelator.java` | 仅映射 | `graphics/pixelator.rs`<br>`@desktop/pixelator_gpu.rs` | 待核 `drawPixelate`、`register` |
| `Shaders.java` | 仅映射 | `@desktop/construct_gpu.rs`<br>`@desktop/env_renderers_gpu.rs` | 待核 `apply`、`init` |
| `Trail.java` | 仅映射 | `graphics/trail.rs` | 待核 `update`、`draw` |
| `Voronoi.java` | 仅映射 | `graphics/voronoi.rs` | 待核 `generate`、`generateVoronoi` |

#### `core/src/mindustry/graphics/g3d/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `GenericMesh.java` | 已核部分 | `graphics/g3d/planet_mesh.rs`<br>`@desktop/planet_gpu.rs` | 行星网格按类型分派，桌面保有 GPU 资源 |
| `HexMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `preRender` |
| `HexMesher.java` | 已核部分 | `graphics/g3d/mesh_builder.rs`<br>`graphics/g3d/planet_mesh.rs` | 行星、恒星、云层及噪声采样 |
| `HexSkyMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `getHeight`、`getColor` |
| `MatMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `render`、`dispose` |
| `MeshBuilder.java` | 仅映射 | `graphics/g3d/mesh_builder.rs` | 待核 `buildIcosphere`、`buildPlanetGrid` |
| `MultiMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `render`、`dispose` |
| `NoiseMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `getHeight`、`getColor` |
| `PlanetGrid.java` | 仅映射 | `graphics/g3d/planet_grid.rs` | 待核 `create`、`initialGrid` |
| `PlanetMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `preRender`、`render` |
| `PlanetParams.java` | 已补待验 | `@desktop/background_gpu.rs`<br>`graphics/g3d/planet_params.rs` | 核对视角及行星参数，新接世界背景 |
| `PlanetRenderer.java` | 已补待验 | `@desktop/planet_gpu.rs`<br>`graphics/g3d/planet_renderer.rs` | 离屏行星画面、原版阈值和强度、6 次模糊 |
| `ShaderSphereMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核定义、默认值和调用处 |
| `SunMesh.java` | 仅映射 | `graphics/g3d/planet_mesh.rs` | 待核 `getHeight`、`getColor` |

### core-input

#### `core/src/mindustry/input/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Binding.java` | 已核部分 | `input/binding.rs` | 固定键名和默认轴；动态模组键位仍待补 |
| `DesktopInput.java` | 已补待验 | `input/desktop_input.rs`<br>`input/payload_input.rs` | 11 已编译 Duo 快捷键建造；另补桌面载荷按键、旋转、底部建造及重生提示 |
| `InputHandler.java` Δ | 已补待验 | `input/payload_input.rs`<br>`input/mobile_input/movement.rs` | 11 已编译 Duo 取放；另补载荷共用请求和蓝图保存入口 |
| `MobileInput.java` | 已补待验 | `input/payload_input.rs`<br>`input/mobile_input/movement.rs` | 共享载荷请求、单位优先级、地块点击和投放检查 |
| `PlaceMode.java` | 仅映射 | `input/place_mode.rs` | 待核枚举值、顺序和使用处 |
| `Placement.java` | 仅映射 | `input/placement.rs` | 待核 `unlockedNow`、`positionsValid` |

### core-io

#### `core/src/mindustry/io/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `JsonIO.java` | 仅映射 | `io/json_io.rs`<br>`io/ubjson.rs` | 待核 `read`、`write` |
| `MapIO.java` | 已补待验 | `io/map_io.rs`<br>`editor/map_editor.rs` | 预览队伍、覆盖、无效块、核心类型、石地板和统计重置；读图在编辑器 |
| `SaveFileReader.java` | 已核部分 | `io/save_file_reader.rs` | 迁移表与 StringMap 读取 |
| `SaveIO.java` | 已补待验 | `io/save_io.rs`<br>`io/save_runtime.rs` | 11 已编译专服自读与 160.8 双向 Maze 存档；另改历史预览跳块及元数据编码 |
| `SaveMeta.java` | 已补待验 | `io/save_runtime_meta.rs`<br>`io/save_meta.rs` | 时间、波次和视角按原版浮点转字符串 |
| `SaveOptions.java` | 已核部分 | `io/save_options.rs` | 存档选项传入现有主流程 |
| `SavePreviewLoader.java` | 已核部分 | `@desktop/minimap_gpu.rs` | 预览载入及 GPU 资源入口 |
| `SaveReadState.java` | 仅映射 | `io/save_runtime_meta.rs` | 待核定义、默认值和调用处 |
| `SaveVersion.java` Δ | 已补待验 | `io/save_version.rs`<br>`io/map_io.rs` | 11 已编译 Maze 双向存档；另改代理格、旧版连续块和地块中心，待验 |
| `TypeIO.java` Δ | 已补待验 | `io/type_io.rs`<br>`io/entity_sync.rs` | 01、02 已编译管理对象和受控单位位姿；新加地块引用及空值 -1 |

#### `core/src/mindustry/io/versions/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `LegacyIO.java` | 已补待验 | `game/spawn_group.rs`<br>`ui/dialogs/join_dialog.rs` | 03 已编译旧单位映射；另补旧服务器列表迁移 |
| `LegacyRegionSaveVersion.java` | 已核部分 | `io/save_io.rs`<br>`io/save_runtime.rs` | v1–6 仅元数据、内容、地图、实体，v7 起自定义区 |
| `LegacySaveVersion.java` Δ | 已补待验 | `io/save_version.rs`<br>`io/map_io.rs` | 01 已编译尺寸限制；另补代理格数据、旧版连续块、读写顺序和地块中心 |
| `LegacySaveVersion2.java` | 编译已过 | `io/save_legacy.rs`<br>`io/world_entity_io.rs` | 10：旧实体类名、无提供器跳段 |
| `Save1.java` | 已核部分 | `io/save_legacy.rs` | 读取地图时跳过旧实体 |
| `Save10.java` | 已核部分 | `io/save_legacy.rs` | 四字节分块及 allBuildings 收尾 |
| `Save11.java` Δ | 编译已过 | `io/data_patches.rs`<br>`io/save_legacy.rs` | 01：补丁及图片分块；已核先读取内容再读补丁 |
| `Save12.java` Δ | 编译已过 | `io/data_patches.rs`<br>`io/save_legacy.rs` | 01：分块和路径过滤；已核先读补丁再读内容 |
| `Save13.java` | 已核部分 | `io/save_legacy.rs` | 先读补丁再读内容，资产按路径筛选 |
| `Save2.java` | 已核部分 | `io/save_legacy.rs` | 读取地图时跳过旧实体 |
| `Save3.java` | 已核部分 | `io/save_legacy.rs` | 旧队列附加方式 |
| `Save4.java` | 已核部分 | `io/save_legacy.rs` | 无实体 ID 的读取通路 |
| `Save5.java` | 已核部分 | `io/save_legacy.rs` | 无实体 ID 的读取通路 |
| `Save6.java` | 编译已过 | `io/save_legacy.rs`<br>`io/world_entity_io.rs` | 10：短块无提供器跳段、同 ID 读取及建筑组收尾 |
| `Save7.java` | 编译已过 | `io/save_legacy.rs`<br>`io/world_entity_io.rs` | 10：短块无提供器跳段、同 ID 读取及建筑组收尾 |
| `Save8.java` | 编译已过 | `io/save_legacy.rs`<br>`io/world_entity_io.rs` | 10：短块无提供器跳段、同 ID 读取及建筑组收尾 |
| `Save9.java` | 编译已过 | `io/save_legacy.rs`<br>`io/world_entity_io.rs` | 10：短块无提供器跳段、同 ID 读取及建筑组收尾 |
| `ShortChunkSaveVersion.java` Δ | 已补待验 | `io/save_version.rs`<br>`io/map_io.rs` | 01 已编译尺寸限制；另补代理格数据、旧版连续块、读写顺序和地块中心 |

### core-logic

#### `core/src/mindustry/logic/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ConditionOp.java` | 已核部分 | `logic/condition_op.rs` | 运算与严格比较分支 |
| `Controllable.java` | 仅映射 | `logic/controllable.rs` | 待核 `control`、`team` |
| `CutsceneAction.java` | 仅映射 | `logic/cutscene_action.rs` | 待核枚举值、顺序和使用处 |
| `FetchType.java` | 仅映射 | `logic/fetch_type.rs` | 待核枚举值、顺序和使用处 |
| `GlobalVars.java` | 已补待验 | `modding/script_host/global_vars.rs`<br>`logic/global_vars.rs` | 02、11 已编译全局文档和脚本注册；新增按原对象判断等待标识 |
| `GlobalVarsDialog.java` | 编译已过 | `ui/dialogs/logic_dialog.rs`<br>`ui/logic/global_entries.rs` | 02：处理器和地图目标共用实时全局文档及状态别名 |
| `LAccess.java` | 编译已过 | `modding/script_host/global_vars.rs`<br>`logic/l_access.rs` | 11：脚本数值转换、权限、枚举及变量访问 |
| `LAssembler.java` | 编译已过 | `logic/l_assembler.rs` | 02：共用状态别名解析 |
| `LCanvas.java` | 已补待验 | `ui/logic/statement_editor.rs`<br>`ui/logic/l_canvas.rs` | 颜色、对齐、绘制层及标记弹层，布尔切换和解析复制 |
| `LCategory.java` | 仅映射 | `logic/l_category.rs` | 待核 `localized`、`description` |
| `LDrawable.java` | 仅映射 | `logic/l_drawable.rs` | 待核 `draw`、`drawable` |
| `LExecutor.java` | 已补待验 | `logic/unit_control.rs`<br>`logic/payload_control.rs` | 04、10、11 已编译物品、过滤器及配置；新增地板异常中断、按原对象判等待 |
| `LLocate.java` | 仅映射 | `logic/l_locate.rs` | 待核枚举值、顺序和使用处 |
| `LMarkerControl.java` | 仅映射 | `logic/l_marker_control.rs` | 待核枚举值、顺序和使用处 |
| `LParser.java` Δ | 编译已过 | `logic/l_parser.rs` | 02：共用状态别名解析 |
| `LPrintable.java` | 仅映射 | `logic/l_printable.rs` | 待核 `printable`、`print` |
| `LReadable.java` | 仅映射 | `logic/l_readable.rs` | 待核 `read`、`readable` |
| `LStatement.java` | 已补待验 | `ui/logic/statement_editor.rs`<br>`ui/logic/l_canvas.rs` | 颜色、对齐、绘制层及标记弹层，布尔切换和解析复制 |
| `LStatements.java` | 已补待验 | `ui/logic/statement_editor.rs`<br>`ui/logic/l_canvas.rs` | 图标、指令、矿物、状态、天气及感知属性选择器，待补声音预听和精确布局 |
| `LUnitControl.java` | 仅映射 | `logic/l_unit_control.rs` | 待核枚举值、顺序和使用处 |
| `LVar.java` | 编译已过 | `modding/script_host/global_vars.rs`<br>`logic/l_var.rs` | 11：脚本数值转换、权限、枚举及变量访问 |
| `LWritable.java` | 仅映射 | `logic/l_writable.rs` | 待核 `write`、`writable` |
| `LogicDialog.java` | 编译已过 | `ui/dialogs/logic_dialog.rs`<br>`ui/logic/global_entries.rs` | 02：处理器和地图目标共用实时全局文档及状态别名 |
| `LogicFx.java` | 仅映射 | `logic/logic_fx.rs` | 待核 `entries`、`add` |
| `LogicOp.java` | 已核部分 | `logic/logic_op.rs` | 运算与严格比较分支 |
| `LogicRule.java` | 仅映射 | `logic/logic_rule.rs` | 待核枚举值、顺序和使用处 |
| `LogicScript.java` | 仅映射 | `logic/logic_script.rs` | 待核 `run` |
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
| `Map.java` | 已补待验 | `maps/map.rs` | 旧类名前缀、缺省规则、热星球推断、滤镜回退及按真实核心另存；工坊待核 |
| `MapException.java` | 已核部分 | `maps/map_exception.rs` | 错误字段与消息 |
| `MapPreviewLoader.java` | 已核部分 | `@desktop/map_preview_gpu.rs`<br>`@desktop/map_preview_textures.rs` | 地图预览加载与纹理生命周期 |
| `Maps.java` Δ | 已补待验 | `maps/maps.rs`<br>`@server/maps.rs` | 旧类名前缀、缺省规则、热星球推断、滤镜回退及按真实核心另存；工坊待核 |
| `SectorDamage.java` | 编译已过 | `maps/sector_damage.rs` | 08：两阶段离线损伤、寻路与重建，严格半径和碎石随机精度 |
| `SectorSubmissions.java` | 仅映射 | `maps/sector_submissions.rs` | 待核 `registerSectors`、`register` |

#### `core/src/mindustry/maps/filters/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlendFilter.java` | 已核部分 | `maps/filters/blend_filter.rs` | 已核采样、阈值、目标及适用的旋转和合成保护 |
| `ClearFilter.java` | 已核部分 | `maps/filters/clear_filter.rs` | 已核采样、阈值、目标及适用的旋转和合成保护 |
| `CoreSpawnFilter.java` | 已核部分 | `maps/filters/core_spawn_filter.rs` | 核心中心或全体核心格与洗牌索引 0 |
| `DistortFilter.java` | 已核部分 | `maps/filters/distort_filter.rs` | 已核采样、阈值、目标及适用的旋转和合成保护 |
| `EnemySpawnFilter.java` | 已核部分 | `maps/filters/enemy_spawn_filter.rs` | 核心中心或全体核心格与洗牌索引 0 |
| `FilterOption.java` | 仅映射 | `maps/filters/filter_option.rs` | 待核 `display`、`build` |
| `GenerateFilter.java` | 编译已过 | `maps/filters/generate_filter.rs` | 11：过滤器缓冲、地块和地图回调顺序 |
| `LogicFilter.java` | 编译已过 | `maps/filters/logic_filter.rs` | 10：空代码更新地图变量、跳过装配失败并保留执行错误 |
| `MedianFilter.java` | 已核部分 | `maps/filters/median_filter.rs` | 已核采样、阈值、目标及适用的旋转和合成保护 |
| `MirrorFilter.java` | 已核部分 | `maps/filters/mirror_filter.rs` | 已核采样、阈值、目标及适用的旋转和合成保护 |
| `NoiseFilter.java` | 已核部分 | `maps/filters/noise_filter.rs` | 已核采样、阈值、目标及适用的旋转和合成保护 |
| `OreFilter.java` | 已核部分 | `maps/filters/ore_filter.rs` | 已核采样、阈值、目标及适用的旋转和合成保护 |
| `OreMedianFilter.java` | 已核部分 | `maps/filters/ore_median_filter.rs` | 已核采样、阈值、目标及适用的旋转和合成保护 |
| `RandomItemFilter.java` | 已核部分 | `maps/filters/random_item_filter.rs` | 重复多格仓库投放规则 |
| `RiverNoiseFilter.java` | 已核部分 | `maps/filters/river_noise_filter.rs` | 已核采样、阈值、目标及适用的旋转和合成保护 |
| `ScatterFilter.java` | 已核部分 | `maps/filters/scatter_filter.rs` | 已核采样、阈值、目标及适用的旋转和合成保护 |
| `SpawnPathFilter.java` | 已核部分 | `maps/filters/spawn_path_filter.rs` | 路径阻塞及半径判定 |
| `TerrainFilter.java` | 已核部分 | `maps/filters/terrain_filter.rs` | 已核采样、阈值、目标及适用的旋转和合成保护 |

#### `core/src/mindustry/maps/generators/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BaseGenerator.java` | 仅映射 | `maps/generators/base_generator.rs` | 待核 `getDifficultyWall`、`generate` |
| `BasicGenerator.java` | 编译已过 | `core/sector_loader.rs`<br>`type_/planet.rs` | 03：星区使用生成器的 defaultLoadout |
| `BlankPlanetGenerator.java` | 仅映射 | `maps/planet/asteroid_generator.rs` | 待核 `addWeather`、`generate` |
| `FileMapGenerator.java` | 已补待验 | `maps/generators/file_map_generator.rs` | 两端统一按模组文件树解析预设及投稿地图 |
| `PlanetGenerator.java` | 仅映射 | `maps/generators/planet_generator.rs` | 待核 `generateSector`、`onSectorCaptured` |
| `WorldGenerator.java` | 仅映射 | `maps/generators/world_generator.rs` | 待核 `generate`、`postGenerate` |

#### `core/src/mindustry/maps/planet/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AsteroidGenerator.java` | 已补待验 | `@desktop/background_gpu.rs`<br>`maps/planet/asteroid_generator.rs` | 核对视角及行星参数，新接世界背景 |
| `ErekirPlanetGenerator.java` | 仅映射 | `maps/planet/erekir_planet_generator.rs` | 待核 `getHeight`、`getColor` |
| `SerpuloPlanetGenerator.java` | 仅映射 | `maps/planet/serpulo_planet_generator.rs`<br>`@desktop/campaign_context.rs` | 待核 `rawHeight`、`onSectorCaptured` |
| `TantrosPlanetGenerator.java` | 仅映射 | `maps/planet/tantros_planet_generator.rs` | 待核 `getHeight`、`getColor` |

### core-mod

#### `core/src/mindustry/mod/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ClassLoaderCloser.java` | 未实现 | `modding/mods.rs` | 与 Java 插件的类加载器关闭入口一起处理 |
| `ClassMap.java` | 仅映射 | `modding/block_class_map.rs` | 待核定义、默认值和调用处 |
| `ContentParser.java` Δ | 已补待验 | `modding/content_parser.rs`<br>`modding/patch_patterns.rs` | 03、09 已编译蓝图、控制器、武器及能力；另补 8 种射击模式 |
| `DataAssetCache.java` | 已核部分 | `modding/data_asset_cache.rs` | 字段及加载语义 |
| `DataAudioLoader.java` | 仅映射 | `@desktop/asset_runtime.rs`<br>`@desktop/audio_backend.rs` | 待核 `load`、`unload` |
| `DataBundleLoader.java` | 已核部分 | `modding/data_bundle_loader.rs`<br>`@desktop/asset_runtime.rs` | 多次加载的还原顺序待核 |
| `DataImagePacker.java` Δ | 编译已过 | `@desktop/asset_runtime.rs`<br>`@desktop/renderer.rs` | 02：依据 PNG 头读取尺寸并限制解码 |
| `DataManager.java` Δ | 编译已过 | `@desktop/map_assets_icons.rs`<br>`modding/data_manager.rs` | 02：地图图标缓存输入复用 PNG 校验 |
| `DataPatcher.java` Δ | 已补待验 | `modding/data_patcher.rs`<br>`modding/patch_draw.rs` | 05、09 已编译共享消费者、能力、队伍及撤销；另补绘制器与部件 |
| `Mod.java` | 未实现 | `modding/mods.rs` | 缺 Java 字节码加载与入口；脚本支持与此分开核 |
| `ModClassLoader.java` | 未实现 | `modding/mods.rs` | 缺 Java 字节码加载与入口；脚本支持与此分开核 |
| `ModListing.java` | 已核部分 | `modding/mod_listing.rs` | 字段及加载语义 |
| `Mods.java` | 已补待验 | `modding/mods.rs`<br>`modding/mod_source.rs` | 11 已编译加载阶段；新增错误按模组和文件分组、滚动裁剪及下载临时名处理 |
| `NoPatch.java` | 已核部分 | `modding/data_patcher.rs`<br>`modding/patch_objects.rs` | 身份字段及部分块字段禁止补丁修改；声明解析与补丁分开 |
| `Plugin.java` | 未实现 | `modding/mods.rs` | 缺 Java 字节码加载与入口；脚本支持与此分开核 |
| `Scripts.java` | 已补待验 | `modding/script_host/packets.rs`<br>`modding/scripts.rs` | 07 已编译对象查询；新增自定义文本及二进制包脚本处理 |

#### `core/src/mindustry/mod/data/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BundleAsset.java` | 仅映射 | `modding/data/bundle_asset.rs` | 待核 `tryLoadCache`、`updateData` |
| `ContentAsset.java` | 仅映射 | `modding/data/content_asset.rs` | 待核 `read`、`write` |
| `DataAsset.java` Δ | 编译已过 | `modding/data/data_asset.rs` | 01：路径规则及分块读取，每次至多 1 MiB |
| `DataAssetType.java` | 仅映射 | `modding/data/data_asset_type.rs` | 待核 `create`、`localized` |
| `ImageAsset.java` Δ | 编译已过 | `modding/data/image_asset.rs`<br>`@desktop/asset_runtime.rs` | 02：服务端推图边长上限 2000，地图和生成缓存 4000 |
| `MusicAsset.java` | 仅映射 | `modding/data/music_asset.rs` | 待核 `getType` |
| `PatchAsset.java` | 仅映射 | `modding/data/patch_asset.rs`<br>`service/random_uuid.rs` | 待核 `read`、`write` |
| `SoundAsset.java` | 仅映射 | `modding/data/sound_asset.rs` | 待核 `getType` |

### core-net

#### `core/src/mindustry/net/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Administration.java` Δ | 已补待验 | `net/administration.rs`<br>`@server/config.rs` | 01、11 已编译交互过滤、名字、子网和投票；继续管理脚本事件 |
| `ArcNetProvider.java` Δ | 编译已过 | `net/transport.rs`<br>`net/arc_net_provider.rs` | 11：1024 字节分片、首次空闲、UDP 批量、主机解析和发现应答 |
| `BeControl.java` | 未实现 | — | 缺抢先版更新流程 |
| `CrashHandler.java` | 仅映射 | `@server/crash_handler.rs` | 待核 `createReport`、`log` |
| `Host.java` | 已核部分 | `net/host.rs` | 服务器信息字段及列表分组 |
| `Net.java` | 已核部分 | `net/snapshot.rs`<br>`@desktop/native_network.rs` | 166 个消息路由、资源字段、800 字节快照及迷雾筛选；待原版互通 |
| `NetConnection.java` | 编译已过 | `net/administration.rs`<br>`net/net_connection.rs` | 01、11：拒绝、踢出、保存时序、聊天格式及命令回调 |
| `NetworkIO.java` | 已核部分 | `net/snapshot.rs`<br>`@desktop/native_network.rs` | writeWorld 使用 inFogTo，不替换为 isSyncHidden；资源字段及快照分组已核 |
| `Packet.java` | 已核部分 | `net/packet.rs`<br>`net/rpc.rs` | 基本结构、流式进度和消息分发 |
| `Packets.java` | 已核部分 | `net/packets.rs` | 基本结构、流式进度和消息分发 |
| `ServerGroup.java` | 已核部分 | `net/server_group.rs` | 服务器信息字段及列表分组 |
| `SteamAdmin.java` | 未实现 | — | 缺 Steam 管理入口 |
| `Streamable.java` | 已核部分 | `net/streamable.rs` | 基本结构、流式进度和消息分发 |
| `ValidateException.java` | 已核部分 | `net/validate_exception.rs` | 基本结构、流式进度和消息分发 |
| `WorldReloader.java` | 编译已过 | `net/world_reloader.rs` | 11：重载前重置、玩家控制、回调和按句柄重分队 |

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
| `Category.java` | 已核部分 | `type_/category.rs` | 前后枚举切换 |
| `CellLiquid.java` | 已核部分 | `type_/cell_liquid.rs`<br>`entities/comp/puddle_comp.rs` | 气化、属性、蔓延和反应 |
| `ErrorContent.java` | 已核部分 | `type_/error_content.rs` | 构造字段 |
| `Item.java` | 已补待验 | `type_/item.rs` | 动画使用模拟循环全局时钟 |
| `ItemSeq.java` | 已补待验 | `type_/item_seq.rs` | 星区与物资读取按原版键名大小写和数值转换 |
| `ItemStack.java` | 已补待验 | `type_/item_stack.rs` | 星区与物资读取按原版键名大小写和数值转换 |
| `Liquid.java` | 已核部分 | `type_/liquid.rs`<br>`entities/comp/puddle_comp.rs` | 气化、属性、蔓延和反应 |
| `LiquidStack.java` | 已核部分 | `type_/liquid_stack.rs` | 比较和乘法 |
| `MapLocales.java` | 已补待验 | `type_/map_locales.rs` | 存档与编辑器统一布尔及数值标签 |
| `PayloadSeq.java` | 已核部分 | `type_/payload_seq.rs` | 新旧格式及计数 |
| `PayloadStack.java` | 已核部分 | `type_/payload_stack.rs` | 默认项与排序 |
| `Planet.java` | 已补待验 | `type_/planet.rs`<br>`core/sector_loader.rs` | 03 已编译初始蓝图；另补真实注册表规则与模组行星数据 |
| `Publishable.java` | 已核部分 | `type_/publishable.rs` | 接口默认值；平台联动另核 |
| `Sector.java` | 编译已过 | `ui/dialogs/research_dialog.rs`<br>`type_/sector.rs` | 11：战役研究取默认队核心，读取并扣除物资 |
| `SectorDifficulty.java` | 已核部分 | `type_/sector_difficulty.rs` | 六个难度门槛 |
| `SectorPreset.java` | 已补待验 | `type_/sector_preset.rs`<br>`modding/patch_campaign.rs` | 两端统一按模组文件树解析预设及投稿地图 |
| `StatusEffect.java` | 已核部分 | `type_/status_effect.rs` | 周期伤害和治疗、转换叠加、统计 |
| `TeamEntry.java` | 编译已过 | `type_/team_entry.rs`<br>`ui/dialogs/content_info_dialog.rs` | 11：真实注册表、解锁、分类、滚动和详情 |
| `UnitType.java` | 编译已过 | `type_/unit_type.rs`<br>`content/runtime_context.rs` | 09、10：单位模板、履带及碾压，另核镜像、指令、研究和传感 |
| `Weapon.java` | 编译已过 | `type_/weapon.rs`<br>`graphics/unit_renderer.rs` | 09：保留原射手；已核自动瞄准、交替连射与延迟 |
| `Weather.java` | 编译已过 | `entities/weather_world.rs`<br>`io/world_entity_sync.rs` | 05：快照及存档沿用组内天气对象；已核粒子和噪声 |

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
| `Bar.java` | 仅映射 | `ui/bar.rs` | 待核 `draw`、`reset` |
| `BorderImage.java` | 仅映射 | `ui/dialogs/schematic_preview.rs`<br>`ui/dialogs/map_play_dialog.rs` | 边框由预览及各对话框内联；待核最近邻采样还原与透明底纹 |
| `CoreItemsDisplay.java` | 已补待验 | `ui/core_items_display.rs` | 按实际发现顺序新增物品，四列、提示与重置 |
| `Displayable.java` | 已核部分 | `ui/fragments/placement_fragment.rs` | 悬停时判定单位、建筑和矿层显示资格，实时取值 |
| `Elems.java` | 仅映射 | `ui/dialogs/settings_menu_dialog.rs` | 待核 `check` |
| `FileChooser.java` | 仅映射 | `ui/file_chooser.rs`<br>`@ios/ios_launcher.rs` | 待核 `export`、`open` |
| `Fonts.java` | 仅映射 | `ui/fonts.rs`<br>`ui/icon_draw.rs` | 待核 `draw`、`getUnicode` |
| `GridImage.java` | 仅映射 | `ui/grid_image.rs` | 待核 `draw`、`setImageSize` |
| `IntFormat.java` | 仅映射 | `ui/int_format.rs` | 待核 `get` |
| `ItemsDisplay.java` | 仅映射 | `ui/items_display.rs` | 待核 `rebuild` |
| `Links.java` | 仅映射 | `ui/links.rs` | 待核 `createLinks`、`getLinks` |
| `Menus.java` Δ | 已补待验 | `ui/menus.rs`<br>`ui/menu_builder.rs` | 11 已编译输入与联机弹窗；新增原对象菜单事件及脚本派发 |
| `Minimap.java` | 仅映射 | `ui/minimap.rs`<br>`@desktop/native_minimap.rs` | 待核 `draw`、`clicked` |
| `MobileButton.java` | 已核部分 | `ui/fragments/menu_fragment.rs`<br>`@desktop/native_mobile_ui.rs` | 移动主菜单图标和文字按菜单布局实现，局内按钮另核 |
| `MultiReqImage.java` | 仅映射 | `ui/multi_req_image.rs`<br>`ui/fragments/building_consumption.rs` | 待核 `add`、`act` |
| `ReqImage.java` | 仅映射 | `ui/req_image.rs`<br>`ui/fragments/building_consumption.rs` | 待核 `draw`、`valid` |
| `Styles.java` | 仅映射 | `ui/styles.rs` | 待核 `load`、`createFlatDown` |
| `WarningBar.java` | 仅映射 | `ui/warning_bar.rs` | 待核 `draw` |

#### `core/src/mindustry/ui/builder/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `MenuBuilder.java` | 仅映射 | `ui/menu_builder.rs` | 待核 `update`、`show` |
| `MenuResult.java` | 仅映射 | `ui/menu_builder.rs` | 待核 `wasCancelled`、`is` |
| `UiBuilder.java` | 仅映射 | `ui/menu_builder.rs` | 待核 `read`、`write` |
| `UiDslParser.java` | 仅映射 | `ui/menu_builder.rs` | 待核 `parse`、`parseStatementsInto` |
| `UiDslWriter.java` | 仅映射 | `ui/menu_builder.rs` | 待核 `write`、`writeEntries` |
| `UiHotReload.java` | 未实现 | — | 桌面 MSUI 文件选择、100ms 变更合并、预览与报错未见接入 |
| `UiKey.java` | 仅映射 | `ui/menu_builder.rs` | 待核枚举值、顺序和使用处 |
| `UiStyleLookup.java` | 仅映射 | `ui/menu_builder.rs` | 待核 `init` |
| `UiTreeBuilder.java` | 编译已过 | `ui/menus.rs`<br>`ui/menu_builder.rs` | 11：输入法、剪贴板、拖选、Tab、回车和动态移除失焦 |

#### `core/src/mindustry/ui/dialogs/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AboutDialog.java` | 编译已过 | `ui/dialogs/about_dialog.rs` | 03：百科事件；另核地址筛选和贡献者 |
| `AdminsDialog.java` | 仅映射 | `ui/dialogs/admins_dialog.rs` | 待核 `setup` |
| `BansDialog.java` | 仅映射 | `ui/dialogs/bans_dialog.rs` | 待核 `setup` |
| `BaseDialog.java` | 仅映射 | `ui/dialogs/campaign_complete_dialog.rs`<br>`ui/dialogs/full_text_dialog.rs` | 待核 `setTitleColor`、`makeButtonOverlay` |
| `CampaignCompleteDialog.java` | 仅映射 | `ui/dialogs/campaign_complete_dialog.rs`<br>`@desktop/ui_actions.rs` | 待核 `show` |
| `CampaignRulesDialog.java` | 仅映射 | `ui/dialogs/campaign_rules_dialog.rs` | 待核 `show`、`rebuild` |
| `CanvasEditDialog.java` | 仅映射 | `ui/dialogs/canvas_edit_dialog.rs`<br>`@desktop/native_building_config.rs` | 待核 `draw`、`convertX` |
| `ColorPicker.java` | 已补待验 | `ui/logic/statement_editor.rs`<br>`ui/dialogs/color_picker.rs` | 逻辑绘图字段接入真实层和颜色选择 |
| `ContentInfoDialog.java` | 仅映射 | `ui/dialogs/content_info_dialog.rs`<br>`@desktop/native_building_config.rs` | 待核 `show` |
| `CustomGameDialog.java` | 仅映射 | `ui/dialogs/custom_game_dialog.rs` | 待核 `showMap` |
| `CustomRulesDialog.java` | 已补待验 | `ui/dialogs/custom_rules_dialog.rs`<br>`ui/dialogs/weather_dialog.rs` | 自定义行星规则传入当前内容表 |
| `DatabaseDialog.java` | 编译已过 | `ui/dialogs/database_dialog.rs`<br>`ui/dialogs/database_context.rs` | 11：真实注册表、解锁、分类、滚动和详情 |
| `DiscordDialog.java` | 仅映射 | `ui/dialogs/discord_dialog.rs` | 待核定义、默认值和调用处 |
| `EditorMapsDialog.java` | 已验局部 | `ui/dialogs/editor_maps_dialog.rs`<br>`@desktop/editor_maps.rs` | 11：桌面从主菜单进入列表、新建命名，画布和工具出现 |
| `EffectsDialog.java` | 仅映射 | `ui/dialogs/effects_dialog.rs`<br>`@desktop/effect_preview.rs` | 待核 `draw`、`show` |
| `FileChooserDialog.java` | 仅映射 | `ui/dialogs/file_chooser_dialog.rs` | 待核 `setupWidgets`、`updateFileFieldStatus` |
| `FullTextDialog.java` | 仅映射 | `ui/dialogs/full_text_dialog.rs` | 待核 `show` |
| `GameOverDialog.java` | 仅映射 | `@desktop/ui_actions.rs`<br>`ui/dialogs/restart_dialog.rs` | 待核 `show`、`rebuild` |
| `HostDialog.java` | 编译已过 | `@desktop/native_network.rs`<br>`ui/dialogs/host_dialog.rs` | 11：开房、断线和提示 |
| `IconSelectDialog.java` | 仅映射 | `ui/dialogs/icon_select_dialog.rs` | 待核 `show` |
| `JoinDialog.java` | 已补待验 | `@desktop/native_network.rs`<br>`ui/dialogs/join_dialog.rs` | 已核列表、重连、收藏和排序；新增社区列表缓存和旧数据导入 |
| `KeybindDialog.java` | 已核部分 | `ui/dialogs/controls_dialog.rs` | 固定键名和默认轴；动态模组键位仍待补 |
| `LanguageDialog.java` | 编译已过 | `@desktop/main.rs`<br>`ui/dialogs/language_dialog.rs` | 03：语言切换同步玩家 locale；另核显示名和选择流程 |
| `LaunchLoadoutDialog.java` | 已补待验 | `ui/dialogs/launch_loadout_dialog.rs`<br>`@desktop/native_campaign.rs` | 按真实核心计算容量 |
| `LoadDialog.java` | 仅映射 | `ui/dialogs/load_dialog.rs`<br>`@desktop/native_ui_scene.rs` | 待核 `show`、`setup` |
| `LoadoutDialog.java` | 仅映射 | `ui/dialogs/loadout_dialog.rs` | 待核 `show`、`setup` |
| `MapListDialog.java` | 仅映射 | `ui/dialogs/map_list_dialog.rs`<br>`ui/dialogs/map_filters_dialog.rs` | 待核 `show`、`setup` |
| `MapPlayDialog.java` | 已补待验 | `ui/dialogs/map_play_dialog.rs` | 自定义行星规则传入当前内容表 |
| `ModBrowserDialog.java` | 仅映射 | `ui/dialogs/mod_browser_dialog.rs`<br>`@desktop/mod_catalog.rs` | 待核 `draw`、`getModList` |
| `ModsDialog.java` Δ | 已补待验 | `@desktop/mod_catalog.rs`<br>`ui/dialogs/mods_dialog.rs` | 11 已编译加载阶段；新增错误按模组和文件分组、滚动裁剪及下载临时名处理 |
| `PaletteDialog.java` | 仅映射 | `ui/dialogs/palette_dialog.rs` | 待核 `show`、`build` |
| `PausedDialog.java` | 仅映射 | `ui/dialogs/paused_dialog.rs`<br>`@desktop/native_building_config.rs` | 待核 `rebuild`、`showQuitConfirm` |
| `PlanetDialog.java` | 已补待验 | `ui/dialogs/planet_dialog.rs`<br>`@desktop/native_campaign.rs` | 旧档重映射、选择持久化、镜头、新解锁公告、统计及进出口、星区列表 |
| `ResearchDialog.java` | 编译已过 | `ui/dialogs/research_dialog.rs`<br>`type_/sector.rs` | 11：战役研究取默认队核心，读取并扣除物资 |
| `SaveDialog.java` | 仅映射 | `ui/dialogs/save_dialog.rs`<br>`@desktop/native_ui_scene.rs` | 待核 `addSetup`、`modifyButton` |
| `SchematicsDialog.java` | 仅映射 | `ui/dialogs/schematics_dialog.rs`<br>`@desktop/native_ui_scene.rs` | 待核 `draw`、`show` |
| `SectorSelectDialog.java` | 仅映射 | `ui/dialogs/sector_select_dialog.rs` | 待核 `show`、`rebuild` |
| `SettingsMenuDialog.java` Δ | 已补待验 | `ui/dialogs/settings_menu_dialog.rs`<br>`@desktop/native_mobile_input.rs` | 01、03、11 已编译归档、事件、滚动及缩放确认；另补服务器列表开关 |
| `TraceDialog.java` | 仅映射 | `ui/dialogs/trace_dialog.rs` | 待核 `show`、`copy` |

#### `core/src/mindustry/ui/fragments/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockConfigFragment.java` | 编译已过 | `ui/fragments/block_config_fragment.rs` | 11：计划面板与配置框配合，点击、取消、重置及发射时隐藏 |
| `BlockInventoryFragment.java` | 仅映射 | `ui/fragments/block_inventory_fragment.rs` | 待核 `build`、`showFor` |
| `ChatFragment.java` | 已补待验 | `ui/fragments/chat_fragment.rs`<br>`@desktop/ui_actions.rs` | ClientChatEvent 在检查标记和实际发送之间，保留脚本原对象 |
| `ConsoleFragment.java` | 已验局部 | `ui/fragments/console_fragment.rs`<br>`@desktop/native_console.rs` | 11：F8、真实宿主变量、草稿、历史、滚动、求值与 clear；移动待验 |
| `FadeInFragment.java` | 已验局部 | `ui/mod.rs`<br>`ui/notifications.rs` | 11：启动遮罩结束后第 90 帧可见中文主菜单；40 次更新为代码对照 |
| `HintsFragment.java` | 已补待验 | `ui/fragments/hints_fragment.rs`<br>`@desktop/native_hints.rs` | 11 已编译 WASD 提示，另改首领对象查询；余下提示需战役实测 |
| `HudFragment.java` Δ | 已补待验 | `ui/fragments/hud_fragment/core_info.rs`<br>`@desktop/native_ui_scene.rs` | 11 已见波次及小地图；新增资源、受击警报和首领条，待核帧率等 |
| `LoadingFragment.java` | 仅映射 | `ui/fragments/loading_fragment.rs` | 待核 `show`、`build` |
| `MenuFragment.java` | 已验局部 | `@desktop/native_mobile_ui.rs`<br>`ui/fragments/menu_fragment.rs` | 11：中文桌面菜单背景和 6 项入口；移动菜单终端入口已编译 |
| `MinimapFragment.java` | 仅映射 | `ui/fragments/minimap_fragment.rs`<br>`@desktop/native_minimap.rs` | 待核 `build`、`getRectBounds` |
| `PerformanceFragment.java` | 已补待验 | `ui/fragments/performance_fragment.rs`<br>`core/perf_counter.rs` | 原版 14 项计时与 9 项分时条，120 帧平均、100ms 刷新；独立进程面板另计 |
| `PlacementFragment.java` | 已补待验 | `@desktop/native_network.rs`<br>`ui/fragments/placement_fragment.rs` | 11 已编译载入顺序；新增核心库存栏动态容量 |
| `PlanConfigFragment.java` | 编译已过 | `ui/fragments/plan_config_fragment.rs` | 11：未开工原计划的配置选项、搜索、滚动、写回与悬停 |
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
| `Build.java` Δ | 编译已过 | `world/build.rs`<br>`net/construction_calls.rs` | 08、10：旋转、废墟、开拆液体、核心即时升级及特权拆除 |
| `CachedTile.java` | 已核部分 | `world/cached_tile.rs`<br>`io/map_io.rs` | 地图预览复用；完整实体初始化待核 |
| `ColorMapper.java` | 已核部分 | `world/color_mapper.rs` | 精确 RGBA 匹配，黑色对应空气 |
| `DirectionalItemBuffer.java` | 已核部分 | `world/directional_item_buffer.rs` | 时间和物品两套打包、到期及回滚出队 |
| `Edges.java` | 已补待验 | `world/edges.rs` | 半格半径像素多边形和 Arc 边顺序 |
| `ItemBuffer.java` | 已核部分 | `world/item_buffer.rs` | 时间和物品两套打包、到期及回滚出队 |
| `Tile.java` | 已补待验 | `world/tile.rs`<br>`world/retained_objects.rs` | 地板与覆盖层事件中断后停止后续修改和发包 |
| `TileGen.java` | 已核部分 | `world/tile_gen.rs` | 重置流程 |
| `Tiles.java` | 已核部分 | `world/tiles.rs` | 索引、临时层与火焰、积液引用 |
| `WorldContext.java` | 已核部分 | `io/map_io.rs`<br>`io/save_runtime.rs` | 地图安装、读建筑及世界完成事件分散在地图与存档层 |
| `WorldParams.java` | 已核部分 | `world/world_params.rs` | 世界参数默认值 |

#### `core/src/mindustry/world/blocks/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Attributes.java` | 编译已过 | `world/blocks/attributes.rs`<br>`game/rules_json.rs` | 11：注册顺序、键过滤和 Arc 值转换 |
| `Autotiler.java` | 编译已过 | `world/blocks/autotiler.rs`<br>`world/blocks/plan_autotiler.rs` | 09：判断实物输出是否连接，另核四向和计划覆盖 |
| `ConstructBlock.java` | 已验局部 | `world/blocks/construct_block.rs`<br>`core/world.rs` | 11：实建 Duo 中间进度、扣费及完成；另核 v1、资源及配置传递 |
| `ControlBlock.java` | 已核部分 | `world/blocks/control_block.rs`<br>`world/blocks/defense/build_turret_context.rs` | 代理控制单位 |
| `ExplosionShield.java` | 已核部分 | `world/blocks/explosion_shield.rs` | 力墙吸收路径 |
| `ItemSelection.java` | 编译已过 | `ui/item_selection.rs`<br>`@desktop/native_tooltips.rs` | 11：选项筛选、滚动和缩放裁剪后的悬停 |
| `LaunchAnimator.java` | 编译已过 | `@desktop/launch_render.rs`<br>`@desktop/native_ui_scene.rs` | 11：起降白色过场在 HUD 后、载入层前绘制 |
| `RotBlock.java` | 已核部分 | `world/blocks/rot_block.rs` | 持续朝向接口 |
| `TileBitmask.java` | 已核部分 | `world/blocks/tile_bitmask.rs` | 256 项映射和 47 种变体命名 |
| `UnitTetherBlock.java` | 已核部分 | `world/blocks/units/cargo_runtime.rs`<br>`@desktop/native_network.rs` | 货运与靶机共享 spawned，先创建特效再改进度和 id |

#### `core/src/mindustry/world/blocks/campaign/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Accelerator.java` | 编译已过 | `@desktop/launch_render.rs`<br>`@desktop/native_ui_scene.rs` | 11：起降白色过场在 HUD 后、载入层前绘制 |
| `LandingPad.java` | 已核部分 | `world/blocks/campaign/landing_pad.rs`<br>`world/consumers/landing_pad_liquid.rs` | 进口冷却、队列优先级及生产卸载 |
| `LaunchPad.java` | 编译已过 | `world/blocks/logic/runtime.rs`<br>`world/blocks/campaign/launch_pad.rs` | 09：发射进度感知；另核货物、目标与移除出口 |

#### `core/src/mindustry/world/blocks/defense/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AutoDoor.java` | 已核部分 | `world/blocks/defense/auto_door.rs`<br>`net/call.rs` | 连锁开关、地面触发与远程广播；不继承 WallBuild |
| `BaseShield.java` | 已补待验 | `world/blocks/defense/base_shield.rs`<br>`world/blocks/defense/leaf_context.rs` | 拦截和吸收回调保留同 ID 的原弹体 |
| `BuildTurret.java` | 已核部分 | `world/blocks/defense/build_turret.rs`<br>`world/blocks/defense/build_turret_context.rs` | 队列、原计划轮转、禁止自拆及存档字段 |
| `Door.java` | 已核部分 | `world/blocks/defense/door.rs`<br>`world/blocks/defense/door_context.rs` | 连锁开关、地面触发与远程广播；不继承 WallBuild |
| `ForceProjector.java` | 已补待验 | `world/blocks/defense/force_projector.rs`<br>`modding/patch_defense.rs` | 08 已编译破盾事件；另补冷却液统计及同 ID 弹吸收 |
| `MendProjector.java` | 已补待验 | `world/blocks/defense/mend_projector.rs`<br>`modding/patch_defense.rs` | 压制、充能及治疗已核；补周期和增益展示 |
| `OverdriveProjector.java` | 已补待验 | `world/blocks/defense/overdrive_projector.rs`<br>`modding/patch_defense.rs` | 效率与相织增益；补物品增益及消耗周期面板 |
| `Radar.java` | 已核部分 | `world/blocks/defense/radar.rs`<br>`world/blocks/defense/leaf_context.rs` | 雾区半径、进度与保存 |
| `RegenProjector.java` | 已补待验 | `world/blocks/defense/regen_projector.rs`<br>`world/blocks/defense/leaf_context.rs` | 首个未抑制投影仪更新共享治疗；补消耗周期面板 |
| `ShieldWall.java` | 已核部分 | `world/blocks/defense/shield_wall.rs`<br>`modding/patch_defense.rs` | 盾值、破盾、恢复和读写 |
| `ShockMine.java` | 已补待验 | `world/blocks/defense/shock_mine.rs`<br>`world/blocks/defense/leaf_context.rs` | 已核敌方触发及弹体；补闪电数量、伤害和颜色 |
| `ShockwaveTower.java` | 已补待验 | `world/blocks/defense/shockwave_tower.rs`<br>`world/blocks/defense/leaf_context.rs` | 拦截和吸收回调保留同 ID 的原弹体 |
| `TargetDummy.java` | 已核部分 | `world/blocks/defense/target_dummy.rs`<br>`ui/fragments/block_config_fragment.rs` | 配置、牵引与 DPS 显示 |
| `Thruster.java` | 已核部分 | `world/blocks/defense/thruster.rs` | 图层和旋转 |
| `Wall.java` | 已核部分 | `world/blocks/defense/wall.rs`<br>`modding/patch_defense.rs` | 反弹、闪光与贴图邻接 |

#### `core/src/mindustry/world/blocks/defense/turrets/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BaseTurret.java` | 已核部分 | `world/blocks/defense/turrets/base_turret.rs`<br>`modding/patch_turrets.rs` | 初始化、激活及射程 |
| `ContinuousLiquidTurret.java` | 已核部分 | `world/blocks/defense/turrets/continuous_liquid_turret.rs` | 液体类型与四帧门限 |
| `ContinuousTurret.java` | 已核部分 | `world/blocks/defense/turrets/continuous_turret.rs` | 光束定位、持续及长度序列化 |
| `ItemTurret.java` | 已验局部 | `world/blocks/defense/turrets/item_turret.rs`<br>`modding/patch_turrets.rs` | 11：Duo 投入 15 铜得到 30 发；另核弹药栈及 v1、v2 |
| `LaserTurret.java` | 已核部分 | `world/blocks/defense/turrets/laser_turret.rs` | 光束时长与冷却 |
| `LiquidTurret.java` | 编译已过 | `world/blocks/defense/turrets/runtime.rs`<br>`world/blocks/defense/turrets/liquid_turret.rs` | 08：灭火目标保留至重选；已核射击队列、冷却和同步 |
| `PayloadAmmoTurret.java` | 已补待验 | `world/blocks/defense/turrets/payload_ammo_turret.rs` | 已核持有和卸弹；另补弹药条及感知当前弹种 |
| `PointDefenseTurret.java` | 已补待验 | `world/blocks/defense/turrets/point_defense_turret.rs`<br>`modding/patch_turrets.rs` | 拦截和吸收回调保留同 ID 的原弹体 |
| `PowerTurret.java` | 已核部分 | `world/blocks/defense/turrets/power_turret.rs`<br>`modding/patch_turrets.rs` | 供电及感知 |
| `ReloadTurret.java` | 已核部分 | `world/blocks/defense/turrets/reload_turret.rs`<br>`modding/patch_turrets.rs` | 冷却液热容和倍率 |
| `TractorBeamTurret.java` | 已核部分 | `world/blocks/defense/turrets/tractor_beam_turret.rs` | 目标筛选、持续穿甲与牵引 |
| `Turret.java` Δ | 编译已过 | `world/blocks/defense/turrets/runtime.rs`<br>`world/blocks/defense/turrets/turret.rs` | 08：灭火目标保留至重选；已核射击队列、冷却和同步 |

#### `core/src/mindustry/world/blocks/distribution/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ArmoredConveyor.java` | 编译已过 | `content/blocks.rs`<br>`world/blocks/distribution/armored_conveyor.rs` | 08：速度 0.0801；另核侧入限制 |
| `BufferedItemBridge.java` | 已核部分 | `world/blocks/distribution/buffered_item_bridge.rs`<br>`world/blocks/distribution/transport_update_refs.rs` | 缓冲、定时入桥转发及断链倾倒 |
| `ChainedBuilding.java` | 已核部分 | `world/blocks/distribution/chained_building.rs` | 传送带使用 nextc，液体管道按 nearby 取下一格 |
| `Conveyor.java` | 已补待验 | `world/blocks/distribution/transport_update_refs.rs`<br>`world/blocks/distribution/conveyor.rs` | 已核传递、链接与暖机；按原版浮点顺序算堵塞横移、限速和箭头速度 |
| `DirectionBridge.java` | 仅映射 | `world/blocks/distribution/direction_bridge.rs`<br>`graphics/building_selection.rs` | 待核 `draw`、`init` |
| `DirectionLiquidBridge.java` | 编译已过 | `world/blocks/production/runtime.rs`<br>`world/blocks/distribution/direction_liquid_bridge.rs` | 08：定向液体运输；已核桥占用与输出端 |
| `DirectionalUnloader.java` | 已补待验 | `content/blocks.rs`<br>`world/blocks/distribution/directional_unloader.rs` | 偏移及禁止从绑定核心抽取已核，另补逻辑配置 |
| `Duct.java` | 已补待验 | `world/blocks/distribution/duct.rs`<br>`world/blocks/plan_autotiler.rs` | 7 种环境掩码、准入及进度已核；另改偶数尺寸负向寻址 |
| `DuctBridge.java` | 已核部分 | `world/blocks/distribution/duct_bridge.rs`<br>`world/blocks/distribution/transport_update_refs.rs` | 占用和换向 |
| `DuctJunction.java` | 已核部分 | `world/blocks/distribution/duct_junction.rs`<br>`world/blocks/distribution/render.rs` | 四向缓冲、读档和取出 |
| `DuctRouter.java` | 已补待验 | `content/blocks.rs`<br>`world/blocks/distribution/duct_router.rs` | 侧向优先级及进度已核，另补逻辑配置 |
| `ItemBridge.java` | 已补待验 | `world/blocks/distribution/transport_update_refs.rs`<br>`world/blocks/distribution/item_bridge.rs` | 已核传递、链接与暖机；按原版浮点顺序算堵塞横移、限速和箭头速度 |
| `Junction.java` | 已核部分 | `world/blocks/distribution/junction.rs`<br>`world/blocks/distribution/metadata.rs` | 四向缓冲、读档和取出 |
| `MassDriver.java` | 仅映射 | `entities/combat_world/mass_driver.rs`<br>`world/blocks/distribution/mass_driver.rs` | 待核 `updateTile`、`read` |
| `OverflowDuct.java` | 已核部分 | `world/blocks/distribution/overflow_duct.rs`<br>`world/blocks/distribution/plan_render.rs` | 侧向优先级和进度 |
| `OverflowGate.java` | 已核部分 | `world/blocks/distribution/overflow_gate.rs`<br>`world/blocks/distribution/transfer_refs.rs` | 溢出与反转 |
| `Router.java` | 已核部分 | `world/blocks/distribution/router.rs`<br>`world/blocks/distribution/router_control.rs` | 按物品轮询与人工控制 |
| `Sorter.java` | 已核部分 | `world/blocks/distribution/sorter.rs`<br>`ui/fragments/block_config_fragment.rs` | 直行与两侧交替 |
| `StackConveyor.java` | 已补待验 | `world/blocks/distribution/stack_conveyor.rs`<br>`world/blocks/construct_overwrite.rs` | 状态、邻接、转移、插值和读写已核；修正多格寻址和离图装入特效 |
| `StackRouter.java` | 已补待验 | `content/blocks.rs`<br>`world/blocks/distribution/stack_router.rs` | 整组卸货已核，另补逻辑配置 |

#### `core/src/mindustry/world/blocks/environment/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AirBlock.java` | 仅映射 | `world/blocks/environment/air_block.rs` | 待核 `init`、`load` |
| `CharacterOverlay.java` | 仅映射 | `world/blocks/environment/character_overlay.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 待核 `drawBase`、`getConfig` |
| `Cliff.java` | 仅映射 | `world/blocks/environment/cliff.rs` | 待核 `drawBase`、`minimapColor` |
| `ColoredFloor.java` | 仅映射 | `world/blocks/environment/colored_floor.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 待核 `init`、`buildEditorConfig` |
| `ColoredWall.java` | 仅映射 | `world/blocks/environment/colored_wall.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 待核 `init`、`getConfig` |
| `EmptyFloor.java` | 仅映射 | `world/blocks/environment/empty_floor.rs`<br>`graphics/floor_renderer.rs` | 待核 `drawBase` |
| `Floor.java` | 仅映射 | `world/blocks/environment/floor.rs`<br>`graphics/floor_renderer.rs` | 待核 `init`、`load` |
| `OreBlock.java` | 仅映射 | `world/blocks/environment/ore_block.rs` | 待核 `init`、`setup` |
| `OverlayFloor.java` | 仅映射 | `world/blocks/environment/overlay_floor.rs` | 待核 `canPlaceOn`、`drawBase` |
| `Prop.java` | 仅映射 | `world/blocks/environment/prop.rs` | 待核 `drawBase`、`icons` |
| `RemoveOre.java` | 仅映射 | `world/blocks/environment/remove_ore.rs`<br>`world/blocks/environment/plan_render.rs` | 待核 `drawPlan`、`canPlaceOn` |
| `RemoveWall.java` | 仅映射 | `world/blocks/environment/remove_wall.rs`<br>`world/blocks/environment/plan_render.rs` | 待核 `drawPlan`、`canPlaceOn` |
| `RuneOverlay.java` | 仅映射 | `world/blocks/environment/rune_overlay.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 待核 `bytesToString`、`stringToBytes` |
| `SeaBush.java` | 仅映射 | `world/blocks/environment/sea_bush.rs` | 待核 `drawBase` |
| `Seaweed.java` | 仅映射 | `world/blocks/environment/seaweed.rs` | 待核 `drawBase` |
| `ShallowLiquid.java` | 仅映射 | `world/blocks/environment/shallow_liquid.rs`<br>`world/blocks/environment/icons.rs` | 待核 `set`、`createIcons` |
| `SpawnBlock.java` | 仅映射 | `world/blocks/environment/spawn_block.rs`<br>`graphics/floor_renderer.rs` | 待核 `drawBase` |
| `StaticProp.java` | 仅映射 | `world/blocks/environment/static_prop.rs` | 待核定义、默认值和调用处 |
| `StaticTree.java` | 仅映射 | `world/blocks/environment/static_tree.rs` | 待核 `drawBase` |
| `StaticWall.java` | 仅映射 | `world/blocks/environment/static_wall.rs`<br>`graphics/block_renderer.rs` | 待核 `load`、`drawBase` |
| `SteamVent.java` | 仅映射 | `world/blocks/environment/steam_vent.rs`<br>`world/blocks/environment/runtime.rs` | 待核 `drawMain`、`updateRender` |
| `TallBlock.java` | 仅映射 | `world/blocks/environment/tall_block.rs` | 待核 `init`、`drawBase` |
| `TiledFloor.java` | 仅映射 | `world/blocks/environment/tiled_floor.rs` | 待核 `load`、`state` |
| `TiledWall.java` | 仅映射 | `world/blocks/environment/tiled_wall.rs` | 待核 `load`、`state` |
| `TreeBlock.java` | 仅映射 | `world/blocks/environment/tree_block.rs` | 待核 `drawBase`、`drawShadow` |
| `WobbleProp.java` | 仅映射 | `world/blocks/environment/wobble_prop.rs` | 待核 `drawBase` |

#### `core/src/mindustry/world/blocks/heat/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `HeatBlock.java` | 已核部分 | `world/blocks/heat/heat_block.rs` | 接口与运行态热传递 |
| `HeatConductor.java` | 已核部分 | `world/blocks/heat/heat_conductor.rs`<br>`ui/fragments/building_bars/heat.rs` | 循环隔离、接触面积、分流、预热、感知和绘制 |
| `HeatConsumer.java` | 已核部分 | `world/blocks/heat/heat_consumer.rs` | 接口与运行态热传递 |
| `HeatProducer.java` | 编译已过 | `world/blocks/heat/heat_producer.rs`<br>`world/blocks/production/runtime.rs` | 06：热量渐变同步应用全局及局部 delta |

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
| `CanvasBlock.java` | 已核部分 | `world/blocks/logic/canvas_block.rs`<br>`@desktop/logic_gpu.rs` | 位序、索引、调色板、蓝图拼接、压缩读写、上传及配置尺寸 |
| `LogicBlock.java` Δ | 已补待验 | `world/blocks/logic/selection.rs`<br>`world/blocks/logic/lifecycle.rs` | 05、10、11 已编译链接、特权拆除和名称查询；另补属性及地图试用 |
| `LogicDisplay.java` Δ | 已补待验 | `world/blocks/logic/logic_display.rs`<br>`@desktop/logic_payload_gpu.rs` | 08 已编译纹理；另补尺寸和统计，续核超限标签 |
| `MemoryBlock.java` | 已补待验 | `world/blocks/logic/memory_block.rs`<br>`logic/value_io.rs` | 10 已编译特权拆除；另补内存容量显示 |
| `MessageBlock.java` | 编译已过 | `world/blocks/logic/message_block.rs`<br>`@desktop/native_building_config.rs` | 10、11：特权拆除、悬停；另核 UTF-16、换行、v0 数据 |
| `SwitchBlock.java` | 编译已过 | `world/blocks/logic/switch_block.rs`<br>`ui/fragments/block_config_fragment.rs` | 10：特权拆除；已核布尔配置、状态和 v1 读写 |
| `TileableLogicDisplay.java` | 已补待验 | `world/blocks/logic/logic_display.rs`<br>`@desktop/logic_payload_gpu.rs` | 08 已编译纹理；另补尺寸和统计，续核超限标签 |

#### `core/src/mindustry/world/blocks/payloads/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockProducer.java` | 编译已过 | `world/blocks/logic/runtime.rs`<br>`world/blocks/payloads/block_producer.rs` | 09：按实际建筑分派进度与载荷感知；另核传送带进出及步进 |
| `BuildPayload.java` | 编译已过 | `entities/comp/payload_comp.rs`<br>`world/blocks/payloads/build_payload.rs` | 11：按规则给原对象派发销毁和销毁后回调，单位载荷无回调 |
| `Constructor.java` | 已补待验 | `graphics/building_selection.rs`<br>`world/blocks/payloads/constructor.rs` | 新加产物与装配范围高亮；前两类已核配置、消耗和计划 |
| `Payload.java` | 仅映射 | `world/blocks/payloads/payload.rs`<br>`@desktop/native_payload_draw.rs` | 待核 `update`、`read` |
| `PayloadBlock.java` | 编译已过 | `world/blocks/payloads/update.rs`<br>`world/blocks/logic/runtime.rs` | 09：按实际建筑分派进度与载荷感知；另核传送带进出及步进 |
| `PayloadConveyor.java` | 编译已过 | `world/blocks/payloads/update.rs`<br>`world/blocks/logic/runtime.rs` | 09：按实际建筑分派进度与载荷感知；另核传送带进出及步进 |
| `PayloadDeconstructor.java` | 编译已过 | `world/blocks/logic/runtime.rs`<br>`world/blocks/payloads/payload_deconstructor.rs` | 09：按实际建筑分派进度与载荷感知；另核传送带进出及步进 |
| `PayloadLoader.java` | 仅映射 | `world/blocks/payloads/payload_loader.rs`<br>`world/blocks/distribution/payload_transfer.rs` | 待核 `updateTile`、`read` |
| `PayloadMassDriver.java` | 已补待验 | `world/blocks/payloads/payload_mass_driver.rs`<br>`ui/fragments/block_config_fragment.rs` | 09 已编译载荷感知；另补点选连接、断开与射程箭头 |
| `PayloadRouter.java` | 已补待验 | `world/blocks/units/assembler_update.rs`<br>`graphics/building_selection.rs` | 11 已编译产出入路由即选出口、客户端装配音效；另补选中高亮 |
| `PayloadSource.java` | 已补待验 | `ui/fragments/plan_config_fragment.rs`<br>`world/blocks/payloads/payload_source.rs` | 已接计划配置选项筛选及写回，非全部方块行为 |
| `PayloadUnloader.java` | 仅映射 | `world/blocks/payloads/payload_unloader.rs`<br>`world/blocks/payloads/update_ref.rs` | 待核 `updateTile`、`outputsItems` |
| `PayloadVoid.java` | 仅映射 | `world/blocks/payloads/payload_void.rs`<br>`world/blocks/payloads/render.rs` | 待核 `updateTile`、`draw` |
| `UnitPayload.java` | 已核部分 | `world/blocks/payloads/unit_payload.rs`<br>`graphics/payload_renderer.rs` | 已核载荷死亡回调本身为空；续核卸载引用 |

#### `core/src/mindustry/world/blocks/power/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Battery.java` | 已核部分 | `world/blocks/power/battery.rs`<br>`world/blocks/construct_overwrite.rs` | 替换与状态 |
| `BeamNode.java` | 已核部分 | `world/blocks/power/beam_node.rs`<br>`ui/fragments/building_bars/power.rs` | 候选搜索、配置、放置及连接方向 |
| `ConsumeGenerator.java` | 已核部分 | `world/blocks/power/consume_generator.rs`<br>`ui/fragments/building_bars/power.rs` | 效率、液体、燃料及存档 |
| `HeaterGenerator.java` | 已核部分 | `world/blocks/power/heater_generator.rs`<br>`ui/fragments/building_bars/power.rs` | 效率、液体、燃料及存档 |
| `ImpactReactor.java` | 已核部分 | `world/blocks/power/impact_reactor.rs`<br>`ui/fragments/building_bars/power.rs` | 热量、产出、爆炸、事件和绘制 |
| `LightBlock.java` | 编译已过 | `world/blocks/power/light_block.rs`<br>`@desktop/logic_gpu.rs` | 11：逻辑改灯光颜色后刷新小地图 |
| `LongPowerNode.java` | 已核部分 | `world/blocks/power/long_power_node.rs`<br>`world/blocks/distribution/plan_render.rs` | 候选搜索、配置、放置及连接方向 |
| `NuclearReactor.java` | 已核部分 | `world/blocks/power/nuclear_reactor.rs`<br>`ui/fragments/building_bars/power.rs` | 热量、产出、爆炸、事件和绘制 |
| `PowerBlock.java` | 已核部分 | `world/blocks/power/power_block.rs` | 方块属性 |
| `PowerDiode.java` | 已核部分 | `world/blocks/power/power_diode.rs`<br>`ui/fragments/building_bars/diode.rs` | 双网转移 |
| `PowerDistributor.java` | 已核部分 | `world/blocks/power/power_distributor.rs` | 方块属性 |
| `PowerGenerator.java` | 已补待验 | `world/blocks/power/power_generator.rs`<br>`@desktop/map_assets_icons.rs` | 已核效率、燃料、存档；延迟点火改用原地块 |
| `PowerGraph.java` | 已补待验 | `world/blocks/power/runtime.rs`<br>`world/blocks/power/power_graph.rs` | 非缓冲生产建筑按 shouldConsume 实时取电 |
| `PowerNode.java` | 已核部分 | `world/blocks/power/power_node.rs`<br>`graphics/building_selection.rs` | 候选搜索、配置、放置及连接方向 |
| `SolarGenerator.java` | 仅映射 | `world/blocks/power/solar_generator.rs`<br>`world/blocks/power/payload.rs` | 待核 `updateTile`、`setStats` |
| `ThermalGenerator.java` | 仅映射 | `world/blocks/power/thermal_generator.rs`<br>`world/blocks/distribution/metadata.rs` | 待核 `updateTile`、`init` |
| `VariableReactor.java` | 已核部分 | `world/blocks/power/variable_reactor.rs`<br>`ui/fragments/building_bars/power.rs` | 热量、产出、爆炸、事件和绘制 |

#### `core/src/mindustry/world/blocks/production/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AttributeCrafter.java` | 编译已过 | `world/blocks/production/attribute_crafter.rs`<br>`ui/fragments/building_bars/crafters.rs` | 09：地形产量及效率面板，另核效率、产量及放置 |
| `BeamDrill.java` Δ | 编译已过 | `world/blocks/production/beam_drill.rs`<br>`world/blocks/production/render.rs` | 05：两束光端点及一次 0.3 × warmup 光照；已核扫描及读写 |
| `BurstDrill.java` | 已核部分 | `world/blocks/production/burst_drill.rs`<br>`ui/fragments/building_bars/mining.rs` | 选矿排序、预热、增压、连续或爆发产出与光效 |
| `Drill.java` | 已核部分 | `world/blocks/production/drill.rs`<br>`ui/fragments/building_bars/mining.rs` | 选矿排序、预热、增压、连续或爆发产出与光效 |
| `Fracker.java` | 已核部分 | `world/blocks/production/fracker.rs`<br>`ui/fragments/building_bars/mining.rs` | 地形及分数、油井耗材、满仓 |
| `GenericCrafter.java` | 已补待验 | `world/blocks/production/generic_crafter.rs`<br>`ui/fragments/building_bars/crafters.rs` | 进出料、容量、读写及感知已核；修正旋转与导管贴图方向 |
| `HeatCrafter.java` | 已核部分 | `world/blocks/production/heat_crafter.rs`<br>`ui/fragments/building_bars/heat.rs` | 热量、过热效率上限、状态提示和热源消费条件 |
| `Incinerator.java` | 已核部分 | `world/blocks/production/incinerator.rs`<br>`world/blocks/production/render.rs` | 开关、吞吐和效果 |
| `ItemIncinerator.java` | 已核部分 | `world/blocks/production/item_incinerator.rs`<br>`world/blocks/production/render.rs` | 开关、吞吐和效果 |
| `Pump.java` | 已核部分 | `world/blocks/production/pump.rs`<br>`ui/fragments/building_bars/mining.rs` | 地形及分数、油井耗材、满仓 |
| `Separator.java` | 已核部分 | `world/blocks/production/separator.rs`<br>`ui/fragments/building_bars/crafters.rs` | 种子及随机产物、输入缓存与存档 |
| `SingleBlockProducer.java` | 已核部分 | `world/blocks/production/single_block_producer.rs` | 产物与载荷运行接线 |
| `SolidPump.java` | 已核部分 | `world/blocks/production/solid_pump.rs`<br>`ui/fragments/building_bars/mining.rs` | 地形及分数、油井耗材、满仓 |
| `WallCrafter.java` | 编译已过 | `world/blocks/production/wall_crafter.rs`<br>`ui/fragments/building_bars/mining.rs` | 09：有效墙体与百分比统计 |

#### `core/src/mindustry/world/blocks/sandbox/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ItemSource.java` | 已补待验 | `content/blocks.rs`<br>`world/blocks/sandbox/item_source.rs` | 补 logicConfigurable 初始值，核配置入口 |
| `ItemVoid.java` | 已核部分 | `world/blocks/sandbox/item_void.rs`<br>`modding/block_content/logistics.rs` | 独立吞吐统计不入存档 |
| `LiquidSource.java` | 已补待验 | `content/blocks.rs`<br>`world/blocks/sandbox/liquid_source.rs` | 补 logicConfigurable 初始值，核配置入口 |
| `LiquidVoid.java` | 已核部分 | `world/blocks/sandbox/liquid_void.rs`<br>`modding/block_content/logistics.rs` | 放置清液与吞吐统计 |
| `PowerSource.java` | 已核部分 | `world/blocks/sandbox/power_source.rs`<br>`modding/block_content/power.rs` | 邻居更新许可及断电归零 |
| `PowerVoid.java` | 已核部分 | `world/blocks/sandbox/power_void.rs`<br>`modding/block_content/power.rs` | 电能消耗与统计移除 |

#### `core/src/mindustry/world/blocks/storage/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `CoreBlock.java` Δ | 已补待验 | `world/blocks/storage/core_block.rs`<br>`world/blocks/distribution/runtime.rs` | 07、09–11 已编译受击、换队、升级和起降；新增悬停共享容量 |
| `StorageBlock.java` | 已核部分 | `world/blocks/storage/storage_block.rs`<br>`modding/block_content/storage.rs` | 共享仓储、容量、堆栈及取出 |
| `Unloader.java` | 已核部分 | `world/blocks/storage/unloader.rs`<br>`modding/block_content/storage.rs` | 过滤、轮询、积累卸载和版本读写 |

#### `core/src/mindustry/world/blocks/units/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Reconstructor.java` | 已核部分 | `world/blocks/units/update_ref.rs`<br>`world/blocks/units/reconstructor.rs` | 主路径在 update_reconstructor_ref，旧同名更新文件只有注释 |
| `RepairTower.java` | 已核部分 | `world/blocks/units/repair_tower.rs`<br>`world/blocks/units/repair_tower_render.rs` | 索敌治疗时序、配置和渲染 |
| `RepairTurret.java` | 已核部分 | `world/blocks/units/repair_turret.rs`<br>`world/blocks/units/repair_turret_content.rs` | 索敌治疗时序、配置和渲染 |
| `UnitAssembler.java` Δ | 已补待验 | `world/blocks/units/assembler_update.rs`<br>`graphics/building_selection.rs` | 11 已编译产出入路由即选出口、客户端装配音效；另补选中高亮 |
| `UnitAssemblerModule.java` | 已补待验 | `graphics/building_selection.rs`<br>`world/blocks/units/unit_assembler_module.rs` | 新加产物与装配范围高亮；前两类已核配置、消耗和计划 |
| `UnitBlock.java` | 已核部分 | `world/blocks/units/unit_block.rs`<br>`net/call.rs` | 主更新、配置、消耗、计划、读写及事件路径 |
| `UnitCargoLoader.java` | 已补待验 | `world/blocks/units/unit_cargo_loader.rs`<br>`net/call.rs` | readUnitId 改为跟踪单位组原对象 |
| `UnitCargoUnloadPoint.java` | 已核部分 | `world/blocks/units/unit_cargo_unload_point.rs`<br>`graphics/building_selection.rs` | 装卸、离线容量、配置和渲染 |
| `UnitFactory.java` | 已补待验 | `graphics/building_selection.rs`<br>`world/blocks/units/unit_factory.rs` | 新加产物与装配范围高亮；前两类已核配置、消耗和计划 |

#### `core/src/mindustry/world/consumers/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Consume.java` | 仅映射 | `world/consumers/consume.rs` | 待核 `update`、`apply` |
| `ConsumeCoolant.java` | 仅映射 | `world/consumers/consume_coolant.rs` | 待核定义、默认值和调用处 |
| `ConsumeItemCharged.java` | 仅映射 | `world/consumers/consume_item_charged.rs` | 待核 `itemEfficiencyMultiplier` |
| `ConsumeItemDynamic.java` | 已核部分 | `world/consumers/consume_dynamic.rs`<br>`world/consumers/consumption_inputs.rs` | 消费分派与实际配方、载荷取值；续核扣除和展示 |
| `ConsumeItemEfficiency.java` | 仅映射 | `world/consumers/consume_item_efficiency.rs` | 待核 `display` |
| `ConsumeItemExplode.java` | 仅映射 | `world/consumers/consume_item_explode.rs`<br>`world/consumers/consumption_pass.rs` | 待核 `update`、`apply` |
| `ConsumeItemExplosive.java` | 仅映射 | `world/consumers/consume_item_explosive.rs` | 待核 `itemEfficiencyMultiplier` |
| `ConsumeItemFilter.java` | 仅映射 | `world/consumers/consume_item_filter.rs` | 待核 `update`、`apply` |
| `ConsumeItemFlammable.java` | 仅映射 | `world/consumers/consume_item_flammable.rs` | 待核 `itemEfficiencyMultiplier` |
| `ConsumeItemList.java` | 仅映射 | `world/consumers/consume_item_list.rs` | 待核 `setMultipliers`、`efficiencyMultiplier` |
| `ConsumeItemRadioactive.java` | 仅映射 | `world/consumers/consume_item_radioactive.rs` | 待核 `itemEfficiencyMultiplier` |
| `ConsumeItems.java` | 仅映射 | `world/consumers/consume_items.rs` | 待核 `apply`、`display` |
| `ConsumeLiquid.java` | 仅映射 | `world/consumers/consume_liquid.rs` | 待核 `update`、`apply` |
| `ConsumeLiquidBase.java` | 已核部分 | `world/consumers/consume_liquid.rs`<br>`world/consumers/consume_liquid_filter.rs` | amount、hasLiquids 和过滤条件并入具体液体消费者 |
| `ConsumeLiquidFilter.java` | 仅映射 | `world/consumers/consume_liquid_filter.rs` | 待核 `update`、`apply` |
| `ConsumeLiquidFlammable.java` | 仅映射 | `world/consumers/consume_liquid_flammable.rs` | 待核 `display`、`liquidEfficiencyMultiplier` |
| `ConsumeLiquids.java` | 仅映射 | `world/consumers/consume_liquids.rs` | 待核 `update`、`apply` |
| `ConsumeLiquidsDynamic.java` | 已核部分 | `world/consumers/consume_dynamic.rs`<br>`world/consumers/consumption_inputs.rs` | 消费分派与实际配方、载荷取值；续核扣除和展示 |
| `ConsumePayloadDynamic.java` | 已核部分 | `world/consumers/consume_dynamic.rs`<br>`world/consumers/consumption_inputs.rs` | 消费分派与实际配方、载荷取值；续核扣除和展示 |
| `ConsumePayloadFilter.java` | 已核部分 | `world/consumers/consume_dynamic.rs`<br>`world/consumers/consumption_inputs.rs` | 消费分派与实际配方、载荷取值；续核扣除和展示 |
| `ConsumePayloads.java` Δ | 已核部分 | `world/consumers/consume_dynamic.rs`<br>`world/consumers/consumption_inputs.rs` | 消费分派与实际配方、载荷取值；续核扣除和展示 |
| `ConsumePower.java` | 已补待验 | `world/blocks/power/runtime.rs`<br>`world/consumers/consume_power.rs` | 非缓冲生产建筑按 shouldConsume 实时取电 |
| `ConsumePowerCondition.java` | 仅映射 | `world/consumers/consume_power.rs` | 待核 `requestedPower` |
| `ConsumePowerDynamic.java` | 仅映射 | `world/consumers/consume_power.rs`<br>`world/blocks/payloads/stats.rs` | 待核 `display`、`requestedPower` |

#### `core/src/mindustry/world/draw/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `DrawArcSmelt.java` | 仅映射 | `world/draw/draw_arc_smelt.rs` | 待核 `draw` |
| `DrawBlock.java` | 已补待验 | `modding/patch_draw.rs`<br>`world/draw/draw_block.rs` | 嵌套绘制器补丁和 load_block 初始化，服务端跳过图像 |
| `DrawBlockParts.java` | 仅映射 | `world/draw/draw_block_parts.rs` | 待核 `draw`、`load` |
| `DrawBlurSpin.java` | 仅映射 | `world/draw/draw_blur_spin.rs` | 待核 `draw`、`load` |
| `DrawBubbles.java` | 仅映射 | `world/draw/draw_bubbles.rs` | 待核 `draw` |
| `DrawCells.java` | 仅映射 | `world/draw/draw_cells.rs` | 待核 `draw`、`load` |
| `DrawCircles.java` | 仅映射 | `world/draw/draw_circles.rs` | 待核 `draw` |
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
| `DrawMulti.java` | 已补待验 | `modding/patch_draw.rs`<br>`world/draw/draw_multi.rs` | 嵌套绘制器补丁和 load_block 初始化，服务端跳过图像 |
| `DrawMultiWeave.java` | 仅映射 | `world/draw/draw_multi_weave.rs` | 待核 `draw`、`load` |
| `DrawParticles.java` | 仅映射 | `world/draw/draw_particles.rs` | 待核 `draw` |
| `DrawPistons.java` | 仅映射 | `world/draw/draw_pistons.rs` | 待核 `draw`、`load` |
| `DrawPlasma.java` | 仅映射 | `world/draw/draw_plasma.rs` | 待核 `draw`、`load` |
| `DrawPower.java` | 仅映射 | `world/draw/draw_power.rs` | 待核 `draw`、`load` |
| `DrawPulseShape.java` | 仅映射 | `world/draw/draw_pulse_shape.rs` | 待核 `draw` |
| `DrawPumpLiquid.java` | 仅映射 | `world/draw/draw_pump_liquid.rs` | 待核 `draw`、`load` |
| `DrawRegion.java` | 仅映射 | `world/draw/draw_region.rs` | 待核 `draw`、`load` |
| `DrawShape.java` | 仅映射 | `world/draw/draw_shape.rs` | 待核 `draw` |
| `DrawSideRegion.java` | 仅映射 | `world/draw/draw_side_region.rs` | 待核 `draw`、`load` |
| `DrawSoftParticles.java` | 仅映射 | `world/draw/draw_soft_particles.rs` | 待核 `draw`、`load` |
| `DrawSpikes.java` | 仅映射 | `world/draw/draw_spikes.rs` | 待核 `draw` |
| `DrawTurret.java` | 已补待验 | `modding/patch_draw.rs`<br>`world/draw/draw_turret.rs` | 嵌套绘制器补丁和 load_block 初始化，服务端跳过图像 |
| `DrawWarmupRegion.java` | 仅映射 | `world/draw/draw_warmup_region.rs` | 待核 `draw`、`load` |
| `DrawWeave.java` | 仅映射 | `world/draw/draw_weave.rs` | 待核 `draw`、`load` |

#### `core/src/mindustry/world/meta/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Attribute.java` | 仅映射 | `world/meta/attribute.rs` | 待核 `get`、`env` |
| `BlockFlag.java` | 仅映射 | `world/meta/block_flag.rs` | 待核枚举值、顺序和使用处 |
| `BlockGroup.java` | 仅映射 | `world/meta/block_group.rs` | 待核枚举值、顺序和使用处 |
| `BlockStatus.java` | 仅映射 | `world/meta/block_status.rs` | 待核枚举值、顺序和使用处 |
| `BuildVisibility.java` | 仅映射 | `world/meta/build_visibility.rs` | 待核 `visible` |
| `Env.java` | 仅映射 | `world/meta/env.rs` | 待核定义、默认值和调用处 |
| `Stat.java` | 仅映射 | `world/meta/stat.rs` | 待核 `localized`、`compareTo` |
| `StatCat.java` | 仅映射 | `world/meta/stat_cat.rs` | 待核 `localized`、`compareTo` |
| `StatUnit.java` | 仅映射 | `world/meta/stat_unit.rs` | 待核 `localized` |
| `StatValue.java` | 仅映射 | `world/meta/stat_value.rs` | 待核 `display` |
| `StatValues.java` | 已补待验 | `world/meta/stat_value.rs`<br>`ui/dialogs/content_info_dialog.rs` | 09 已编译属性产量和效率；另补防御投影器面板 |
| `Stats.java` | 仅映射 | `world/meta/stats.rs`<br>`ui/dialogs/content_info_dialog.rs` | 待核 `add`、`addPercent` |

#### `core/src/mindustry/world/modules/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockModule.java` | 已核部分 | `world/modules/block_module.rs` | 模块的读写及旧格式处理 |
| `ItemModule.java` | 已补待验 | `world/modules/item_module.rs`<br>`modding/script_host/game_objects.rs` | 队列及共享复制、流量、旧档已核；新增 Java 整数环绕 |
| `LiquidModule.java` | 已核部分 | `world/modules/liquid_module.rs`<br>`world/modules/flow.rs` | 流量统计和旧档映射 |
| `PowerModule.java` | 已核部分 | `world/modules/power_module.rs` | 电网链接及非有限值读回 |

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
| `ErrorDialog.java` | 未实现 | `@desktop/main.rs`<br>`@desktop/startup_launcher.rs` | 缺桌面启动失败原生消息框，应与游戏内对话框区分 |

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
| `ServerControl.java` | 已验局部 | `@server/server_control.rs`<br>`@server/commands.rs` | 11：Maze 运行波次、存读和 gameover 轮换 Fork；43 条命令已看，待核终端与插件 |
| `ServerLauncher.java` | 已验局部 | `@server/server_launcher.rs`<br>`@server/runtime.rs` | 11：专服启动、开图、停止及正常退出；脚本加载事件已编译 |

### annotations

#### `annotations/src/main/java/mindustry/annotations/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Annotations.java` | 仅映射 | `entities/comp/world_label_comp.rs` | 待核 `value` |
| `BaseProcessor.java` | 仅映射 | `entities/unit_creation.rs` | 待核 `write`、`init` |

#### `annotations/src/main/java/mindustry/annotations/entity/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `EntityIO.java` | 编译已过 | `io/entity_sync.rs`<br>`io/entity_save.rs` | 02：本地单位消费同步值但保持本地位姿，插值两端归当前值 |
| `EntityProcess.java` | 编译已过 | `io/world_entity_io.rs`<br>`entities/all_group.rs` | 10：实体别名及 UnitWaterMove 映射 |

#### `annotations/src/main/java/mindustry/annotations/impl/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AssetsProcess.java` | 仅映射 | `@desktop/audio_backend.rs`<br>`@desktop/font.rs` | 待核 `process`、`processUI` |
| `StructProcess.java` | 待定位 | — | 编译期位域布局；待按生成值核对 Rust 数据打包 |

#### `annotations/src/main/java/mindustry/annotations/misc/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `LoadRegionProcessor.java` | 待定位 | — | 编译期材质区域展开；待核加载名和索引 |
| `LogicStatementProcessor.java` | 仅映射 | `logic/l_statements.rs` | 待核 `process` |

#### `annotations/src/main/java/mindustry/annotations/remote/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `CallGenerator.java` | 已补待验 | `net/rpc_schema.rs`<br>`net/call.rs` | 签名顺序已核，补可靠及不可靠文本与二进制收发 |
| `MethodEntry.java` | 已核部分 | `net/rpc_schema.rs` | 方向、目标、优先级、转发及不可靠标志并入 RPC 表 |
| `RemoteProcess.java` | 已核部分 | `net/rpc_schema.rs`<br>`net/call.rs` | 166 个远程方法签名和顺序已核；待逐条核实际游戏副作用 |
| `SerializerResolver.java` | 仅映射 | `net/rpc_schema.rs`<br>`io/type_io.rs` | 现有序列化类型表和读写器，待核扩展类型解析 |

#### `annotations/src/main/java/mindustry/annotations/util/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AnnotationProxyMaker.java` | 待定位 | — | 编译期元素及注解处理辅助类；按生成结果核，不计游戏运行时缺口 |
| `Selement.java` | 待定位 | — | 编译期元素及注解处理辅助类；按生成结果核，不计游戏运行时缺口 |
| `Smethod.java` | 待定位 | — | 编译期元素及注解处理辅助类；按生成结果核，不计游戏运行时缺口 |
| `Stype.java` | 待定位 | — | 编译期元素及注解处理辅助类；按生成结果核，不计游戏运行时缺口 |
| `Svar.java` | 待定位 | — | 编译期元素及注解处理辅助类；按生成结果核，不计游戏运行时缺口 |
| `TypeIOResolver.java` | 仅映射 | `net/rpc_schema.rs`<br>`io/type_io.rs` | 现有序列化类型表和读写器，待核扩展类型解析 |

### tests

#### `tests/src/test/java/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ApplicationTests.java` | 仅参考 | — | 方块、地图、资源、载荷及存档行为示例 |
| `DataAssetTests.java` | 仅参考 | — | 资产表与内容加载示例 |
| `GenericModTest.java` | 仅参考 | — | 模组加载和内容存在性示例 |
| `LogicTests.java` | 仅参考 | — | 换行、常量、字符串及逻辑解析示例 |
| `ModTestAllure.java` | 仅参考 | — | 模组加载和内容存在性示例 |
| `PatcherTests.java` | 仅参考 | — | 字段修改、追加、对象引用及撤销示例 |

#### `tests/src/test/java/power/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ConsumeGeneratorTests.java` | 仅参考 | — | 电力生产、直接消耗、网络及模拟环境示例 |
| `DirectConsumerTests.java` | 仅参考 | — | 电力生产、直接消耗、网络及模拟环境示例 |
| `PowerTestFixture.java` | 仅参考 | — | 电力生产、直接消耗、网络及模拟环境示例 |
| `PowerTests.java` | 仅参考 | — | 电力生产、直接消耗、网络及模拟环境示例 |

### tools

#### `tools/src/mindustry/tools/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Generators.java` | 仅映射 | `@desktop/renderer.rs`<br>`graphics/block_icons.rs` | 待核 `run`、`fluid` |
| `HeadlessSetup.java` | 仅映射 | `@server/server_launcher.rs` | 专服已有无头启动；待核工具同线程初始化与编辑器接入 |
| `IconConverter.java` | 待定位 | — | 开发工具：像素图标转矢量轮廓 |
| `ImagePacker.java` | 仅映射 | `graphics/block_icons.rs`<br>`graphics/content_icons.rs` | 待核 `get`、`main` |
| `ImageTileGenerator.java` | 仅映射 | `world/blocks/environment/tiles_generator.rs` | 待核 `generate` |
| `MapFixer.java` | 待定位 | — | 开发工具：迁移地图名称及元数据 |
| `SchemaGenerator.java` | 待定位 | — | 开发工具：由内容类型和默认值生成模式 |
| `ScriptMainGenerator.java` | 仅映射 | `modding/block_class_map.rs`<br>`modding/scripts_bootstrap.js` | 脚本初始化与内容类名表已拆开；待核生成步骤 |

## 检查遗漏与刷新统计

<details>
<summary>维护者：改完表格后在仓库根目录用 Python 3 执行以下代码</summary>

按原版相对路径找漏行、重复行、多余行和无效状态。通过后只重算本文分区表；不改逐文件记录或游戏代码。更新上游时还需手动更新基准数、Δ 与发布范围。

```python
from collections import Counter, defaultdict
from pathlib import Path
import re

doc = Path("PORT_HANDOVER.md")
text = doc.read_text(encoding="utf-8")
local, extra = Path("mindustry-yuanban"), Path("reference/Mindustry")
expected = {p.relative_to(local).as_posix() for p in (local / "core/src").rglob("*.java")}
expected |= {p.relative_to(extra).as_posix() for p in extra.rglob("*.java")
             if p.relative_to(extra).parts[0] != "core"}
rows, counts = Counter(), defaultdict(Counter)
head, body = text.split("\n## 逐文件记录\n")
overview = r"^(\| ([^|\[]+?) \| )\*\*[\d,]+ 个\*\*( \| [^|]+ \|)$"
states = [s for _, s, _ in re.findall(overview, head, re.M) if s != "**合计**"]
for line in body.splitlines():
    if line.startswith("### "):
        group = line[4:]
    if line.startswith("#### `"):
        folder = line.split("`")[1]
    if line.startswith("| `") and ".java`" in line:
        path, state = folder + line.split("`")[1], line.split("|")[2].strip()
        assert state in states, (path, state)
        rows[path] += 1
        counts[group][state] += 1
assert rows == Counter(expected), (Counter(expected) - rows, rows - Counter(expected))
def summary(match):
    c = counts[match[2]]
    pairs = [f"{s} {c[s]:,} 个" for s in states if c[s]]
    chunks = [" · ".join(pairs[i:i+3]) for i in range(0, len(pairs), 3)]
    return match[1] + f"**{sum(c.values()):,} 个** | " + "<br>".join(chunks) + " |"
pattern = r"^(\| \[[^\]]+\]\(#([\w-]+)\) \| ).*$"
assert set(counts) == {key for _, key in re.findall(pattern, head, re.M) if key}
totals = sum(counts.values(), Counter())
assert sum(totals.values()) == len(expected)
totals["**合计**"] = len(expected)
head = re.sub(overview, lambda m: m[1] + f"**{totals[m[2]]:,} 个**" + m[3], head, flags=re.M)
doc.write_text(re.sub(pattern, summary, head, flags=re.M) + "\n## 逐文件记录\n" + body, encoding="utf-8")
```

</details>
