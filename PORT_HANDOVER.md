# Mindustry Rust 逐文件交接

**2026-12-29 · 移植中**　[分区进度](#分区进度) · [接力说明](#接力说明) · [推送记录](#已推送范围与下一步) · [运行记录](#实际运行记录) · [逐文件清单](#逐文件记录)

逐文件完整验收率 **1.74216%**　·　尚未完整验收 **98.25784%**

计算：871 − 10 份仅参考测试 = 861 份验收对象；完整验收 15 / 861 × 100%，尚未完整验收 846 / 861 × 100%。

**这是逐文件验收比例，不是游戏功能实现率。** 每个文件等权重，只计一次；局部验收和编译通过均不计完整验收。占比按原始数值四舍五入到小数点后五位。

## 核对总览

| 状态 | 文件数 | 验收对象占比 | 含义与下一步 |
| :-- | --: | --: | :-- |
| 待定位 | **0 个** | 0.00000% | 尚未找到对应实现，先查合并实现和调用处。 |
| 未实现 | **0 个** | 0.00000% | 该文件的主要功能尚无实现，需补齐。局部缺口见逐文件记录。 |
| 仅映射 | **0 个** | 0.00000% | 已有代码位置，尚未对照行为。 |
| 已核部分 | **271 个** | 31.47503% | 已对照部分行为，继续查其余分支。 |
| 已补待验 | **402 个** | 46.68990% | 本机已修改，等待统一构建或合入。 |
| 编译已过 | **167 个** | 19.39605% | 所列改动通过对应构建检查并推送，待运行验证。 |
| 已验局部 | **6 个** | 0.69686% | 所列场景已实际运行，其余场景仍待验。 |
| 整体验收 | **15 个** | 1.74216% | 按文件职责验收。纯声明逐项核对定义、默认值和使用处；复杂行为须运行验证。 |
| 仅参考 | **10 个** | 不计入 | 上游测试源码，只作行为参考。 |
| **合计** | **871 个** | — | 全部原版 Java 源文件，含仅参考项 |

## 分区进度

点击目录跳到对应清单。只列出该目录中数量非零的状态。

| 目录 | 共计 | 状态与文件数 |
| :-- | --: | :-- |
| [core/root](#core-root) | **2 个** | 已补待验 2 个 |
| [core/ai](#core-ai) | **30 个** | 已核部分 16 个 · 已补待验 8 个 · 编译已过 6 个 |
| [core/async](#core-async) | **4 个** | 已补待验 2 个 · 编译已过 2 个 |
| [core/audio](#core-audio) | **5 个** | 已核部分 2 个 · 已补待验 3 个 |
| [core/content](#core-content) | **15 个** | 已核部分 1 个 · 已补待验 13 个 · 整体验收 1 个 |
| [core/core](#core-core) | **13 个** | 已核部分 1 个 · 已补待验 10 个 · 编译已过 2 个 |
| [core/ctype](#core-ctype) | **4 个** | 已核部分 2 个 · 已补待验 2 个 |
| [core/editor](#core-editor) | **28 个** | 已核部分 2 个 · 已补待验 20 个 · 编译已过 5 个<br>已验局部 1 个 |
| [core/entities](#core-entities) | **139 个** | 已核部分 47 个 · 已补待验 58 个 · 编译已过 30 个<br>整体验收 4 个 |
| [core/game](#core-game) | **21 个** | 已核部分 2 个 · 已补待验 13 个 · 编译已过 5 个<br>整体验收 1 个 |
| [core/graphics](#core-graphics) | **40 个** | 已核部分 11 个 · 已补待验 26 个 · 编译已过 1 个<br>整体验收 2 个 |
| [core/input](#core-input) | **6 个** | 已补待验 5 个 · 整体验收 1 个 |
| [core/io](#core-io) | **28 个** | 已核部分 11 个 · 已补待验 5 个 · 编译已过 11 个<br>整体验收 1 个 |
| [core/logic](#core-logic) | **36 个** | 已核部分 23 个 · 已补待验 8 个 · 编译已过 5 个 |
| [core/maps](#core-maps) | **34 个** | 已核部分 8 个 · 已补待验 9 个 · 编译已过 17 个 |
| [core/mod](#core-mod) | **24 个** | 已核部分 6 个 · 已补待验 14 个 · 编译已过 2 个<br>已验局部 2 个 |
| [core/net](#core-net) | **15 个** | 已核部分 3 个 · 已补待验 9 个 · 编译已过 3 个 |
| [core/service](#core-service) | **3 个** | 已核部分 2 个 · 已补待验 1 个 |
| [core/type](#core-type) | **34 个** | 已核部分 13 个 · 已补待验 14 个 · 编译已过 5 个<br>整体验收 2 个 |
| [core/ui](#core-ui) | **84 个** | 已核部分 15 个 · 已补待验 54 个 · 编译已过 13 个<br>已验局部 2 个 |
| [core/world](#core-world) | **258 个** | 已核部分 91 个 · 已补待验 108 个 · 编译已过 55 个<br>已验局部 1 个 · 整体验收 3 个 |
| [android](#android) | **2 个** | 已核部分 1 个 · 已补待验 1 个 |
| [desktop](#desktop) | **7 个** | 已补待验 4 个 · 编译已过 3 个 |
| [ios](#ios) | **1 个** | 已补待验 1 个 |
| [server](#server) | **2 个** | 已补待验 2 个 |
| [annotations](#annotations) | **18 个** | 已核部分 12 个 · 已补待验 4 个 · 编译已过 2 个 |
| [tests](#tests) | **10 个** | 仅参考 10 个 |
| [tools](#tools) | **8 个** | 已核部分 2 个 · 已补待验 6 个 |

## 接力说明

- **基准**：`mindustry-yuanban/core/src/mindustry/` 全部 823 个 Java 文件优先；平台、服务端、注解处理器、工具、上游测试从 `reference/Mindustry/` 补 48 个，共 **871 个、不重复计数**。Δ 表示本地核心源码与较早参考版内容有变化（37 个），按本地版核。资源和 Arc 依赖不混入 Java 数。测试源码只作行为参考。
- **路径**：各表标题 + 第一列是原版相对路径。Rust 列相对 `crates/mindustry/src/`；`@desktop/` 代表 `crates/desktop/src/`，`@native/jvm-host/` 代表 `crates/native/jvm-host/src/`，其余同理。只列主要切入点；拆分实现可继续搜索完整 Java 路径的 `Source:` 注释。已补待验项包括本机在做的改动，新增文件可能还不在远端。
- **接力**：先查 `git status --short`、`git log origin/main --oneline`，避免重复改动。优先续验改动中的游戏路径，再查缺失和 Δ，最后逐目录清理其余项。按原版入口跟到 Rust 的调用者、状态、绘制或网络落点。**直接更新对应行**的切入点、所核行为和下一步，补发布记录；新增源码按目录补行。文末给出[检查遗漏与刷新统计](#检查遗漏与刷新统计)的方法。待核方法是阅读入口，不表示同名方法缺失。

## 已推送范围与下一步

以下批次均已推送到 `origin/main`。01–12 经隔离源码 `cargo check --workspace --locked`，13b 已检查移动端宿主，13c 已构建桌面和专服。编译与运行分开记录，**全部移植验收前不进入性能优化阶段**。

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
| 12 | 地图与预览、存档物资、蓝图、绘制补丁、弹体引用、物流、电网、控制与逻辑编辑 | 核地图兼容、多格边界、导弹归属、模组撤销及组合输入 |
| 13 | Arc 工具、环境图集、分片流、炮管翻转、热光、世界与脚本事件、实体同步、专服、战役、编辑器及渲染 | 核存档脚本、联机事件、载荷更新、编辑器资源和地图图层；仅实测下列场景 |
| 14 | Arc 噪声、整数步长、日志和线程入口，目标递归及格式化、星球格、树布局和属性文本，拆分共享客户端入口 | 14a 工作区编译检查通过，续核目标触发和平台启动 |
| 15 | 15d 桌面及专服已构建并推送。异步与物理、提示、脚本权限、JVM 宿主、崩溃和更新、部件绘制、模组事件、双端同步、建筑、单位、地图、战役和编辑器 | 已验最小插件、Rust 回环及桌面部分场景；续核原版专服互通、完整插件接口和移动设备 |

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
| 10+11 Rust 桌面 → 原版专服 | 原版 160.8 开启 `allowCustomClients=true`，Rust 以 custom 连入 Maze 沙盒。两端坐标 x 从 888 到 1054.7014，聊天回显；第 590 帧 (136,84) 的传送带同为 45 HP、队伍 1。第 650 帧客户端同步到第 2 波和 1 个移动敌人。右键拆除后第 816 帧两端均为空，正常断开，双方退出码 0。 | `runtime-server/net11d/` |
| 10+11 内置地图编辑 | 从中文目录进入 Triad，详情、石墙和阴影、矿脉、核心、浅水及深水可见；滚轮缩放和中键平移生效。未验建筑旋转。 | `runtime-ui/batch11/terrain-*.png` |
| 13c 原生桌面截图 | Maze 第 210 帧按 F12；1350×1050 窗口保存 2048×2048 不透明全图，无 HUD、朝向正常，随后镜头和 HUD 恢复，退出码 0。极长路径提示按原版居中溢出。未包含后续阴影与着色器调整。 | `runtime-render/batch13/` |
| 13c Rust 专服 | Maze 沙盒执行 `runwave`，脚本 `WaveEvent` 打印 WAVE，波次 1→2，1 单位、1 敌人；已写 `remote_belt.msav`。`Vars.world.tile(31,64).block()` 报 TypeError，15d 另验同方法可读核心和传送带。另一次联机尝试因局域网列表变化未连到目标专服，联机结果作废。 | `runtime-server/net13c/server/` |
| 13c 战役 | 中文主菜单→新战役→塞普罗「零号地区」→着陆→保存退出→继续。614 帧内回到同一槽位 `sector-serpulo-170.msav` 并进入游戏。 | `campaign-serpulo/` |
| 13c 专服命令与脚本 | Maze 的规则命令设置波次间隔 240（4 秒），拒绝未知字段。脚本 IntSeq、Vec2 得到 `[true, 5]`，`runwave` 打印 WAVE 2，重载仍在第 2 波、1 单位和 1 敌人，换图至 Fork 第 1 波。已见 Play、SaveWrite、SaveLoad、RulesLoad、Wave、GameOver，退出码 0。脚本直接读 `waveSpacing` 报未知字段，15d 已验读取 240。 | `runtime-server/commands13c/` |
| 15d Rust 专服嵌入 JVM | JDK 17 加载两枚以 160.8 编译的本地插件样例。构造及内容注册、43 个服务端和 6 个客户端命令列表、初始化、服务启动、世界载入、存档回调及回调内新注册的命令可用。Java 和脚本均见物品、状态及液体 ID `[22, 23, 11]`，Maze 保存并退出 0。未验完整插件 ABI、移动端或多图集。 | `runtime-server/jni15/run15d/stdout.log` |
| 工具隔离生成 | 临时目录生成脚本导入 99 包、类映射 501 项，两份输出与原版逐行一致；另生成 416 份 JSON Schema，未改参考树。未跑 `fixMaps`、`allContent.json` 或 Inkscape 合并。 | `../port-audit/blocklogic/` |
| 15d Rust 回环 | 仅本机。Maze 沙盒进入、移动、聊天、建造传送带，专服读到 `conveyor:45:1`。跳波后双端第 2 波、1 敌人；拆除后服务器读到 air，退出后 0 玩家，双端退出码 0。脚本读波次间隔 240、核心 core-shard、实体组及换控和聊天事件正常。**不代替原版专服交叉验收**。 | `runtime-server/local15d/` |
| 15d 桌面控制台 | 中文单人 Maze 隐窗运行 230 帧，F8 和 `c.toggle()` 各触发一次开窗事件；回车返回 42，控制台同一对象、日志顺序和级别过滤、清空及关闭编辑区正确，退出码 0。 | `console-20261229/15d/` |
| 13c 编辑器 | 中文菜单打开 Triad，三列工具栏、10 项菜单及缩放后的真实地形可见，退出码 0。 | `runtime-ui/batch13c/` |
| 15d 移动输入模拟 | Windows 共享客户端 `-testMobile` 运行 Maze，双触点缩放 4→5.71785，点左上菜单后状态 Paused 且暂停窗可见，退出码 0。非 Android 或 iOS 设备。 | `runtime-ui/batch15d/` |

## 逐文件记录

### core-root

#### `core/src/mindustry/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ClientLauncher.java` | 已补待验 | `@desktop/main.rs`<br>`@desktop/startup_launcher.rs` | 13 已编译日志和 GL 信息；另补音频按需、Steam 初始化及客户端加载事件顺序 |
| `Vars.java` | 已补待验 | `@desktop/main.rs`<br>`@desktop/native_console.rs` | 11 已编译初始化；另接加载日志、GL 信息、控制台及聊天 150 上限 |

### core-ai

#### `core/src/mindustry/ai/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Astar.java` | 已核部分 | `ai/astar.rs` | 寻路队列和路径回溯 |
| `BaseBuilderAI.java` | 编译已过 | `ai/base_builder_ai.rs`<br>`ai/team_runtime.rs` | 04：随机序列与核心类型判定 |
| `BaseRegistry.java` | 已补待验 | `ai/base_registry.rs` | 基地蓝图读取接实时研究节点；续验服务端基地加载 |
| `BlockIndexer.java` | 已补待验 | `ai/block_indexer.rs` | 07 已编译脱表建筑查询；另补地面与墙矿统一查询 |
| `ControlPathfinder.java` | 编译已过 | `ai/control_pathfinder.rs` | 13：簇失效、射线、周期清理和目标更新；独立线程和调试绘制待核 |
| `ItemUnitStance.java` | 已补待验 | `ai/item_unit_stance.rs` | 默认注册已核，另补小图标、脚本字段、键位清理和物品引用 |
| `PathfindQueue.java` | 已核部分 | `ai/pathfind_queue.rs` | 寻路队列和路径回溯 |
| `Pathfinder.java` | 编译已过 | `ai/pathfinder.rs`<br>`ai/world_adapter.rs` | 13：首次实际取目标、未注册场不移动，波次载入强制注册 |
| `RtsAI.java` | 已补待验 | `ai/rts_ai.rs`<br>`entities/world_labels.rs` | 04 已编译战力判定及派令；另补真实建筑权重与调试标签 |
| `UnitCommand.java` | 已补待验 | `ai/unit_command.rs` | 默认注册已核，另补小图标、脚本字段、键位清理和物品引用 |
| `UnitGroup.java` | 编译已过 | `ai/unit_group.rs` | 13：命令持有及释放编队，客户端共享编队及射线顺序 |
| `UnitStance.java` | 已补待验 | `ai/unit_stance.rs` | 默认注册已核，另补小图标、脚本字段、键位清理和物品引用 |
| `WaveSpawner.java` | 已补待验 | `ai/unit_wave_spawn_host.rs`<br>`ai/wave_spawner.rs` | 01 已编译出生冲击；另改逐点动态读取覆盖层、队伍核心、指令坐标和地形 |

#### `core/src/mindustry/ai/types/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AssemblerAI.java` | 已核部分 | `ai/types/assembler_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `BoostAI.java` | 已核部分 | `ai/types/boost_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `BuilderAI.java` | 已核部分 | `ai/types/builder_ai.rs` | 建造队列、计划、充能及转移，nearEnemy 范围扫描与原版炮塔树有别 |
| `CargoAI.java` | 已核部分 | `ai/types/cargo_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `CommandAI.java` | 已补待验 | `ai/types/command_ai.rs`<br>`ai/types/command_runtime.rs` | 命令持有编队及成员顺序；另改高位姿态读取 |
| `DefenderAI.java` Δ | 已核部分 | `ai/types/defender_ai.rs` | 跟随目标筛选、间距及无目标处理 |
| `FlyingAI.java` | 已核部分 | `ai/types/flying_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `FlyingFollowAI.java` | 已核部分 | `ai/types/flying_follow_ai.rs` | 跟随目标筛选、间距及无目标处理 |
| `GroundAI.java` | 已核部分 | `ai/types/ground_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `HugAI.java` | 已核部分 | `ai/types/hug_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `LogicAI.java` | 编译已过 | `ai/types/logic_ai.rs` | 10：过期检查后寻路，检查武器，飞行卸载失败恢复控制器 |
| `MinerAI.java` | 已核部分 | `ai/types/miner_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `MissileAI.java` | 编译已过 | `ai/types/missile_ai.rs` | 09：建筑碰撞同步击杀，保留导弹射手与控制单位 |
| `NoAI.java` | 已核部分 | `ai/types/no_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `PrebuildAI.java` | 已核部分 | `ai/types/prebuild_ai.rs` | 建造计划、目标筛选、计时、移动与充能 |
| `RepairAI.java` | 已核部分 | `ai/types/repair_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |
| `SuicideAI.java` | 已核部分 | `ai/types/suicide_ai.rs` | 目标筛选、计时、移动及相应资源或回调 |

### core-async

#### `core/src/mindustry/async/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AsyncCore.java` | 已补待验 | `asyncs/async_core.rs`<br>`asyncs/avoidance_process.rs` | 客户端和专服帧首、模块更新及帧尾，重置和世界载入；动态注册待接 |
| `AsyncProcess.java` | 编译已过 | `asyncs/async_process.rs`<br>`asyncs/async_core.rs` | 15：五个空默认回调，shouldProcess 默认 true；动态进程接入另核 |
| `AvoidanceProcess.java` | 编译已过 | `asyncs/avoidance_process.rs` | 15：避让半径向上取整及钳制；活动过滤和双缓冲已核 |
| `PhysicsProcess.java` | 已补待验 | `asyncs/physics_process.rs`<br>`asyncs/unit_physics.rs` | 四层物理、上帧位移及交换删除已核；另补等待计时与帧循环 |

### core-audio

#### `core/src/mindustry/audio/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AmbientSource.java` | 已核部分 | `audio/ambient_source.rs` | 位置、有效性和音量协议；续核各类建筑实际贡献 |
| `MusicContainer.java` | 已补待验 | `audio/music_container.rs` | 音乐注册、实际曲目与脚本参数，按需解析，规则优先于行星和首领切换 |
| `SoundControl.java` | 已补待验 | `audio/sound_control.rs`<br>`core/logic.rs` | 规则优先于行星及首领；补独立重叠声道、游戏三路总线和脚本调用，待设备试听 |
| `SoundLoop.java` | 已补待验 | `audio/sound_loop.rs` | 循环声使用同一挂架及调用位置；已核 0.05 渐变、停止和重播 |
| `SoundPriority.java` | 已核部分 | `audio/sound_priority.rs` | 分组、优先级、并发、停顿和衰减表 |

### core-content

#### `core/src/mindustry/content/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Blocks.java` Δ | 已补待验 | `content/blocks.rs`<br>`content/block_defenses.rs` | 447 项按 418 具名、16 建造、8 矿物、5 兼容汇总；新增末端按类型与 ID 单次初始化 |
| `Bullets.java` | 已补待验 | `content/bullets.rs` | 6 个定义、闪电两次复制、按序初始化一次射程及脚本访问 |
| `ErekirTechTree.java` | 已补待验 | `content/erekir_tech_tree.rs`<br>`content/runtime_context.rs` | 152 节点、116 显式目标已核；调整弹种再平衡早于模组 |
| `Fx.java` | 已补待验 | `content/fx.rs`<br>`@desktop/render_lines.rs` | 267 项参数、方波闪电及烟雾已核；新增脚本常量及创建入口，续核渲染回调 |
| `Items.java` | 已补待验 | `content/items.rs` | 22 项顺序和数值已核；新增脚本中的两星球列表及差集 |
| `Liquids.java` | 已核部分 | `content/liquids.rs` | 11 项、共存和细胞液 |
| `Loadouts.java` | 已补待验 | `content/loadouts.rs` | 默认蓝图在科技树前加载；补研究节点读取及空节点，待验导入 |
| `Planets.java` | 已补待验 | `content/planets.rs`<br>`graphics/g3d/planet_mesh.rs` | 7 个星球、规则、网格与小行星参数已核；新增脚本静态访问 |
| `SectorPresets.java` | 已补待验 | `content/sector_presets.rs` | 45 个预设顺序和字段已核；新增脚本静态访问，续核资源接线 |
| `SerpuloTechTree.java` | 已补待验 | `content/serpulo_tech_tree.rs` | 223 节点、191 显式目标和 Crawler 成本已核；调整早于模组初始化 |
| `StatusEffects.java` | 已补待验 | `content/status_effects.rs` | 23 状态定义已核；将延迟的 7 个闭包与模组替换按真实顺序初始化 |
| `TeamEntries.java` | 整体验收 | `content/registry.rs`<br>`core/content_loader.rs`<br>`modding/content_parser.rs` | 唯一 load 为空；基础内容不生成队伍条目，只有模组解析才注册 |
| `TechTree.java` | 已补待验 | `content/tech_tree.rs`<br>`content/runtime_context.rs` | 模组阵营条目共享、默认成本、字符串目标、存档名、解锁和研究 |
| `UnitTypes.java` | 已补待验 | `content/unit_types.rs`<br>`content/unit_types_naval.rs` | 62 个根定义、3 个导弹、控制器及主副弹顺序已核；新增脚本静态访问 |
| `Weathers.java` | 已补待验 | `content/weathers.rs` | 6 项属性、风、声音及时长已核；新增脚本静态访问 |

### core-core

#### `core/src/mindustry/core/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ContentLoader.java` | 已补待验 | `core/content_loader.rs`<br>`modding/script_host/content_loader.rs` | 11 已编译加载事件；另补两端加载、炮塔派生延后、效果 ID 和脚本查询 |
| `Control.java` | 已补待验 | `@desktop/native_campaign.rs`<br>`@desktop/capture_save.rs` | 战役着陆、自动建服、移动命令面板及动态音乐；补试玩标记及无核心错误后重开，待实测 |
| `FileTree.java` | 已补待验 | `core/file_tree.rs`<br>`@desktop/audio_backend.rs` | 已核路径和模组优先级；补生成音效、按名载入及脚本共用实际混音器 |
| `GameState.java` | 编译已过 | `game/game_state.rs`<br>`core/logic.rs` | 10–12：队伍及模式、禁建边界与雾区；真实首领和出生点用于音乐、HUD、叠层及刷兵 |
| `Logic.java` | 已补待验 | `core/logic.rs`<br>`core/simulation_events.rs` | 11 已验专服波次及轮换，13 已编译事件；另接正常、客户端、脚本波次和 Play 的 Java 桥 |
| `NetClient.java` | 已补待验 | `core/net_client.rs`<br>`@desktop/native_network.rs` | 11 已验原版，15d 已验 Rust 双端；补收信和本地展示两处聊天事件与真实玩家 |
| `NetServer.java` Δ | 已补待验 | `core/net_server.rs`<br>`modding/script_host.rs` | 15d 已验 Rust 回环建拆、聊天和波次；另补分队、快照和聊天事件的真实玩家、Java 桥 |
| `PerfCounter.java` | 编译已过 | `ui/fragments/performance_fragment.rs`<br>`core/perf_counter.rs` | 13：14 项计时、9 条分时、120 帧均值和 100ms 刷新 |
| `Platform.java` | 已补待验 | `@desktop/native_network/presence.rs`<br>`@desktop/desktop_launcher.rs` | 已核 GL 参数、文件选择和设备标识；新增 Discord 与 Steam 状态，未实连 |
| `Renderer.java` | 已补待验 | `@desktop/renderer.rs`<br>`@desktop/restore_graphics.rs`<br>`@desktop/map_screenshot.rs` | 13c 已验全图；补 Lod、矩阵、GL 采样和移动 GLES 上下文重建、FBO 读回，待设备 |
| `UI.java` | 已补待验 | `ui/mod.rs`<br>`entities/world_labels.rs` | 11 已验中文菜单；补世界标签、弹窗、焦点及字符串参数格式；缺核地图错误、法文和重排占位符 |
| `Version.java` | 已核部分 | `core/version.rs` | 默认值、Steam、构建子版本、自定义版和版本判定 |
| `World.java` | 已补待验 | `core/world.rs`<br>`core/world/map_loader.rs`<br>`modding/script_host/world.rs` | 生成与脚本世界查询；开始、结束事件延迟到生成标记解除后派发，续核订阅时序 |

### core-ctype

#### `core/src/mindustry/ctype/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Content.java` | 已核部分 | `ctype/content.rs`<br>`ctype/content_value.rs` | ID 比较、来源、错误状态 |
| `ContentType.java` | 已补待验 | `ctype/content_type.rs` | 18 项序号和目录已核；新增脚本静态访问 |
| `MappableContent.java` | 已核部分 | `ctype/mappable_content.rs`<br>`content/registry.rs` | 内部名和字符串；模组前缀由注册表及解析器转换 |
| `UnlockableContent.java` | 已补待验 | `ctype/unlockable_content.rs`<br>`graphics/unit_icons.rs` | 已核图标和解锁；补数据库页等元字段及禁改字段诊断 |

### core-editor

#### `core/src/mindustry/editor/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BannedContentDialog.java` | 已补待验 | `ui/dialogs/banned_content_dialog.rs` | 已核过滤、分组及批量范围；新增输入法、提示、双栏触控与滚动条 |
| `DrawOperation.java` | 编译已过 | `editor/draw_operation.rs`<br>`editor/world_operation_target.rs` | 13：地板与覆盖层修改的事件错误向上返回 |
| `EditorRenderer.java` | 已验局部 | `editor/editor_renderer.rs`<br>`editor/editor_sprite_cache.rs` | 11：Triad 石墙、阴影、浅深水和矿脉；续核层序及多格旋转 |
| `EditorSpriteCache.java` | 编译已过 | `editor/editor_renderer.rs`<br>`editor/editor_sprite_cache.rs` | 11：地形复用、60 格分块、旋转和层序、线性阴影及隔帧刷新 |
| `EditorTile.java` | 已补待验 | `editor/editor_tile.rs` | 地板和覆盖层出错即停；新增编辑器加载时直接创建编辑地块 |
| `EditorTool.java` | 编译已过 | `editor/editor_tool.rs` | 13：地板与覆盖层修改的事件错误向上返回 |
| `MapEditor.java` | 已补待验 | `editor/map_editor.rs`<br>`@desktop/editor_maps.rs`<br>`io/save_runtime.rs` | 编辑改动错误返回，四处入口改经完整 SaveIO 读取资源、实体、标记和补丁 |
| `MapEditorDialog.java` | 已补待验 | `ui/dialogs/map_editor_dialog.rs`<br>`editor/map_load_dialog.rs` | 13c 已验 Triad 三列工具栏及 10 项菜单；补试玩读档事件、失败后重开原图与错误框 |
| `MapGenerateDialog.java` | 已补待验 | `ui/dialogs/map_generate_dialog.rs`<br>`maps/filters/filter.rs` | 13 已编译双缓冲和镜像；另接惯性滚动、滑条步进、镜轴圆盘及 7 tick 写回 |
| `MapInfoDialog.java` | 已补待验 | `editor/map_info_dialog.rs`<br>`@desktop/map_info_editor.rs` | 50/1000/50 长度、7 按钮及种子和语言处理已核；新增面板操作和触控 |
| `MapLoadDialog.java` | 已补待验 | `editor/map_load_dialog.rs` | 11 已验 Triad 列表和详情；另接统一预览边框、采样及裁剪 |
| `MapLocalesDialog.java` | 编译已过 | `editor/map_locales_dialog.rs`<br>`editor/map_locales_model.rs` | 13：语言过滤、JDK 显示名、复制导入、补词、图标、提示、滚动及输入法 |
| `MapObjectivesCanvas.java` | 已补待验 | `editor/map_objectives_canvas.rs` | 网格、回滚、双向连接和曲线已核；补手形、模态命中和移动独立确认取消 |
| `MapObjectivesDialog.java` | 已补待验 | `@desktop/map_objectives_editor.rs`<br>`editor/map_objectives_dialog.rs` | 添加列表滚动、移动模式和文本命令按字段立即回传；待验剪贴板、触控和软键盘 |
| `MapProcessorsDialog.java` | 已补待验 | `editor/map_processors_dialog.rs`<br>`editor/map_processors_context.rs` | 已核处理器引用、添加及删除；补滚动和焦点，移动重命名仍有二次弹窗 |
| `MapResizeDialog.java` | 已核部分 | `editor/map_resize_dialog.rs`<br>`@desktop/map_resize_editor.rs` | 50–800、位移跨显示保留、无效输入沿用上次值、相同不调度；移动焦点待核 |
| `MapView.java` | 已补待验 | `editor/editor_gestures.rs`<br>`ui/dialogs/map_editor_dialog/map_view.rs` | 11、13c 已验缩放平移及地形；右键和中键按来源恢复，待实测按住改工具再松开 |
| `OperationStack.java` | 已核部分 | `editor/operation_stack.rs` | 清空、撤销后截断、30 条上限和负索引撤销重做 |
| `SectorGenerateDialog.java` | 已补待验 | `editor/sector_generate_dialog.rs`<br>`@desktop/sector_generate.rs` | 选星和种子、清理复原、二阶段载入及规则重置已核；补滚动及移动选择 |
| `WaveGraph.java` | 编译已过 | `editor/editor_gestures.rs`<br>`editor/wave_graph.rs` | 11：双指缩放、图例横向滚动、地图网格与笔刷预览 |
| `WaveInfoDialog.java` | 已补待验 | `editor/wave_info_dialog.rs` | 读写、分组、筛选、排序、出生点和剪贴板已核；补弹层、图标、滚动与移动 |

#### `core/src/mindustry/editor/data/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AssetView.java` | 已补待验 | `editor/map_assets_dialog.rs` | 6 分类及切换已核；补滑动、双轴滚条、按钮、390/450 列宽、70 底距和提示 |
| `MapAssetsDialog.java` | 已补待验 | `editor/map_assets_dialog.rs`<br>`editor/map_assets_io.rs`<br>`@desktop/map_assets_editor.rs` | 6 分类及切换已核；补滑动、双轴滚条、按钮、390/450 列宽、70 底距和提示 |
| `MapAudioView.java` | 已补待验 | `@desktop/map_asset_audio.rs`<br>`editor/map_assets_dialog.rs` | 音源、互斥和懒加载已核；补名称、提示、0.1 秒滑块和导入后试听状态 |
| `MapBundlesView.java` | 已补待验 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 缓存、校验、行数与换入换出已核；补菜单图标与提示 |
| `MapContentView.java` | 已补待验 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 分类和图标重建已核；补类型切换、同名定位及逐条等宽错误显示 |
| `MapImagesView.java` | 已补待验 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 图片重命名和图标已核；补预览边框、分类提示；待接原生移动名称输入 |
| `MapPatchesView.java` | 已补待验 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 递归计数、替换和回滚已核；补专属导入错误和逐条警告 |

### core-entities

#### `core/src/mindustry/entities/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Damage.java` | 已补待验 | `entities/combat_world.rs`<br>`entities/damage.rs` | 补共用射线吸收、命中后实时筛选和激光原阵营，移除临时代理 |
| `Effect.java` | 已补待验 | `entities/effect.rs`<br>`entities/decals.rs` | 注册次序、地色、冲击尘及脚本 all/get、wrap、at/create；JS 回调构造待接 |
| `EntityCollisions.java` | 已补待验 | `entities/entity_collisions.rs` | 移动、逐段、腿和水碰撞已核；改按原浮点顺序计算上帧框和取整 |
| `EntityGroup.java` | 已补待验 | `modding/script_host/groups.rs`<br>`modding/script_host/groups/entities.rs` | 更新、映射、树和绘制分组；脚本接 10 组及引用、共享游标，增删和重入待核 |
| `EntityIndexer.java` | 已核部分 | `entities/sync_group.rs` | 交换移除末项时按组内对象回写索引，未另建回调类 |
| `Fires.java` | 已补待验 | `entities/fires.rs`<br>`core/logic.rs` | 13 已编译原地块引用；另接液体弹、点燃和灭火的共享地块 |
| `GroupDefs.java` | 已补待验 | `modding/script_host/groups.rs`<br>`modding/script_host/groups/entities.rs` | 更新、映射、树和绘制分组；脚本接 10 组及引用、共享游标，增删和重入待核 |
| `Leg.java` | 整体验收 | `entities/comp/legs_comp.rs`<br>`graphics/unit_renderer/chassis.rs` | 关节和足端向量、组号、移动标志、步态进度逐字段默认；触地换组及机体绘制均消费 |
| `LegDestroyData.java` | 已核部分 | `entities/effect.rs`<br>`content/fx/data.rs` | 腿段数据与 leg_destroy 绘制；触发见 LegsComp |
| `Lightning.java` Δ | 已补待验 | `entities/combat_world/context.rs`<br>`entities/lightning.rs` | 闪电按原所有者和弹种判定；嵌套共享随机源和命中集，默认 damageLightning |
| `Mover.java` | 已核部分 | `entities/mover.rs` | 子弹移动回调取得移动对象、时间和相对位移 |
| `Predict.java` Δ | 已核部分 | `entities/predict.rs`<br>`type_/weapon.rs` | 速度小于 0.01 或跟随瞄准时不计算提前量 |
| `Puddles.java` | 已补待验 | `entities/puddles.rs` | 保留原地块引用，火球联机创建，火焰和液池移除及创建事件 |
| `Sized.java` | 已核部分 | `entities/unit_abilities.rs`<br>`entities/abilities/ability.rs` | 接口按具体对象内联 hit_size；续核各碰撞调用 |
| `TargetPriority.java` | 整体验收 | `entities/target_priority.rs`<br>`world/block.rs`<br>`ai/block_indexer.rs` | 六级 -3 至 2；核各类构造、underBullets 覆写与建筑索引按优先级选敌 |
| `UnitSorts.java` | 已核部分 | `entities/unit_sorts.rs` | 距离、血量、护甲、护盾、聚类排序及含水建筑加权 |
| `Units.java` | 已补待验 | `entities/combat_world/context.rs`<br>`entities/unit_creation.rs` | 07 已编译追踪及脚本查询；新增死亡后按同型最近单位接管 |

#### `core/src/mindustry/entities/abilities/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Ability.java` | 已补待验 | `entities/abilities/ability.rs`<br>`entities/unit_abilities.rs` | 默认值、主生命周期或回调次序已核；新增脚本字段读写 |
| `ArmorPlateAbility.java` | 已补待验 | `entities/abilities/armor_plate_ability.rs`<br>`modding/patch_abilities.rs` | 图标名、UI 缩放和护甲材质缺省后缀；无头服纹理解析待核 |
| `EmptyDataAbility.java` | 整体验收 | `entities/abilities/empty_data_ability.rs`<br>`io/entity_save.rs`<br>`entities/comp/unit_comp.rs` | 空子类无新增行为；读取数量不符时保存 data，按首项占位判断重建并顺序恢复 |
| `EnergyFieldAbility.java` | 已补待验 | `entities/abilities/energy_field_ability.rs`<br>`entities/unit_ability_adapters.rs` | 状态施加及持续伤害路径接实际帧、死亡与破盾事件 |
| `ForceFieldAbility.java` Δ | 编译已过 | `entities/abilities/force_field_ability.rs`<br>`entities/unit_abilities.rs` | 02、12：护盾、反弹、同 ID 弹的引用和回读 |
| `LiquidExplodeAbility.java` | 已核部分 | `entities/abilities/liquid_explode_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 死亡沉积半径最小 1，Simplex 剔除和径向衰减 |
| `LiquidRegenAbility.java` | 已核部分 | `entities/abilities/liquid_regen_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 受损且不飞行、0.6 倍半径吸取指定液体，速度 5、恢复倍率 6 |
| `MoveEffectAbility.java` | 已核部分 | `entities/abilities/move_effect_ability.rs` | 无头跳过、速度平方门槛、间隔或概率、可见性及偏移 |
| `MoveLightningAbility.java` | 已补待验 | `entities/abilities/move_lightning_ability.rs`<br>`entities/unit_ability_adapters.rs` | 地面发电区、逐帧触发、原对象和圆环采样 |
| `RegenAbility.java` | 已核部分 | `entities/abilities/regen_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 最大生命百分比与固定值相加再乘 delta |
| `RepairFieldAbility.java` | 已补待验 | `entities/abilities/repair_field_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 生命周期已核；补整数环绕 |
| `ShieldArcAbility.java` | 编译已过 | `entities/abilities/shield_arc_ability.rs`<br>`entities/unit_ability_adapters.rs`<br>`entities/unit_abilities.rs` | 02、12：护盾、反弹、同 ID 弹的引用和回读 |
| `ShieldRegenFieldAbility.java` | 已核部分 | `entities/abilities/shield_regen_field_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 冷却后同队半径查找、上限、仅有效时特效和随机音调 |
| `SpawnDeathAbility.java` | 编译已过 | `entities/abilities/spawn_death_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 05：按实际对象设置出生朝向 |
| `StatusFieldAbility.java` | 已补待验 | `entities/abilities/status_field_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 状态施加及持续伤害路径接实际帧、死亡与破盾事件 |
| `SuppressionFieldAbility.java` | 已核部分 | `entities/abilities/suppression_field_ability.rs`<br>`entities/unit_ability_adapters.rs` | 非活跃隐藏、maxDelay 周期、旋转偏移压制与粒子曲线 |
| `UnitSpawnAbility.java` | 编译已过 | `graphics/unit_renderer.rs`<br>`entities/abilities/unit_spawn_ability.rs` | 11：队伍未超上限且不在载荷中时绘制产出投影 |

#### `core/src/mindustry/entities/bullet/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ArtilleryBulletType.java` | 已核部分 | `entities/bullet/artillery_bullet_type.rs` | fslope 和 timer0 拖尾 |
| `BasicBulletType.java` | 编译已过 | `entities/bullet/basic_bullet_type.rs` | 10：按父类及各自顺序绘制部件、拖尾和水下层次 |
| `BombBulletType.java` | 已核部分 | `entities/bullet/bomb_bullet_type.rs` | 缩放与溅射参数 |
| `BulletType.java` Δ | 已补待验 | `entities/bullet/bullet_type.rs`<br>`entities/combat_world/context.rs` | 追踪、溅射、命中与延迟碎片已核；补网络创建、纹理和子弹不继承父弹 data |
| `ContinuousBulletType.java` | 已核部分 | `entities/bullet/continuous_bullet_type.rs` | 间隔、时间倍率和伤害还原 |
| `ContinuousFlameBulletType.java` | 已核部分 | `entities/bullet/continuous_flame_bullet_type.rs` | 核对自定义绘制，不套用普通弹头绘制 |
| `ContinuousLaserBulletType.java` | 已核部分 | `entities/bullet/continuous_laser_bullet_type.rs` | 核对自定义绘制，不套用普通弹头绘制 |
| `EmpBulletType.java` | 已补待验 | `entities/bullet/emp_bullet_type.rs`<br>`entities/combat_world/context.rs`<br>`ai/block_indexer.rs` | 状态施加及持续伤害路径接实际帧、死亡与破盾事件 |
| `EmptyBulletType.java` | 整体验收 | `entities/bullet/empty_bullet_type.rs`<br>`content/blocks.rs`<br>`modding/patch_bullets.rs` | 六项覆写：不可命中、关闭地空及地块碰撞、速度 0、不继承速度；碎片及间隔弹、补丁构造均引用 |
| `ExplosionBulletType.java` | 已核部分 | `entities/bullet/explosion_bullet_type.rs` | 生成即消失和区域自毁 |
| `FireBulletType.java` | 编译已过 | `entities/bullet/fire_bullet_type.rs` | 13：保留原地块引用、联机创建火球及火焰事件 |
| `FlakBulletType.java` | 已核部分 | `entities/bullet/flak_bullet_type.rs` | 近炸引信回调 |
| `InterceptorBulletType.java` | 已补待验 | `entities/bullet/interceptor_bullet_type.rs` | 扫掠和拦截已核；单槽 data 接拦截目标 |
| `LaserBoltBulletType.java` | 编译已过 | `entities/bullet/laser_bolt_bullet_type.rs` | 10：按父类及各自顺序绘制部件、拖尾和水下层次 |
| `LaserBulletType.java` | 已核部分 | `entities/bullet/laser_bullet_type.rs` | 核对自定义绘制，不套用普通弹头绘制 |
| `LightningBulletType.java` | 已核部分 | `entities/bullet/lightning_bullet_type.rs` | 射程、随机长度和伤害 |
| `LiquidBulletType.java` | 已补待验 | `entities/bullet/liquid_bullet_type.rs` | 13 已编译原地块引用；另接液体弹、点燃和灭火的共享地块 |
| `MassDriverBolt.java` | 已补待验 | `entities/bullet/mass_driver_bolt.rs`<br>`entities/combat_world/mass_driver.rs` | 投射、收货及掉落已核；补共享货单数据槽 |
| `MissileBulletType.java` | 已核部分 | `entities/bullet/missile_bullet_type.rs` | 初始参数和追踪 |
| `MultiBulletType.java` | 已补待验 | `entities/bullet/multi_bullet_type.rs` | 次数、最后返回和 DPS 已核；多发间共享质量驱动器货单 |
| `PointBulletType.java` | 已补待验 | `entities/bullet/point_bullet_type.rs` | 命中、吸血、电磁弹与贴附按真实单位或建筑引用回调 |
| `PointLaserBulletType.java` | 已补待验 | `entities/bullet/point_laser_bullet_type.rs` | 碰撞后实时查目标，吸血束按 targetable，脚本及载入时恢复材质和部件 |
| `RailBulletType.java` | 已核部分 | `entities/bullet/rail_bullet_type.rs` | 穿透投影和特效 |
| `SapBulletType.java` | 已补待验 | `entities/bullet/sap_bullet_type.rs` | 吸血束按 targetable 判断，单槽 data 保存目标实时引用 |
| `ShrapnelBulletType.java` | 已核部分 | `entities/bullet/shrapnel_bullet_type.rs` | 核对自定义绘制，不套用普通弹头绘制 |
| `SpaceLiquidBulletType.java` | 已补待验 | `entities/bullet/space_liquid_bullet_type.rs` | 10 已编译绘制层次；单槽 data 接太空液体 |

#### `core/src/mindustry/entities/comp/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockUnitComp.java` | 已核部分 | `entities/comp/block_unit_comp.rs`<br>`world/blocks/defense/turrets/runtime.rs` | 代理绑定及贴图、尺寸、队伍、弹药、生命和死亡转发 |
| `BuilderComp.java` | 已补待验 | `entities/comp/builder_comp.rs`<br>`@desktop/native_builder_plan.rs` | 13 已编译施工距离、音效和事件；另改实际核心组及星球判断 |
| `BuildingComp.java` | 已补待验 | `world/building.rs`<br>`world/retained_objects.rs` | 多格寻址和禁用引用已核；补电网断连、地块身份及无版本号同步写入 |
| `BuildingTetherComp.java` | 已核部分 | `entities/comp/building_tether_comp.rs`<br>`entities/unit_world.rs` | 逐帧检查建筑引用、死亡和队伍，失效发送单位消失请求 |
| `BulletComp.java` | 已补待验 | `entities/comp/bullet_comp.rs`<br>`entities/combat_world.rs` | 子弹目标、地块与黏附引用已核；补单一 data 槽及入池重置，任意脚本对象未接 |
| `ChildComp.java` | 已核部分 | `entities/comp/child_comp.rs`<br>`entities/effect.rs` | 特效创建时记相对位移及转角，逐帧跟随父对象平移或旋转 |
| `CrawlComp.java` | 已核部分 | `entities/comp/crawl_comp.rs`<br>`entities/unit_world.rs` | 逐格碾压敌方建筑、深水占比 0.75、固体减速与节段转角、扬尘 |
| `DamageComp.java` | 已核部分 | `entities/comp/damage_comp.rs`<br>`entities/comp/bullet_comp.rs`<br>`entities/combat_world.rs` | 单字段已合入 Bullet：初值 0 和空引用，发射时写入、回池复位 |
| `DecalComp.java` | 已核部分 | `entities/comp/decal_comp.rs`<br>`entities/decals.rs` | 混色、末 2% 淡出、裁剪 2 倍图宽、池化和不序列化；30 张焦痕已接图集 |
| `DrawComp.java` | 已核部分 | `entities/draw_group.rs`<br>`@desktop/native_draw_group.rs` | 按绘制组分派 draw 与 clipSize；续核原版缺省裁剪范围 |
| `EffectStateComp.java` | 已核部分 | `entities/effect/effect_state.rs`<br>`@desktop/native_draw_group.rs` | 绘制回写寿命、clip 和复用重置 |
| `ElevationMoveComp.java` | 已核部分 | `entities/comp/vel_comp.rs` | 通过 VelComp 按飞行状态切换普通实体碰撞 |
| `EntityComp.java` | 编译已过 | `entities/unit_creation.rs`<br>`entities/unit_ref.rs` | 13：玩家控制器保留原玩家对象；换控重置插值，编号仅用于传输 |
| `FireComp.java` | 已补待验 | `entities/comp/fire_comp.rs`<br>`io/world_entity_sync.rs`<br>`io/world_entity_save.rs` | 状态施加及持续伤害路径接实际帧、死亡与破盾事件 |
| `HealthComp.java` | 已核部分 | `entities/comp/health_comp.rs`<br>`entities/unit_world.rs` | 有效性、受击 9 tick 衰减、持续伤害阈值、回血上限、死亡事件 |
| `HitboxComp.java` | 已补待验 | `entities/comp/hitbox_comp.rs`<br>`entities/comp/unit_comp.rs` | 添加、碰撞尺寸及位移已核；另补读档后刷新 |
| `ItemsComp.java` | 已核部分 | `entities/comp/unit_comp.rs`<br>`entities/unit_world.rs` | 同类叠加、不同类替换、按容量钳制和逐帧 0.05 携物插值 |
| `LaunchCoreComp.java` | 已补待验 | `entities/comp/launch_core_comp.rs`<br>`@desktop/native_draw_group.rs` | 类 11 不序列化；补分组、父对象、烟雾、图标和阴影；原版未见主动创建 |
| `LegsComp.java` | 编译已过 | `entities/comp/legs_comp.rs`<br>`entities/unit_world.rs` | 11：死亡三次动态爆炸、腿段及延长段碎片 |
| `MechComp.java` | 已补待验 | `io/entity_sync.rs`<br>`entities/comp/mech_comp.rs` | 已核可见性与脚步绘制；另补迷雾、地色、脚步及履带视觉随机 |
| `MinerComp.java` | 已补待验 | `entities/comp/miner_comp.rs`<br>`entities/unit_world.rs` | 13 已编译循环声；另接地面及墙矿查询 |
| `OwnerComp.java` | 已核部分 | `entities/comp/owner_comp.rs`<br>`entities/comp/bullet_comp.rs`<br>`entities/combat_world.rs` | 单字段已合入 Bullet：初值 0 和空引用，发射时写入、回池复位 |
| `PayloadComp.java` | 已补待验 | `entities/comp/payload_comp.rs`<br>`entities/application_tasks.rs` | 销毁、失败投放、未入组对象同步派发及同一对象只扣一次 |
| `PhysicsComp.java` | 已核部分 | `entities/comp/physics_comp.rs`<br>`world/blocks/defense/turrets/tractor_beam_turret.rs` | 质量为命中尺寸平方乘 π，牵引炮远端冲量同步更新速度和位移 |
| `PlayerComp.java` | 已补待验 | `entities/comp/player_comp.rs`<br>`io/player_serialization.rs`<br>`entities/player_world.rs` | 11 已编译交互；补保留连接、私信、本机回显和换控前清选择 |
| `PosComp.java` | 已补待验 | `entities/comp/pos_comp.rs`<br>`io/entity_sync.rs` | 02 编译本地同步；另接单位坐标位移、地块、建筑、地面及固体查询，续核其余宿主 |
| `PosTeamDef.java` | 已核部分 | `ai/types/logic_ai.rs` | 原版为空目标定义，逻辑坐标目标用 WeaponTargetRef::Position |
| `PowerGraphUpdaterComp.java` | 已补待验 | `core/logic.rs`<br>`world/blocks/power/runtime.rs` | 独立更新者实体、组成员和顺序，载荷及放置、编辑器、合并拆分、重建和清场 |
| `PuddleComp.java` | 已补待验 | `entities/comp/puddle_comp.rs`<br>`io/world_entity_sync.rs`<br>`io/world_entity_save.rs` | 中心保留原地块，周围取当前世界；扣液、扩散及移除按实际对象 |
| `RotComp.java` | 编译已过 | `io/entity_sync.rs`<br>`entities/comp/rot_comp.rs` | 02：本地单位消费同步值但保持本地位姿，插值两端归当前值 |
| `SegmentComp.java` | 编译已过 | `input/command_selection_queries.rs`<br>`entities/comp/segment_comp.rs` | 12、13：非头节选取、节段持有、速度更新顺序及邻居引用 |
| `ShieldComp.java` | 已补待验 | `entities/comp/shield_comp.rs`<br>`entities/unit_combat_access.rs` | 先盾后血和破盾边界已核；状态伤害接实际帧、死亡 RPC 与破盾特效 |
| `ShielderComp.java` | 已核部分 | `entities/comp/bullet_comp.rs`<br>`entities/bullet/defense_adapter.rs` | 空接口的实际吸收行为在子弹与防御适配层 |
| `StatusComp.java` | 已补待验 | `entities/comp/status_comp.rs`<br>`entities/unit_world.rs` | 实时伤害、反应、死亡 RPC、破盾、解锁、回调重入及撤销首个匹配项 |
| `SyncComp.java` | 编译已过 | `entities/unit_world.rs`<br>`entities/world_labels.rs` | 11：客户端移除单位登记 removed |
| `TankComp.java` | 已补待验 | `entities/comp/tank_comp.rs`<br>`entities/comp/unit_comp.rs` | 已核可见性与脚步绘制；另补迷雾、地色、脚步及履带视觉随机 |
| `TargetDummyComp.java` | 已核部分 | `entities/comp/target_dummy_comp.rs`<br>`entities/unit_combat_access.rs` | 允许着陆，排除空地载荷，伤害转发假人命中 |
| `TeamComp.java` | 编译已过 | `entities/comp/team_comp.rs` | 13：大单位的迷雾判定和按当前视野显示 |
| `TimedComp.java` | 已补待验 | `entities/comp/timed_comp.rs`<br>`entities/effect.rs` | 统一弹体时间、灯光分派及移除和吸收对象 |
| `TimedKillComp.java` | 已核部分 | `entities/unit_world.rs` | 单位更新末端限时钳制和 kill_ref；续核 fin |
| `TimerComp.java` | 已核部分 | `entities/comp/timer_comp.rs`<br>`world/building.rs` | Building 与 Bullet 共用间隔触发，遇无穷时间不触发，时间回拨重置 |
| `UnderwaterMoveComp.java` | 已补待验 | `entities/comp/underwater_move_comp.rs` | 补可选水下层、目标过滤及地面混色绘制；原版无内置对应实体，待自定义绑定 |
| `UnitComp.java` | 已补待验 | `entities/comp/unit_comp.rs`<br>`entities/unit_world.rs` | 销毁、失败投放、未入组对象同步派发及同一对象只扣一次 |
| `UnitTetherComp.java` | 已补待验 | `entities/comp/unit_tether_comp.rs`<br>`entities/unit_world.rs` | 读档和同步后按分组查原单位，死亡、移除或换队时移除；无内置类，不扩协议 |
| `VelComp.java` | 已补待验 | `entities/comp/vel_comp.rs`<br>`entities/unit_world.rs` | 12、13 编译节段及速度顺序；补移动、通行及保留 NaN 的速度衰减 |
| `WaterCrawlComp.java` | 已补待验 | `entities/comp/unit_comp.rs`<br>`entities/comp/vel_comp.rs` | 水域碰撞、速度及液面读取按 floorWorld 与 floorOn 区分，待验地形边界 |
| `WaterMoveComp.java` | 已补待验 | `entities/comp/water_move_comp.rs`<br>`graphics/unit_renderer.rs` | 水域碰撞、速度及液面读取按 floorWorld 与 floorOn 区分，待验地形边界 |
| `WeaponsComp.java` | 已补待验 | `entities/comp/unit_comp.rs`<br>`entities/unit_world.rs` | 挂架保留原引用、延迟射击与回调重入，按实际挂架恢复炮管和同步槽 |
| `WorldLabelComp.java` | 编译已过 | `entities/comp/world_label_comp.rs`<br>`io/world_entity_sync.rs`<br>`io/world_entity_save.rs` | 05、12：同 ID 对象快照，定向标签沿用原连接 |

#### `core/src/mindustry/entities/effect/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ExplosionEffect.java` | 已核部分 | `entities/effect/explosion_effect.rs`<br>`content/unit_types/effects.rs` | 冲击圈、烟和火星参数，按 ID 与 ID+1 取向量，火星光随剩余寿命缩放 |
| `MultiEffect.java` | 已补待验 | `entities/effect.rs` | 已核多重、嵌套、旋转及顺序；补加载时两端按父子次序注册效果 ID |
| `NoiseEffect.java` | 已核部分 | `entities/effect/noise_effect.rs`<br>`graphics/env_renderers.rs` | 噪声滚动、分层倍率和视口 |
| `ParticleEffect.java` | 已核部分 | `entities/effect/particle_effect.rs` | 随机长度、镜像、宽高延时插值与光照 |
| `RadialEffect.java` | 已补待验 | `entities/effect.rs` | 已核多重、嵌套、旋转及顺序；补加载时两端按父子次序注册效果 ID |
| `SeqEffect.java` | 已补待验 | `entities/effect/seq_effect.rs` | 已核多重、嵌套、旋转及顺序；补加载时两端按父子次序注册效果 ID |
| `SoundEffect.java` | 已补待验 | `entities/effect.rs`<br>`modding/patch_fields.rs` | 仅显式初始化时继承子特效延迟，创建不隐式初始化 |
| `TriangleEffect.java` | 已核部分 | `entities/effect/triangle_effect.rs` | 尺寸插值、旋转与偏移，色值使用主插值、灯光使用色彩插值 |
| `WaveEffect.java` | 已核部分 | `entities/effect/wave_effect.rs`<br>`content/unit_types.rs` | 半径、多边形旋转和光照 |
| `WrapEffect.java` | 已补待验 | `entities/effect.rs` | 已核多重、嵌套、旋转及顺序；补加载时两端按父子次序注册效果 ID |

#### `core/src/mindustry/entities/part/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `DrawPart.java` | 编译已过 | `modding/patch_draw.rs`<br>`entities/part/draw_part.rs` | 12、15：绘制补丁、镜像父子偏移、运动旋转轴、角度查表及热光 |
| `EffectSpawnerPart.java` | 编译已过 | `modding/patch_draw.rs`<br>`entities/part/effect_spawner_part.rs` | 12、15：绘制补丁、镜像父子偏移、运动旋转轴、角度查表及热光 |
| `FlarePart.java` | 编译已过 | `modding/patch_draw.rs`<br>`entities/part/flare_part.rs` | 12、15：绘制补丁、镜像父子偏移、运动旋转轴、角度查表及热光 |
| `HaloPart.java` | 编译已过 | `modding/patch_draw.rs`<br>`entities/part/halo_part.rs` | 12、15：绘制补丁、镜像父子偏移、运动旋转轴、角度查表及热光 |
| `HoverPart.java` | 编译已过 | `modding/patch_draw.rs`<br>`entities/part/hover_part.rs` | 12、15：绘制补丁、镜像父子偏移、运动旋转轴、角度查表及热光 |
| `RegionPart.java` | 编译已过 | `modding/patch_draw.rs`<br>`entities/part/region_part.rs` | 12、15：绘制补丁、镜像父子偏移、运动旋转轴、角度查表及热光 |
| `ShapePart.java` | 编译已过 | `modding/patch_draw.rs`<br>`entities/part/shape_part.rs` | 12、15：绘制补丁、镜像父子偏移、运动旋转轴、角度查表及热光 |

#### `core/src/mindustry/entities/pattern/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ShootAlternate.java` | 编译已过 | `entities/pattern/shoot_alternate.rs` | 12、13：解析、翻转及整数环绕 |
| `ShootBarrel.java` | 编译已过 | `entities/pattern/shoot_barrel.rs` | 12、13：解析和残缺三元组处理 |
| `ShootHelix.java` | 编译已过 | `entities/pattern/shoot_helix.rs` | 12、13：解析和自定义 offset 构造 |
| `ShootMulti.java` | 编译已过 | `entities/pattern/shoot_multi.rs` | 12：8 种射击模式的解析、嵌套及默认值，已核回调顺序 |
| `ShootPattern.java` | 已补待验 | `entities/pattern/shoot_pattern.rs` | 默认值、主生命周期或回调次序已核；新增脚本字段读写 |
| `ShootSine.java` | 编译已过 | `entities/pattern/shoot_sine.rs` | 12：8 种射击模式的解析、嵌套及默认值，已核回调顺序 |
| `ShootSpread.java` | 编译已过 | `entities/pattern/shoot_spread.rs` | 12：8 种射击模式的解析、嵌套及默认值，已核回调顺序 |
| `ShootSummon.java` | 编译已过 | `entities/pattern/shoot_summon.rs` | 12：8 种射击模式的解析、嵌套及默认值，已核回调顺序 |

#### `core/src/mindustry/entities/units/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AIController.java` | 编译已过 | `entities/units/ai_controller.rs`<br>`io/entity_sync.rs` | 13：首次实际取目标、未注册场不移动，波次载入强制注册 |
| `BuildPlan.java` | 已补待验 | `entities/units/build_plan.rs` | 已核旋转、命中和完成；改共享点配置与处理器链接变换，翻转整数环绕 |
| `StatusEntry.java` | 已补待验 | `entities/units/status_entry.rs` | 初值已核；改同一对象和 5000 容量后进先出复用，区分普通计时重置与动态项 |
| `UnitController.java` | 编译已过 | `entities/units/unit_controller.rs` | 13：玩家控制器保留原玩家对象；换控重置插值，编号仅用于传输 |
| `WeaponMount.java` | 已补待验 | `entities/units/weapon_mount.rs` | 挂架保留原引用、延迟射击与回调重入，按实际挂架恢复炮管和同步槽 |

### core-game

#### `core/src/mindustry/game/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AttackIndicators.java` | 已补待验 | `game/attack_indicators.rs`<br>`@desktop/native_minimap.rs`<br>`graphics/minimap_renderer.rs` | 伤害重置、900 tick、末槽交换删除；按未暂停 delta 计时并供小地图绘制 |
| `CampaignRules.java` | 已核部分 | `game/campaign_rules.rs`<br>`core/campaign_runtime.rs` | 九项持久字段、迷雾和暂停、目标计时、队伍 RTS 切换和非玩家重设、难度倍率 |
| `CampaignStats.java` | 编译已过 | `game/stats_json.rs`<br>`game/campaign_stats.rs` | 13 编译空值序列化；七表四标量、建拆和死亡统计、星区进出与父星球持久化已核 |
| `Difficulty.java` | 整体验收 | `game/difficulty.rs`<br>`ui/dialogs/campaign_rules_dialog.rs`<br>`game/campaign_rules.rs` | 五档顺序与三倍率、百分比正反色、无修饰词和末换行；战役面板、规则与刷兵均消费 |
| `EventType.java` | 已补待验 | `game/event_type.rs`<br>`core/simulation_events.rs` | 13c、15d 已验专服脚本及聊天；另补桌面事件、存档及 JNI 玩家，续核加载时序 |
| `FogControl.java` | 编译已过 | `game/fog_control.rs` | 10：半径和炮击取整；另核无头服不写本地可见标记，续核同步与异步时序 |
| `GameStats.java` | 编译已过 | `game/stats_json.rs`<br>`game/game_stats.rs` | 13：省略全零或空表，保留非空表中的零值项 |
| `Gamemode.java` | 已补待验 | `game/gamemode.rs` | 五项顺序、隐藏、出生点及队数约束；攻击模式改实际队伍而不是临时规则 |
| `MapMarkers.java` | 已补待验 | `game/map_markers.rs`<br>`game/objective_markers.rs`<br>`@desktop/native_draw_group.rs` | 原建筑、图标与 UV，JSON 省略默认及临时值、旧标记、RPC 创建和绑定 |
| `MapObjectives.java` | 已补待验 | `game/map_objectives.rs`<br>`game/map_objectives_json.rs`<br>`game/objective_markers.rs` | 14 已编译子目标递归、命令筛选和任务文本；另补标记引用、UV 及默认字段省略 |
| `Objectives.java` | 已补待验 | `game/objectives.rs` | 模组阵营条目共享、默认成本、字符串目标、存档名、解锁和研究 |
| `Rules.java` | 已补待验 | `game/rules.rs`<br>`game/rules_json.rs`<br>`modding/script_host/rules.rs` | 13 编译字段读写；15d 已验脚本读取 waveSpacing=240，另补规则标量，待全字段 |
| `Saves.java` | 已补待验 | `game/saves.rs`<br>`@desktop/capture_save.rs` | 补元数据重读、双阶段换槽、计划迁移日志、扇区重绑定和失败报告；续验备份恢复 |
| `Schematic.java` | 已补待验 | `game/schematic.rs` | 12 已编译真实核心；另补字典标签 5 和 23、解锁及工坊订阅读写 |
| `Schematics.java` | 已补待验 | `game/schematics.rs`<br>`game/schematics_generation.rs` | 配置先解再滤废弃和空气块；类型 9 从当前内容查研究节点，含数组、空节点和非法内容错误 |
| `SectorInfo.java` | 编译已过 | `content/runtime_context.rs`<br>`game/sector_info.rs` | 12：按发射台索引判定出口，另核储量、光照、60 采样及进出口缓存 |
| `SpawnGroup.java` | 已补待验 | `game/spawn_group.rs`<br>`ai/unit_wave_spawn_host.rs` | 状态施加及持续伤害路径接实际帧、死亡与破盾事件 |
| `Team.java` | 已补待验 | `game/team.rs`<br>`modding/script_host/game_objects.rs` | 六基础队、第 6 号免上限、7–255 号种子 8 配色、低八位和调色板；AI 与玩家数消费已核 |
| `Teams.java` | 已补待验 | `game/teams.rs`<br>`core/logic.rs`<br>`logic/unit_control.rs` | 保留真实玩家句柄用于预览、雾区及逻辑；越界重建分类槽，每帧清空后直读 |
| `Universe.java` | 已核部分 | `game/universe.rs`<br>`core/campaign_runtime.rs` | 公转、时钟、载入方案、照明、进出口、离线生产及入侵 |
| `Waves.java` | 编译已过 | `game/waves.rs` | 03：模组批量录入；另核默认编组和过程式波次 |

### core-graphics

#### `core/src/mindustry/graphics/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockRenderer.java` | 已补待验 | `graphics/block_renderer.rs`<br>`graphics/block_renderer/index.rs`<br>`graphics/block_renderer/passes.rs` | 四叉树、阴影、分块缓存和独立光树；另补 GPU 恢复时阴影暗区失效，续核换覆盖层 |
| `BuildingCacheLayer.java` | 已补待验 | `graphics/building_cache_layer.rs`<br>`graphics/block_renderer/passes.rs` | Under 和 Normal 层、30×30 分块及每三块一组；补按改图和首次发现失效 |
| `CacheLayer.java` | 已核部分 | `graphics/cache_layer.rs`<br>`@desktop/surface_gpu.rs`<br>`@desktop/main.rs` | 9 层顺序、固定 7 插入及重排逻辑；实际绘制仍用固定 ID，动态层和自定义着色器待接 |
| `CubemapMesh.java` | 已补待验 | `graphics/cubemap_mesh.rs`<br>`@desktop/planet_gpu.rs` | 新增脚本动态切换天空盒，真实 GL 六面上传、滤波、环绕与释放，待实机 |
| `DebugCollisionRenderer.java` | 已核部分 | `graphics/debug_collision_renderer.rs`<br>`input/desktop_input.rs`<br>`@desktop/main.rs` | 调试快捷键切换 drawhitboxes；单位与弹体碰撞框、实心边界、地面格框及红半径进入世界绘制 |
| `Drawf.java` | 已补待验 | `graphics/drawf.rs`<br>`graphics/floor_renderer.rs`<br>`@desktop/main.rs` | 热图、光照及液体已核；另补施工与激光透明度、虚线、轮廓和文字着色 |
| `EnvRenderers.java` | 已核部分 | `graphics/env_renderers.rs`<br>`@desktop/env_renderers_gpu.rs`<br>`@desktop/main.rs` | 按环境绘制水下色调、焦散、50 条光束与粒子，以及炽热四层噪声、跟随雾层的深度 |
| `FloorRenderer.java` Δ | 已补待验 | `graphics/floor_renderer.rs`<br>`@desktop/renderer.rs` | 30×30 分块、半格扩展、16 位坐标与 UV、墙及异页错误材质，空液层保留水下绘制 |
| `FogRenderer.java` | 已补待验 | `@desktop/native_network.rs`<br>`graphics/fog_renderer.rs` | 补地块身份、雾区偏移和 GPU 恢复；同队本地读档和战役切区未刷新旧探索 |
| `IntelGpuCheck.java` | 已补待验 | `@desktop/intel_gpu_check.rs`<br>`@desktop/startup_launcher.rs`<br>`@desktop/main.rs` | 上次 Intel 标记和 GL 档位读写，Intel 2.1/2.0 路径待平台验证 |
| `InverseKinematics.java` | 已核部分 | `graphics/inverse_kinematics.rs`<br>`entities/comp/legs_comp.rs` | 两种求解入口、侧向 ±1° 引导、投影和长度钳位、严格有效界限，腿部更新调用 |
| `Layer.java` | 整体验收 | `graphics/layer.rs`<br>`ui/logic/statement_editor.rs`<br>`modding/script_host/renderer.rs` | 35 项名称、顺序与浮点值；稳定层序、逻辑选择器和脚本表逐项一致 |
| `LightRenderer.java` | 已核部分 | `graphics/light_renderer.rs`<br>`@desktop/light_gpu.rs`<br>`@desktop/main.rs` | 规则、环境透明度与开关控制；线身与双端、区域后绘制圆光，四分之一尺寸缓冲、相加与最大值混合、环境合成 |
| `LoadRenderer.java` | 已补待验 | `graphics/load_renderer.rs`<br>`@desktop/startup_launcher.rs`<br>`@desktop/load_renderer_gpu.rs` | 启动阶段、模组名及进度、字体和模板缓冲已核；补 GLES 300 es 和失效资源处理 |
| `Lod.java` | 整体验收 | `graphics/lod.rs`<br>`@desktop/main.rs`<br>`@desktop/map_screenshot.rs` | 15d：禁用重置、1.4/0.8 阈值、0.2 渐变和 1/255 开关；像素截断前更新，截图不重算 |
| `MenuRenderer.java` | 已核部分 | `graphics/menu_renderer.rs`<br>`@desktop/main.rs` | 桌面与移动地形尺寸、六矿九机、阴影翻转和地板墙缓存；主循环接地形、飞机阴影、机体、0.3 黑色遮罩 |
| `MinimapRenderer.java` | 已补待验 | `graphics/minimap_renderer.rs`<br>`@desktop/native_minimap.rs`<br>`@desktop/minimap_gpu.rs` | 13 已编译标记及文字；另补瓦片身份与发现刷新。仅全图非移动端显示视口框 |
| `MultiPacker.java` | 已补待验 | `graphics/multi_packer.rs`<br>`graphics/unit_icons.rs`<br>`@desktop/mod_atlas.rs` | 四页统计、轮廓及残骸，另接 JNI 增加和读取图块；返回裁图副本，非完整可写视图 |
| `NvGpuInfo.java` | 已核部分 | `@desktop/nv_gpu_info.rs`<br>`@desktop/renderer.rs` | 缓存 NVX 扩展、总量与可用显存查询枚举；启动按 KB×1000 输出总量 |
| `OverlayRenderer.java` | 已补待验 | `graphics/overlay_renderer.rs`<br>`@desktop/native_overlay.rs`<br>`graphics/building_selection.rs` | 镜头外阵营标记、迷雾和设置开关；修正死亡时选框 |
| `Pal.java` | 已核部分 | `graphics/pal.rs` | 115 个常量逐通道对齐原版 f32，含 slate、shield 透明度、suppress 倍率与别名；绘制和界面实际引用 |
| `ParticleRenderer.java` | 已补待验 | `graphics/particle_renderer.rs`<br>`@desktop/particle_gpu.rs` | 实验点精灵容量、拖曳寿命、优先最新、异步与暂停；原版未见直接调用 |
| `Pixelator.java` | 已核部分 | `graphics/pixelator.rs`<br>`@desktop/pixelator_gpu.rs` | 缩放、截断、半像素偏移和结束层回写 |
| `Shaders.java` | 已补待验 | `@desktop/construct_gpu.rs`<br>`@desktop/env_renderers_gpu.rs` | 雾、光、像素及行星已核；另补真实构造及护甲着色器、矩阵和颜色，原版冲击波未启用 |
| `Trail.java` | 已核部分 | `graphics/trail.rs`<br>`entities/comp/water_move_comp.rs`<br>`content/fx.rs` | 复制字段、按 delta 插删与宽度插值、微宽跳过、四边形及末端盖；水上单位、子弹、trailFade 衰减绘制 |
| `Voronoi.java` | 已核部分 | `graphics/voronoi.rs` | 稳定 Y/X 排序、PQ/EL 桶及事件平局、精度、边界和格号，核心保护边界实际调用 |

#### `core/src/mindustry/graphics/g3d/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `GenericMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |
| `HexMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |
| `HexMesher.java` | 已补待验 | `graphics/g3d/mesh_builder.rs`<br>`@desktop/planet_gpu.rs` | 采样、发光、短索引、法线及颜色打包，逐面递归球体细分 |
| `HexSkyMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |
| `MatMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |
| `MeshBuilder.java` | 已补待验 | `graphics/g3d/mesh_builder.rs`<br>`@desktop/planet_gpu.rs` | 采样、发光、短索引、法线及颜色打包，逐面递归球体细分 |
| `MultiMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |
| `NoiseMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |
| `PlanetGrid.java` | 编译已过 | `graphics/g3d/planet_grid.rs` | 14：Ptile 坐标并补核邻接和缓存 |
| `PlanetMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |
| `PlanetParams.java` | 已补待验 | `@desktop/background_gpu.rs`<br>`graphics/g3d/planet_params.rs` | 核对视角及行星参数，新接世界背景 |
| `PlanetRenderer.java` | 已补待验 | `@desktop/planet_gpu.rs`<br>`graphics/g3d/planet_renderer.rs` | 离屏、事件、泛光、近裁面、逆投影拾取、视锥和图标顶点 |
| `ShaderSphereMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |
| `SunMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |

### core-input

#### `core/src/mindustry/input/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Binding.java` | 已补待验 | `input/binding.rs` | 动态绑定表、模组重新绑定、轴与滚轮、脚本和设置持久化；待核布局键名和设备 |
| `DesktopInput.java` | 已补待验 | `input/desktop_input.rs`<br>`input/payload_input.rs` | 11 已验 Duo 和联机建拆；另改按帧计划树、旋转、队列、删除和死亡接管 |
| `InputHandler.java` Δ | 已补待验 | `input/input_handler.rs`<br>`input/remote_control.rs`<br>`input/payload_input.rs` | 11、15d 已验本地或联机建拆；另核五类路径替换，补玩家句柄、桥接、蓝图变换与计划树 |
| `MobileInput.java` | 已补待验 | `input/mobile_input.rs`<br>`input/mobile_input/host.rs`<br>`@desktop/native_mobile_input.rs` | 15d Windows 移动模式已验双指缩放和点击暂停；另补触摸取消、小地图双击、安全区和输入法，待设备 |
| `PlaceMode.java` | 整体验收 | `input/place_mode.rs`<br>`input/desktop_input.rs`<br>`input/mobile_input/plans.rs` | 5 项顺序和 none 缺省；桌面放拆、移动端蓝图及重建选择、绘制与复位一致 |
| `Placement.java` | 已补待验 | `input/placement.rs`<br>`input/placement_hooks.rs`<br>`input/placement_chain.rs` | 全文件静核路径、链、桥接、A* 及矩形归一化；补默认桥重载、避让谓词和三类运输钩子 |

### core-io

#### `core/src/mindustry/io/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `JsonIO.java` | 已补待验 | `io/json_io.rs`<br>`game/rules_json.rs`<br>`game/json_fields.rs` | 规则按字段、Arc 非有限值、旧名称迁移；补标记及目标原型省略 |
| `MapIO.java` | 已补待验 | `io/map_io.rs`<br>`editor/map_editor.rs` | 预览共用建筑基类及旧版字段，保留覆盖层语义；部分非旧版子类字段仅跳过，不创建实体 |
| `SaveFileReader.java` | 已核部分 | `io/save_file_reader.rs` | 迁移表与 StringMap 读取 |
| `SaveIO.java` | 已补待验 | `io/save_io.rs`<br>`io/save_runtime.rs` | 11 已验双向存档，13 已验保存重载；另接真实世界流式安装、事件和备份 |
| `SaveMeta.java` | 编译已过 | `io/save_runtime_meta.rs`<br>`io/save_meta.rs` | 12：按原版浮点写时间、波次和视角 |
| `SaveOptions.java` | 整体验收 | `io/save_options.rs`<br>`io/save_runtime.rs`<br>`io/save_runtime_meta.rs` | 默认不嵌资源、无额外标签；地图、导出、专服入参分别传资源区及标签副本 |
| `SavePreviewLoader.java` | 已核部分 | `@desktop/minimap_gpu.rs` | 预览载入及 GPU 资源入口 |
| `SaveReadState.java` | 已核部分 | `io/save_runtime_meta.rs`<br>`io/save_runtime.rs` | 版本规则推迟解析，建筑按读取顺序传入实体阶段；预览独立 |
| `SaveVersion.java` Δ | 已补待验 | `io/save_version.rs`<br>`io/save_runtime.rs`<br>`io/map_io.rs` | 11 已验双向存档；另补分区直写、实时地块双遍历、实体和预览共用读图流程 |
| `TypeIO.java` Δ | 已补待验 | `io/type_io.rs`<br>`io/entity_sync.rs` | 11 已验建拆；补引用、字典、内嵌对象和蓝图类型 9 查实时内容的研究节点 |

#### `core/src/mindustry/io/versions/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `LegacyIO.java` | 编译已过 | `game/spawn_group.rs`<br>`ui/dialogs/join_dialog.rs` | 03、13：旧单位映射与旧服务器列表迁移 |
| `LegacyRegionSaveVersion.java` | 已核部分 | `io/save_io.rs`<br>`io/save_runtime.rs` | v1–6 仅元数据、内容、地图、实体，v7 起自定义区 |
| `LegacySaveVersion.java` Δ | 编译已过 | `io/save_version.rs`<br>`io/map_io.rs` | 01、12：尺寸限制、旧地图连续块、代理格与读写顺序 |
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
| `ShortChunkSaveVersion.java` Δ | 编译已过 | `io/save_version.rs`<br>`io/map_io.rs` | 01、12：尺寸限制、旧地图连续块、代理格与读写顺序 |

### core-logic

#### `core/src/mindustry/logic/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ConditionOp.java` | 已核部分 | `logic/condition_op.rs` | 运算与严格比较分支 |
| `Controllable.java` | 已核部分 | `logic/controllable.rs` | 两个 control 重载与所属队 |
| `CutsceneAction.java` | 已核部分 | `logic/cutscene_action.rs` | 7 项枚举顺序及参数 |
| `FetchType.java` | 已核部分 | `logic/fetch_type.rs` | 8 项枚举顺序及参数 |
| `GlobalVars.java` | 已补待验 | `modding/script_host/global_vars.rs`<br>`logic/global_vars.rs` | 02、11 已编译文档和注册；补实际等待标识及音频卸载移除变量 |
| `GlobalVarsDialog.java` | 已补待验 | `ui/dialogs/logic_dialog.rs`<br>`ui/logic/global_entries.rs` | 字体及图集、15 tick 刷新、滚动及分组；补标题、原生提示及变量显示条件 |
| `LAccess.java` | 编译已过 | `modding/script_host/global_vars.rs`<br>`logic/l_access.rs` | 11：脚本数值转换、权限、枚举及变量访问 |
| `LAssembler.java` | 编译已过 | `logic/l_assembler.rs` | 02：共用状态别名解析 |
| `LCanvas.java` | 已补待验 | `ui/logic/l_canvas.rs`<br>`ui/logic/l_canvas/statement_layout.rs` | 12 已编译颜色、弹层及复制；补分组换行、字体、标题、按钮命中及跳线高度 |
| `LCategory.java` | 已补待验 | `logic/l_category.rs` | 按字体及图集排版，数值 15 tick 刷新，保留滚动；按注册顺序生成分组 |
| `LDrawable.java` | 已核部分 | `world/blocks/logic/runtime.rs`<br>`logic/l_drawable.rs` | 权限、绘制队列、UTF-16 和变量读写在 WorldLogicHost 分派 |
| `LExecutor.java` | 已补待验 | `logic/l_executor.rs`<br>`logic/unit_control.rs`<br>`logic/payload_control.rs` | 11 已编译配置及子弹目标；新增引用、事件、队列等待和非特权脚本执行 |
| `LLocate.java` | 已核部分 | `logic/l_locate.rs` | 4 项枚举顺序及参数 |
| `LMarkerControl.java` | 已核部分 | `logic/l_marker_control.rs` | 26 项枚举顺序及参数 |
| `LParser.java` Δ | 编译已过 | `logic/l_parser.rs` | 02：共用状态别名解析 |
| `LPrintable.java` | 已核部分 | `world/blocks/logic/runtime.rs`<br>`logic/l_printable.rs` | 权限、绘制队列、UTF-16 和变量读写在 WorldLogicHost 分派 |
| `LReadable.java` | 已核部分 | `world/blocks/logic/runtime.rs`<br>`logic/l_readable.rs` | 权限、绘制队列、UTF-16 和变量读写在 WorldLogicHost 分派 |
| `LStatement.java` | 已补待验 | `logic/l_statement.rs`<br>`ui/logic/l_canvas.rs`<br>`ui/logic/l_canvas/statement_layout.rs` | 12 已编译颜色、弹层及复制；补分组换行、字体、标题、按钮命中及跳线高度 |
| `LStatements.java` | 已补待验 | `logic/l_statements.rs`<br>`ui/logic/statement_editor.rs`<br>`ui/logic/l_canvas.rs` | 12 已编译图形选择；补试听、类型过滤和语句紧凑布局，53 条注册生效 |
| `LUnitControl.java` | 已核部分 | `logic/l_unit_control.rs` | 21 项枚举顺序及参数 |
| `LVar.java` | 编译已过 | `modding/script_host/global_vars.rs`<br>`logic/l_var.rs` | 11：脚本数值转换、权限、枚举及变量访问 |
| `LWritable.java` | 已核部分 | `world/blocks/logic/runtime.rs`<br>`logic/l_writable.rs` | 权限、绘制队列、UTF-16 和变量读写在 WorldLogicHost 分派 |
| `LogicDialog.java` | 已补待验 | `ui/dialogs/logic_dialog.rs`<br>`ui/dialogs/logic_dialog/layout.rs` | 工具栏、编辑、禁用和命中；移动重命名待接原生弹窗 |
| `LogicFx.java` | 已核部分 | `logic/logic_fx.rs` | 33 项效果、参数和图标范围；替换保持有序键与引用 |
| `LogicOp.java` | 已核部分 | `logic/logic_op.rs` | 运算与严格比较分支 |
| `LogicRule.java` | 已核部分 | `logic/logic_rule.rs` | 31 项枚举顺序及参数 |
| `LogicScript.java` | 编译已过 | `logic/logic_script.rs` | 15：特权汇编与非特权执行分离；超时及停止已核，原版未启用 |
| `MessageType.java` | 已核部分 | `logic/message_type.rs` | 4 项枚举顺序及参数 |
| `QueryShape.java` | 已核部分 | `logic/query_shape.rs` | 2 项枚举顺序及参数 |
| `QueryType.java` | 已核部分 | `logic/query_type.rs` | 3 项枚举；仅单位和建筑支持 queryable |
| `RadarSort.java` | 已核部分 | `logic/radar_sort.rs` | 雷达排序和目标筛选 |
| `RadarTarget.java` | 已核部分 | `logic/radar_target.rs` | 雷达排序和目标筛选 |
| `Ranged.java` | 已核部分 | `logic/ranged.rs` | 位置、阵营及半径 |
| `Senseable.java` | 已核部分 | `logic/senseable.rs` | 区分 NoSensed 与空对象；默认内容感知为 0 |
| `Settable.java` | 已核部分 | `logic/settable.rs` | 三类 setProp |
| `TileLayer.java` | 已核部分 | `logic/tile_layer.rs` | 4 项枚举；settable 排除 building |

### core-maps

#### `core/src/mindustry/maps/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Map.java` | 已补待验 | `maps/map.rs` | 12 已编译预览及规则；另接用户扩展名、按模组顺序装载、预览排序和工坊来源 |
| `MapException.java` | 已核部分 | `maps/map_exception.rs`<br>`@server/runtime.rs` | 结构有地图与消息；专服无核心时仍拼文本错误，未携带地图对象 |
| `MapPreviewLoader.java` | 编译已过 | `maps/map_preview_loader.rs`<br>`@desktop/map_preview_gpu.rs` | 13：世界载入、重置、更新及雾区前预览检查 |
| `Maps.java` Δ | 已补待验 | `maps/maps.rs`<br>`@server/maps.rs` | 12 已编译预览；另接工坊和模组，补波次最小 JSON 及空对象生成滤镜 |
| `SectorDamage.java` | 编译已过 | `maps/sector_damage.rs` | 08：两阶段离线损伤、寻路与重建，严格半径和碎石随机精度 |
| `SectorSubmissions.java` | 已核部分 | `maps/sector_submissions.rs` | 46 登记、51 讨论、3 类特殊预设和敌基地链接 |

#### `core/src/mindustry/maps/filters/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlendFilter.java` | 编译已过 | `maps/filters/blend_filter.rs` | 13：圆形扫描三层，排除忽略项，按类型替换地板或方块 |
| `ClearFilter.java` | 编译已过 | `maps/filters/clear_filter.rs` | 13：三层忽略和命中，区分清空覆盖层、地板及方块 |
| `CoreSpawnFilter.java` | 已核部分 | `maps/filters/core_spawn_filter.rs` | 核心中心或全体核心格与洗牌索引 0 |
| `DistortFilter.java` | 编译已过 | `maps/filters/distort_filter.rs` | 13：双轴噪声、取样地板和覆盖、排除合成建筑 |
| `EnemySpawnFilter.java` | 已核部分 | `maps/filters/enemy_spawn_filter.rs` | 核心中心或全体核心格与洗牌索引 0 |
| `FilterOption.java` | 编译已过 | `maps/filters/filter_option.rs` | 11、13：选项、镜线、滤镜回调、双缓冲预览及移动采样 |
| `GenerateFilter.java` | 已补待验 | `maps/filters/generate_filter.rs` | 13 已编译镜像及滤镜回调；另补字段转换、顺序和随机初始化 |
| `LogicFilter.java` | 编译已过 | `maps/filters/logic_filter.rs` | 10：空代码更新地图变量、跳过装配失败并保留执行错误 |
| `MedianFilter.java` | 编译已过 | `maps/filters/median_filter.rs` | 13：圆形取样和排序、地板与方块分开取中值、防止覆盖合成建筑 |
| `MirrorFilter.java` | 已补待验 | `maps/filters/mirror_filter.rs` | 13 已编译镜像及滤镜回调；另补字段转换、顺序和随机初始化 |
| `NoiseFilter.java` | 编译已过 | `maps/filters/noise_filter.rs` | 13：倾斜、严格阈值、目标筛选及非合成方块替换 |
| `OreFilter.java` | 编译已过 | `maps/filters/ore_filter.rs` | 13：倾斜和严格阈值、可驻留地面、保留出生点 |
| `OreMedianFilter.java` | 编译已过 | `maps/filters/ore_median_filter.rs` | 13：保留出生点、2×2 同矿无静态墙、半径排序 |
| `RandomItemFilter.java` | 已补待验 | `maps/filters/random_item_filter.rs` | 13 已编译镜像及滤镜回调；另补字段转换、顺序和随机初始化 |
| `RiverNoiseFilter.java` | 编译已过 | `maps/filters/river_noise_filter.rs` | 13：两段含等号阈值、实心墙和二级地板替换 |
| `ScatterFilter.java` | 编译已过 | `maps/filters/scatter_filter.rs` | 13：按坐标概率、空格和底面筛选，区分方块与覆盖层 |
| `SpawnPathFilter.java` | 已核部分 | `maps/filters/spawn_path_filter.rs` | 路径阻塞及半径判定 |
| `TerrainFilter.java` | 编译已过 | `maps/filters/terrain_filter.rs` | 13：倾斜噪声叠加归一化中心距离，含等号阈值控制墙体 |

#### `core/src/mindustry/maps/generators/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BaseGenerator.java` | 已补待验 | `maps/generators/base_generator.rs` | 墙与矿机类型、核心和地块引用、生成滤镜、天气地貌同分次序 |
| `BasicGenerator.java` | 已补待验 | `maps/generators/basic_generator.rs` | 核墙及矿机类型、核心、地块和滤镜，续验生成次序 |
| `BlankPlanetGenerator.java` | 已核部分 | `maps/planet/asteroid_generator.rs` | 空白世界、行星与地形生成步骤 |
| `FileMapGenerator.java` | 编译已过 | `maps/generators/file_map_generator.rs` | 13：地块和核心引用、生成滤镜、天气与地貌同分次序 |
| `PlanetGenerator.java` | 编译已过 | `maps/generators/planet_generator.rs` | 13：地块和核心引用、生成滤镜、天气与地貌同分次序 |
| `WorldGenerator.java` | 已核部分 | `maps/generators/world_generator.rs` | 空白世界、行星与地形生成步骤 |

#### `core/src/mindustry/maps/planet/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AsteroidGenerator.java` | 编译已过 | `@desktop/background_gpu.rs`<br>`maps/planet/asteroid_generator.rs` | 13：小行星生成和世界背景参数 |
| `ErekirPlanetGenerator.java` | 已补待验 | `maps/planet/erekir_planet_generator.rs` | 发射、地形、矿脉、喷气孔、波次已核；邻矿高树按真实 TallBlock 移除 |
| `SerpuloPlanetGenerator.java` | 已补待验 | `maps/planet/serpulo_planet_generator.rs`<br>`@desktop/campaign_context.rs` | 房间、地形、遗迹和规则已核；补噪声双精比较、地块身份及世界层写入 |
| `TantrosPlanetGenerator.java` | 已核部分 | `maps/planet/tantros_planet_generator.rs` | 空白世界、行星与地形生成步骤 |

### core-mod

#### `core/src/mindustry/mod/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ClassLoaderCloser.java` | 已补待验 | `@native/jvm-host/lib.rs`<br>`@native/jvm-host/vm.rs`<br>`modding/java_mod.rs` | JNI 宿主和最小 Java ABI 处理 JAR 子优先、依赖顺序、关闭和卸载；完整插件 API 待验 |
| `ClassMap.java` | 已补待验 | `modding/content_parser.rs`<br>`modding/block_class_map.rs` | 天气、液体与阵营类型声明、文件定位和加载身份 |
| `ContentParser.java` Δ | 已补待验 | `modding/content_parser.rs`<br>`modding/patch_patterns.rs` | 支持模组和地图内容中单位能力内联状态；直接补丁新增内联状态待接 |
| `DataAssetCache.java` | 已补待验 | `modding/data_asset_cache.rs` | 单一同步缓存，后台逐项写入且覆盖和查询共用对象 |
| `DataAudioLoader.java` | 已补待验 | `ui/logic/l_canvas/sound_picker.rs`<br>`@desktop/audio_backend/logic_sound.rs` | 已核声音编号从 100001、流式阈值、路径和卸载；补试听、失效档案及变量移除 |
| `DataBundleLoader.java` | 已核部分 | `modding/data_bundle_loader.rs`<br>`@desktop/asset_runtime.rs` | 多次加载的还原顺序待核 |
| `DataImagePacker.java` Δ | 编译已过 | `@desktop/asset_runtime.rs`<br>`@desktop/renderer.rs` | 02：依据 PNG 头读取尺寸并限制解码 |
| `DataManager.java` Δ | 已补待验 | `@desktop/map_assets_icons.rs`<br>`modding/data_manager.rs` | 02 已编译地图图标 PNG 输入；新增内容图标重建和公共描边 |
| `DataPatcher.java` Δ | 已补待验 | `modding/data_patcher.rs`<br>`modding/patch_draw.rs` | 普通声明、读取和初始化错误回滚单项并保留合法相邻 ID；真实未接反射字段另报 |
| `Mod.java` | 已验局部 | `modding/java_mod.rs`<br>`modding/java_mod/content.rs`<br>`@native/jvm-host/java_content.rs` | 15d JDK 17 已验构造、内容、命令、初始化、配置及事件；限最小 ABI，不含完整 Java API |
| `ModClassLoader.java` | 已补待验 | `@native/jvm-host/lib.rs`<br>`@native/jvm-host/vm.rs`<br>`modding/java_mod.rs` | JNI 宿主和最小 Java ABI 处理 JAR 子优先、依赖顺序、关闭和卸载；完整插件 API 待验 |
| `ModListing.java` | 已补待验 | `modding/mod_listing.rs` | 安装、重装、依赖、HTTP 分类、检索、错误和图标；移动、模拟和桌面缓存分开 |
| `Mods.java` | 已补待验 | `modding/mods.rs`<br>`modding/mod_source.rs` | 15d 已验 Java 构造、内容及命令；新增打包与 AtlasPackEvent，API 仍有缺项 |
| `NoPatch.java` | 已核部分 | `modding/data_patcher.rs`<br>`modding/patch_objects.rs` | 身份字段及部分块字段禁止补丁修改；声明解析与补丁分开 |
| `Plugin.java` | 已验局部 | `modding/java_mod.rs`<br>`modding/java_mod/content.rs`<br>`@native/jvm-host/java_content.rs` | 15d JDK 17 已验构造、内容、命令、初始化、配置及事件；限最小 ABI，不含完整 Java API |
| `Scripts.java` | 已补待验 | `modding/scripts.rs`<br>`modding/script_host/log.rs`<br>`modding/script_host/content_fields.rs` | 13c 已验 IntSeq 和 Vec2；15d 已验波次字段、地块、实体组、事件及日志；游戏加载事件同步待验 |

#### `core/src/mindustry/mod/data/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BundleAsset.java` | 已补待验 | `modding/data/bundle_asset.rs` | 缓存部分加载失败时保留成功项、记错后继续刷新 |
| `ContentAsset.java` | 已核部分 | `modding/data/content_asset.rs` | 默认单位、6 类、完整路径和覆写，短枚举及 i32 长度文本 |
| `DataAsset.java` Δ | 已补待验 | `modding/data/data_asset.rs` | 01 已编译路径及 1 MiB 分块；另接后台缓存 |
| `DataAssetType.java` | 已核部分 | `modding/data/data_asset_type.rs` | 6 枚举的文件夹、扩展名、构造、嵌入及本地化 |
| `ImageAsset.java` Δ | 编译已过 | `modding/data/image_asset.rs`<br>`@desktop/asset_runtime.rs` | 02：服务端推图边长上限 2000，地图和生成缓存 4000 |
| `MusicAsset.java` | 已核部分 | `modding/data/music_asset.rs` | 仅指定资源类型，复用基础读写 |
| `PatchAsset.java` | 已补待验 | `modding/data/patch_asset.rs`<br>`service/random_uuid.rs` | 非对象显示原文，对象用最小化格式；编辑页保留原始文本 |
| `SoundAsset.java` | 已核部分 | `modding/data/sound_asset.rs` | 仅指定资源类型，复用基础读写 |

### core-net

#### `core/src/mindustry/net/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Administration.java` Δ | 已补待验 | `net/administration.rs`<br>`@server/config.rs` | 13 已编译封禁解禁事件；另改投票和踢出日志及持久化 |
| `ArcNetProvider.java` Δ | 编译已过 | `net/transport.rs`<br>`net/arc_net_provider.rs` | 11：1024 字节分片、首次空闲、UDP 批量、主机解析和发现应答 |
| `BeControl.java` | 已补待验 | `net/be_control.rs`<br>`@desktop/be_control.rs`<br>`@server/server_launcher.rs` | 非 Steam 抢先版每 60 秒检查、手动查询及取消下载；仅保存上游包，不替换或重启 Rust |
| `CrashHandler.java` | 编译已过 | `net/crash_handler.rs`<br>`@desktop/error_dialog.rs`<br>`@server/crash_handler.rs` | 15：归一错误、报告、脚本和 Java 栈归因、补丁顺序、设置与断线；移动入口另核 |
| `Host.java` | 已补待验 | `net/host.rs` | 脚本预连接可改主机属性，并共享模式和主机事件对象 |
| `Net.java` | 已补待验 | `net/net.rs`<br>`net/snapshot.rs` | 11 已验 160.8 custom，15d 已验 Rust 双端；166 消息路由、800 字节快照和错误处置待复验 |
| `NetConnection.java` | 已补待验 | `net/administration.rs`<br>`net/net_connection.rs` | 连接、踢出、日志已核；以 player_handle 和玩家连接替代 ID，防同 ID 错发 |
| `NetworkIO.java` | 已补待验 | `io/network_io.rs`<br>`net/network_io.rs`<br>`@desktop/native_network.rs` | 11 已验 160.8 custom 建拆，15d 已验 Rust 双端；补流式加载和按连接玩家写世界 |
| `Packet.java` | 已核部分 | `net/packet.rs`<br>`net/rpc.rs` | 基本结构、流式进度和消息分发 |
| `Packets.java` | 已补待验 | `net/packets.rs`<br>`modding/script_host/packets.rs` | 消息结构已核；补握手事件中的可变字段及原地模组列表 |
| `ServerGroup.java` | 已核部分 | `net/server_group.rs` | 服务器信息字段及列表分组 |
| `SteamAdmin.java` | 编译已过 | `net/steam_admin.rs`<br>`@desktop/native_network/steam_admin.rs` | 15：原生管理入口和开房定时刷新，未实连 Steam |
| `Streamable.java` | 已核部分 | `net/streamable.rs` | 基本结构、流式进度和消息分发 |
| `ValidateException.java` | 已补待验 | `net/validate_exception.rs`<br>`net/net.rs` | 日志 Player#id 与原版一致；保留当次 ID 而非 Player，补直接及一层包装错误识别 |
| `WorldReloader.java` | 已补待验 | `net/world_reloader.rs` | 11 已编译重载前重置、回调和分队；另接连接保留的实际玩家 |

### core-service

#### `core/src/mindustry/service/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Achievement.java` | 已核部分 | `service/achievement.rs` | 90 项名称和顺序、25 项统计关联及门槛均已核；续验实际触发 |
| `GameService.java` | 已补待验 | `service/game_service.rs`<br>`service/building_achievements.rs`<br>`service/event_registration.rs` | 13 已编译首批事件；另接运输、建造、工厂、研究及战役成就，未写真实平台 |
| `SStat.java` | 已核部分 | `service/s_stat.rs` | 21 个统计、增量队列与延迟检查 |

### core-type

#### `core/src/mindustry/type/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Category.java` | 整体验收 | `type_/category.rs`<br>`ui/fragments/placement_fragment.rs`<br>`modding/patch_meta.rs` | 10 项及名称、前后回绕，建造栏跳空回选与模组解析一致 |
| `CellLiquid.java` | 已补待验 | `type_/cell_liquid.rs`<br>`entities/comp/puddle_comp.rs` | 中心保留原地块，周围取当前世界；扣液、扩散及移除按实际对象 |
| `ErrorContent.java` | 已核部分 | `type_/error_content.rs`<br>`modding/mods.rs` | 定义有 ID 及 error 类型；模组载入异常仅记 ModContentError，未创建或注册错误内容 |
| `Item.java` | 已补待验 | `type_/item.rs` | 动画改用全局时钟；新增脚本字段读写 |
| `ItemSeq.java` | 编译已过 | `type_/item_seq.rs` | 12：按原版键名和数值规则读写 |
| `ItemStack.java` | 编译已过 | `type_/item_stack.rs` | 12：按原版键名和数值规则读写 |
| `Liquid.java` | 已补待验 | `type_/liquid.rs`<br>`entities/comp/puddle_comp.rs` | 气化、属性、蔓延及反应已核；新增脚本字段读写 |
| `LiquidStack.java` | 编译已过 | `type_/liquid_stack.rs` | 13：序列化省略初始水和零，读取浮点；另核比较和乘法 |
| `MapLocales.java` | 编译已过 | `type_/map_locales.rs` | 12：存档与编辑器统一布尔及数值标签 |
| `PayloadSeq.java` | 已核部分 | `type_/payload_seq.rs` | 新旧格式及计数 |
| `PayloadStack.java` | 已核部分 | `type_/payload_stack.rs` | 默认项与排序 |
| `Planet.java` | 已补待验 | `type_/planet.rs`<br>`core/sector_loader.rs` | 03 已编译初始蓝图；另补真实注册表规则与模组行星数据 |
| `Publishable.java` | 已补待验 | `type_/publishable.rs` | 接口默认值已核；接地图、蓝图和模组订阅及发布，未实连 Steam |
| `Sector.java` | 已补待验 | `ui/dialogs/research_dialog.rs`<br>`type_/sector.rs` | 11 已编译默认队资源；另补基地、投影、光照和图标选择 |
| `SectorDifficulty.java` | 整体验收 | `type_/sector_difficulty.rs`<br>`maps/sector_submissions.rs`<br>`type_/sector_model.rs` | 0、3、5、8、10、13；46+3 个预设及威胁分级到星球面板一致 |
| `SectorPreset.java` | 编译已过 | `type_/sector_preset.rs`<br>`modding/patch_campaign.rs` | 13：两端统一通过模组文件树解析预设及投稿地图 |
| `StatusEffect.java` | 已补待验 | `type_/status_effect.rs` | 实时伤害、反应、死亡 RPC、破盾、解锁、回调重入及撤销首个匹配项 |
| `TeamEntry.java` | 已补待验 | `type_/team_entry.rs`<br>`ui/dialogs/content_info_dialog.rs` | 模组阵营条目共享、默认成本、字符串目标、存档名、解锁和研究 |
| `UnitType.java` | 已补待验 | `type_/unit_type.rs`<br>`content/runtime_context.rs` | 10 已编译履带；新增特效注册、补丁和脚本字段，旧嵌套对象身份待核 |
| `Weapon.java` | 已补待验 | `type_/weapon.rs`<br>`graphics/unit_renderer.rs` | 挂架保留原引用、延迟射击与回调重入，按实际挂架恢复炮管和同步槽 |
| `Weather.java` | 已补待验 | `type_/weather.rs`<br>`entities/weather_world.rs`<br>`io/world_entity_sync.rs` | 状态施加及持续伤害路径接实际帧、死亡与破盾事件 |

#### `core/src/mindustry/type/unit/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ErekirUnitType.java` | 已核部分 | `type_/unit/erekir_unit_type.rs` | 深色轮廓、禁用太空、研究成本倍率 10 |
| `MissileUnitType.java` | 已核部分 | `type_/unit/missile_unit_type.rs` | 不可操控、不计单位上限、飞行定时、无物理、寿命 102、拖尾 7 及循环音 |
| `NeoplasmUnitType.java` | 已核部分 | `type_/unit/neoplasm_unit_type.rs` | 燃烧和熔化免疫、70 秒自愈、死亡泼洒及液体恢复的顺序和色值 |
| `TankUnitType.java` | 已核部分 | `type_/unit/tank_unit_type.rs` | 继承 Erekir 配置，方形、先转向、非全向，转速 1.3、速度 0.8 |

#### `core/src/mindustry/type/weapons/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BuildWeapon.java` | 已核部分 | `type_/weapons/build_weapon.rs` | 光束瞄准与前向空闲 |
| `MineWeapon.java` | 已核部分 | `type_/weapons/mine_weapon.rs` | 光束瞄准与前向空闲 |
| `PointDefenseBulletWeapon.java` | 已补待验 | `type_/weapons/point_defense_bullet_weapon.rs` | 原挂架和延迟回调、炮管及同步槽，另补 data 目标覆盖 |
| `PointDefenseWeapon.java` | 已补待验 | `type_/weapons/point_defense_weapon.rs`<br>`ui/dialogs/content_info_dialog.rs` | 挂架保留原引用、延迟射击与回调重入，按实际挂架恢复炮管和同步槽 |
| `RepairBeamWeapon.java` | 已补待验 | `type_/weapons/repair_beam_weapon.rs`<br>`ui/dialogs/content_info_dialog.rs` | 挂架保留原引用、延迟射击与回调重入，按实际挂架恢复炮管和同步槽 |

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
| `Bar.java` | 已核部分 | `ui/bar.rs` | 构造、重设、下降闪动、插值、描边、过窄裁剪与文字 |
| `BorderImage.java` | 已补待验 | `ui/border_image.rs`<br>`graphics/draw.rs`<br>`@desktop/renderer.rs` | 9 个调用点、边框内描、居中舍入、底纹裁剪及最近邻采样后还原 |
| `CoreItemsDisplay.java` | 已补待验 | `ui/core_items_display.rs` | 每次更新至多新增一项，按内容注册序排四列；补小图标、文字命中和数值提示 |
| `Displayable.java` | 已核部分 | `ui/fragments/placement_fragment.rs` | 悬停时判定单位、建筑和矿层显示资格，实时取值 |
| `Elems.java` | 已核部分 | `ui/dialogs/settings_menu_dialog.rs` | 设置项样式、边距、图标和文字高度 |
| `FileChooser.java` | 已补待验 | `ui/file_chooser.rs`<br>`@ios/ios_launcher.rs` | 文件扩展与多选、7 tick 导出、取消和异常；iOS 分享及安卓 URI 依赖宿主 |
| `Fonts.java` | 已补待验 | `ui/fonts.rs`<br>`@desktop/native_cursor.rs` | 138 项图标已核；补 7 种光标、热点、字体大小及区分 Iconc 与 Small 图标 |
| `GridImage.java` | 已核部分 | `ui/grid_image.rs` | 10 像素最小跳格、取整和末竖线加 1；地图视图调用 |
| `IntFormat.java` | 已核部分 | `ui/int_format.rs` | 首次极小值、缓存、双值和转换函数 |
| `ItemsDisplay.java` | 已补待验 | `ui/items_display.rs` | 按本地化名称、数字、箭头及行高排版，补折叠背景和滚动面板 |
| `Links.java` | 编译已过 | `ui/links.rs` | 13：12 个链接及缺省标题 |
| `Menus.java` Δ | 已补待验 | `ui/menus.rs`<br>`ui/menu_builder.rs` | 11 已编译输入与弹窗；新增真实玩家事件、旧菜单行宽、尺寸、裁剪及双轴滚动 |
| `Minimap.java` | 编译已过 | `ui/minimap.rs`<br>`@desktop/native_minimap.rs` | 13：标记文字、按键、边界、触摸及焦点；已核局部坐标、UV 和缩放 |
| `MobileButton.java` | 编译已过 | `ui/fragments/menu_fragment.rs`<br>`@desktop/native_mobile_ui.rs` | 13：主菜单图标、文字、DPI 和双轴手势滚动 |
| `MultiReqImage.java` | 已核部分 | `ui/multi_req_image.rs`<br>`ui/fragments/building_consumption.rs` | 先更新可见项、显示首个有效项或按 delta / 60 轮转 |
| `ReqImage.java` | 已核部分 | `ui/req_image.rs`<br>`ui/fragments/building_consumption.rs` | 勾销颜色、线偏移及建筑消费显示调用 |
| `Styles.java` | 已补待验 | `ui/styles.rs`<br>`@desktop/native_ui_scene.rs` | 已核布局属性；补控件命中、裁切、光标切换和 Small 字体选择 |
| `WarningBar.java` | 已核部分 | `ui/warning_bar.rs` | 斜纹、边线及加载界面调用 |

#### `core/src/mindustry/ui/builder/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `MenuBuilder.java` | 已补待验 | `ui/menu_builder.rs` | 已核样式和节点；接独立滚动表、惯性及更新后焦点，嵌套捕获待核 |
| `MenuResult.java` | 编译已过 | `modding/script_host/menu_result.rs`<br>`ui/menu_builder.rs`<br>`io/type_io.rs` | 13：按 Arc 原序读写、默认值、共享修改及文本呈现 |
| `UiBuilder.java` | 已补待验 | `ui/menu_builder.rs` | 节点构造、ID 引用、增量更新、字段和控件尺寸；续核触摸滚动 |
| `UiDslParser.java` | 已补待验 | `ui/menu_builder.rs` | 按 Java 空白、浮点格式及 ASCII 条件分词 |
| `UiDslWriter.java` | 已补待验 | `ui/menu_builder.rs` | 按 Java 空白、浮点格式及 ASCII 条件分词 |
| `UiHotReload.java` | 已补待验 | `ui/menus.rs`<br>`@desktop/ui_actions.rs` | 脚本调用选择 .msui 文件，变更后 100ms 刷新预览和报错 |
| `UiKey.java` | 已核部分 | `ui/menu_builder.rs` | 节点属性顺序及样式类型映射 |
| `UiStyleLookup.java` | 已核部分 | `ui/menu_builder.rs` | 节点属性顺序及样式类型映射 |
| `UiTreeBuilder.java` | 已补待验 | `ui/menus.rs`<br>`ui/menu_builder.rs` | 已核样式和节点；接独立滚动表、惯性及更新后焦点，嵌套捕获待核 |

#### `core/src/mindustry/ui/dialogs/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AboutDialog.java` | 已补待验 | `ui/dialogs/about_dialog.rs` | 横竖屏尺寸、按字高换行、滚动、制作人员叠加和三列宽度 |
| `AdminsDialog.java` | 已补待验 | `ui/dialogs/admins_dialog.rs` | 滚动、图标和确认；撤销管理员只遍历非本地玩家 |
| `BansDialog.java` | 已补待验 | `ui/dialogs/bans_dialog.rs` | 列表、命令和复制已核；补滚动、图标、居中确认和取消权限、解封 |
| `BaseDialog.java` | 已补待验 | `ui/dialogs/base_dialog.rs`<br>`ui/dialogs/campaign_complete_dialog.rs`<br>`ui/dialogs/full_text_dialog.rs` | 关闭音效、暂停及焦点；新增 0.1 秒淡入淡出和后续菜单替换时序 |
| `CampaignCompleteDialog.java` | 已核部分 | `ui/dialogs/campaign_complete_dialog.rs`<br>`@desktop/ui_actions.rs` | 图标、累计存档时长、1.1 秒和 6 秒动画及退出保存 |
| `CampaignRulesDialog.java` | 已补待验 | `ui/dialogs/campaign_rules_dialog.rs` | 13 已编译提示及横竖屏；已核可见条件和难度，另补实际滚动面板 |
| `CanvasEditDialog.java` | 已补待验 | `ui/dialogs/canvas_edit_dialog.rs`<br>`@desktop/native_building_config.rs` | 画线、填充、取色、导入、2 秒同步与关闭保存已核；补图标、命中及悬停 |
| `ColorPicker.java` | 编译已过 | `ui/logic/statement_editor.rs`<br>`ui/dialogs/color_picker.rs` | 12：逻辑图形字段实际层次与颜色选择 |
| `ContentInfoDialog.java` | 已补待验 | `ui/dialogs/content_info_dialog.rs`<br>`@desktop/native_building_config.rs` | F1 延后关闭、滚动、即时折叠和资料提示 |
| `CustomGameDialog.java` | 已补待验 | `ui/dialogs/custom_game_dialog.rs`<br>`ui/mod.rs` | 列表真实设置、按地图缓存规则、星球、模式和来源、搜索、滚动及清除 |
| `CustomRulesDialog.java` | 编译已过 | `ui/dialogs/custom_rules_dialog.rs`<br>`ui/dialogs/weather_dialog.rs` | 13：自定义行星规则使用当前内容表 |
| `DatabaseDialog.java` | 已补待验 | `ui/dialogs/database_dialog.rs`<br>`ui/dialogs/database_context.rs` | 统一资料页提示监听和裁剪 |
| `DiscordDialog.java` | 已补待验 | `ui/dialogs/discord_dialog.rs` | 窗口内边距、按钮、真实场景高度和触控 |
| `EditorMapsDialog.java` | 已补待验 | `ui/dialogs/editor_maps_dialog.rs`<br>`@desktop/editor_maps.rs` | 11 已验列表；补同名覆盖、共享设置和工坊写回；移动名称输入待核 |
| `EffectsDialog.java` | 编译已过 | `ui/dialogs/effects_dialog.rs`<br>`@desktop/effect_preview.rs`<br>`@desktop/render_lines.rs` | 13：效果范围预览使用统一的折线接缝 |
| `FileChooserDialog.java` | 已补待验 | `ui/dialogs/file_chooser_dialog.rs` | 文本框、目录历史、筛选排序、回车确认和省略号；移动真机待验 |
| `FullTextDialog.java` | 已补待验 | `ui/dialogs/full_text_dialog.rs` | 接战役目标及战役存档入口，修窗口安全边距、居中换行、按钮和分隔线 |
| `GameOverDialog.java` | 已补待验 | `@desktop/ui_actions.rs`<br>`ui/dialogs/restart_dialog.rs` | 180 tick 后锁定标题、统计和原星区；时间分步、HUD 恢复及返回，续核难度指南 |
| `HostDialog.java` | 已补待验 | `ui/dialogs/host_dialog.rs`<br>`ui/dialogs/network_widgets.rs` | 13 已编译开服及端口；补说明、合法端口、保留未提交值及移除回车误开服 |
| `IconSelectDialog.java` | 已核部分 | `ui/dialogs/icon_select_dialog.rs` | 31 个图标、5 类内容、锁定隐藏、0 清空和按处理器原引用更新 |
| `JoinDialog.java` | 已补待验 | `@desktop/native_network.rs`<br>`ui/dialogs/join_dialog.rs` | 11 已验原版服；共享连接状态、移动确认、无名提示及取消，补 Steam 大厅同一延时入口 |
| `KeybindDialog.java` | 已补待验 | `ui/dialogs/controls_dialog.rs` | 动态绑定表、模组重新绑定、轴与滚轮、脚本和设置持久化；待核布局键名和设备 |
| `LanguageDialog.java` | 编译已过 | `@desktop/main.rs`<br>`ui/dialogs/language_dialog.rs` | 03：语言切换同步玩家 locale；另核显示名和选择流程 |
| `LaunchLoadoutDialog.java` | 已补待验 | `ui/dialogs/launch_loadout_dialog.rs`<br>`@desktop/native_campaign.rs` | 12 已编译核心容量；另补滚动、四列、按钮、空方案、移动换行和本地解锁 |
| `LoadDialog.java` | 已补待验 | `ui/dialogs/load_dialog.rs`<br>`@desktop/native_ui_scene.rs` | 13 已编译列表及预览；另接 Arc 双轴滚动和缺资源窗口 |
| `LoadoutDialog.java` | 已补待验 | `ui/dialogs/loadout_dialog.rs` | 步进和排序已核；补原生数字输入 10 UTF-16 单元、非空与容量、延迟关闭、最大值免回调和移动单列 |
| `MapListDialog.java` | 已补待验 | `ui/dialogs/map_list_dialog.rs`<br>`ui/dialogs/map_filters_dialog.rs` | 列表真实设置、按地图缓存规则、星球、模式和来源、搜索、滚动及清除 |
| `MapPlayDialog.java` | 已补待验 | `ui/dialogs/map_play_dialog.rs` | 13 已编译行星规则；补预览边框、移动横屏尺寸和模式按钮 |
| `ModBrowserDialog.java` | 已补待验 | `ui/dialogs/mod_browser_dialog.rs`<br>`@desktop/mod_catalog.rs` | 安装、重装、依赖、HTTP 分类、检索、错误和图标；移动、模拟和桌面缓存分开 |
| `ModsDialog.java` Δ | 已补待验 | `@desktop/mod_catalog.rs`<br>`ui/dialogs/mods_dialog.rs` | 工坊及安装、图标、信息，另补内容滚动、拖动、返回图标和提示 |
| `PaletteDialog.java` | 已补待验 | `ui/dialogs/palette_dialog.rs` | 建服和加入时 4×4 色板与回调；移除非原版强制保存 |
| `PausedDialog.java` | 已补待验 | `ui/dialogs/paused_dialog.rs`<br>`@desktop/native_building_config.rs` | 联网和战役、退出确认、试玩返回、描述提示；13 已验战役保存退出 |
| `PlanetDialog.java` | 已补待验 | `ui/dialogs/planet_dialog.rs`<br>`@desktop/native_campaign.rs` | 13 已验新战役进入零号地区；补按键、滚动、星区编辑和触控 |
| `ResearchDialog.java` | 已补待验 | `ui/dialogs/research_dialog.rs`<br>`type_/sector.rs` | 11 已编译资源；补数据库、节点详情、缩放、物资面板及阵营条目自动研究 |
| `SaveDialog.java` | 已补待验 | `ui/dialogs/save_dialog.rs`<br>`@desktop/native_ui_scene.rs` | 13 已编译列表及预览；另接 Arc 双轴滚动和缺资源窗口 |
| `SchematicsDialog.java` | 已补待验 | `ui/dialogs/schematics_dialog.rs`<br>`@desktop/native_ui_scene.rs` | 搜索、滚动和工坊；补详情暂停差异、四列材料、电量和 800 上限预览 |
| `SectorSelectDialog.java` | 已补待验 | `ui/dialogs/sector_select_dialog.rs` | 接开发选项下的星区右键选择、搜索、阵营切换、时间、网格重建及保存 |
| `SettingsMenuDialog.java` Δ | 已补待验 | `ui/dialogs/settings_menu_dialog.rs`<br>`@desktop/native_mobile_input.rs` | 脚本类别增删重排、名称和图标、表身份及滑条回调、说明和重建；自定义绘制未全接 |
| `TraceDialog.java` | 已补待验 | `ui/dialogs/trace_dialog.rs` | 列表、命令和复制已核；补高度、滚条、拖动、图标及居中确认 |

#### `core/src/mindustry/ui/fragments/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockConfigFragment.java` | 已补待验 | `ui/fragments/block_config_fragment.rs` | 11、12 已编译计划配置及载荷连线；新增物品桥选中和配置保留原引用 |
| `BlockInventoryFragment.java` | 已补待验 | `ui/fragments/block_inventory_fragment.rs` | 转移、提取及原建筑引用已核；菜单和换图未隐藏旧库存，待补 WorldLoadEvent 及清理 |
| `ChatFragment.java` | 已补待验 | `ui/fragments/chat_fragment.rs`<br>`@desktop/ui_actions.rs` | 11 已验进原版服回显；接 Arc 文本框、150 上限、光标处替换图标、历史和移动聊天 |
| `ConsoleFragment.java` | 已验局部 | `ui/fragments/console_fragment.rs`<br>`@desktop/native_console.rs` | 11 已验历史和滚动；15d 实测 F8、脚本与界面同对象、打开事件两次、日志过滤和清空 |
| `FadeInFragment.java` | 已验局部 | `ui/mod.rs`<br>`ui/notifications.rs` | 11：启动遮罩结束后第 90 帧可见中文主菜单；40 次更新为代码对照 |
| `HintsFragment.java` | 编译已过 | `ui/fragments/hints_fragment.rs`<br>`@desktop/native_hints.rs` | 11 已验 WASD 提示；12：按真实首领对象查询 Guardian |
| `HudFragment.java` Δ | 已补待验 | `ui/fragments/hud_fragment.rs`<br>`ui/fragments/hud_fragment/status_info.rs`<br>`@desktop/native_ui_scene.rs` | 11 已验波次和小地图；另补状态、移动堆、核心信息和聊天；续核图层与长任务 |
| `LoadingFragment.java` | 已补待验 | `ui/fragments/loading_fragment.rs` | 遮罩、进度和淡出已核；补取消按钮独占焦点、安全边距与图集按钮 |
| `MenuFragment.java` | 已补待验 | `@desktop/native_mobile_ui.rs`<br>`ui/fragments/menu_fragment.rs` | 11 已验中文菜单和 6 个入口；移动端脚本控制台切换改用同一对象 |
| `MinimapFragment.java` | 编译已过 | `ui/fragments/minimap_fragment.rs`<br>`@desktop/native_minimap.rs` | 13：标记文字、按键、边界、触摸及焦点；已核局部坐标、UV 和缩放 |
| `PerformanceFragment.java` | 编译已过 | `ui/fragments/performance_fragment.rs`<br>`core/perf_counter.rs` | 13：14 项计时、9 条分时、120 帧均值和 100ms 刷新 |
| `PlacementFragment.java` | 已补待验 | `ui/fragments/placement_fragment.rs`<br>`@desktop/native_command_selection.rs` | 13c 已验空分类；补命令面板重建、保留按压和移动勾选；本地读档及战役未重置选择 |
| `PlanConfigFragment.java` | 编译已过 | `ui/fragments/plan_config_fragment.rs` | 11：未开工原计划的配置选项、搜索、滚动、写回与悬停 |
| `PlayerListFragment.java` | 已补待验 | `ui/fragments/player_list_fragment.rs`<br>`@desktop/ui_actions.rs` | 观战提示及当前玩家句柄；移动端仍用手工文字输入 |

#### `core/src/mindustry/ui/layout/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BranchTreeLayout.java` | 编译已过 | `ui/layout/branch_tree_layout.rs` | 14：右下边界为最小正次正规数；上下分行、两次遍历及间距已核 |
| `RadialTreeLayout.java` | 已核部分 | `ui/layout/radial_tree_layout.rs` | 广度遍历，按叶数分角；起始高 2.4、步进 20.4 |
| `RowTreeLayout.java` | 已核部分 | `ui/layout/row_tree_layout.rs` | 按层计数和序号，行距为 5 倍节点高 |
| `TreeLayout.java` | 已核部分 | `ui/layout/tree_layout.rs` | 父子引用、叶判定、宽度缓存及尺寸 |

### core-world

#### `core/src/mindustry/world/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Block.java` | 已补待验 | `ui/fragments/plan_config_fragment.rs`<br>`world/block.rs` | 已核初值及初始化；补研究、生命和容量取整、消费移除及补丁重施、计划配置 |
| `Build.java` Δ | 已补待验 | `world/build.rs`<br>`net/construction_calls.rs` | 08、10 已编译开拆及升级；补原地块开工、占用、清障、快速旋转、实际核心和行星 |
| `CachedTile.java` | 已核部分 | `world/cached_tile.rs`<br>`io/map_io.rs` | 预览复用与坐标已核；需补 changeBuild 的真实模块初始化 |
| `ColorMapper.java` | 已核部分 | `world/color_mapper.rs` | 精确 RGBA 匹配，黑色对应空气 |
| `DirectionalItemBuffer.java` | 已核部分 | `world/directional_item_buffer.rs` | 时间和物品两套打包、到期及回滚出队 |
| `Edges.java` | 编译已过 | `world/edges.rs` | 12：半格半径像素多边形与边顺序 |
| `ItemBuffer.java` | 已核部分 | `world/item_buffer.rs` | 时间和物品两套打包、到期及回滚出队 |
| `Tile.java` | 已补待验 | `world/tile.rs`<br>`world/retained_objects.rs` | 15d 已验脚本 block() 查询核心和传送带；另核原地块引用、矿物及相对位置 |
| `TileGen.java` | 整体验收 | `world/tile_gen.rs`<br>`maps/generators/planet_generator.rs`<br>`maps/planet/serpulo_planet_generator.rs` | 构造和重置为石地与两层空气；逐格重置后按地面、覆盖、建筑传实际引用 |
| `Tiles.java` | 已核部分 | `world/tiles.rs` | 索引、临时层与火焰、积液引用 |
| `WorldContext.java` | 已补待验 | `io/map_io.rs`<br>`io/save_runtime.rs` | 编辑器非地图上下文及事件，地图、世界和存档分开承接接口 |
| `WorldParams.java` | 整体验收 | `world/world_params.rs`<br>`core/sector_loader.rs`<br>`maps/generators/file_map_generator.rs` | 种子偏移和核心覆盖默认 0，saveInfo 为 true；核编辑器、星区保存和文件地图入口 |

#### `core/src/mindustry/world/blocks/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Attributes.java` | 编译已过 | `world/blocks/attributes.rs`<br>`game/rules_json.rs` | 11：注册顺序、键过滤和 Arc 值转换 |
| `Autotiler.java` | 编译已过 | `world/blocks/autotiler.rs`<br>`world/blocks/plan_autotiler.rs` | 09：实物输出连接；另核计划覆盖、四向和蓝图临时空气地块坐标 |
| `ConstructBlock.java` | 已补待验 | `world/blocks/construct_block.rs`<br>`core/world.rs` | 11 已验 Duo 施工、扣费及完成；另补退料、取整、寻路刷新和移除时序 |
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
| `Accelerator.java` | 已补待验 | `world/blocks/campaign/accelerator.rs`<br>`@desktop/launch_render.rs`<br>`@desktop/native_ui_scene.rs` | 战役配置样式、禁用提示和取消选择，修正加速器进入目标星区来源 |
| `LandingPad.java` | 已补待验 | `world/blocks/campaign/landing_pad.rs`<br>`world/consumers/landing_pad_liquid.rs` | 战役配置样式、禁用提示和取消选择，修正加速器进入目标星区来源 |
| `LaunchPad.java` | 已补待验 | `world/blocks/logic/runtime.rs`<br>`world/blocks/campaign/launch_pad.rs` | 战役配置样式、禁用提示和取消选择，修正加速器进入目标星区来源 |

#### `core/src/mindustry/world/blocks/defense/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AutoDoor.java` | 已补待验 | `world/blocks/defense/auto_door.rs`<br>`net/call.rs` | 连锁和广播已核；补计时器补丁、变体和图标 |
| `BaseShield.java` | 编译已过 | `world/blocks/defense/base_shield.rs`<br>`world/blocks/defense/leaf_context.rs` | 12：同 ID 弹拦截及吸收保留原对象 |
| `BuildTurret.java` | 已补待验 | `world/blocks/defense/build_turret.rs`<br>`world/blocks/defense/build_turret_context.rs` | 计划及存档已核；补内部单位注册时机、主变体与图标 |
| `Door.java` | 已补待验 | `world/blocks/defense/door.rs`<br>`world/blocks/defense/door_context.rs` | 连锁和广播已核；补计时器补丁、变体和图标 |
| `ForceProjector.java` | 已补待验 | `world/blocks/defense/force_projector.rs`<br>`modding/patch_defense.rs` | 08、12 已编译破盾及同 ID 吸收；另补雾区和 timerUse |
| `MendProjector.java` | 已补待验 | `world/blocks/defense/mend_projector.rs`<br>`modding/patch_defense.rs` | 压制、充能和治疗已核；补周期、增益和 timerUse |
| `OverdriveProjector.java` | 已补待验 | `world/blocks/defense/overdrive_projector.rs`<br>`modding/patch_defense.rs` | 效率与相织增益；补物品增益及消耗周期面板 |
| `Radar.java` | 已补待验 | `world/blocks/defense/radar.rs`<br>`world/blocks/defense/leaf_context.rs` | 雾区半径和存档已核；补主变体与图标加载 |
| `RegenProjector.java` | 已补待验 | `world/blocks/defense/regen_projector.rs`<br>`world/blocks/defense/leaf_context.rs` | 共享治疗、消耗周期面板及图标不旋转 |
| `ShieldWall.java` | 已补待验 | `world/blocks/defense/shield_wall.rs`<br>`modding/patch_defense.rs` | 八邻同队同块位图改为变化时重建；盾值、破盾恢复及存档另核 |
| `ShockMine.java` | 已补待验 | `world/blocks/defense/shock_mine.rs`<br>`world/blocks/defense/leaf_context.rs` | 已核触发及弹体；补闪电数量、伤害、颜色及 timerDamage |
| `ShockwaveTower.java` | 已补待验 | `world/blocks/defense/shockwave_tower.rs`<br>`world/blocks/defense/leaf_context.rs` | 12 已编译同 ID 拦截；另补 timerCheck |
| `TargetDummy.java` | 已补待验 | `world/blocks/defense/target_dummy.rs`<br>`ui/fragments/block_config_fragment.rs` | 放置、移动、建造及蓝图叠加所选单位图标，补 dpsUpdateTime |
| `Thruster.java` | 已补待验 | `world/blocks/defense/thruster.rs` | 八邻同队同块位图、图标变体及旋转，续核后改 suffix |
| `Wall.java` | 已补待验 | `world/blocks/defense/wall.rs`<br>`modding/patch_defense.rs` | 八邻同队同块位图改为变化时重建；盾值、破盾恢复及存档另核 |

#### `core/src/mindustry/world/blocks/defense/turrets/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BaseTurret.java` | 已补待验 | `world/blocks/defense/turrets/base_turret.rs`<br>`modding/patch_turrets.rs` | 补载荷内独立炮塔状态读写 |
| `ContinuousLiquidTurret.java` | 已补待验 | `world/blocks/defense/turrets/continuous_liquid_turret.rs` | 光束时序及冷却已核；新改引用实际创建的弹体而非同 ID 对象 |
| `ContinuousTurret.java` | 编译已过 | `world/blocks/defense/turrets/continuous_turret.rs` | 13：光束保留实际创建的弹体而非同 ID 对象；已核时序及冷却 |
| `ItemTurret.java` | 已验局部 | `world/blocks/defense/turrets/item_turret.rs`<br>`modding/patch_turrets.rs` | 11：Duo 投入 15 铜得到 30 发；另核弹药栈及 v1、v2 |
| `LaserTurret.java` | 编译已过 | `world/blocks/defense/turrets/laser_turret.rs` | 13：光束保留实际创建的弹体而非同 ID 对象；已核时序及冷却 |
| `LiquidTurret.java` | 编译已过 | `world/blocks/defense/turrets/runtime.rs`<br>`world/blocks/defense/turrets/liquid_turret.rs` | 08：灭火目标保留至重选；已核射击队列、冷却和同步 |
| `PayloadAmmoTurret.java` | 编译已过 | `world/blocks/defense/turrets/payload_ammo_turret.rs` | 12：弹药条及当前弹种感知；核持有和卸载优先级 |
| `PointDefenseTurret.java` | 已补待验 | `world/blocks/defense/turrets/point_defense_turret.rs`<br>`modding/patch_turrets.rs` | 12 已编译同 ID 拦截；另补 timerTarget、主变体与图标 |
| `PowerTurret.java` | 已核部分 | `world/blocks/defense/turrets/power_turret.rs`<br>`modding/patch_turrets.rs` | 供电及感知 |
| `ReloadTurret.java` | 已补待验 | `world/blocks/defense/turrets/reload_turret.rs`<br>`modding/patch_turrets.rs` | 补载荷内独立炮塔状态读写 |
| `TractorBeamTurret.java` | 已补待验 | `world/blocks/defense/turrets/tractor_beam_turret.rs` | 接实际状态伤害、破盾事件、变体及图标 |
| `Turret.java` Δ | 已补待验 | `world/blocks/defense/turrets/runtime.rs`<br>`world/blocks/defense/turrets/turret.rs` | 08 已编译灭火目标；另补真实所有者与射手、timerTarget |

#### `core/src/mindustry/world/blocks/distribution/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ArmoredConveyor.java` | 编译已过 | `content/blocks.rs`<br>`world/blocks/distribution/armored_conveyor.rs` | 08：速度 0.0801；另核侧入限制 |
| `BufferedItemBridge.java` | 已核部分 | `world/blocks/distribution/buffered_item_bridge.rs`<br>`world/blocks/distribution/transport_update_refs.rs` | 缓冲、定时入桥转发及断链倾倒 |
| `ChainedBuilding.java` | 编译已过 | `world/blocks/distribution/chained_building.rs` | 12：传送带取 nextc，管道按 nearby 取下一格 |
| `Conveyor.java` | 编译已过 | `world/blocks/distribution/transport_update_refs.rs`<br>`world/blocks/distribution/conveyor.rs` | 12、13：堵塞和横移，读档立即步进含休眠、禁用及载荷 |
| `DirectionBridge.java` | 编译已过 | `world/blocks/distribution/direction_bridge.rs`<br>`graphics/building_selection.rs` | 13：选中层读原建筑；核最近同队、占位和计划桥段 |
| `DirectionLiquidBridge.java` | 编译已过 | `world/blocks/production/runtime.rs`<br>`world/blocks/distribution/direction_liquid_bridge.rs` | 08：定向液体运输；已核桥占用与输出端 |
| `DirectionalUnloader.java` | 编译已过 | `content/blocks.rs`<br>`world/blocks/distribution/directional_unloader.rs` | 12：多格相邻寻址及移动状态，修正负向偶数尺寸边界 |
| `Duct.java` | 编译已过 | `world/blocks/distribution/duct.rs`<br>`world/blocks/plan_autotiler.rs` | 12：多格相邻寻址及移动状态，修正负向偶数尺寸边界 |
| `DuctBridge.java` | 编译已过 | `world/blocks/distribution/duct_bridge.rs`<br>`world/blocks/distribution/transport_update_refs.rs` | 12：多格相邻寻址及移动状态，修正负向偶数尺寸边界 |
| `DuctJunction.java` | 已核部分 | `world/blocks/distribution/duct_junction.rs`<br>`world/blocks/distribution/render.rs` | 四向缓冲、读档和取出 |
| `DuctRouter.java` | 编译已过 | `content/blocks.rs`<br>`world/blocks/distribution/duct_router.rs` | 12：按原版允许逻辑配置 |
| `ItemBridge.java` | 已补待验 | `world/blocks/distribution/item_bridge.rs`<br>`world/blocks/distribution/bridge_render.rs` | 12 已编译暖机及箭头；新增保留选中建筑、lastBuild 清理 |
| `Junction.java` | 已核部分 | `world/blocks/distribution/junction.rs`<br>`world/blocks/distribution/metadata.rs` | 四向缓冲、读档和取出 |
| `MassDriver.java` | 编译已过 | `entities/combat_world/mass_driver.rs`<br>`world/blocks/distribution/mass_driver.rs` | 13：严格射程、点击边界、原物体引用与相对配置；已核队列收发和读写 |
| `OverflowDuct.java` | 编译已过 | `world/blocks/distribution/overflow_duct.rs`<br>`world/blocks/distribution/plan_render.rs` | 12：多格相邻寻址及移动状态，修正负向偶数尺寸边界 |
| `OverflowGate.java` | 已核部分 | `world/blocks/distribution/overflow_gate.rs`<br>`world/blocks/distribution/transfer_refs.rs` | 溢出与反转 |
| `Router.java` | 已核部分 | `world/blocks/distribution/router.rs`<br>`world/blocks/distribution/router_control.rs` | 按物品轮询与人工控制 |
| `Sorter.java` | 已核部分 | `world/blocks/distribution/sorter.rs`<br>`ui/fragments/block_config_fragment.rs` | 直行与两侧交替 |
| `StackConveyor.java` | 编译已过 | `world/blocks/distribution/stack_conveyor.rs`<br>`world/blocks/construct_overwrite.rs` | 12：多格相邻寻址及移动状态，修正负向偶数尺寸边界 |
| `StackRouter.java` | 编译已过 | `content/blocks.rs`<br>`world/blocks/distribution/stack_router.rs` | 12：按原版允许逻辑配置 |

#### `core/src/mindustry/world/blocks/environment/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AirBlock.java` | 已补待验 | `world/blocks/environment/air_block.rs` | 仅边缘绘制已核；按原版不运行通用初始方法 |
| `CharacterOverlay.java` | 编译已过 | `world/blocks/environment/character_overlay.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 13：配置共享及拾取；已核字符位域、符文和 UTF-16 |
| `Cliff.java` | 已核部分 | `world/blocks/environment/cliff.rs` | 凸缘图层及地图着色 |
| `ColoredFloor.java` | 已补待验 | `world/blocks/environment/colored_floor.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 主体绘制已核，改为统一末端初始化 |
| `ColoredWall.java` | 已核部分 | `world/blocks/environment/colored_wall.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 完整 extraData 标志比较 |
| `EmptyFloor.java` | 已核部分 | `world/blocks/environment/empty_floor.rs`<br>`graphics/floor_renderer.rs` | 实心、不可放置、无阴影，不绘本体，仍绘边缘及非空气覆盖层 |
| `Floor.java` | 已补待验 | `world/blocks/environment/floor.rs`<br>`graphics/floor_renderer.rs` | 混边、变体和覆盖已核；末端初始化解析墙体与装饰 |
| `OreBlock.java` | 已补待验 | `world/blocks/environment/ore_block.rs` | 13 已编译物品名；末端初始化重取实际物品 |
| `OverlayFloor.java` | 已核部分 | `world/blocks/environment/overlay_floor.rs` | 地面覆盖、壁矿、图标阴影和本地化 |
| `Prop.java` | 已核部分 | `world/blocks/environment/prop.rs` | 可破坏、瞬拆、始终允许替换；移动破坏和效果，按地块位置选变体 |
| `RemoveOre.java` | 已核部分 | `world/blocks/environment/remove_ore.rs`<br>`world/blocks/environment/plan_render.rs` | 清除与预览 |
| `RemoveWall.java` | 已核部分 | `world/blocks/environment/remove_wall.rs`<br>`world/blocks/environment/plan_render.rs` | 清除与预览 |
| `RuneOverlay.java` | 编译已过 | `world/blocks/environment/rune_overlay.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 13：配置共享及拾取；已核字符位域、符文和 UTF-16 |
| `SeaBush.java` | 编译已过 | `world/blocks/environment/sea_bush.rs` | 13：首变体基图、阴影中心、贴墙裁切及像素标尺 |
| `Seaweed.java` | 编译已过 | `world/blocks/environment/seaweed.rs` | 13：四角旋转、动态变形与 UV 顺序 |
| `ShallowLiquid.java` | 已核部分 | `world/blocks/environment/shallow_liquid.rs`<br>`world/blocks/environment/icons.rs` | 液体图标混合 |
| `SpawnBlock.java` | 已核部分 | `world/blocks/environment/spawn_block.rs`<br>`graphics/floor_renderer.rs` | 仅在编辑器显示 |
| `StaticProp.java` | 已核部分 | `world/blocks/environment/static_prop.rs` | 继承 Prop 初值，关闭动态绘制、启用缓存 |
| `StaticTree.java` | 编译已过 | `world/blocks/environment/static_tree.rs` | 13：首变体基图、阴影中心、贴墙裁切及像素标尺 |
| `StaticWall.java` | 已核部分 | `world/blocks/environment/static_wall.rs`<br>`graphics/block_renderer.rs` | 自动拼接和大型分片 |
| `SteamVent.java` | 已核部分 | `world/blocks/environment/steam_vent.rs`<br>`world/blocks/environment/runtime.rs` | 3×3 中心索引及右上绘制位置 |
| `TallBlock.java` | 已补待验 | `world/blocks/environment/tall_block.rs` | 主体绘制已核，改为统一末端初始化 |
| `TiledFloor.java` | 已补待验 | `world/blocks/environment/tiled_floor.rs` | 最大拼接与旧根刷新，服务端跳过客户端缓存 |
| `TiledWall.java` | 已补待验 | `world/blocks/environment/tiled_wall.rs` | 最大拼接与旧根刷新，服务端跳过客户端缓存 |
| `TreeBlock.java` | 编译已过 | `world/blocks/environment/tree_block.rs` | 13：四角旋转、动态变形与 UV 顺序 |
| `WobbleProp.java` | 编译已过 | `world/blocks/environment/wobble_prop.rs` | 13：四角旋转、动态变形与 UV 顺序 |

#### `core/src/mindustry/world/blocks/heat/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `HeatBlock.java` | 已核部分 | `world/blocks/heat/heat_block.rs` | 接口与运行态热传递 |
| `HeatConductor.java` | 已补待验 | `world/blocks/heat/heat_conductor.rs`<br>`ui/fragments/building_bars/heat.rs` | 循环、接触、分流和感知已核；改总进度为游戏时间 |
| `HeatConsumer.java` | 已核部分 | `world/blocks/heat/heat_consumer.rs` | 接口与运行态热传递 |
| `HeatProducer.java` | 编译已过 | `world/blocks/heat/heat_producer.rs`<br>`world/blocks/production/runtime.rs` | 06：热量渐变同步应用全局及局部 delta |

#### `core/src/mindustry/world/blocks/legacy/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `LegacyBlock.java` | 已核部分 | `world/blocks/legacy.rs`<br>`core/world.rs` | 地图结束载入时默认移除 |
| `LegacyCommandCenter.java` | 已核部分 | `world/blocks/legacy.rs`<br>`io/building_save.rs` | 旧数据读一字节，写回附零；加载后按旧建筑处理 |
| `LegacyMechPad.java` | 已核部分 | `world/blocks/legacy.rs`<br>`io/building_save.rs` | 更新、供电及旧版附加 3 个浮点数读取；无对应新增写入 |
| `LegacyUnitFactory.java` | 已核部分 | `world/blocks/legacy.rs`<br>`io/building_save.rs` | 旧计数和替换时保留队伍、朝向 |

#### `core/src/mindustry/world/blocks/liquid/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ArmoredConduit.java` | 已核部分 | `world/blocks/liquid/armored_conduit.rs`<br>`modding/liquid_content.rs` | 侧面准入和非贴邻例外 |
| `Conduit.java` | 已核部分 | `world/blocks/liquid/conduit.rs`<br>`modding/liquid_content.rs` | 休眠、朝向、流速与转角绘制 |
| `LiquidBlock.java` | 已补待验 | `world/blocks/liquid/liquid_block.rs`<br>`modding/liquid_content.rs` | 液体切片保留小数 UV；显示尺寸按像素取整后缩放，透明度钳制 |
| `LiquidBridge.java` | 已补待验 | `world/blocks/liquid/liquid_bridge.rs`<br>`world/blocks/distribution/transport_update_refs.rs` | 液体切片保留小数 UV；显示尺寸按像素取整后缩放，透明度钳制 |
| `LiquidJunction.java` | 已核部分 | `world/blocks/liquid/liquid_junction.rs`<br>`modding/liquid_content.rs` | 递归出口和停用 |
| `LiquidRouter.java` | 已核部分 | `world/blocks/liquid/liquid_router.rs`<br>`modding/liquid_content.rs` | 混液阈值与倾倒 |

#### `core/src/mindustry/world/blocks/logic/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `CanvasBlock.java` | 已核部分 | `world/blocks/logic/canvas_block.rs`<br>`@desktop/logic_gpu.rs` | 位序、索引、调色板、蓝图拼接、压缩读写、上传及配置尺寸 |
| `LogicBlock.java` Δ | 已补待验 | `world/blocks/logic/logic_block.rs`<br>`world/blocks/logic/selection.rs`<br>`world/blocks/logic/lifecycle.rs` | 13 已编译禁用者同步；另补蓝图链接共享及旋转，续核字符和 UTF-16 配置 |
| `LogicDisplay.java` Δ | 已补待验 | `world/blocks/logic/logic_display.rs`<br>`@desktop/logic_payload_gpu.rs` | 08 已编译纹理；补普通和载荷首帧命令、拼接切片、标记、ABGR 及线形；待验字体 |
| `MemoryBlock.java` | 已补待验 | `world/blocks/logic/memory_block.rs`<br>`logic/value_io.rs` | 容量、载荷中的实际槽位读回，afterReadAll 只解顶层单位和建筑引用 |
| `MessageBlock.java` | 已补待验 | `world/blocks/logic/message_block.rs`<br>`@desktop/native_building_config.rs` | 移动端编辑保留原多行及内容长度上限，提交前读取实际建筑内容比较 |
| `SwitchBlock.java` | 已补待验 | `world/blocks/logic/switch_block.rs`<br>`ui/fragments/block_config_fragment.rs` | 10 已编译特权拆除；新增启用叠图、点击音效与交互判定 |
| `TileableLogicDisplay.java` | 已补待验 | `world/blocks/logic/tileable_logic_display.rs`<br>`world/blocks/logic/logic_display.rs`<br>`@desktop/logic_payload_gpu.rs` | 08 已编译纹理；补普通和载荷首帧命令、拼接切片、标记、ABGR 及线形；待验字体 |

#### `core/src/mindustry/world/blocks/payloads/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockProducer.java` | 编译已过 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/payloads/block_producer.rs` | 13：悬停面板显示进度、上限、材料和载荷；嵌套计划补丁 |
| `BuildPayload.java` | 已补待验 | `entities/comp/payload_comp.rs`<br>`world/blocks/payloads/build_payload.rs` | 读取时共用世界、帧及随机数；新增先分配建筑 ID，再创建初始独立电网 |
| `Constructor.java` | 已补待验 | `graphics/building_selection.rs`<br>`world/blocks/payloads/constructor.rs` | 新加产物与装配范围高亮；前两类已核配置、消耗和计划 |
| `Payload.java` | 已补待验 | `world/blocks/payloads/payload.rs`<br>`@desktop/native_payload_draw.rs` | 11 已编译销毁；另接多类载荷更新，已核类型、递归读写和空地块还原 |
| `PayloadBlock.java` | 编译已过 | `world/blocks/payloads/payload_block.rs`<br>`world/blocks/payloads/update.rs`<br>`world/blocks/logic/runtime.rs` | 09：按实际建筑分派进度与载荷感知；另核传送带进出及步进 |
| `PayloadConveyor.java` | 已补待验 | `world/blocks/payloads/payload_conveyor.rs`<br>`world/blocks/payloads/update.rs`<br>`world/blocks/logic/runtime.rs` | 13 已编译载荷传输；另补实际接收者更新、移动、裁剪与像素定位 |
| `PayloadDeconstructor.java` | 已补待验 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/payloads/payload_deconstructor.rs` | 13 已编译材料和进度面板；另补按地块释放液池，续核地图外的空地块 |
| `PayloadLoader.java` | 编译已过 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/payloads/payload_loader.rs` | 13：悬停面板显示进度、上限、材料和载荷；嵌套计划补丁 |
| `PayloadMassDriver.java` | 已补待验 | `world/blocks/payloads/payload_mass_driver.rs`<br>`ui/fragments/block_config_fragment.rs` | 12、13 已编译连线、射手及延迟释放；另补等待队列验证和图标轮廓 |
| `PayloadRouter.java` | 已补待验 | `world/blocks/payloads/payload_router.rs`<br>`world/blocks/payloads/update.rs`<br>`graphics/building_selection.rs` | 13 已编译载荷传输；另补实际接收者更新、移动、裁剪与像素定位 |
| `PayloadSource.java` | 已补待验 | `ui/fragments/plan_config_fragment.rs`<br>`world/blocks/payloads/payload_source.rs` | 配置、命令、缩放、读回及创建事件已核；新增动态补丁 |
| `PayloadUnloader.java` | 编译已过 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/payloads/payload_unloader.rs` | 13：悬停面板显示进度、上限、材料和载荷；嵌套计划补丁 |
| `PayloadVoid.java` | 已补待验 | `world/blocks/payloads/payload_void.rs`<br>`world/blocks/payloads/render.rs` | 消除器字段纳入动态补丁；已核移入、效率、特效、声音及消除 |
| `UnitPayload.java` | 已核部分 | `world/blocks/payloads/unit_payload.rs`<br>`graphics/payload_renderer.rs` | 已核死亡空回调、警告、阴影、卸载容量及碰撞、客户端分支、入组与事件次序 |

#### `core/src/mindustry/world/blocks/power/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Battery.java` | 已补待验 | `world/blocks/power/battery.rs`<br>`world/blocks/construct_overwrite.rs` | 替换与状态已核；另接载入时图标轮廓 |
| `BeamNode.java` | 已补待验 | `world/blocks/power/beam_node.rs`<br>`ui/fragments/building_bars/power.rs` | 已核搜索与放置；改为共用实际载荷电网对象 |
| `ConsumeGenerator.java` | 已核部分 | `world/blocks/power/consume_generator.rs`<br>`ui/fragments/building_bars/power.rs` | 效率、液体、燃料及存档 |
| `HeaterGenerator.java` | 已核部分 | `world/blocks/power/heater_generator.rs`<br>`ui/fragments/building_bars/power.rs` | 效率、液体、燃料及存档 |
| `ImpactReactor.java` | 已补待验 | `world/blocks/power/impact_reactor.rs`<br>`ui/fragments/building_bars/power.rs` | 地面行为已核；另接载荷更新、伤害及燃料和使用计时器补丁 |
| `LightBlock.java` | 已补待验 | `world/blocks/power/light_block.rs`<br>`@desktop/logic_gpu.rs` | 11 已编译颜色及小地图；另改所有配置同步刷新 |
| `LongPowerNode.java` | 已核部分 | `world/blocks/power/long_power_node.rs`<br>`world/blocks/distribution/plan_render.rs` | 候选搜索、配置、放置及连接方向 |
| `NuclearReactor.java` | 已补待验 | `world/blocks/power/nuclear_reactor.rs`<br>`ui/fragments/building_bars/power.rs` | 地面行为已核；另接载荷更新、伤害及燃料和使用计时器补丁 |
| `PowerBlock.java` | 已补待验 | `world/blocks/power/power_block.rs` | 补模组纯基础建筑 revision 0 读写 |
| `PowerDiode.java` | 已补待验 | `world/blocks/power/power_diode.rs`<br>`ui/fragments/building_bars/diode.rs` | 地面行为已核；另接携带更新、反应堆伤害及二极管取向 |
| `PowerDistributor.java` | 已补待验 | `world/blocks/power/power_distributor.rs` | 补模组纯基础建筑 revision 0 读写 |
| `PowerGenerator.java` | 已补待验 | `world/blocks/power/power_generator.rs`<br>`@desktop/map_assets_icons.rs` | 已核效率、燃料、存档；延迟点火改用原地块 |
| `PowerGraph.java` | 已补待验 | `world/blocks/power/power_graph.rs`<br>`world/blocks/power/demand.rs`<br>`world/blocks/power/runtime.rs` | 独立更新者实体、组成员和顺序，载荷及放置、编辑器、合并拆分、重建和清场 |
| `PowerNode.java` | 已补待验 | `world/blocks/power/power_node.rs`<br>`graphics/building_selection.rs` | 共用实际载荷电网、绘制建筑变体与旋转队色 |
| `SolarGenerator.java` | 已核部分 | `world/blocks/power/solar_generator.rs`<br>`world/blocks/power/payload.rs` | 禁用、环境光及太阳倍率 |
| `ThermalGenerator.java` | 已补待验 | `world/blocks/power/thermal_generator.rs`<br>`world/blocks/distribution/metadata.rs` | 液体、产热、特效及拾取已核；补实际占地范围 |
| `VariableReactor.java` | 已核部分 | `world/blocks/power/variable_reactor.rs`<br>`ui/fragments/building_bars/power.rs` | 热量、产出、爆炸、事件和绘制 |

#### `core/src/mindustry/world/blocks/production/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AttributeCrafter.java` | 编译已过 | `world/blocks/production/attribute_crafter.rs`<br>`ui/fragments/building_bars/crafters.rs` | 09：地形产量及效率面板，另核效率、产量及放置 |
| `BeamDrill.java` Δ | 已补待验 | `world/blocks/production/beam_drill.rs`<br>`world/blocks/production/render.rs` | 05 已编译光束；新增首次扫描、火星角度及原建筑 0 号计时器倾倒 |
| `BurstDrill.java` | 已补待验 | `world/blocks/production/burst_drill.rs`<br>`ui/fragments/building_bars/mining.rs` | 选矿、预热、增压和光效已核；改用原建筑 0 号计时器倾倒 |
| `Drill.java` | 已补待验 | `world/blocks/production/drill.rs`<br>`ui/fragments/building_bars/mining.rs` | 选矿、预热、增压和光效已核；改用原建筑 0 号计时器倾倒 |
| `Fracker.java` | 已核部分 | `world/blocks/production/fracker.rs`<br>`ui/fragments/building_bars/mining.rs` | 地形及分数、油井耗材、满仓 |
| `GenericCrafter.java` | 已补待验 | `world/blocks/production/generic_crafter.rs`<br>`ui/fragments/building_bars/crafters.rs` | 出入和容量已核；旋转、导管方向及按原建筑 0 号计时器倾倒 |
| `HeatCrafter.java` | 已核部分 | `world/blocks/production/heat_crafter.rs`<br>`ui/fragments/building_bars/heat.rs` | 热量、过热效率上限、状态提示和热源消费条件 |
| `Incinerator.java` | 已核部分 | `world/blocks/production/incinerator.rs`<br>`world/blocks/production/render.rs` | 开关、吞吐和效果 |
| `ItemIncinerator.java` | 已核部分 | `world/blocks/production/item_incinerator.rs`<br>`world/blocks/production/render.rs` | 开关、吞吐和效果 |
| `Pump.java` | 已核部分 | `world/blocks/production/pump.rs`<br>`ui/fragments/building_bars/mining.rs` | 地形及分数、油井耗材、满仓 |
| `Separator.java` | 已补待验 | `world/blocks/production/separator.rs`<br>`ui/fragments/building_bars/crafters.rs` | 种子、随机产物、输入缓存和存档已核；修正倾倒计时器 |
| `SingleBlockProducer.java` | 已核部分 | `world/blocks/production/single_block_producer.rs` | 产物与载荷运行接线 |
| `SolidPump.java` | 已核部分 | `world/blocks/production/solid_pump.rs`<br>`ui/fragments/building_bars/mining.rs` | 地形及分数、油井耗材、满仓 |
| `WallCrafter.java` | 已补待验 | `world/blocks/production/wall_crafter.rs`<br>`ui/fragments/building_bars/mining.rs` | 09 已编译墙体及统计；另改倾倒计时器和 timerUse |

#### `core/src/mindustry/world/blocks/sandbox/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ItemSource.java` | 编译已过 | `content/blocks.rs`<br>`world/blocks/sandbox/item_source.rs` | 12：按原版允许逻辑配置 |
| `ItemVoid.java` | 已核部分 | `world/blocks/sandbox/item_void.rs`<br>`modding/block_content/logistics.rs` | 独立吞吐统计不入存档 |
| `LiquidSource.java` | 编译已过 | `content/blocks.rs`<br>`world/blocks/sandbox/liquid_source.rs` | 12：按原版允许逻辑配置 |
| `LiquidVoid.java` | 已核部分 | `world/blocks/sandbox/liquid_void.rs`<br>`modding/block_content/logistics.rs` | 放置清液与吞吐统计 |
| `PowerSource.java` | 已核部分 | `world/blocks/sandbox/power_source.rs`<br>`modding/block_content/power.rs` | 邻居更新许可及断电归零 |
| `PowerVoid.java` | 已核部分 | `world/blocks/sandbox/power_void.rs`<br>`modding/block_content/power.rs` | 电能消耗与统计移除 |

#### `core/src/mindustry/world/blocks/storage/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `CoreBlock.java` Δ | 已补待验 | `world/blocks/storage/core_block.rs`<br>`world/blocks/distribution/runtime.rs` | 已核升级和物资；另按实际核心组检查升级和最后一座拆除 |
| `StorageBlock.java` | 已补待验 | `world/blocks/storage/storage_block.rs`<br>`modding/block_content/storage.rs` | 共享仓储及容量已核；按原建筑的对面边缘产生焚烧效果 |
| `Unloader.java` | 编译已过 | `world/blocks/storage/unloader.rs`<br>`modding/block_content/storage.rs` | 13：后进先出复用 ContainerStat 并保留 lastUsed；核筛选及读写 |

#### `core/src/mindustry/world/blocks/units/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Reconstructor.java` | 编译已过 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/units/reconstructor.rs` | 13：悬停面板显示进度、上限、材料和载荷；嵌套计划补丁 |
| `RepairTower.java` | 已核部分 | `world/blocks/units/repair_tower.rs`<br>`world/blocks/units/repair_tower_render.rs` | 索敌治疗时序、配置和渲染 |
| `RepairTurret.java` | 已核部分 | `world/blocks/units/repair_turret.rs`<br>`world/blocks/units/repair_turret_content.rs` | 索敌治疗时序、配置和渲染 |
| `UnitAssembler.java` Δ | 编译已过 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/units/unit_assembler.rs` | 13：悬停面板显示进度、上限、材料和载荷；嵌套计划补丁 |
| `UnitAssemblerModule.java` | 已补待验 | `graphics/building_selection.rs`<br>`world/blocks/units/unit_assembler_module.rs` | 新加产物与装配范围高亮；前两类已核配置、消耗和计划 |
| `UnitBlock.java` | 已核部分 | `world/blocks/units/unit_block.rs`<br>`net/call.rs` | 主更新、配置、消耗、计划、读写及事件路径 |
| `UnitCargoLoader.java` | 编译已过 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/units/unit_cargo_loader.rs` | 12、13：readUnitId、进度、上限和动态补丁 |
| `UnitCargoUnloadPoint.java` | 已核部分 | `world/blocks/units/unit_cargo_unload_point.rs`<br>`graphics/building_selection.rs` | 装卸、离线容量、配置和渲染 |
| `UnitFactory.java` | 编译已过 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/units/unit_factory.rs` | 13：悬停面板显示进度、上限、材料和载荷；嵌套计划补丁 |

#### `core/src/mindustry/world/consumers/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Consume.java` | 编译已过 | `world/consumers/consume.rs` | 13：逐对象保留可选性、倍率及触发顺序，续验需求格 |
| `ConsumeCoolant.java` | 已补待验 | `world/consumers/consume_coolant.rs` | 资料面板按条件和解锁状态过滤需求，修正排列与间距 |
| `ConsumeItemCharged.java` | 已补待验 | `world/consumers/consume_item_charged.rs` | 资料面板按条件和解锁状态过滤需求，修正排列与间距 |
| `ConsumeItemDynamic.java` | 编译已过 | `world/consumers/consume_dynamic.rs`<br>`world/consumers/consumption_inputs.rs` | 13：逐对象保留可选性、倍率及触发顺序，续验需求格 |
| `ConsumeItemEfficiency.java` | 已补待验 | `world/consumers/consume_item_efficiency.rs` | 资料面板按条件和解锁状态过滤需求，修正排列与间距 |
| `ConsumeItemExplode.java` | 已核部分 | `world/consumers/consume_item_explode.rs`<br>`world/consumers/consumption_pass.rs` | 爆炸概率、伤害、特效和触发顺序 |
| `ConsumeItemExplosive.java` | 已补待验 | `world/consumers/consume_item_explosive.rs` | 资料面板按条件和解锁状态过滤需求，修正排列与间距 |
| `ConsumeItemFilter.java` | 已补待验 | `world/consumers/consume_item_filter.rs` | 资料面板按条件和解锁状态过滤需求，修正排列与间距 |
| `ConsumeItemFlammable.java` | 已补待验 | `world/consumers/consume_item_flammable.rs` | 资料面板按条件和解锁状态过滤需求，修正排列与间距 |
| `ConsumeItemList.java` | 已补待验 | `world/consumers/consume_item_list.rs` | 资料面板按条件和解锁状态过滤需求，修正排列与间距 |
| `ConsumeItemRadioactive.java` | 已补待验 | `world/consumers/consume_item_radioactive.rs` | 资料面板按条件和解锁状态过滤需求，修正排列与间距 |
| `ConsumeItems.java` | 编译已过 | `world/consumers/consume_items.rs` | 13：逐对象保留可选性、倍率及触发顺序，续验需求格 |
| `ConsumeLiquid.java` | 已核部分 | `world/consumers/consume_liquid.rs` | 可用液量、过滤与实际消耗顺序 |
| `ConsumeLiquidBase.java` | 已核部分 | `world/consumers/consume_liquid.rs`<br>`world/consumers/consume_liquid_filter.rs` | 可用液量、过滤与实际消耗顺序 |
| `ConsumeLiquidFilter.java` | 已补待验 | `world/consumers/consume_liquid_filter.rs` | 资料面板按条件和解锁状态过滤需求，修正排列与间距 |
| `ConsumeLiquidFlammable.java` | 已补待验 | `world/consumers/consume_liquid_flammable.rs` | 资料面板按条件和解锁状态过滤需求，修正排列与间距 |
| `ConsumeLiquids.java` | 编译已过 | `world/consumers/consume_liquids.rs` | 13：逐对象保留可选性、倍率及触发顺序，续验需求格 |
| `ConsumeLiquidsDynamic.java` | 编译已过 | `world/consumers/consume_dynamic.rs`<br>`world/consumers/consumption_inputs.rs` | 13：逐对象保留可选性、倍率及触发顺序，续验需求格 |
| `ConsumePayloadDynamic.java` | 编译已过 | `world/consumers/consume_dynamic.rs`<br>`world/consumers/consumption_inputs.rs` | 13：逐对象保留可选性、倍率及触发顺序，续验需求格 |
| `ConsumePayloadFilter.java` | 已补待验 | `world/consumers/consume_dynamic.rs`<br>`world/consumers/consumption_inputs.rs` | 按实际对象、倍率和顺序消费；补资料面板五列载荷 |
| `ConsumePayloads.java` Δ | 已补待验 | `world/consumers/consume_dynamic.rs`<br>`world/consumers/consumption_inputs.rs` | 消费倍率、五列资料面板及补丁持有真实载荷需求引用 |
| `ConsumePower.java` | 已补待验 | `world/consumers/consume_power.rs`<br>`world/blocks/power/demand.rs`<br>`world/blocks/power/runtime.rs` | 逐消费对象保留可选性、倍率和触发顺序；续核需求格展示 |
| `ConsumePowerCondition.java` | 已核部分 | `world/consumers/consume_power.rs` | 按条件判断耗电及调用顺序 |
| `ConsumePowerDynamic.java` | 编译已过 | `world/consumers/consume_power.rs`<br>`world/blocks/payloads/stats.rs` | 13：逐对象保留可选性、倍率及触发顺序，续验需求格 |

#### `core/src/mindustry/world/draw/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `DrawArcSmelt.java` | 已补待验 | `world/draw/draw_arc_smelt.rs` | 图标、动画及预热已核；改用原角度查表、向量变换和长度步进 |
| `DrawBlock.java` | 已补待验 | `modding/patch_draw.rs`<br>`world/draw/draw_block.rs` | 12 已编译嵌套补丁；补绘制器校验、主变体、图标覆盖和区域身份，后改 suffix 待核 |
| `DrawBlockParts.java` | 编译已过 | `world/draw/draw_block_parts.rs` | 12、13：嵌套补丁，热光随贴图位置和缩放单次提交 |
| `DrawBlurSpin.java` | 已核部分 | `world/draw/draw_blur_spin.rs` | 预热过 0.7 换模糊图，按总进度自旋，图标取普通图 |
| `DrawBubbles.java` | 已核部分 | `world/draw/draw_bubbles.rs` | 按细节层和预热决定可见性，气泡位置与寿命按建筑 ID 取样 |
| `DrawCells.java` | 已核部分 | `world/draw/draw_cells.rs` | 中间液面、细胞随机时间偏移和色差，半径用 slope 插值 |
| `DrawCircles.java` | 已核部分 | `world/draw/draw_circles.rs` | 按时间错开多圈半径，描边由三次插值和预热控制 |
| `DrawCrucibleFlame.java` | 已核部分 | `world/draw/draw_crucible_flame.rs` | 中心两色火焰、加色混合和 30 粒子，逆进度控制粒子半径 |
| `DrawCultivator.java` | 已核部分 | `world/draw/draw_cultivator.rs` | 位置作随机种子，液面和气泡受预热影响，八边形轮廓 |
| `DrawDefault.java` | 已补待验 | `world/draw/draw_default.rs` | 计划、阵营色、炮台旋转减 90°；补载入主变体及图标 |
| `DrawFade.java` | 已核部分 | `world/draw/draw_fade.rs` | 顶部图层按总进度 3 倍周期、0.6 幅度与预热控制透明度 |
| `DrawFlame.java` | 已核部分 | `world/draw/draw_flame.rs`<br>`world/blocks/production/render.rs` | 加载启用光源并扩裁剪半径；内外火焰、偏移与预热光照 |
| `DrawFrames.java` | 已核部分 | `world/draw/draw_frames.rs` | 总进度按正弦或循环选帧，图标取第 0 帧；内置未直接构造 |
| `DrawGlowRegion.java` | 已核部分 | `world/draw/draw_glow_region.rs` | 预热阈值、正弦透明度、图层及自旋与建筑朝向叠加 |
| `DrawHeatInput.java` | 已补待验 | `world/draw/draw_heat_input.rs` | 按实际热量消费者类型、四面需求绘制 |
| `DrawHeatOutput.java` | 已补待验 | `world/draw/draw_heat_output.rs` | 顶图常绘，仅真正供热者热量为正时发光 |
| `DrawHeatRegion.java` | 已补待验 | `world/draw/draw_heat_region.rs` | 仅受热制造机按需求及图层发光 |
| `DrawLiquidOutputs.java` | 已补待验 | `world/draw/draw_liquid_outputs.rs` | 12 已编译嵌套补丁；追加和替换按实际方块校验绘制器类型，热光仅提交一次 |
| `DrawLiquidRegion.java` | 已核部分 | `world/draw/draw_liquid_region.rs` | 要求启用液体，指定液体或当前液体按容量缩放透明度 |
| `DrawLiquidTile.java` | 已补待验 | `world/draw/draw_liquid_tile.rs`<br>`world/blocks/liquid/liquid_block.rs` | 液体切片保留小数 UV；显示尺寸按像素取整后缩放，透明度钳制 |
| `DrawMulti.java` | 已补待验 | `modding/patch_draw.rs`<br>`world/draw/draw_multi.rs` | 12 已编译嵌套补丁；补绘制器校验、主变体、图标覆盖和区域身份，后改 suffix 待核 |
| `DrawMultiWeave.java` | 已核部分 | `world/draw/draw_multi_weave.rs` | 双速反向旋转叠加脉冲发光，淡入模式省略图标 |
| `DrawParticles.java` | 已核部分 | `world/draw/draw_particles.rs` | 按建筑 ID 生成相位、逆向开关、两种插值与多边形或圆形绘制 |
| `DrawPistons.java` | 已补待验 | `world/draw/draw_pistons.rs` | 图标、动画及预热已核；改用原角度查表、向量变换和长度步进 |
| `DrawPlasma.java` | 已补待验 | `world/draw/draw_plasma.rs` | 粒子和透明度已核；修正世界尺寸不二次缩放及反向插值 |
| `DrawPower.java` | 已核部分 | `world/draw/draw_power.rs` | 电量控制混色或空满图层，非混色且有空图时提供计划及图标 |
| `DrawPulseShape.java` | 已核部分 | `world/draw/draw_pulse_shape.rs`<br>`content/block_defenses.rs` | 按时钟变化描边，方形和四向闭合折线两个分支 |
| `DrawPumpLiquid.java` | 已补待验 | `world/draw/draw_pump_liquid.rs` | 限定抽取泵的 liquidDrop，排除制造机输出 |
| `DrawRegion.java` | 已核部分 | `world/draw/draw_region.rs` | 先按指定名否则按后缀取图，叠加偏移、自旋、朝向及预览旋转 |
| `DrawShape.java` | 已核部分 | `world/draw/draw_shape.rs`<br>`content/block_defenses.rs` | 随总进度旋转的实心多边形，可按预热缩放半径，恢复原图层 |
| `DrawSideRegion.java` | 已核部分 | `world/draw/draw_side_region.rs` | 按朝向切两套顶部图，预览同向，图标固定第一图；内置未直接构造 |
| `DrawSoftParticles.java` | 已补待验 | `world/draw/draw_soft_particles.rs` | 粒子和透明度已核；修正世界尺寸不二次缩放及反向插值 |
| `DrawSpikes.java` | 已补待验 | `world/draw/draw_spikes.rs` | 图标、动画及预热已核；改用原角度查表、向量变换和长度步进 |
| `DrawTurret.java` | 已补待验 | `modding/patch_draw.rs`<br>`world/draw/draw_turret.rs` | 12 已编译嵌套补丁；补绘制器校验、主变体、图标覆盖和区域身份，后改 suffix 待核 |
| `DrawWarmupRegion.java` | 已核部分 | `world/draw/draw_warmup_region.rs` | 顶部图层使用预热和全局时间正弦透明度，计划为空 |
| `DrawWeave.java` | 已补待验 | `world/draw/draw_weave.rs` | 图标、动画及预热已核；改用原角度查表、向量变换和长度步进 |

#### `core/src/mindustry/world/meta/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Attribute.java` | 编译已过 | `world/meta/attribute.rs` | 14：属性名称显示及查找错误；核注册次序和环境值 |
| `BlockFlag.java` | 已核部分 | `world/meta/block_flag.rs` | 18 项与逻辑可见的 10 项 |
| `BlockGroup.java` | 整体验收 | `world/meta/block_group.rs`<br>`world/block.rs`<br>`modding/block_content_fields.rs` | 12 组含 8 个可互换组；同组、尺寸及子类替换条件和模组解析一致 |
| `BlockStatus.java` | 已核部分 | `world/meta/block_status.rs` | 6 种状态及颜色 |
| `BuildVisibility.java` | 已核部分 | `world/meta/build_visibility.rs` | 12 项可见条件 |
| `Env.java` | 已核部分 | `world/meta/env.rs` | 环境位标志和掩码 |
| `Stat.java` | 编译已过 | `world/meta/stat.rs` | 14：名称显示；另核 88 项 ID、名称与类别 |
| `StatCat.java` | 编译已过 | `world/meta/stat_cat.rs` | 14：名称显示；另核 7 类顺序 |
| `StatUnit.java` | 已补待验 | `world/meta/stat_unit.rs` | 27 项单位已核；补 none 单例身份和自定义图标 |
| `StatValue.java` | 已补待验 | `world/meta/stat_value.rs` | 资料面板过滤、解锁及五列载荷；非消费展示待查 |
| `StatValues.java` | 已补待验 | `world/meta/stat_values.rs`<br>`ui/dialogs/content_info_dialog.rs`<br>`world/meta/stat_value.rs` | 武器、冷却、矿速和增幅已核；补消费、单位图标与嵌套弹即时折叠 |
| `Stats.java` | 已核部分 | `world/meta/stats.rs`<br>`ui/dialogs/content_info_dialog.rs` | 排序、添加、移除、替换和提示 |

#### `core/src/mindustry/world/modules/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockModule.java` | 已核部分 | `world/modules/block_module.rs` | 模块的读写及旧格式处理 |
| `ItemModule.java` | 编译已过 | `world/modules/item_module.rs`<br>`modding/script_host/game_objects.rs` | 07、12、13：脚本读写、整数环绕和动态消耗；已核复制及共享 |
| `LiquidModule.java` | 已核部分 | `world/modules/liquid_module.rs`<br>`world/modules/flow.rs` | 流量统计和旧档映射 |
| `PowerModule.java` | 已补待验 | `world/modules/power_module.rs` | 独立更新者实体、组成员和顺序，载荷及放置、编辑器、合并拆分、重建和清场 |

### android

#### `android/src/mindustry/android/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AndroidLauncher.java` | 已补待验 | `@android/android_launcher.rs`<br>`@android/jni_runtime.rs`<br>`@android/jni_host.rs` | JNI 入口、共享客户端、ART、输入弹窗、文件及 Gradle；GLES2 降级未接，待 NDK 和实机 |
| `AndroidRhinoContext.java` | 已核部分 | `@android/android_rhino_context.rs` | SDK 26 分界及 DEX 抽象已核；脚本使用 Boa，未实现完整 Rhino |

### desktop

#### `desktop/src/mindustry/desktop/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `DesktopLauncher.java` | 已补待验 | `@desktop/desktop_launcher.rs`<br>`@desktop/gl_profiler.rs`<br>`@desktop/native_network/presence.rs` | 原生 GL、调试计数及文件选择；补首次参数大厅、真实 Steam 状态、初始化异常和首登昵称 |
| `ErrorDialog.java` | 已补待验 | `@desktop/error_dialog.rs`<br>`@desktop/startup_launcher.rs` | 启动及 GL 错误、退出码、隐藏模式和统一崩溃处理 |

#### `desktop/src/mindustry/desktop/steam/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `SNet.java` | 已补待验 | `@desktop/steam/s_net.rs`<br>`@desktop/steam/s_net_io.rs` | P2P、邀请、好友限制及断线；补冷启动大厅在客户端载入后直接发起加入，待 Steam 双端 |
| `SStats.java` | 编译已过 | `@desktop/steam_stats.rs`<br>`service/random_uuid.rs` | 13：原生平台初始化、身份、资料、回调及统计；未实连 Steam |
| `SUser.java` | 编译已过 | `@desktop/steam_stats.rs`<br>`service/random_uuid.rs` | 13：原生平台初始化、身份、资料、回调及统计；未实连 Steam |
| `SVars.java` | 编译已过 | `@desktop/steam_stats.rs`<br>`service/random_uuid.rs` | 13：原生平台初始化、身份、资料、回调及统计；未实连 Steam |
| `SWorkshop.java` | 已补待验 | `@desktop/steam_workshop.rs`<br>`@desktop/steam_workshop/api.rs`<br>`ui/dialogs/workshop_dialog.rs` | UGC v021、订阅与发布、作者、EULA、400 字更新日志和回写；未实连 Steam |

### ios

#### `ios/src/mindustry/ios/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `IOSLauncher.java` | 已补待验 | `@ios/ios_launcher.rs`<br>`@ios/uikit.rs`<br>`@ios/startup.rs` | mindustry_ios_main、UIKit、共享客户端、输入弹窗、文件和 Xcode；GLES2 未接，待 Apple SDK 和实机 |

### server

#### `server/src/mindustry/server/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ServerControl.java` | 已补待验 | `@server/server_control.rs`<br>`@server/rule_file.rs` | 11 已验换图，13c 已验命令和存档，15d 已验 JVM 命令及回环联机；另核终端 |
| `ServerLauncher.java` | 已补待验 | `@server/server_launcher.rs`<br>`@server/runtime.rs` | 11、13 已验服启动，15d 已验 JVM 及命令；另补更新和网络宿主顺序 |

### annotations

#### `annotations/src/main/java/mindustry/annotations/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Annotations.java` | 已核部分 | `net/rpc_schema.rs`<br>`io/entity_schema.rs` | 核远程调用、实体、组及同步默认注解；Rust 用静态表承接生成结果 |
| `BaseProcessor.java` | 已核部分 | `net/rpc_schema.rs`<br>`io/entity_schema.rs` | JDK 17 轮次与生成目录；Rust 用静态协议及实体表，不执行 Java 编译器 |

#### `annotations/src/main/java/mindustry/annotations/entity/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `EntityIO.java` | 已补待验 | `io/entity_schema.rs`<br>`io/entity_sync.rs`<br>`io/world_entity_save.rs` | 169 版、3386 字段已核；另改存档及同步共用读写实现，保留各自字段布局 |
| `EntityProcess.java` | 编译已过 | `io/world_entity_io.rs`<br>`io/entity_schema.rs` | 10：别名及类型；核稀疏编号、去重、旧版、10 组及混组；续核自定义类和组件优先级 |

#### `annotations/src/main/java/mindustry/annotations/impl/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AssetsProcess.java` | 已补待验 | `ui/fonts.rs`<br>`editor/map_locale_icons.rs`<br>`@desktop/audio_backend.rs` | 205 项声音、138 图标已核；补 Small 字体、Iconc 正反映射及内容字符 |
| `StructProcess.java` | 编译已过 | `ai/control_pathfinder.rs`<br>`world/tile.rs` | 13：IntraEdge 浮点符号扩展及移位；另核 16 个结构位域 |

#### `annotations/src/main/java/mindustry/annotations/misc/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `LoadRegionProcessor.java` | 已核部分 | — | 67 类 137 字段：抽核编号、尺寸索引、符文、导管、拼接屏、炮塔底座 |
| `LogicStatementProcessor.java` | 已核部分 | `logic/l_statements.rs`<br>`logic/l_assembler.rs` | 53 语句、203 字段、25 特权、18 枚举 305 名称及继承、解析缺省和异常分派 |

#### `annotations/src/main/java/mindustry/annotations/remote/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `CallGenerator.java` | 已补待验 | `net/rpc_schema.rs`<br>`net/call.rs` | 本机先调用、双向 caller 和转发已核；9 个 Object 字段区分安全解码及原引用 |
| `MethodEntry.java` | 已核部分 | `net/rpc_schema.rs` | 方向、目标、优先级、转发及不可靠标志并入 RPC 表 |
| `RemoteProcess.java` | 已核部分 | `net/rpc_schema.rs`<br>`net/call.rs` | 166 项从 7 起、按方法串排序、重载从 2 起；续核实际副作用 |
| `SerializerResolver.java` | 已核部分 | `net/item_transfer_calls.rs` | 通用玩家和物品持有者按同步组 i32，单位标签加编号，建筑和地块用位置 |

#### `annotations/src/main/java/mindustry/annotations/util/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AnnotationProxyMaker.java` | 已核部分 | `net/rpc_schema.rs`<br>`io/entity_schema.rs` | 默认参数覆盖、枚举和类数组；Rust 以静态表承接 |
| `Selement.java` | 已核部分 | `net/rpc_schema.rs`<br>`io/entity_schema.rs` | 源名、归属和注解筛选；对应静态协议与组件表 |
| `Smethod.java` | 已核部分 | `net/rpc_schema.rs` | 参数顺序及去生成包前缀的方法描述；对应静态远程调用表 |
| `Stype.java` | 已核部分 | `io/entity_schema.rs`<br>`logic/l_statements.rs` | 继承接口和排除构造器；Rust 由静态实体和逻辑表承接 |
| `Svar.java` | 已核部分 | `io/entity_schema.rs`<br>`logic/l_statements.rs` | 修饰符、初值和声明次序；对应静态字段序列 |
| `TypeIOResolver.java` | 已补待验 | `io/type_io.rs`<br>`io/entity_save.rs` | 静态 handler、Net 优先、覆盖及原位修改；修正两处 RPC 误用存档解码 |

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
| `Generators.java` | 已补待验 | `graphics/surface_icons.rs`<br>`graphics/unit_icons.rs` | 已接 256 个悬崖遮罩、100 帧流体及 30 张焦痕；另补单位残骸三段裂纹和缺角 |
| `HeadlessSetup.java` | 已补待验 | `@tools/headless_setup.rs` | 工具在调用线程初始化服务端及编辑器，不启动游戏主循环和监听 |
| `IconConverter.java` | 已补待验 | `@tools/icon_converter.rs` | 逐像素透明度取样、轮廓追踪、半像素偏移和 SVG 输出 |
| `ImagePacker.java` | 已核部分 | `graphics/block_icons.rs`<br>`graphics/content_icons.rs` | 图标、裂纹和飞溅气泡接入，工具资源全集待核 |
| `ImageTileGenerator.java` | 已核部分 | `world/blocks/environment/tiles_generator.rs` | 方形整除 4、384×128 布局和 47 张切图 |
| `MapFixer.java` | 已补待验 | `@tools/map_fixer.rs` | 无头加载及编辑器接入，隐藏地图和星球专属地图也参与迁移 |
| `SchemaGenerator.java` | 已补待验 | `@tools/schema_generator.rs`<br>`@tools/schema_generator/content.rs` | 已隔离生成 416 份 JSON Schema；allContent.json 和工具整体构建待验 |
| `ScriptMainGenerator.java` | 已补待验 | `@tools/script_main_generator.rs`<br>`@tools/java_source.rs` | 已隔离生成 99 包 global.js、501 项 ClassMap，源输出逐行一致；待工具整体构建 |

## 检查遗漏与刷新统计

<details>
<summary>维护者：改完表格后在仓库根目录用 Python 3 执行以下代码</summary>

按原版相对路径找漏行、重复行、多余行和无效状态。通过后重算验收比例、计算式、核对总览和分区进度；不改逐文件记录或游戏代码。更新上游时还需手动更新基准数、Δ 与发布范围。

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
overview = r"^(\| ([^|\[]+?) \| )\*\*[\d,]+ 个\*\* \| [^|\n]+( \| [^|\n]+ \|)$"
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
reference, accepted = totals["仅参考"], totals["整体验收"]
eligible = len(expected) - reference
headline = f"逐文件完整验收率 **{100*accepted/eligible:.5f}%**　·　尚未完整验收 **{100*(eligible-accepted)/eligible:.5f}%**"
formula = f"计算：{len(expected)} − {reference} 份仅参考测试 = {eligible} 份验收对象；完整验收 {accepted} / {eligible} × 100%，尚未完整验收 {eligible-accepted} / {eligible} × 100%。"
head, replaced = re.subn(r"^逐文件完整验收率 .*\n\n计算：.*$", headline + "\n\n" + formula, head, flags=re.M)
assert replaced == 1
totals["**合计**"] = len(expected)
def status_line(match):
    state = match[2]
    share = {"仅参考": "不计入", "**合计**": "—"}.get(state, f"{100*totals[state]/eligible:.5f}%")
    return match[1] + f"**{totals[state]:,} 个** | {share}" + match[3]
head = re.sub(overview, status_line, head, flags=re.M)
doc.write_text(re.sub(pattern, summary, head, flags=re.M) + "\n## 逐文件记录\n" + body, encoding="utf-8")
```

</details>
