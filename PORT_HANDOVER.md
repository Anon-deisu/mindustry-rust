# Mindustry Rust 逐文件交接

**2026-12-29 · 移植中**　[分区进度](#分区进度) · [接力说明](#接力说明) · [推送记录](#已推送范围与下一步) · [运行记录](#实际运行记录) · [逐文件清单](#逐文件记录)

逐文件完整验收率 **7.54936%**　·　尚未完整验收 **92.45064%**

计算：871 − 10 份仅参考测试 = 861 份验收对象；完整验收 65 / 861 × 100%，尚未完整验收 796 / 861 × 100%。

**这是逐文件验收比例，不是游戏功能实现率。** 每个文件等权重，只计一次；局部验收和编译通过均不计完整验收。占比按原始数值四舍五入到小数点后五位。

## 核对总览

| 状态 | 文件数 | 验收对象占比 | 含义与下一步 |
| :-- | --: | --: | :-- |
| 待定位 | **0 个** | 0.00000% | 尚未找到对应实现，先查合并实现和调用处。 |
| 未实现 | **0 个** | 0.00000% | 该文件的主要功能尚无实现，需补齐。局部缺口见逐文件记录。 |
| 仅映射 | **0 个** | 0.00000% | 已有代码位置，尚未对照行为。 |
| 已核部分 | **178 个** | 20.67364% | 已对照部分行为，继续查其余分支。 |
| 已补待验 | **284 个** | 32.98490% | 本机已修改，等待统一构建或合入。 |
| 编译已过 | **287 个** | 33.33333% | 所列改动通过对应构建检查并推送，待运行验证。 |
| 已验局部 | **47 个** | 5.45877% | 所列场景已实际运行，其余场景仍待验。 |
| 整体验收 | **65 个** | 7.54936% | 按文件职责验收。纯声明逐项核对定义、默认值和使用处；复杂行为须运行验证。 |
| 仅参考 | **10 个** | 不计入 | 上游测试源码，只作行为参考。 |
| **合计** | **871 个** | — | 全部原版 Java 源文件，含仅参考项 |

## 分区进度

点击目录跳到对应清单。只列出该目录中数量非零的状态。

| 目录 | 共计 | 状态与文件数 |
| :-- | --: | :-- |
| [core/root](#core-root) | **2 个** | 已补待验 2 个 |
| [core/ai](#core-ai) | **30 个** | 已核部分 13 个 · 已补待验 8 个 · 编译已过 9 个 |
| [core/async](#core-async) | **4 个** | 编译已过 4 个 |
| [core/audio](#core-audio) | **5 个** | 已补待验 5 个 |
| [core/content](#core-content) | **15 个** | 已补待验 8 个 · 编译已过 2 个 · 已验局部 4 个<br>整体验收 1 个 |
| [core/core](#core-core) | **13 个** | 已核部分 1 个 · 已补待验 11 个 · 编译已过 1 个 |
| [core/ctype](#core-ctype) | **4 个** | 已核部分 1 个 · 已补待验 3 个 |
| [core/editor](#core-editor) | **28 个** | 已核部分 2 个 · 已补待验 11 个 · 编译已过 13 个<br>已验局部 2 个 |
| [core/entities](#core-entities) | **139 个** | 已核部分 33 个 · 已补待验 32 个 · 编译已过 63 个<br>已验局部 3 个 · 整体验收 8 个 |
| [core/game](#core-game) | **21 个** | 已核部分 2 个 · 已补待验 9 个 · 编译已过 6 个<br>已验局部 3 个 · 整体验收 1 个 |
| [core/graphics](#core-graphics) | **40 个** | 已核部分 8 个 · 已补待验 21 个 · 编译已过 8 个<br>整体验收 3 个 |
| [core/input](#core-input) | **6 个** | 已补待验 3 个 · 编译已过 2 个 · 整体验收 1 个 |
| [core/io](#core-io) | **28 个** | 已核部分 5 个 · 已补待验 3 个 · 编译已过 5 个<br>已验局部 5 个 · 整体验收 10 个 |
| [core/logic](#core-logic) | **36 个** | 已核部分 7 个 · 已补待验 11 个 · 编译已过 3 个<br>已验局部 2 个 · 整体验收 13 个 |
| [core/maps](#core-maps) | **34 个** | 已核部分 5 个 · 已补待验 6 个 · 编译已过 19 个<br>已验局部 4 个 |
| [core/mod](#core-mod) | **24 个** | 已核部分 2 个 · 已补待验 11 个 · 编译已过 4 个<br>已验局部 4 个 · 整体验收 3 个 |
| [core/net](#core-net) | **15 个** | 已核部分 2 个 · 已补待验 6 个 · 编译已过 4 个<br>已验局部 2 个 · 整体验收 1 个 |
| [core/service](#core-service) | **3 个** | 已核部分 2 个 · 编译已过 1 个 |
| [core/type](#core-type) | **34 个** | 已核部分 6 个 · 已补待验 9 个 · 编译已过 11 个<br>已验局部 2 个 · 整体验收 6 个 |
| [core/ui](#core-ui) | **84 个** | 已核部分 13 个 · 已补待验 38 个 · 编译已过 27 个<br>已验局部 5 个 · 整体验收 1 个 |
| [core/world](#core-world) | **258 个** | 已核部分 63 个 · 已补待验 76 个 · 编译已过 95 个<br>已验局部 8 个 · 整体验收 16 个 |
| [android](#android) | **2 个** | 已补待验 1 个 · 编译已过 1 个 |
| [desktop](#desktop) | **7 个** | 已补待验 2 个 · 编译已过 4 个 · 整体验收 1 个 |
| [ios](#ios) | **1 个** | 已补待验 1 个 |
| [server](#server) | **2 个** | 已补待验 1 个 · 已验局部 1 个 |
| [annotations](#annotations) | **18 个** | 已核部分 12 个 · 已补待验 2 个 · 编译已过 4 个 |
| [tests](#tests) | **10 个** | 仅参考 10 个 |
| [tools](#tools) | **8 个** | 已核部分 1 个 · 已补待验 4 个 · 编译已过 1 个<br>已验局部 2 个 |

## 接力说明

- **基准**：`mindustry-yuanban/core/src/mindustry/` 全部 823 个 Java 文件优先；平台、服务端、注解处理器、工具、上游测试从 `reference/Mindustry/` 补 48 个，共 **871 个、不重复计数**。Δ 表示本地核心源码与较早参考版内容有变化（37 个），按本地版核。资源和 Arc 依赖不混入 Java 数。测试源码只作行为参考。
- **验收边界**：按文件自身职责记账。纯配置核对字段、默认值、构造和真实使用处；例如 `Save5–10` 与 `Save13` 仅指定版本，已核分派，不代表父类读写或历史存档均已通过。动态回调、画面、网络和平台行为需对应场景运行。新修改尚待验证时保留既有实测范围。
- **当前截点**：第七版按 19c 已发布范围结算，20 批起在途改动保留待验。先复验首次选埃里克尔后存退再开战役的选星、地图新建框双光标及跨图资源释放。19c 专服初值相同不等于后续装载顺序已验；物品、液体、默认蓝图、星区预设及投稿仍按待验计。新增验收为 BlockModule、Save4、SaveReadState；ColorMapper 因改动装载时机退回待验，较上版净增 2 个。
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
| 16 | 16b 工作区编译检查通过。图标转换、地图修正、脚本类表与 Schema 工具、语言包格式化、战役槽位重映射、地形和灯光透明度及虚线和文字着色；后续改动随 17b 合入 | 17b 工具生成和两图写回见运行记录；续验缺语言键、多槽迁移及画面 |
| 17 | 17b 在 Windows 完成桌面、专服与工具原生链接。命令与姿态缺键、交叉器容量、成就集合、双端资源目录、流式存档、实体同步、模组图集和 Java 事件、客户端复用、Android 和 iOS 启动及输入 | 已验蓝图重启及 Rust 插件回环。两个移动模块仅在 Windows 隔离检查了 Rust 类型，未做 NDK 或 Xcode 链接和真机验证 |
| 18 | 18c 七次推送共 303 个文件。运输缓冲、交替射击、独立预览建筑、Java 单位与队伍引用及定向消息、地区与语言键、天气行星补丁、物液对象、图集和音频、分层建造及 Android EGL 选择 | 实测原版服建拆、编辑器无核心恢复、Duo 及 Segment、埃里克尔首任务。首次选星后重开曾回塞普罗；未验移动真机、音频设备和跨图全部回调 |
| 19 | 19c 六次推送共 184 个文件。弹体所有者、单位效果、环境着色器、地图预览子类与语言筛选、资源补丁、Java 事件、建筑索引、逻辑编辑、声音调度及 Android 类加载 | 已验专服初值、原版补丁档及桌面微型处理器存读。Android JNI 为 Windows 隔离类型检查；继续验内容装载顺序、撤销、动态回调、设备音画及移动端 |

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
| 15d 零号地区采铜与研究 | 中文独立战役，手采 0→43 铜，研究机械钻头扣 10，建造再扣 12，核心余 21。钻头在 (135,51)，160 HP，产 1 铜后教程转传送带。保存退出再进，核心仍 21，钻头 160 HP、继续产至 2，研究 10/10 且解锁，退出码 0。 | `campaign-serpulo-copper/` |
| 原版 160.8 专服补丁基准 | Java 17.0.8，Maze 沙盒一次性监听后保存并重读：一条补丁、无警告，雨滴槽 12→3，均为空；无图集。Erekir、Serpulo、Tantros 的种子及参数保留。**仅是原版基准，待 Rust 交叉读档**。 | `runtime-server/java17-patch/` |
| 17b Rust 双端插件回环 | Maze，自编插件和模组按 160.8 接口编译。专服及客户端命令的全局引用和次序正确，图集打包及事件均读 336699ff。脚本和 Java 新物品、墙、单位 ID 为 [22,447,69]，墙血量 333、单位血量 123、速度 1.5。已验更新前嵌套事件；聊天到 `/greet` 再退服均为同一玩家，画面见 Hello ABI loopback。载图、存档重载的 isMap 真→假，双端退出 0。未验后续事件及天气补丁。 | `runtime-server/jni15/pair17b/` |
| 17b Windows 蓝图 | 中文 Maze 沙盒，临时配置对调 R/F 和 E/T。框选硅源和两条东向传送带，保存 SiliconLine。3×1 详情显示 2 铜、未暂停；图库暂停，预览中心 #53565c。滚轮转北，(115,83) 保留硅 ID 9，两带各 3 硅，原预览仍横向。完整重启，读回 124 字节 MSCH v1，结果相同，第二进程退出 0。未验剪贴板或联机。 | `runtime-schematic/maze17/` |
| 17b 正式工具 | 隔离运行 updateScripts 退出 0，417 份 JSON 含八类 681 项 allContent；独立副本中 MapFixer 按英文包改名，Frozen Forest v11→13、Ground Zero v13→13。回读退出 0，无再改写。核 105536 格地形及方块、84 建筑坐标种类生命队伍朝向和七处理器源码及链接数。旧 v11 的 infiniteAmmo 已非当前规则字段，视图及控制组按无头重置。另修无帧循环时旧图回收和空设置告警，未复验其余 112 图。 | `../port-audit/blocklogic/official-17b/`、`../port-audit/blocklogic/fix-17b/` |
| 18c Rust 桌面 → 原版专服 | 固定本机回环，未改动的 160.8 官方专服开启 `allowCustomClients=true`。Maze 沙盒，客户端横坐标 888→约 1036，双方见 Maze local 18。第 628 帧 (135,84) 建成传送带，原版服读 conveyor:45:1；705 与 855 帧均为第 2 波、1 敌人。拆后原版服读 air，断开后 0 玩家，双端退出 0。只验这条 custom 路径。 | `runtime-server/java18c/` |
| 13c、15d 界面尺寸复核 | 1350×1050、缩放 1.5，13c 中文主菜单六行中心间隔 105±0.5，标志宽 1152。15d 移动模拟暂停三列两行、间距 210；桌面战役暂停四行中心约 358、456、553、651。部分轮廓存在 1 像素取整偏差，后续修改待复验。以 Java 布局与 Rust 截图核对，非原版桌面对屏。 | `runtime-ui/batch13c/menu.png`、`runtime-ui/batch15d/mobile-pause.png`、`campaign-serpulo-copper/d14-pause.png` |
| 18c 桌面编辑器 | 1350×1050，新建 Terrain18 并回车，污水地板画 L，Shift 试玩自动保存。第 317 帧无核心错误覆盖编辑器，Esc 后 354 帧保留地形。右键临时橡皮→R 喷枪、中键缩放→E 橡皮，两次松开均还原铅笔，390 帧仍能左键切网格。394 帧退出 0，保存有 Terrain18.msav。 | `runtime-ui/batch18-editor/` 下 `editor.events`、`name.png`、`playtest.view.png`、`tools.view.png` |
| 18c 桌面战斗 | Maze 沙盒建 Duo，投 15 铜得 30 发，供水 20，蓝图放电源及 Segment。开第 2 波，4404–4576 帧 Duo 锁敌，29→7 发约 345.09 tick，Dagger 150→141…6→击杀，4612 帧弹体清零。4460 帧可见 Segment 拦截束及末端特效，末血 982。水源一直补满，未单测耗液或逐发拦截。4800 帧及退出保存可见，子进程退出码未取到。 | `runtime-defense/batch18/` 下 `stderr.log`、`combat-4460.png`、`battle.detail.png`、`result.md` |
| 18c 埃里克尔战役 | 首选埃里克尔→始发地区发射成功，**同会话存退再开战役却回到塞普罗**。手选回埃里克尔后，墙矿 (290,106) 采铍 0→6→86，点击停止为 87。任务变为建造一台涡轮冷凝器。存退→战役→始发地区重进，87 铍、任务、玩家位置和 (276,107) 城堡核心 4500 血保留，退出 0。两次流程分开，不以后一条代替前一条。 | `runtime-ui/onset18/` 下 `onset.stderr.log`、`08-before-save.png`、`11-continue.png`、`ore.stderr.log`、`26-reopened.png` 至 `34-reload.png` |
| 19c 专服内容对照 | 开图前读原版 160.8 和 Rust 专服，10 类共 721 个名称及序号一致（物品 22、液体 11、状态 23、天气 6、单位 70、方块 447、命令 10、姿态 30、星区 95、行星 7）。弹种 202×6、单位 70×4、效果 428×2 共 2348 个字段相同；弹种 183 的碎片和间隔弹均为 184。只覆盖该构建初值，不含后续装载次序及客户端。 | `runtime-server/content18.py`、`runtime-server/java18c/server/stdout.log`、`runtime-server/rust19c/stdout.log` |
| 19c 原版补丁存档→Rust 专服 | 原版生成及回读 java_patch17.msav，Rust 载入 Maze 第 1 波。雨 12→3 项空值、雪与图集均为空，三行星生成器 11 项与原版相同。补丁 1 个，错误否、无警告，资源与序列均同一引用。应用任务为同步、首帧两个、嵌套次帧，退出 0。stop 仅退菜单，未验卸载。 | `runtime-server/java17-patch/stdout.log`、`runtime-server/rust19c/stdout.log` |
| 19c 桌面逻辑处理器 | 中文 1350×1050，Maze 沙盒在 (108,84) 放微型处理器，铅笔→Shift+Enter 搜 set，拖选 0 键入 731，Esc 后重开变量见 @counter=1、result=731（数字）。保存 Logic731，重启进程读档，同格代码与变量仍为 731，两次退出 0。未覆盖其他指令、动态扩展或后续手势改动。 | `runtime-logic/maze19/` 下 `03-filter.png`、`07-live.png`、`13-code.png`、`14-reloaded-live.png`、两组事件及日志 |
| 17b–19c 旧图分派复核 | 17b 和 18c 使用的 Maze 为 v4，四区末尾实体区 24 字节，队伍 2 和 1 均无计划、零世界实体，17b 第 449 帧核心 (111,84) 有 200 铜。仅验 v4 先读队伍，再用默认类表委派。18c 网络入图和预览、19c v13 原版补丁档核读图状态容器；未验 v4 非空实体和全部预览子类。 | `../assets/maps/default/maze.msav`、`runtime-schematic/maze17/maze.command`、`maze.stderr.log`、`runtime-server/java18c/client/profile/previews/maze_v2.png` |

## 逐文件记录

### core-root

#### `core/src/mindustry/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ClientLauncher.java` | 已补待验 | `@desktop/main.rs`<br>`@desktop/startup_launcher.rs`<br>`@desktop/client_atlas.rs` | 小图集、资源恢复和 delta 限幅；改脚本前装底图与颜色，先图标后内容加载，待验音乐注册顺序 |
| `Vars.java` | 已补待验 | `@desktop/main.rs`<br>`@desktop/native_console.rs` | 默认、外置和完整地区语言包分流，聊天长度、GL 和 Steam 发行目录；待验资源加载先后 |

### core-ai

#### `core/src/mindustry/ai/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Astar.java` | 已核部分 | `ai/astar.rs` | 四向、启发、先计权后判闭集、路径回溯和 NaN 顺序；返回容器寿命与动态比较器不同 |
| `BaseBuilderAI.java` | 编译已过 | `ai/base_builder_ai.rs`<br>`ai/team_runtime.rs` | 04、17：每 360 tick 补人，按 50 步扩展四邻路，六次选点、旋转、占用和钻矿限制；待验施工 |
| `BaseRegistry.java` | 编译已过 | `ai/base_registry.rs` | 17：基地蓝图、三组部件、矿种及钻泵中心和建造成本排序，资源键仍按 ID，待验动态替换 |
| `BlockIndexer.java` | 已补待验 | `ai/block_indexer.rs` | 19 编译建筑实际引用；另补重复载入清树、摘除和载荷实时射程，待验旧对象 |
| `ControlPathfinder.java` | 已补待验 | `ai/control_pathfinder.rs` | 请求主表和队列分离，旧请求先失效，新请求不误删；改按原集合槽序，仍非独立线程 |
| `ItemUnitStance.java` | 已补待验 | `ai/item_unit_stance.rs`<br>`ai/unit_stance.rs`<br>`ai/types/miner_ai.rs` | 名称、自动采矿互斥和动态文字；补脚本每次用当前物品图标重建，内置索引仍按 ID |
| `PathfindQueue.java` | 已核部分 | `ai/pathfind_queue.rs` | 默认 12、两段扩容、空时返回 0、同权选左；实际寻路和放置均使用 |
| `Pathfinder.java` | 编译已过 | `ai/pathfinder.rs`<br>`ai/world_adapter.rs` | 18：六成本、28 位地块、八向和预热；登记后发布及重采排队，60 Hz 为帧内调度 |
| `RtsAI.java` | 已补待验 | `ai/rts_ai.rs`<br>`entities/world_labels.rs` | 120 tick 派令及 420 补员，补逻辑射程和队伍惰性访问，待验同分及调试 |
| `UnitCommand.java` | 已补待验 | `ai/unit_command.rs`<br>`modding/script_host/content_loader.rs` | 十命令、绑定、五载荷标志及缺键；补 getIcon 查表或 cancel，自定义工厂仍未齐 |
| `UnitGroup.java` | 编译已过 | `ai/unit_group.rs` | 13、17：顺序插入、40 上限、压缩与避让射线；独立任务非共用执行器，待验发布帧 |
| `UnitStance.java` | 已补待验 | `ai/unit_stance.rs`<br>`ai/types/command_ai.rs`<br>`modding/script_host/content_loader.rs` | 八姿态、绑定、缺键、双向姿态及命令互斥；补脚本 getIcon 共用 Icon 表，待原生加载和缺图 |
| `WaveSpawner.java` | 已补待验 | `ai/unit_wave_spawn_host.rs`<br>`ai/wave_spawner.rs` | 地面末点、空中边界及冲击；补 JS、JNI 单位出生现场派发，待验逐个递增、波号及回调修改位置 |

#### `core/src/mindustry/ai/types/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AssemblerAI.java` | 已核部分 | `ai/types/assembler_ai.rs` | 非零目标才靠近，5 内转向，10 内且角差 15 以内在位；待实机 |
| `BoostAI.java` | 编译已过 | `ai/types/boost_ai.rs` | 17：普通及嵌套控制器调整高度后触发 UnitCommandBoost，待实际调用 |
| `BuilderAI.java` | 编译已过 | `ai/types/builder_ai.rs` | 18：重建轮换、共用计划、逃离和升空，改用实时炮塔树，待验换弹后的敌情判断 |
| `CargoAI.java` | 已核部分 | `ai/types/cargo_ai.rs` | 卸点失效和数量排序，90 tick 交付、120 tick 轮换，续核多点及重配 |
| `CommandAI.java` | 编译已过 | `ai/types/command_ai.rs`<br>`ai/types/command_runtime.rs` | 17：队列去重、巡逻、追击、寻路、载荷、姿态及升空；续验编队，嵌套自定义工厂未齐 |
| `DefenderAI.java` Δ | 已核部分 | `ai/types/defender_ai.rs` | 重选时过滤无效及同型，用血量距离评分，首选己方核心，按半径加 15 跟随；待实测失效周期 |
| `FlyingAI.java` | 已核部分 | `ai/types/flying_ai.rs` | 近核心优先、随机候选 9 取至多 5 次、活动过滤及卸载，续验随机波次和环绕 |
| `FlyingFollowAI.java` | 已核部分 | `ai/types/flying_follow_ai.rs` | PvP 与非波次队改用普通飞行；每 30 tick 按血量和距离重选，续验跟随切换 |
| `GroundAI.java` | 已核部分 | `ai/types/ground_ai.rs` | 停追半径、核心炮口及落区，阻塞阈值和邻居传播；自爆单位不接收未读的阻塞字段 |
| `HugAI.java` | 已核部分 | `ai/types/hug_ai.rs` | 射程内逐格查通行，按体形均值进入 90° 环绕；续验射线与分节单位 |
| `LogicAI.java` | 编译已过 | `ai/types/logic_ai.rs` | 10 编译过期后寻路；600 控制超时、90 传输延迟、40 tick 清雷达和指令缓存，续验读档 |
| `MinerAI.java` | 已核部分 | `ai/types/miner_ai.rs` | 240 tick 选低库存、60 tick 先地矿后墙矿、满载交付及升空，待验联机物品量 |
| `MissileAI.java` | 编译已过 | `ai/types/missile_ai.rs` | 09 编译射手引用和碰撞；初值 -5、每 4 tick 重选、追踪延迟及平方加速，续验射手死亡 |
| `NoAI.java` | 已核部分 | `ai/types/no_ai.rs`<br>`ai/types/mod.rs`<br>`ai/types/command_runtime.rs` | dummy 绑定 ID 和对象，更新及移除为空、控制有效；嵌套控制器换绑只看 ID，待核重用 |
| `PrebuildAI.java` | 已补待验 | `ai/types/prebuild_ai.rs` | 计划按类别、耗时排序，按距离和资源选建，采矿先地后墙；排序转至世界载入末尾，待实测 |
| `RepairAI.java` | 已核部分 | `ai/types/repair_ai.rs` | 每 15 tick 找受损建筑并排施工，按姿态追击或不动；40 tick 查敌及 180 tick 撤退待验 |
| `SuicideAI.java` | 已核部分 | `ai/types/suicide_ai.rs` | 重选排普通及装甲运输带和管道、直追阻挡、落区和开火；待验实际引爆 |

### core-async

#### `core/src/mindustry/async/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AsyncCore.java` | 编译已过 | `asyncs/async_core.rs`<br>`asyncs/avoidance_process.rs` | 15：客户端和专服帧首、模块更新及帧尾，重置和世界载入；动态注册待接 |
| `AsyncProcess.java` | 编译已过 | `asyncs/async_process.rs`<br>`asyncs/async_core.rs` | 15：五个空回调、shouldProcess 默认 true；AsyncCore 内部可调，正式循环未接通用扩展 |
| `AvoidanceProcess.java` | 编译已过 | `asyncs/avoidance_process.rs` | 15：避让半径向上取整及钳制；活动过滤和双缓冲已核 |
| `PhysicsProcess.java` | 编译已过 | `asyncs/physics_process.rs`<br>`asyncs/unit_physics.rs` | 15：四层物理、上帧位移及交换删除已核；另补等待计时与帧循环 |

### core-audio

#### `core/src/mindustry/audio/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AmbientSource.java` | 已补待验 | `audio/ambient_source.rs`<br>`@desktop/audio_backend.rs`<br>`audio/sound_control.rs` | 位置、地块失效及重置；20 Hz 取真实耗用状态，补炮塔、桥、发射台、载荷与生产分支，待验启停断链 |
| `MusicContainer.java` | 已补待验 | `audio/music_container.rs` | 曲名、空值和缓存；另接后端暂停、重播及属性保持，待试听 |
| `SoundControl.java` | 已补待验 | `audio/sound_control.rs`<br>`core/logic.rs` | 波次、重置和选曲；改低通重播及模组初始化后先音乐注册，待验真输出和监听顺序 |
| `SoundLoop.java` | 已补待验 | `audio/sound_loop.rs` | 0.05 渐变、0.001 停播，按对象移除；脚本改用实际循环声，待试听 |
| `SoundPriority.java` | 已补待验 | `audio/sound_priority.rs` | 100 声道、同组时限和首播优先级，改以设备采样帧推进，待试听暂停和打断 |

### core-content

#### `core/src/mindustry/content/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Blocks.java` Δ | 已补待验 | `content/blocks.rs`<br>`content/block_defenses.rs` | 19c 双服核 447 名称及序号，107 地面含 13 矿层；待验新装载及脚本前图集 |
| `Bullets.java` | 编译已过 | `content/bullets.rs` | 15：6 个定义、闪电两次复制、按序初始化一次射程及脚本访问 |
| `ErekirTechTree.java` | 编译已过 | `content/erekir_tech_tree.rs`<br>`content/runtime_context.rs` | 15：152 节点、116 显式目标已核；调整弹种再平衡早于模组 |
| `Fx.java` | 已验局部 | `content/fx.rs`<br>`@desktop/render_lines.rs` | 19c 核 428 个效果寿命和裁剪，含五个匿名波纹；待验回调、复用及客户端绘制 |
| `Items.java` | 已补待验 | `content/items.rs` | 19c 实测 22 名及序号；核 RGBA、55 赋值、16/12/6 三组及实际使用，待新装载 |
| `Liquids.java` | 已补待验 | `content/liquids.rs` | 19c 实测 11 名及序号；核 52 赋值、四气体、瘤液共存和实际使用，待新装载 |
| `Loadouts.java` | 已补待验 | `content/loadouts.rs` | 四个内嵌 MSCH 和读取顺序、生成器取用及共享引用已核；改在天气、行星前创建 |
| `Planets.java` | 已验局部 | `content/planets.rs`<br>`graphics/g3d/planet_mesh.rs` | 19c 核七行星序号、名称和三个生成器 11 项补丁，待验撤销及贴图 |
| `SectorPresets.java` | 已补待验 | `content/sector_presets.rs` | 19c 星区 95 项名称和序号；核 29+17 预设及 76 赋值、别名和行星，待新装载 |
| `SerpuloTechTree.java` | 已验局部 | `content/serpulo_tech_tree.rs` | 15d 已验机械钻头 10 铜研究及读档保留；其余节点、模组研究和撤销待验 |
| `StatusEffects.java` | 已补待验 | `content/status_effects.rs` | 19c 实测 23 项名称和序号；85 赋值、七初始化、十对立和六亲和，待验延迟覆盖 |
| `TeamEntries.java` | 整体验收 | `content/registry.rs`<br>`core/content_loader.rs`<br>`modding/content_parser.rs` | 唯一 load 为空；基础内容不生成队伍条目，只有模组解析才注册 |
| `TechTree.java` | 已验局部 | `content/tech_tree.rs`<br>`content/runtime_context.rs` | 15d 已验机械钻头 10 铜研究及读档保留；其余节点、模组研究和撤销待验 |
| `UnitTypes.java` | 已补待验 | `content/unit_types.rs`<br>`content/unit_types_naval.rs` | 19c 双服验单位 70×4、弹种 202×6、效果 428×2 字段；另改单位 65→69→70 顺序，待验 |
| `Weathers.java` | 已补待验 | `content/weathers.rs` | 19c 核六项名称和雨雪补丁，83 赋值及雾缩放 0.6；待核颜色共享及撤销 |

### core-core

#### `core/src/mindustry/core/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ContentLoader.java` | 已补待验 | `core/content_loader.rs`<br>`modding/java_mod/content/catalog.rs`<br>`modding/java_mod/content/statics.rs` | 19c 双服初值已验；另改弹种→单位→方块及四导弹→默认蓝图→天气→行星，静态表及初始化待验 |
| `Control.java` | 已补待验 | `@desktop/native_campaign.rs`<br>`@desktop/capture_save.rs` | 18c 已验无核心试玩、始发存退重进保留 87 铍；另补时区与缺省名，待验首选星记忆 |
| `FileTree.java` | 已补待验 | `core/file_tree.rs`<br>`@desktop/audio_backend.rs` | 路径、模组优先级、脚本 Fi 音频路径及按名载入；与实际混音器联验 |
| `GameState.java` | 已补待验 | `game/game_state.rs`<br>`modding/java_mod/game_view.rs`<br>`@native/jvm-host/game_view.rs` | 19c 读原版补丁图；脚本 State 单例和 Java 状态只读，set 同步派发及写回待核 |
| `Logic.java` | 已补待验 | `core/logic.rs`<br>`core/simulation_events.rs` | 19c 已验应用任务嵌套次帧；另补出生派发、实体入口取一次编辑器位及终局回调重查胜波 |
| `NetClient.java` | 已补待验 | `core/net_client.rs`<br>`@desktop/native_network.rs` | 18c 已验原版服正常建拆；另补踢出、追踪和重连，联调 Java 与脚本交错监听 |
| `NetServer.java` Δ | 已补待验 | `core/net_server.rs`<br>`modding/script_host.rs` | 17b 已验插件聊天；Java 和脚本共享包引用与订阅顺序，待验重复回调、删除及多人 |
| `PerfCounter.java` | 编译已过 | `ui/fragments/performance_fragment.rs`<br>`core/perf_counter.rs` | 13：14 项计时、9 条分时、120 帧均值和 100ms 刷新 |
| `Platform.java` | 已补待验 | `@desktop/platform.rs`<br>`@desktop/native_network/presence.rs`<br>`@desktop/desktop_launcher.rs` | 17 编译 GL、标识及平台状态；补 Android JAR 和脚本上下文，待验 ART 和桌面 API |
| `Renderer.java` | 已补待验 | `@desktop/renderer.rs`<br>`@desktop/restore_graphics.rs`<br>`@desktop/map_screenshot.rs` | 13c 已验全图；补动态图集、GLES 恢复、顶点色及着色层，区分实时相机和上次投影 |
| `UI.java` | 已补待验 | `ui/mod.rs`<br>`entities/world_labels.rs` | 11 已验中文菜单；补共享通知及播报状态、同步载图标和错误图，待验淡出、脚本预取及重载 |
| `Version.java` | 已核部分 | `core/version.rs` | 默认值、Steam、构建子版本、自定义版和版本判定 |
| `World.java` | 已补待验 | `core/world.rs`<br>`core/world/map_loader.rs`<br>`@server/runtime.rs` | 加载前后、跨图资源留存及 Java 实时地块、建筑、通行查询，待验重入与生命周期 |

### core-ctype

#### `core/src/mindustry/ctype/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Content.java` | 已补待验 | `ctype/content.rs`<br>`ctype/content_value.rs` | 物液卸载保留；另补 Java minfo 来源及错误绑定，未还原 Throwable 具体类型与全部数据资源 |
| `ContentType.java` | 已补待验 | `ctype/content_type.rs` | 18 项序号、12 个目录与类、6 个空位，类型读写和脚本已核；JNI 仅部分类型 |
| `MappableContent.java` | 已核部分 | `ctype/mappable_content.rs`<br>`content/registry.rs` | 名称前缀、显示名及注册表转换；续核解析后反射改名及前缀键 |
| `UnlockableContent.java` | 已补待验 | `ctype/unlockable_content.rs`<br>`graphics/unit_icons.rs` | 15 编译图标与解锁；补图集大小图标原位、补丁恢复及缺图保留 ID，待联验 |

### core-editor

#### `core/src/mindustry/editor/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BannedContentDialog.java` | 编译已过 | `ui/dialogs/banned_content_dialog.rs` | 17：过滤、分组及批量范围、输入法、提示、双栏触控与滚动条 |
| `DrawOperation.java` | 编译已过 | `editor/draw_operation.rs`<br>`editor/world_operation_target.rs` | 13：地板与覆盖层修改的事件错误向上返回 |
| `EditorRenderer.java` | 已验局部 | `editor/editor_renderer.rs`<br>`editor/editor_sprite_cache.rs` | 11：Triad 石墙、阴影、浅深水和矿脉；续核层序及多格旋转 |
| `EditorSpriteCache.java` | 编译已过 | `editor/editor_renderer.rs`<br>`editor/editor_sprite_cache.rs` | 11：地形复用、60 格分块、旋转和层序、线性阴影及隔帧刷新 |
| `EditorTile.java` | 已补待验 | `editor/editor_tile.rs` | 地板和覆盖层出错即停；新增编辑器加载时直接创建编辑地块 |
| `EditorTool.java` | 编译已过 | `editor/editor_tool.rs` | 13：地板与覆盖层修改的事件错误向上返回 |
| `MapEditor.java` | 已补待验 | `editor/map_editor.rs`<br>`@desktop/editor_maps.rs`<br>`io/save_runtime.rs` | 18c 已验绘制、自动保存及失败回图；另补未入组建筑和同尺寸重用地块的清理 |
| `MapEditorDialog.java` | 已补待验 | `ui/dialogs/map_editor_dialog.rs`<br>`editor/map_load_dialog.rs` | 18c 已验无核心试玩和恢复；另补按当前语言校验发布及保存，待重名 |
| `MapGenerateDialog.java` | 编译已过 | `ui/dialogs/map_generate_dialog.rs`<br>`maps/filters/filter.rs` | 13、15：双缓冲和镜像；另接惯性滚动、滑条步进、镜轴圆盘及 7 tick 写回 |
| `MapInfoDialog.java` | 编译已过 | `editor/map_info_dialog.rs`<br>`@desktop/map_info_editor.rs` | 17：50/1000/50 长度、七按钮、种子和语言、面板操作和触控 |
| `MapLoadDialog.java` | 编译已过 | `editor/map_load_dialog.rs` | 11 已验 Triad，19 编译空白标签按当前语言，待验缺键和预览 |
| `MapLocalesDialog.java` | 已补待验 | `editor/map_locales_dialog.rs`<br>`editor/map_locales_model.rs` | 13 编译过滤、复制、补词及输入；另统一编辑地图与运行时语言路径 |
| `MapObjectivesCanvas.java` | 已补待验 | `editor/map_objectives_canvas.rs` | 网格、回滚、双向连接和曲线已核；补手形、模态命中和移动独立确认取消 |
| `MapObjectivesDialog.java` | 编译已过 | `@desktop/map_objectives_editor.rs`<br>`editor/map_objectives_dialog.rs` | 17：列表滚动、移动模式和文本按字段回传；待验剪贴板、触控和软键盘 |
| `MapProcessorsDialog.java` | 编译已过 | `editor/map_processors_dialog.rs`<br>`editor/map_processors_context.rs` | 18：按原建筑及当前 tag 以原生框重命名，确认后重建，待验取消和建筑变化 |
| `MapResizeDialog.java` | 已核部分 | `editor/map_resize_dialog.rs`<br>`@desktop/map_resize_editor.rs` | 50–800、位移跨显示保留、无效输入沿用上次值、相同不调度；移动焦点待核 |
| `MapView.java` | 已验局部 | `editor/editor_gestures.rs`<br>`ui/dialogs/map_editor_dialog/map_view.rs` | 11、13c 已验缩放平移，18c 实测临时右键及中键按住改工具，松开均回铅笔，下一点击正常 |
| `OperationStack.java` | 已核部分 | `editor/operation_stack.rs` | 清空、撤销后截断、30 条上限和负索引撤销重做 |
| `SectorGenerateDialog.java` | 编译已过 | `editor/sector_generate_dialog.rs`<br>`@desktop/sector_generate.rs` | 17：选星和种子、清理复原、二阶段载入、规则重置、滚动及移动选择 |
| `WaveGraph.java` | 编译已过 | `editor/editor_gestures.rs`<br>`editor/wave_graph.rs` | 11：双指缩放、图例横向滚动、地图网格与笔刷预览 |
| `WaveInfoDialog.java` | 已补待验 | `editor/wave_info_dialog.rs` | 17 前已核编辑器入口、导入和滚动；另补数值按整数传入、空语言包保留空值 |

#### `core/src/mindustry/editor/data/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AssetView.java` | 编译已过 | `editor/map_assets_dialog.rs` | 17：六分类及切换、双轴滚动、按钮、390/450 列宽、70 底距和提示 |
| `MapAssetsDialog.java` | 已补待验 | `editor/map_assets_dialog.rs`<br>`editor/map_assets_io.rs`<br>`@desktop/map_assets_editor.rs` | 17 前已核编辑器入口、导入和滚动；另补数值按整数传入、空语言包保留空值 |
| `MapAudioView.java` | 已补待验 | `@desktop/map_asset_audio.rs`<br>`editor/map_assets_dialog.rs` | 导入后试听、dp- 名、UI 音量及当前曲目 0.1 秒滑块；新增懒加载，待设备 |
| `MapBundlesView.java` | 已补待验 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 17 前已核编辑器入口、导入和滚动；另补数值按整数传入、空语言包保留空值 |
| `MapContentView.java` | 编译已过 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 17：分类和图标重建、类型切换、同名定位及逐条等宽错误显示 |
| `MapImagesView.java` | 已补待验 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 17 前已核编辑器入口、导入和滚动；另补数值按整数传入、空语言包保留空值 |
| `MapPatchesView.java` | 已补待验 | `@desktop/map_assets_editor.rs`<br>`editor/map_assets_dialog.rs` | 17 前已核编辑器入口、导入和滚动；另补数值按整数传入、空语言包保留空值 |

### core-entities

#### `core/src/mindustry/entities/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Damage.java` | 已补待验 | `entities/combat_world.rs`<br>`entities/damage.rs` | 溅射、状态、穿透和死亡事件；火焰建筑回调后重新定位伤害范围 |
| `Effect.java` | 已补待验 | `entities/effect.rs`<br>`entities/decals.rs` | 15 编译注册和创建；补 JS 闭包、原生绘制、延时和数据身份、贴花及烧痕，待验回调及卸载 |
| `EntityCollisions.java` | 编译已过 | `entities/entity_collisions.rs` | 15：移动、逐段、腿和水碰撞已核；改按原浮点顺序计算上帧框和取整 |
| `EntityGroup.java` | 已补待验 | `modding/script_host/groups.rs`<br>`modding/script_host/groups/entities.rs` | 天气重号、玩家清组和共享游标，原数组扩容及空槽；脚本 items 仍快照，移除方法未齐 |
| `EntityIndexer.java` | 已核部分 | `entities/sync_group.rs` | 核按实际对象交换、直接移除和错位回查；同步等六组共用索引，其余组和脚本增删未全核 |
| `Fires.java` | 已补待验 | `entities/fires.rs`<br>`core/logic.rs` | 13 已编译原地块引用；另接液体弹、点燃和灭火的共享地块 |
| `GroupDefs.java` | 已补待验 | `modding/script_host/groups.rs`<br>`modding/script_host/groups/entities.rs` | 天气重号、玩家清组和共享游标，原数组扩容及空槽；脚本 items 仍快照，移除方法未齐 |
| `Leg.java` | 整体验收 | `entities/comp/legs_comp.rs`<br>`graphics/unit_renderer/chassis.rs` | 关节和足端向量、组号、移动标志、步态进度逐字段默认；触地换组及机体绘制均消费 |
| `LegDestroyData.java` | 已核部分 | `entities/effect.rs`<br>`entities/comp/legs_comp.rs`<br>`content/fx/data.rs` | 两端点、纹理及绘制；第二端原版借关节或脚底引用，Rust 为值，续核回调和后续变化 |
| `Lightning.java` Δ | 已补待验 | `entities/combat_world/context.rs`<br>`entities/lightning.rs` | 闪电按原所有者和弹种判定；嵌套共享随机源和命中集，默认 damageLightning |
| `Mover.java` | 已核部分 | `entities/mover.rs` | 子弹移动回调取得移动对象、时间和相对位移 |
| `Predict.java` Δ | 已核部分 | `entities/predict.rs`<br>`type_/weapon.rs` | 速度小于 0.01 或跟随瞄准时不计算提前量 |
| `Puddles.java` | 编译已过 | `entities/puddles.rs` | 17：保留原地块引用，联机火球，火焰和液池创建及移除事件 |
| `Sized.java` | 已核部分 | `entities/unit_abilities.rs`<br>`entities/abilities/ability.rs` | 接口按具体对象内联 hit_size；续核各碰撞调用 |
| `TargetPriority.java` | 整体验收 | `entities/target_priority.rs`<br>`world/block.rs`<br>`ai/block_indexer.rs` | 六级 -3 至 2；核各类构造、underBullets 覆写与建筑索引按优先级选敌 |
| `UnitSorts.java` | 已核部分 | `entities/unit_sorts.rs` | 距离、血量、护甲、护盾、聚类排序及含水建筑加权 |
| `Units.java` | 已补待验 | `entities/combat_world/context.rs`<br>`entities/unit_creation.rs` | 07 已编译追踪及脚本查询；新增死亡后按同型最近单位接管 |

#### `core/src/mindustry/entities/abilities/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Ability.java` | 已补待验 | `entities/abilities/ability.rs`<br>`entities/unit_abilities.rs` | 默认值、主生命周期或回调次序已核；新增脚本字段读写 |
| `ArmorPlateAbility.java` | 编译已过 | `entities/abilities/armor_plate_ability.rs`<br>`modding/patch_abilities.rs` | 15：图标名、UI 缩放和护甲材质缺省后缀；无头服纹理解析待核 |
| `EmptyDataAbility.java` | 整体验收 | `entities/abilities/empty_data_ability.rs`<br>`io/entity_save.rs`<br>`entities/comp/unit_comp.rs` | 空子类无新增行为；读取数量不符时保存 data，按首项占位判断重建并顺序恢复 |
| `EnergyFieldAbility.java` | 编译已过 | `entities/abilities/energy_field_ability.rs`<br>`entities/unit_ability_adapters.rs` | 17：内联状态序列、索引和追加补丁，缺名、冲突及失败撤销，待实测 |
| `ForceFieldAbility.java` Δ | 编译已过 | `entities/abilities/force_field_ability.rs`<br>`entities/unit_abilities.rs` | 02、12：护盾、反弹、同 ID 弹的引用和回读 |
| `LiquidExplodeAbility.java` | 已核部分 | `entities/abilities/liquid_explode_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 死亡沉积半径最小 1，Simplex 剔除和径向衰减 |
| `LiquidRegenAbility.java` | 已核部分 | `entities/abilities/liquid_regen_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 受损且不飞行、0.6 倍半径吸取指定液体，速度 5、恢复倍率 6 |
| `MoveEffectAbility.java` | 已核部分 | `entities/abilities/move_effect_ability.rs` | 无头跳过、速度平方门槛、间隔或概率、可见性及偏移 |
| `MoveLightningAbility.java` | 编译已过 | `entities/abilities/move_lightning_ability.rs`<br>`entities/unit_ability_adapters.rs` | 15：地面发电区、逐帧触发、原对象和圆环采样 |
| `RegenAbility.java` | 已核部分 | `entities/abilities/regen_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 最大生命百分比与固定值相加再乘 delta |
| `RepairFieldAbility.java` | 已补待验 | `entities/abilities/repair_field_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 生命周期已核；补整数环绕 |
| `ShieldArcAbility.java` | 编译已过 | `entities/abilities/shield_arc_ability.rs`<br>`entities/unit_ability_adapters.rs`<br>`entities/unit_abilities.rs` | 02、12：护盾、反弹、同 ID 弹的引用和回读 |
| `ShieldRegenFieldAbility.java` | 已核部分 | `entities/abilities/shield_regen_field_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 冷却后同队半径查找、上限、仅有效时特效和随机音调 |
| `SpawnDeathAbility.java` | 编译已过 | `entities/abilities/spawn_death_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 05：按实际对象设置出生朝向 |
| `StatusFieldAbility.java` | 编译已过 | `entities/abilities/status_field_ability.rs`<br>`ui/dialogs/content_info_dialog.rs` | 17：内联状态序列、索引和追加补丁，缺名、冲突及失败撤销，待实测 |
| `SuppressionFieldAbility.java` | 已核部分 | `entities/abilities/suppression_field_ability.rs`<br>`entities/unit_ability_adapters.rs` | 非活跃隐藏、maxDelay 周期、旋转偏移压制与粒子曲线 |
| `UnitSpawnAbility.java` | 编译已过 | `graphics/unit_renderer.rs`<br>`entities/abilities/unit_spawn_ability.rs` | 11：队伍未超上限且不在载荷中时绘制产出投影 |

#### `core/src/mindustry/entities/bullet/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ArtilleryBulletType.java` | 已核部分 | `entities/bullet/artillery_bullet_type.rs` | fslope 和 timer0 拖尾 |
| `BasicBulletType.java` | 编译已过 | `entities/bullet/basic_bullet_type.rs` | 10：按父类及各自顺序绘制部件、拖尾和水下层次 |
| `BombBulletType.java` | 整体验收 | `entities/bullet/bomb_bullet_type.rs`<br>`content/unit_types.rs`<br>`modding/patch_bullets.rs` | 三构造、shell 贴图、速度 0.7、寿命 30、缩放和碰撞等十项覆写；内建 27/25 及补丁均用 |
| `BulletType.java` Δ | 已补待验 | `entities/bullet/bullet_type.rs`<br>`entities/combat_world/context.rs` | 追踪、溅射、命中与延迟碎片已核；补网络创建、纹理和子弹不继承父弹 data |
| `ContinuousBulletType.java` | 已核部分 | `entities/bullet/continuous_bullet_type.rs` | 间隔、时间倍率和伤害还原 |
| `ContinuousFlameBulletType.java` | 已核部分 | `entities/bullet/continuous_flame_bullet_type.rs` | 核对自定义绘制，不套用普通弹头绘制 |
| `ContinuousLaserBulletType.java` | 已核部分 | `entities/bullet/continuous_laser_bullet_type.rs` | 核对自定义绘制，不套用普通弹头绘制 |
| `EmpBulletType.java` | 已补待验 | `entities/bullet/emp_bullet_type.rs`<br>`entities/combat_world/context.rs`<br>`ai/block_indexer.rs` | 状态施加及持续伤害路径接实际帧、死亡与破盾事件 |
| `EmptyBulletType.java` | 整体验收 | `entities/bullet/empty_bullet_type.rs`<br>`content/blocks.rs`<br>`modding/patch_bullets.rs` | 六项覆写：不可命中、关闭地空及地块碰撞、速度 0、不继承速度；碎片及间隔弹、补丁构造均引用 |
| `ExplosionBulletType.java` | 整体验收 | `entities/bullet/explosion_bullet_type.rs`<br>`content/block_missiles.rs`<br>`modding/patch_bullets.rs` | 两构造及十项初值；射程取 20 与半径乘 2 再除 3 的较大值；七种内建导弹及补丁均用 |
| `FireBulletType.java` | 编译已过 | `entities/bullet/fire_bullet_type.rs` | 13：保留原地块引用、联机创建火球及火焰事件 |
| `FlakBulletType.java` | 已核部分 | `entities/bullet/flak_bullet_type.rs` | 近炸引信回调 |
| `InterceptorBulletType.java` | 编译已过 | `entities/bullet/interceptor_bullet_type.rs` | 17：扫掠和拦截，单槽 data 接拦截目标 |
| `LaserBoltBulletType.java` | 编译已过 | `entities/bullet/laser_bolt_bullet_type.rs` | 10：按父类及各自顺序绘制部件、拖尾和水下层次 |
| `LaserBulletType.java` | 已核部分 | `entities/bullet/laser_bullet_type.rs` | 核对自定义绘制，不套用普通弹头绘制 |
| `LightningBulletType.java` | 已核部分 | `entities/bullet/lightning_bullet_type.rs` | 射程、随机长度和伤害 |
| `LiquidBulletType.java` | 已补待验 | `entities/bullet/liquid_bullet_type.rs` | 13 已编译原地块引用；另接液体弹、点燃和灭火的共享地块 |
| `MassDriverBolt.java` | 编译已过 | `entities/bullet/mass_driver_bolt.rs`<br>`entities/combat_world/mass_driver.rs` | 17：投射、收货及掉落，共享货单数据槽 |
| `MissileBulletType.java` | 整体验收 | `entities/bullet/missile_bullet_type.rs`<br>`content/unit_types.rs`<br>`content/blocks.rs` | 三构造、双颜色、0.08 追踪、8×8、爆炸音、0.2 拖尾和寿命 52；八种单位弹及三种方块弹同模板 |
| `MultiBulletType.java` | 已补待验 | `entities/bullet/multi_bullet_type.rs` | 次数、最后返回和 DPS 已核；多发间共享质量驱动器货单 |
| `PointBulletType.java` | 编译已过 | `entities/bullet/point_bullet_type.rs` | 15：命中、吸血、电磁弹与贴附按真实单位或建筑引用回调 |
| `PointLaserBulletType.java` | 编译已过 | `entities/bullet/point_laser_bullet_type.rs` | 15：碰撞后实时查目标，吸血束按 targetable，脚本及载入时恢复材质和部件 |
| `RailBulletType.java` | 已核部分 | `entities/bullet/rail_bullet_type.rs` | 穿透投影和特效 |
| `SapBulletType.java` | 编译已过 | `entities/bullet/sap_bullet_type.rs` | 17：吸血束按 targetable 判断，单槽 data 保存目标实时引用 |
| `ShrapnelBulletType.java` | 已核部分 | `entities/bullet/shrapnel_bullet_type.rs` | 核对自定义绘制，不套用普通弹头绘制 |
| `SpaceLiquidBulletType.java` | 编译已过 | `entities/bullet/space_liquid_bullet_type.rs` | 10、17：绘制层次及单槽 data 接太空液体 |

#### `core/src/mindustry/entities/comp/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockUnitComp.java` | 已核部分 | `entities/comp/block_unit_comp.rs`<br>`world/blocks/defense/turrets/runtime.rs` | 代理绑定及贴图、尺寸、队伍、弹药、生命和死亡转发 |
| `BuilderComp.java` | 编译已过 | `entities/comp/builder_comp.rs`<br>`@desktop/native_builder_plan.rs` | 18：施工帧保留原核心和库存；选择事件后重读建造者、队伍、类型及限额，待验搬迁 |
| `BuildingComp.java` | 已补待验 | `world/building.rs`<br>`world/retained_objects.rs` | 真实配置、空玩家和保留 lastConfig；补默认建筑实体与队伍层取实际贴图，待验动态覆盖 |
| `BuildingTetherComp.java` | 编译已过 | `entities/comp/building_tether_comp.rs`<br>`entities/unit_world.rs` | 17：按原建筑地块引用、队伍及死亡判断失效并请求单位消失 |
| `BulletComp.java` | 编译已过 | `entities/comp/bullet_comp.rs`<br>`entities/combat_world.rs` | 17：子弹目标、地块及黏附引用，单一 data 槽及入池重置，任意脚本对象未接 |
| `ChildComp.java` | 已补待验 | `world/blocks/rot_block.rs`<br>`entities/effect.rs`<br>`core/logic.rs` | 修理炮、各炮塔、建造炮塔、质量及载荷驱动共用真实对象角度，待验借出、拾取和退役 |
| `CrawlComp.java` | 已核部分 | `entities/comp/crawl_comp.rs`<br>`entities/unit_world.rs` | 逐格碾压敌方建筑、深水占比 0.75、固体减速与节段转角、扬尘 |
| `DamageComp.java` | 整体验收 | `entities/comp/damage_comp.rs`<br>`entities/comp/bullet_comp.rs`<br>`entities/combat_world.rs` | 唯一字段为 f32 伤害，唯一宿主弹体初值和池重置均 0，创建时按弹种及倍率赋值 |
| `DecalComp.java` | 已核部分 | `entities/comp/decal_comp.rs`<br>`entities/decals.rs` | 混色、末 2% 淡出、裁剪 2 倍图宽、池化和不序列化；30 张焦痕已接图集 |
| `DrawComp.java` | 已核部分 | `entities/draw_group.rs`<br>`@desktop/native_draw_group.rs` | 缺省最大 f32，天气及两种发射对象使用，另八类取重载裁剪；待验边界 |
| `EffectStateComp.java` | 编译已过 | `entities/effect/effect_state.rs`<br>`@desktop/native_draw_group.rs` | 18：复用原绘制参数和颜色，脚本按组先后执行，寿命写回及池回收，待验延迟和对象身份 |
| `ElevationMoveComp.java` | 已核部分 | `entities/comp/vel_comp.rs` | 通过 VelComp 按飞行状态切换普通实体碰撞 |
| `EntityComp.java` | 编译已过 | `entities/unit_creation.rs`<br>`entities/unit_ref.rs` | 13：玩家控制器保留原玩家对象；换控重置插值，编号仅用于传输 |
| `FireComp.java` | 编译已过 | `entities/comp/fire_comp.rs`<br>`io/world_entity_sync.rs`<br>`io/world_entity_save.rs` | 17：建筑受伤回调后重读同一火焰当前地块和坐标，再按顺序伤害及点燃单位 |
| `HealthComp.java` | 编译已过 | `entities/comp/health_comp.rs`<br>`entities/unit_world.rs` | 17：受击衰减、持续伤害、回血和死亡，kill 与 clamp 浮点边界 |
| `HitboxComp.java` | 已补待验 | `entities/comp/hitbox_comp.rs`<br>`entities/comp/unit_comp.rs` | 添加、碰撞尺寸及位移已核；另补读档后刷新 |
| `ItemsComp.java` | 编译已过 | `entities/comp/items_comp.rs`<br>`entities/comp/unit_comp.rs` | 17：物品堆栈、异类替换、32 位环绕、容量钳制及逐帧 0.05 插值 |
| `LaunchCoreComp.java` | 已补待验 | `entities/comp/launch_core_comp.rs`<br>`@desktop/native_draw_group.rs` | 类 11 不序列化；补分组、父对象、烟雾、图标和阴影；原版未见主动创建 |
| `LegsComp.java` | 编译已过 | `entities/comp/legs_comp.rs`<br>`entities/unit_world.rs` | 11：死亡三次动态爆炸、腿段及延长段碎片 |
| `MechComp.java` | 编译已过 | `io/entity_sync.rs`<br>`entities/comp/mech_comp.rs` | 17：可见性与脚步绘制，迷雾、地色、脚步及履带视觉随机 |
| `MinerComp.java` | 已验局部 | `entities/comp/miner_comp.rs`<br>`entities/unit_world.rs` | 15d 零号地区手采至 43 铜、达标转建造，续验墙矿及联机 |
| `OwnerComp.java` | 编译已过 | `entities/comp/owner_comp.rs`<br>`entities/comp/bullet_comp.rs`<br>`entities/combat_world.rs` | 19：弹体生成、消费及回池共用真实单位、建筑或弹体引用；其余 Entityc 未接 |
| `PayloadComp.java` | 编译已过 | `entities/comp/payload_comp.rs`<br>`entities/application_tasks.rs` | 17：销毁、失败投放、未入组对象同步派发及同一对象只扣一次 |
| `PhysicsComp.java` | 已核部分 | `entities/comp/physics_comp.rs`<br>`world/blocks/defense/turrets/tractor_beam_turret.rs` | 质量为命中尺寸平方乘 π，远端 impulseNet 经碰撞感知移动；续验牵引及同步 |
| `PlayerComp.java` | 已补待验 | `entities/comp/player_comp.rs`<br>`io/player_serialization.rs`<br>`entities/player_world.rs` | 17b 聊天身份已验；清组先卸标记再换控，补真实玩家断线及编辑器清组，待多人 |
| `PosComp.java` | 已补待验 | `entities/comp/pos_comp.rs`<br>`io/entity_sync.rs` | 12 类位置读写和地块查询，脚本保留对象并写回单位坐标和旋转，待验重入 |
| `PosTeamDef.java` | 已补待验 | `entities/comp/pos_team_def.rs`<br>`ai/types/logic_ai.rs` | 类 28 单独分配、默认队和零向量；逻辑控制器复用同一对象，脚本创建和全部 IO 未接 |
| `PowerGraphUpdaterComp.java` | 已补待验 | `core/logic.rs`<br>`world/blocks/power/runtime.rs` | 独立更新者实体、组成员和顺序，载荷及放置、编辑器、合并拆分、重建和清场 |
| `PuddleComp.java` | 编译已过 | `entities/comp/puddle_comp.rs`<br>`io/world_entity_sync.rs`<br>`io/world_entity_save.rs` | 17：中心用原地块，周围取当前世界；扣液、扩散及移除按实际对象 |
| `RotComp.java` | 编译已过 | `io/entity_sync.rs`<br>`entities/comp/rot_comp.rs` | 02：本地单位消费同步值但保持本地位姿，插值两端归当前值 |
| `SegmentComp.java` | 编译已过 | `input/command_selection_queries.rs`<br>`entities/comp/segment_comp.rs` | 12、13：非头节选取、节段持有、速度更新顺序及邻居引用 |
| `ShieldComp.java` | 编译已过 | `entities/comp/shield_comp.rs`<br>`entities/unit_combat_access.rs` | 17：先盾后血、破盾及浮点边界，死亡回调后重查实际护盾 |
| `ShielderComp.java` | 已核部分 | `entities/comp/bullet_comp.rs`<br>`entities/bullet/defense_adapter.rs` | 空接口的实际吸收行为在子弹与防御适配层 |
| `StatusComp.java` | 已补待验 | `entities/comp/status_comp.rs`<br>`entities/unit_world.rs` | 实时伤害、反应、死亡 RPC、破盾、解锁、回调重入及撤销首个匹配项 |
| `SyncComp.java` | 已补待验 | `entities/unit_world.rs`<br>`entities/world_labels.rs` | 补真实玩家、单位和天气移除及客户端删除集合，待验换控、重入和同号 |
| `TankComp.java` | 已补待验 | `entities/comp/tank_comp.rs`<br>`entities/comp/unit_comp.rs` | 已核可见性与脚步绘制；另补迷雾、地色、脚步及履带视觉随机 |
| `TargetDummyComp.java` | 编译已过 | `entities/comp/target_dummy_comp.rs`<br>`entities/unit_combat_access.rs` | 17：着陆及载荷豁免，受伤转发按真实防御子类和载荷实例 |
| `TeamComp.java` | 编译已过 | `entities/comp/team_comp.rs` | 13：大单位的迷雾判定和按当前视野显示 |
| `TimedComp.java` | 编译已过 | `entities/comp/timed_comp.rs`<br>`entities/effect.rs` | 15：统一弹体时间、灯光分派及移除和吸收对象 |
| `TimedKillComp.java` | 编译已过 | `entities/comp/timed_kill_comp.rs`<br>`entities/unit_world.rs` | 17：末优先级限时、kill 及 fin 供实际更新与绘制，待验载荷交接 |
| `TimerComp.java` | 已补待验 | `entities/comp/timer_comp.rs`<br>`world/building.rs` | 玩家六槽、建筑和弹体，区分无穷禁用与时钟回拨；接脚本实时槽，待实测 |
| `UnderwaterMoveComp.java` | 编译已过 | `entities/comp/underwater_move_comp.rs` | 17：可选水下层、目标过滤及地面混色绘制；无内置对应实体，待自定义绑定 |
| `UnitComp.java` | 已补待验 | `entities/comp/unit_comp.rs`<br>`entities/unit_world.rs` | 升空和脚本感知；补死亡幂运算、射后重读类型、移除拖尾和登记，待验坠毁 |
| `UnitTetherComp.java` | 已补待验 | `entities/comp/unit_tether_comp.rs`<br>`entities/unit_world.rs` | 读档和同步后按分组查原单位，死亡、移除或换队时移除；无内置类，不扩协议 |
| `VelComp.java` | 编译已过 | `entities/comp/vel_comp.rs`<br>`entities/unit_world.rs` | 12、13、17：节段、移动与通行顺序，保留 NaN 的速度衰减 |
| `WaterCrawlComp.java` | 已补待验 | `entities/comp/unit_comp.rs`<br>`entities/comp/vel_comp.rs` | 水域碰撞、速度及液面读取按 floorWorld 与 floorOn 区分，待验地形边界 |
| `WaterMoveComp.java` | 已补待验 | `entities/comp/water_move_comp.rs`<br>`graphics/unit_renderer.rs` | 水域碰撞、速度及液面读取按 floorWorld 与 floorOn 区分，待验地形边界 |
| `WeaponsComp.java` | 已补待验 | `entities/comp/unit_comp.rs`<br>`entities/unit_world.rs` | 补真实玩家、单位和天气移除及客户端删除集合，待验换控、重入和同号 |
| `WorldLabelComp.java` | 编译已过 | `entities/comp/world_label_comp.rs`<br>`io/world_entity_sync.rs`<br>`io/world_entity_save.rs` | 05、12：同 ID 对象快照，定向标签沿用原连接 |

#### `core/src/mindustry/entities/effect/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ExplosionEffect.java` | 已核部分 | `entities/effect/explosion_effect.rs`<br>`content/unit_types/effects.rs` | 冲击圈、烟和火星参数，按 ID 与 ID+1 取向量，火星光随剩余寿命缩放 |
| `MultiEffect.java` | 编译已过 | `entities/effect.rs` | 15：已核多重、嵌套、旋转及顺序；补加载时两端按父子次序注册效果 ID |
| `NoiseEffect.java` | 已核部分 | `entities/effect/noise_effect.rs`<br>`graphics/env_renderers.rs` | 噪声滚动、分层倍率和视口 |
| `ParticleEffect.java` | 已核部分 | `entities/effect/particle_effect.rs` | 随机长度、镜像、宽高延时插值与光照 |
| `RadialEffect.java` | 编译已过 | `entities/effect.rs` | 15：已核多重、嵌套、旋转及顺序；补加载时两端按父子次序注册效果 ID |
| `SeqEffect.java` | 编译已过 | `entities/effect/seq_effect.rs` | 15：已核多重、嵌套、旋转及顺序；补加载时两端按父子次序注册效果 ID |
| `SoundEffect.java` | 已补待验 | `entities/effect.rs`<br>`modding/patch_fields.rs` | 仅显式初始化时继承子特效延迟，创建不隐式初始化 |
| `TriangleEffect.java` | 已核部分 | `entities/effect/triangle_effect.rs` | 尺寸插值、旋转与偏移，色值使用主插值、灯光使用色彩插值 |
| `WaveEffect.java` | 已核部分 | `entities/effect/wave_effect.rs`<br>`content/unit_types.rs` | 半径、多边形旋转和光照 |
| `WrapEffect.java` | 编译已过 | `entities/effect.rs` | 15：已核多重、嵌套、旋转及顺序；补加载时两端按父子次序注册效果 ID |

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
| `ShootAlternate.java` | 已验局部 | `entities/pattern/shoot_alternate.rs` | 18c Duo 战斗，双管偏移、翻转和环绕取余已核；未量逐管及中途改配 |
| `ShootBarrel.java` | 编译已过 | `entities/pattern/shoot_barrel.rs` | 12、13：解析和残缺三元组处理 |
| `ShootHelix.java` | 编译已过 | `entities/pattern/shoot_helix.rs` | 12、13：解析和自定义 offset 构造 |
| `ShootMulti.java` | 编译已过 | `entities/pattern/shoot_multi.rs` | 12：8 种射击模式的解析、嵌套及默认值，已核回调顺序 |
| `ShootPattern.java` | 已验局部 | `entities/pattern/shoot_pattern.rs` | 18c Dagger 普通射击；逐发延迟、空 mover、不增桶，待验动态覆写 |
| `ShootSine.java` | 编译已过 | `entities/pattern/shoot_sine.rs` | 12：两构造、4/20 初值、环绕弹序及正弦查表，逐发延迟不增桶；待核回调中途改配 |
| `ShootSpread.java` | 编译已过 | `entities/pattern/shoot_spread.rs` | 12：默认 5、圆周 360f 除点数、居中角与逐发延迟，不增桶；待核回调中途改配 |
| `ShootSummon.java` | 编译已过 | `entities/pattern/shoot_summon.rs` | 12：8 种射击模式的解析、嵌套及默认值，已核回调顺序 |

#### `core/src/mindustry/entities/units/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AIController.java` | 编译已过 | `entities/units/ai_controller.rs`<br>`io/entity_sync.rs` | 13：首次实际取目标、未注册场不移动，波次载入强制注册 |
| `BuildPlan.java` | 已补待验 | `entities/units/build_plan.rs` | 构造复制、可放置、旋转、修废墟、命中及坐标环绕；待验文本、Java 直连及配置引用 |
| `StatusEntry.java` | 编译已过 | `entities/units/status_entry.rs` | 15：初值已核；改同一对象和 5000 容量后进先出复用，区分普通计时重置与动态项 |
| `UnitController.java` | 编译已过 | `entities/units/unit_controller.rs` | 13：玩家控制器保留原玩家对象；换控重置插值，编号仅用于传输 |
| `WeaponMount.java` | 编译已过 | `entities/units/weapon_mount.rs` | 17：挂架实时引用、延迟射击及回调重入，按实际挂架恢复炮管和同步槽 |

### core-game

#### `core/src/mindustry/game/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AttackIndicators.java` | 已补待验 | `game/attack_indicators.rs`<br>`@desktop/native_minimap.rs`<br>`graphics/minimap_renderer.rs` | 伤害重置、900 tick、末槽交换删除；按未暂停 delta 计时并供小地图绘制 |
| `CampaignRules.java` | 已核部分 | `game/campaign_rules.rs`<br>`core/campaign_runtime.rs` | 九项持久字段、迷雾和暂停、目标计时、队伍 RTS 切换和非玩家重设、难度倍率 |
| `CampaignStats.java` | 编译已过 | `game/stats_json.rs`<br>`game/campaign_stats.rs` | 13 编译七表四标量读写；建拆、波次、失区和时长已核，单位表仍用 ID，待验跨图替换 |
| `Difficulty.java` | 整体验收 | `game/difficulty.rs`<br>`ui/dialogs/campaign_rules_dialog.rs`<br>`game/campaign_rules.rs` | 五档顺序与三倍率、百分比正反色、无修饰词和末换行；战役面板、规则与刷兵均消费 |
| `EventType.java` | 已补待验 | `game/event_type.rs`<br>`core/simulation_events.rs` | 17b 已验嵌套、聊天和图集；另补波次、出生及终局的每次独立事件对象和同次监听共享 |
| `FogControl.java` | 已补待验 | `game/fog_control.rs` | 即时队伍雾更新，阴影、小地图、缓存按序触发；世界加载前清雾，异步时序待验 |
| `GameStats.java` | 编译已过 | `game/stats_json.rs`<br>`game/game_stats.rs` | 13：省略全零或空表，保留非空表中的零值项 |
| `Gamemode.java` | 已补待验 | `game/gamemode.rs` | 五模式字段和实际攻击队；补脚本缺键描述，编辑器返回 ???mode.editor.description???，valid 待核 |
| `MapMarkers.java` | 已补待验 | `game/map_markers.rs`<br>`game/objective_markers.rs`<br>`@desktop/native_draw_group.rs` | 三通道交换删除、索引及 UBJSON 读写，补建筑及图标绑定，续验存档与客户端 |
| `MapObjectives.java` | 已补待验 | `game/map_objectives.rs`<br>`game/map_objectives_json.rs`<br>`game/objective_markers.rs` | 18c 已验始发首任务及重进；六项任务计数保留整数传参，待验分组和语言回退 |
| `Objectives.java` | 编译已过 | `game/objectives.rs` | 15：模组阵营条目共享、默认成本、字符串目标、存档名、解锁和研究 |
| `Rules.java` | 已补待验 | `game/rules.rs`<br>`game/rules_json.rs`<br>`modding/script_host/rules.rs` | 15d 已验间隔；队伍规则脚本读写，Java 常用标量只读，复杂对象和复制待验 |
| `Saves.java` | 已验局部 | `game/saves.rs`<br>`@desktop/capture_save.rs` | 19c Logic731 完整重启读档；时区、地区和同槽恢复待验 |
| `Schematic.java` | 已验局部 | `game/schematic.rs` | 17b 已验本机 3×1 蓝图、重启保留配置和旋转；另编译覆盖共享标签及可空配置，待验临时池 |
| `Schematics.java` | 已验局部 | `game/schematics.rs`<br>`game/schematics_library.rs`<br>`game/schematics_selection.rs`<br>`graphics/schematic_renderer.rs`<br>`@desktop/schematic_gpu.rs` | 17b 本地 MSCH v1 物品及空配置、重启、预览；未验直接设块旋转及重名覆盖 |
| `SectorInfo.java` | 编译已过 | `content/runtime_context.rs`<br>`game/sector_info.rs` | 12：按发射台索引判定出口，另核储量、光照、60 采样及进出口缓存 |
| `SpawnGroup.java` | 编译已过 | `game/spawn_group.rs`<br>`ai/unit_wave_spawn_host.rs` | 15：数量、护盾、首领、载荷及 JSON；模组事件中改同一引用和空单位类型未支持 |
| `Team.java` | 已补待验 | `game/team.rs`<br>`modding/script_host/game_objects.rs` | 六基础队和后续配色、核心及实时规则；补属性感知、对象感知和无感知标志 |
| `Teams.java` | 已补待验 | `game/teams.rs`<br>`game/team_unit_count.rs`<br>`modding/script_host/team_data.rs` | 惰性槽、活动队和清树；补计划队列、移除和配置真实引用及建筑类型查询，待验换图 |
| `Universe.java` | 已核部分 | `game/universe.rs`<br>`core/campaign_runtime.rs` | 公转、时钟、载入方案、照明、进出口、离线生产及入侵 |
| `Waves.java` | 编译已过 | `game/waves.rs` | 03 编译模组录入；版本 7、28 组默认及星球过程生成已核，待验随机序 |

### core-graphics

#### `core/src/mindustry/graphics/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockRenderer.java` | 编译已过 | `graphics/block_renderer.rs`<br>`graphics/block_renderer/index.rs`<br>`graphics/block_renderer/passes.rs` | 18：四叉树、阴影、分块缓存和独立光树，GPU 恢复时阴影暗区失效，续核换覆盖 |
| `BuildingCacheLayer.java` | 整体验收 | `graphics/building_cache_layer.rs`<br>`graphics/block_renderer/index.rs` | Under 和 Normal 为 29.5、30；顺序、数量及层表逐项供分块缓存索引使用 |
| `CacheLayer.java` | 已补待验 | `graphics/cache_layer.rs`<br>`@desktop/surface_gpu.rs`<br>`@desktop/main.rs` | 引用和 ID 分离，新增、末尾追加、重复对象及动态层失效，待验自定义覆写与恢复 |
| `CubemapMesh.java` | 已补待验 | `graphics/cubemap_mesh.rs`<br>`@desktop/planet_gpu.rs` | 新增脚本动态切换天空盒，真实 GL 六面上传、滤波、环绕与释放，待实机 |
| `DebugCollisionRenderer.java` | 已核部分 | `graphics/debug_collision_renderer.rs`<br>`input/desktop_input.rs`<br>`@desktop/main.rs` | 调试快捷键切换 drawhitboxes；单位与弹体碰撞框、实心边界、地面格框及红半径进入世界绘制 |
| `Drawf.java` | 编译已过 | `graphics/drawf.rs`<br>`graphics/floor_renderer.rs`<br>`@desktop/main.rs` | 16：施工与激光透明度、虚线角步长、轮廓和文字着色 |
| `EnvRenderers.java` | 已补待验 | `graphics/env_renderers.rs`<br>`@desktop/env_renderers_gpu.rs`<br>`@desktop/main.rs` | 焦散及脚本缓存层共用程序、文件纹理和特效缓冲，按动画开关变尺寸，待验水下及附加混合 |
| `FloorRenderer.java` Δ | 已补待验 | `graphics/floor_renderer.rs`<br>`@desktop/renderer.rs` | 16 编译地形透明度；补动态层、墙、液体重放和同 shader 分 FBO，待验模组绘制 |
| `FogRenderer.java` | 已补待验 | `@desktop/native_network.rs`<br>`graphics/fog_renderer.rs` | 统一重置和当前玩家队伍即时排队，待验同尺寸同队读档及切队 |
| `IntelGpuCheck.java` | 已补待验 | `@desktop/intel_gpu_check.rs`<br>`@desktop/startup_launcher.rs`<br>`@desktop/main.rs` | 上次 Intel 标记和 GL 档位读写，Intel 2.1/2.0 路径待平台验证 |
| `InverseKinematics.java` | 已核部分 | `graphics/inverse_kinematics.rs`<br>`entities/comp/legs_comp.rs` | 两种求解入口、侧向 ±1° 引导、投影和长度钳位、严格有效界限，腿部更新调用 |
| `Layer.java` | 整体验收 | `graphics/layer.rs`<br>`ui/logic/statement_editor.rs`<br>`modding/script_host/renderer.rs` | 35 项名称、顺序与浮点值；稳定层序、逻辑选择器和脚本表逐项一致 |
| `LightRenderer.java` | 编译已过 | `graphics/light_renderer.rs`<br>`@desktop/light_gpu.rs`<br>`@desktop/main.rs` | 16：区域及线光透明度钳制、圆光不截、最小 FBO；环境合成及图层已核 |
| `LoadRenderer.java` | 编译已过 | `graphics/load_renderer.rs`<br>`@desktop/startup_launcher.rs`<br>`@desktop/load_renderer_gpu.rs` | 18：进度、GPU 字体及星球、GLES 300 es、资源释放及 24 字节顶点色 |
| `Lod.java` | 整体验收 | `graphics/lod.rs`<br>`@desktop/main.rs`<br>`@desktop/map_screenshot.rs` | 15d：禁用重置、1.4/0.8 阈值、0.2 渐变和 1/255 开关；像素截断前更新，截图不重算 |
| `MenuRenderer.java` | 编译已过 | `graphics/menu_renderer.rs`<br>`@desktop/main.rs` | 18：逐格缓存，生成前后只置生成位，待验模组多格 |
| `MinimapRenderer.java` | 编译已过 | `graphics/minimap_renderer.rs`<br>`@desktop/native_minimap.rs`<br>`@desktop/minimap_gpu.rs` | 18：预览专用环境颜色，不访问实时建筑，待验多格 |
| `MultiPacker.java` | 已补待验 | `graphics/multi_packer.rs`<br>`graphics/unit_icons.rs`<br>`@desktop/mod_atlas.rs` | 四页统计、轮廓及残骸，另接 JNI 增加和读取图块；返回裁图副本，非完整可写视图 |
| `NvGpuInfo.java` | 已核部分 | `@desktop/nv_gpu_info.rs`<br>`@desktop/renderer.rs` | 缓存 NVX 扩展、总量与可用显存查询枚举；启动按 KB×1000 输出总量 |
| `OverlayRenderer.java` | 已补待验 | `graphics/overlay_renderer.rs`<br>`@desktop/native_overlay.rs`<br>`graphics/building_selection.rs` | 队友本地计划、配置后选框、悬停后触摸预览分三阶段，待验同层顺序 |
| `Pal.java` | 已核部分 | `graphics/pal.rs` | 115 色逐通道 f32、透明度和别名已核；原版为可变颜色，脚本改色与共享引用未核 |
| `ParticleRenderer.java` | 编译已过 | `graphics/particle_renderer.rs`<br>`@desktop/particle_gpu.rs` | 15：实验点精灵容量、拖曳寿命、优先最新、异步与暂停；原版未见直接调用 |
| `Pixelator.java` | 已核部分 | `graphics/pixelator.rs`<br>`@desktop/pixelator_gpu.rs` | 缩放、截断、半像素偏移和结束层回写 |
| `Shaders.java` | 已补待验 | `@desktop/cache_shader_gpu.rs`<br>`@desktop/env_renderers_gpu.rs`<br>`modding/script_host/cache_layers.rs` | 缓存层和焦散；补 LoadShader、SpaceShader 文件及程序、日志和浮点整数 uniform；矩阵、attribute 和自定义 apply 未齐 |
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
| `MeshBuilder.java` | 已补待验 | `graphics/g3d/mesh_builder.rs`<br>`@desktop/planet_gpu.rs` | 仅六边形网格按基础种子重置，再复制渲染快照，待验补丁重建 |
| `MultiMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |
| `NoiseMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |
| `PlanetGrid.java` | 编译已过 | `graphics/g3d/planet_grid.rs` | 14：Ptile 坐标并补核邻接和缓存 |
| `PlanetMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |
| `PlanetParams.java` | 已核部分 | `graphics/g3d/planet_params.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/background_gpu.rs` | 视角、行星、缩放、界面及视口默认值；Rust 分开传投影绘制，未直接保留 renderer 回调 |
| `PlanetRenderer.java` | 已补待验 | `@desktop/planet_gpu.rs`<br>`graphics/g3d/planet_renderer.rs` | 离屏、事件、泛光、近裁面、逆投影拾取、视锥和图标顶点 |
| `ShaderSphereMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |
| `SunMesh.java` | 已补待验 | `graphics/g3d/planet_mesh.rs`<br>`graphics/g3d/planet_renderer.rs`<br>`@desktop/planet_gpu.rs` | 绝对半径、子网格、矩阵、云层和球体着色器；续核子矩阵解析及脚本 |

### core-input

#### `core/src/mindustry/input/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Binding.java` | 编译已过 | `input/binding.rs` | 18：SDL 物理与原始键名分离，Android 默认 Back，触屏忽略鼠标重绑，待设备 |
| `DesktopInput.java` | 已补待验 | `input/desktop_input.rs`<br>`input/payload_input.rs` | 18c 已验原版服建拆；另补单引用首匹配删除、命令和悬停共用地图遮挡 |
| `InputHandler.java` Δ | 已补待验 | `input/input_handler.rs`<br>`input/remote_control.rs`<br>`input/payload_input.rs` | 17b 已验蓝图；另补按调用窗口查询命中和队友计划悬停，待验镜头同帧变化 |
| `MobileInput.java` | 已补待验 | `input/mobile_input.rs`<br>`input/mobile_input/host.rs`<br>`@desktop/native_mobile_input.rs` | 15d 模拟双指暂停，另改逐触点命中、原地块双击、移除首个计划和大地图焦点 |
| `PlaceMode.java` | 整体验收 | `input/place_mode.rs`<br>`input/desktop_input.rs`<br>`input/mobile_input/plans.rs` | 5 项顺序和 none 缺省；桌面放拆、移动端蓝图及重建选择、绘制与复位一致 |
| `Placement.java` | 编译已过 | `input/placement.rs`<br>`input/placement_hooks.rs`<br>`input/placement_chain.rs` | 18：路径、链、A* 和矩形；智能桥按格和原建筑判可放置，待验运输钩子 |

### core-io

#### `core/src/mindustry/io/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `JsonIO.java` | 编译已过 | `io/json_io.rs`<br>`game/rules_json.rs`<br>`game/json_fields.rs` | 15：规则按字段、Arc 非有限值、旧名称迁移；补标记及目标原型省略 |
| `MapIO.java` | 已补待验 | `io/map_io.rs`<br>`editor/map_editor.rs` | 18 编译预览建筑；另补生成位、物流生产、货运、旧类及部分逻辑；处理器、内存 v1+、炮塔、施工与载荷读取未全接 |
| `SaveFileReader.java` | 已验局部 | `io/save_file_reader.rs` | 17b 旧图短块和 MSCH，19c 原版分区；51 个方块、4 个模组别名，待验错长和自定义区 |
| `SaveIO.java` | 已补待验 | `io/save_io.rs`<br>`io/save_runtime.rs` | 17b 工具、18c 入图、19c 读档；另补错误头有符号输出，待验异常释放 |
| `SaveMeta.java` | 已验局部 | `io/save_runtime_meta.rs`<br>`io/save_meta.rs` | 17b 槽位及备份、18c Terrain18 标签；版本按标签缺省 0，续验损坏 mods、空名及备份读取 |
| `SaveOptions.java` | 整体验收 | `io/save_options.rs`<br>`io/save_runtime.rs`<br>`io/save_runtime_meta.rs` | 默认不嵌资源、无额外标签；地图、导出、专服入参分别传资源区及标签副本 |
| `SavePreviewLoader.java` | 已核部分 | `@desktop/minimap_gpu.rs` | 去 .spreview 后解码，失败删错图并记日志；Rust 同步，已有预览 PNG 仅证明写入 |
| `SaveReadState.java` | 整体验收 | `io/map_io.rs`<br>`io/save_runtime_meta.rs`<br>`io/save_runtime.rs` | 固定上下文、预览位、可空规则串和空建筑序列；17b v4、18c 预览与网络、19c v13 按序移交 |
| `SaveVersion.java` Δ | 已补待验 | `io/save_version.rs`<br>`io/save_runtime.rs`<br>`io/map_io.rs` | 19c 已验原版 v13 补丁档；补类表越界和错误资产类型，未开放插件自定义区注册 |
| `TypeIO.java` Δ | 编译已过 | `io/type_io.rs`<br>`io/entity_sync.rs` | 11 已验建拆，18 编译物液保留实物，线上仍标记 5 和类型、ID；本地字符不增线上标号 |

#### `core/src/mindustry/io/versions/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `LegacyIO.java` | 编译已过 | `game/spawn_group.rs`<br>`ui/dialogs/join_dialog.rs` | 03、13：旧单位映射与旧服务器列表迁移 |
| `LegacyRegionSaveVersion.java` | 已验局部 | `io/save_io.rs`<br>`io/save_runtime.rs` | 17b、18c v4 四区；1–6 仅元数据、内容、地图及实体，映射异常释放待验 |
| `LegacySaveVersion.java` Δ | 编译已过 | `io/save_version.rs`<br>`io/map_io.rs` | 01、12：尺寸限制、旧地图连续块、代理格与读写顺序 |
| `LegacySaveVersion2.java` | 已验局部 | `io/save_legacy.rs`<br>`io/world_entity_io.rs` | 17b v4 零实体；4–5 无 ID，u16 块、u8 类，缺失跳余长，待验非空实体 |
| `Save1.java` | 已核部分 | `io/save_legacy.rs` | 有符号字节组数及每组 i32 数量，逐条跳过无符号短块，待验旧图 |
| `Save10.java` | 整体验收 | `io/save_io.rs`<br>`io/save_version.rs`<br>`io/world_entity_io.rs` | 仅选版本 10；地图及实体改四字节长度，含标记和自定义区 |
| `Save11.java` Δ | 已验局部 | `io/data_patches.rs`<br>`io/save_legacy.rs` | 17b Frozen Forest 迁移成功，内容后补丁区仅零计数；未验非空 UTF-8 补丁 |
| `Save12.java` Δ | 已核部分 | `io/data_patches.rs`<br>`io/save_legacy.rs` | 先补丁再内容，忽略版本和图尺寸，以 i32 为数量，读完按路径缓存，待实测 |
| `Save13.java` | 整体验收 | `io/save_io.rs`<br>`io/save_runtime.rs`<br>`io/data_patches.rs` | 仅选当前版本 13；补丁先于内容读取，资源格式及规则解析按 13 分派 |
| `Save2.java` | 已核部分 | `io/save_legacy.rs` | 有符号字节组数及每组 i32 数量，逐条跳过无符号短块，待验旧图 |
| `Save3.java` | 已核部分 | `io/save_legacy.rs` | 短坐标、旋转和方块，整型配置追加不去重，再逐条跳过旧实体 |
| `Save4.java` | 整体验收 | `io/save_legacy.rs`<br>`io/save_version.rs`<br>`io/world_entity_io.rs` | 仅选 v4，先队伍后按默认类表委派，不读映射；17b、18c Maze 两队空计划、零实体 |
| `Save5.java` | 整体验收 | `io/save_io.rs`<br>`io/save_legacy.rs`<br>`io/world_entity_io.rs` | 仅选版本 5；实体映射起点，仍用无 ID 短块且不读自定义区 |
| `Save6.java` | 整体验收 | `io/save_io.rs`<br>`io/save_runtime.rs`<br>`io/world_entity_io.rs` | 仅选版本 6；旧分区短块，首次读取实体 ID，不读自定义区 |
| `Save7.java` | 整体验收 | `io/save_io.rs`<br>`io/save_runtime.rs`<br>`io/world_entity_io.rs` | 仅选版本 7；短块、读取自定义区，无标记区 |
| `Save8.java` | 整体验收 | `io/save_io.rs`<br>`io/save_runtime.rs`<br>`io/world_entity_io.rs` | 仅选版本 8；短块，首次读取标记区及其后的自定义区 |
| `Save9.java` | 整体验收 | `io/save_io.rs`<br>`io/save_version.rs`<br>`io/world_entity_io.rs` | 仅选版本 9；最后一种短块，兼容旧数据和七字节地块数据 |
| `ShortChunkSaveVersion.java` Δ | 编译已过 | `io/save_version.rs`<br>`io/map_io.rs` | 01、12：尺寸限制、旧地图连续块、代理格与读写顺序 |

### core-logic

#### `core/src/mindustry/logic/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ConditionOp.java` | 已补待验 | `logic/condition_op.rs` | 八符号、1e-6 和严格类型；物液已改按身份，待验跨图 strictEqual，其他类别未全接 |
| `Controllable.java` | 已核部分 | `logic/controllable.rs` | 两个 control 重载与所属队 |
| `CutsceneAction.java` | 整体验收 | `logic/cutscene_action.rs`<br>`logic/l_assembler.rs`<br>`world/blocks/logic/runtime.rs` | 七项顺序、名称和解析表，装配后分派状态、平移、缩放、停止、震动及 HUD 读写 |
| `FetchType.java` | 整体验收 | `logic/fetch_type.rs`<br>`logic/l_assembler.rs`<br>`world/blocks/logic/runtime.rs` | 单位、玩家、核心、建筑的对象和数量共八项；名称、装配与取值分派一致 |
| `GlobalVars.java` | 编译已过 | `modding/script_host/global_vars.rs`<br>`logic/global_vars.rs` | 18：物液双向保留实际对象，ID 查询校验现有身份，待验同号和回收 |
| `GlobalVarsDialog.java` | 编译已过 | `ui/dialogs/logic_dialog.rs`<br>`ui/logic/global_entries.rs` | 15：字体及图集、15 tick 刷新、滚动及分组；补标题、原生提示及变量显示条件 |
| `LAccess.java` | 整体验收 | `logic/l_access.rs`<br>`ui/logic/l_canvas/content_picker.rs`<br>`io/type_io.rs` | 77 项顺序和名称、两种对象、四项相机特权；71/75 项感知、五种控制和 15 个可设项在编辑器与读写一致 |
| `LAssembler.java` | 已验局部 | `logic/l_assembler.rs` | 19c 实测 set 装配、执行、重开和读档，待验动态类别、标签及非法指令 |
| `LCanvas.java` | 已补待验 | `ui/logic/l_canvas.rs`<br>`ui/logic/l_canvas/statement_layout.rs` | 19c 已验搜索 set 及拖选编辑；另补边缘滚动、中键、Tab、0.43s 长按提示和取消点击 |
| `LCategory.java` | 已补待验 | `logic/l_category.rs` | 七组颜色图标、14 键及 53 语句；接动态注册和类别身份筛选，待验扩展 |
| `LDrawable.java` | 已核部分 | `world/blocks/logic/runtime.rs`<br>`logic/l_drawable.rs` | 权限、绘制队列、UTF-16 和变量读写在 WorldLogicHost 分派 |
| `LExecutor.java` | 已补待验 | `logic/l_executor.rs`<br>`logic/unit_control.rs`<br>`logic/payload_control.rs` | 19c 处理器实际执行 result=731；另接出生事件与位置目标，待验同帧连跳波 |
| `LLocate.java` | 整体验收 | `logic/l_locate.rs`<br>`logic/l_statements.rs`<br>`logic/unit_locate.rs` | 矿、建筑、出生点、受损四项；顺序、默认 building、编辑参数及四路定位分派 |
| `LMarkerControl.java` | 整体验收 | `logic/l_marker_control.rs`<br>`ui/logic/statement_editor.rs`<br>`game/objective_markers.rs` | 26 项名称和顺序、38 个参数标签；编辑器重建、装配和标记控制同表 |
| `LParser.java` Δ | 已补待验 | `logic/l_parser.rs` | 扩展语句共用注册、筛选和读写，待验自定义控件和脚本 |
| `LPrintable.java` | 已核部分 | `world/blocks/logic/runtime.rs`<br>`logic/l_printable.rs` | 权限、绘制队列、UTF-16 和变量读写在 WorldLogicHost 分派 |
| `LReadable.java` | 已核部分 | `world/blocks/logic/runtime.rs`<br>`logic/l_readable.rs` | 权限、绘制队列、UTF-16 和变量读写在 WorldLogicHost 分派 |
| `LStatement.java` | 已补待验 | `logic/l_statement.rs`<br>`ui/logic/l_canvas.rs`<br>`ui/logic/l_canvas/statement_layout.rs` | 12 已编译颜色、弹层及复制；补分组换行、字体、标题、按钮命中及跳线高度 |
| `LStatements.java` | 已补待验 | `logic/l_statements.rs`<br>`ui/logic/statement_editor.rs`<br>`ui/logic/l_canvas.rs` | 19c 已验 set；另补三处边距、试听与类型过滤，待验 53 条布局和扩展 |
| `LUnitControl.java` | 整体验收 | `logic/l_unit_control.rs`<br>`ui/logic/statement_editor.rs`<br>`logic/unit_control.rs` | 21 项名称和顺序、38 个参数标签；编辑器、装配和单位控制分派一致 |
| `LVar.java` | 已验局部 | `modding/script_host/global_vars.rs`<br>`logic/l_var.rs` | 19c 变量面板数字 731 重启保持；另核物液实际引用，天气旧定义仍按序号 |
| `LWritable.java` | 已核部分 | `world/blocks/logic/runtime.rs`<br>`logic/l_writable.rs` | 权限、绘制队列、UTF-16 和变量读写在 WorldLogicHost 分派 |
| `LogicDialog.java` | 已补待验 | `ui/dialogs/logic_dialog.rs`<br>`ui/dialogs/logic_dialog/layout.rs` | 19c 已验 set 编辑和重启读回；另补编辑页轮询剪贴板、100ms 按压和移动提示 |
| `LogicFx.java` | 整体验收 | `logic/logic_fx.rs`<br>`logic/l_assembler.rs`<br>`ui/dialogs/effects_dialog.rs` | 33 项有序名称、效果、大小、旋转、颜色、数据和边界；同名替换不改顺序，装配和界面取注册对象 |
| `LogicOp.java` | 已补待验 | `logic/logic_op.rs` | 45 运算、16 单参、6 函数和随机源；待验跨图同 ID 物品及液体的 equal |
| `LogicRule.java` | 整体验收 | `logic/logic_rule.rs`<br>`logic/l_assembler.rs`<br>`world/blocks/logic/runtime.rs` | 31 项规则含十项队伍参数；逐项顺序、装配、地图范围、禁用和规则分派 |
| `LogicScript.java` | 编译已过 | `logic/logic_script.rs` | 15：特权汇编与执行分离，原版游戏未启用；构造未按规则传 allowLogicData |
| `MessageType.java` | 整体验收 | `logic/message_type.rs`<br>`ui/logic/statement_editor.rs`<br>`world/blocks/logic/runtime.rs` | 四种消息顺序、名称、announce 默认值，编辑器时长和任务文本分支 |
| `QueryShape.java` | 整体验收 | `logic/query_shape.rs`<br>`ui/logic/statement_editor.rs`<br>`world/blocks/logic/runtime.rs` | circle 和 rect 的顺序、切换、半径或宽高参数及查询区域分派 |
| `QueryType.java` | 整体验收 | `logic/query_type.rs`<br>`ui/logic/statement_editor.rs`<br>`logic/l_executor.rs` | 三类名称和顺序；编辑器仅列单位和建筑，bullet 可解析但执行跳过 |
| `RadarSort.java` | 整体验收 | `logic/radar_sort.rs`<br>`logic/radar.rs`<br>`entities/unit_world.rs` | 五种 f32 排序含负距离平方；按正反向取最大值，首项或严格更优才换，平分保留树遍历先项 |
| `RadarTarget.java` | 已补待验 | `logic/radar_target.rs` | 八种判定和高度阈值已核；攻方读取当前类型 canBoost，待验动态修改后再次扫描 |
| `Ranged.java` | 已补待验 | `logic/ranged.rs` | 八实现半径来源及索引、RTS、雷达、感知；补处理器和载荷实时射程，待联验 |
| `Senseable.java` | 已核部分 | `logic/senseable.rs` | 区分 NoSensed 与空对象；默认内容感知为 0 |
| `Settable.java` | 已核部分 | `logic/settable.rs` | 三类 setProp |
| `TileLayer.java` | 整体验收 | `logic/tile_layer.rs`<br>`ui/logic/statement_editor.rs`<br>`world/blocks/logic/runtime.rs` | 地面、矿层、方块、建筑读分派；编辑器和执行器写入均排除建筑 |

### core-maps

#### `core/src/mindustry/maps/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Map.java` | 已补待验 | `maps/map.rs` | 19 编译缺失和空标签本地化；另改排序、按原名匹配文件，待验空名与“未知”冲突 |
| `MapException.java` | 已补待验 | `maps/map_exception.rs`<br>`@server/runtime.rs`<br>`@server/server_control.rs` | 专服无核心改携真实地图，区别存档流错误；待验初次开图不开服、轮图时关闭 |
| `MapPreviewLoader.java` | 编译已过 | `maps/map_preview_loader.rs`<br>`@desktop/map_preview_gpu.rs` | 13：世界载入、重置、更新及雾区前预览检查 |
| `Maps.java` Δ | 已补待验 | `maps/maps.rs`<br>`@server/maps.rs` | 按末点取预览名；另补实时语言排序和首个原名匹配，待验专服重载及工具 |
| `SectorDamage.java` | 编译已过 | `maps/sector_damage.rs` | 08：两阶段离线损伤、寻路与重建，严格半径和碎石随机精度 |
| `SectorSubmissions.java` | 已补待验 | `maps/sector_submissions.rs` | 46 作者、地图、难度和波次及 51 讨论链逐项核，27 号护盾和三特例、星球面板取链；待新装载 |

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
| `RandomItemFilter.java` | 编译已过 | `maps/filters/random_item_filter.rs` | 13、15：镜像及滤镜回调；另补字段转换、顺序和随机初始化 |
| `RiverNoiseFilter.java` | 编译已过 | `maps/filters/river_noise_filter.rs` | 13：两段含等号阈值、实心墙和二级地板替换 |
| `ScatterFilter.java` | 编译已过 | `maps/filters/scatter_filter.rs` | 13：按坐标概率、空格和底面筛选，区分方块与覆盖层 |
| `SpawnPathFilter.java` | 已核部分 | `maps/filters/spawn_path_filter.rs` | 路径阻塞及半径判定 |
| `TerrainFilter.java` | 编译已过 | `maps/filters/terrain_filter.rs` | 13：倾斜噪声叠加归一化中心距离，含等号阈值控制墙体 |

#### `core/src/mindustry/maps/generators/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BaseGenerator.java` | 编译已过 | `maps/generators/base_generator.rs` | 18：墙与矿机类型、核心和地块引用、生成滤镜及天气地貌同分次序，待生成实测 |
| `BasicGenerator.java` | 编译已过 | `maps/generators/basic_generator.rs` | 15：核墙及矿机类型、核心、地块和滤镜，续验生成次序 |
| `BlankPlanetGenerator.java` | 已核部分 | `maps/planet/asteroid_generator.rs` | 空白世界、行星与地形生成步骤 |
| `FileMapGenerator.java` | 编译已过 | `maps/generators/file_map_generator.rs` | 13：地块和核心引用、生成滤镜、天气与地貌同分次序 |
| `PlanetGenerator.java` | 已验局部 | `maps/generators/planet_generator.rs` | 19c 三种生成器补丁 11 值对照；待验网格重置及默认蓝图 |
| `WorldGenerator.java` | 已核部分 | `maps/generators/world_generator.rs` | 空白世界、行星与地形生成步骤 |

#### `core/src/mindustry/maps/planet/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AsteroidGenerator.java` | 编译已过 | `@desktop/background_gpu.rs`<br>`maps/planet/asteroid_generator.rs` | 13：小行星生成和世界背景参数 |
| `ErekirPlanetGenerator.java` | 已验局部 | `maps/planet/erekir_planet_generator.rs` | 19c 实读原版档两种子和五项地貌参数；待验动态生成、还原及跨图 |
| `SerpuloPlanetGenerator.java` | 已验局部 | `maps/planet/serpulo_planet_generator.rs`<br>`@desktop/campaign_context.rs` | 19c 实读原版档双种子值，待验高度、别名、网格和跨图 |
| `TantrosPlanetGenerator.java` | 已验局部 | `maps/planet/tantros_planet_generator.rs` | 19c 实读原版档双种子值，待验高度、别名、网格和跨图 |

### core-mod

#### `core/src/mindustry/mod/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ClassLoaderCloser.java` | 已补待验 | `@native/jvm-host/lib.rs`<br>`@native/jvm-host/vm.rs`<br>`modding/java_mod.rs` | JNI 宿主和最小 Java ABI 处理 JAR 子优先、依赖顺序、关闭和卸载；完整插件 API 待验 |
| `ClassMap.java` | 已补待验 | `modding/content_parser.rs`<br>`modding/block_class_map.rs` | 天气、液体与阵营类型声明、文件定位和加载身份 |
| `ContentParser.java` Δ | 已补待验 | `modding/content_parser.rs`<br>`modding/patch_patterns.rs` | 失败保留声明 ID；接天气和八个武器区域字段，待验补丁加载及撤销 |
| `DataAssetCache.java` | 编译已过 | `modding/data_asset_cache.rs` | 15：单一同步缓存，后台逐项写入且覆盖和查询共用对象 |
| `DataAudioLoader.java` | 已补待验 | `ui/logic/l_canvas/sound_picker.rs`<br>`@desktop/audio_backend/logic_sound.rs` | 100001 起始、流式阈值、路径及卸载；接文件或字节、流式内存和脚本一次性回调 |
| `DataBundleLoader.java` | 已核部分 | `modding/data_bundle_loader.rs`<br>`@desktop/asset_runtime.rs` | 多次加载的还原顺序待核 |
| `DataImagePacker.java` Δ | 编译已过 | `@desktop/asset_runtime.rs`<br>`@desktop/renderer.rs` | 02：依据 PNG 头读取尺寸并限制解码 |
| `DataManager.java` Δ | 已补待验 | `@desktop/map_assets_icons.rs`<br>`modding/data_manager.rs` | 19c 原版档补丁事件对象及列表同源；重打包及卸载旧引用待验 |
| `DataPatcher.java` Δ | 已补待验 | `modding/data_patcher.rs`<br>`modding/patch_draw.rs` | 19c 雨雪及行星补丁值已验；另改 Java 撤销和贴图，默认蓝图、科技树与网格未齐 |
| `Mod.java` | 已验局部 | `modding/java_mod.rs`<br>`modding/java_mod/content.rs`<br>`@native/jvm-host/java_content.rs` | 15d、17b JDK 17 已验构造、内容、命令、初始化和回调；双端同一玩家身份，续核其余 Java 接口 |
| `ModClassLoader.java` | 已补待验 | `@native/jvm-host/lib.rs`<br>`@native/jvm-host/vm.rs`<br>`modding/java_mod.rs` | JNI 宿主和最小 Java ABI 处理 JAR 子优先、依赖顺序、关闭和卸载；完整插件 API 待验 |
| `ModListing.java` | 已补待验 | `modding/mod_listing.rs` | 安装、重装、依赖、HTTP 分类、检索、错误和图标；移动、模拟和桌面缓存分开 |
| `Mods.java` | 已补待验 | `modding/mods.rs`<br>`modding/mod_source.rs` | 17b 已验图集和内容；另接 Java 依赖、元数据及构造可见顺序，待验共享引用和撤销 |
| `NoPatch.java` | 已补待验 | `modding/data_patcher.rs`<br>`modding/patch_objects.rs` | 身份和部分方块字段禁改；载入覆盖的 region 及 UI 图标不再误报 |
| `Plugin.java` | 已验局部 | `modding/java_mod.rs`<br>`modding/java_mod/content.rs`<br>`@native/jvm-host/java_content.rs` | 15d、17b JDK 17 已验构造、内容、命令、初始化和回调；双端同一玩家身份，续核其余 Java 接口 |
| `Scripts.java` | 已补待验 | `modding/scripts.rs`<br>`modding/script_host/i18n_bundle.rs`<br>`modding/scripts_bootstrap.js` | 19c 已验应用队列及档内补丁；补平台、语言、数值和实体组件，待验复杂样式与平台身份 |

#### `core/src/mindustry/mod/data/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BundleAsset.java` | 编译已过 | `modding/data/bundle_asset.rs` | 15：缓存部分加载失败时保留成功项、记错后继续刷新 |
| `ContentAsset.java` | 已核部分 | `modding/data/content_asset.rs` | 默认单位、6 类、完整路径和覆写，短枚举及 i32 长度文本 |
| `DataAsset.java` Δ | 已验局部 | `modding/data/data_asset.rs` | 19c 已验一项原版存档补丁无警告、对象同源及列表同一；卸载和多次重载待验 |
| `DataAssetType.java` | 整体验收 | `modding/data/data_asset_type.rs`<br>`editor/map_assets_io.rs`<br>`io/data_patches.rs` | 六项顺序、目录、扩展、构造器、嵌入及本地化；编辑器导入和资源读写均消费 |
| `ImageAsset.java` Δ | 编译已过 | `modding/data/image_asset.rs`<br>`@desktop/asset_runtime.rs` | 02：服务端推图边长上限 2000，地图和生成缓存 4000 |
| `MusicAsset.java` | 整体验收 | `modding/data/music_asset.rs`<br>`modding/data/data_asset_type.rs`<br>`modding/data_manager.rs` | 仅返回 music 类型；按类型实例化，经共用数据读写后分流至音乐列表 |
| `PatchAsset.java` | 已验局部 | `modding/data/patch_asset.rs`<br>`service/random_uuid.rs` | 19c 已验一项原版存档补丁无警告、对象同源及列表同一；卸载和多次重载待验 |
| `SoundAsset.java` | 整体验收 | `modding/data/sound_asset.rs`<br>`modding/data/data_asset_type.rs`<br>`modding/data_manager.rs` | 仅返回 sound 类型；按类型实例化，经共用数据读写后分流至音效列表 |

### core-net

#### `core/src/mindustry/net/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Administration.java` Δ | 编译已过 | `net/administration.rs`<br>`@server/config.rs` | 13、17：封禁解禁事件、投票和踢出日志及持久化 |
| `ArcNetProvider.java` Δ | 已验局部 | `net/transport.rs`<br>`net/arc_net_provider.rs` | 11、18c 已验原版专服本机互通；续验 UDP 注册失败、满员和中途断开 |
| `BeControl.java` | 已补待验 | `net/be_control.rs`<br>`@desktop/be_control.rs`<br>`@server/server_launcher.rs` | 非 Steam 抢先版每 60 秒检查、手动查询及取消下载；仅保存上游包，不替换或重启 Rust |
| `CrashHandler.java` | 已补待验 | `net/crash_handler.rs`<br>`@desktop/mobile_crash.rs`<br>`@server/crash_handler.rs` | 15 编译本地报告；补移动快照和跨线程地区及时区，Android 取系统时区，待设备 |
| `Host.java` | 整体验收 | `net/host.rs`<br>`net/network_io.rs`<br>`modding/script_host/network_host.rs` | 两构造的 13 字段；默认端口 6567、空模式名，发现和大厅共用，预连接只可改延迟和端口 |
| `Net.java` | 已验局部 | `net/net.rs`<br>`net/snapshot.rs` | 11、18c 已验 160.8 custom，15d、17b 已验 Rust 双端；续验完整消息路由及异常 |
| `NetConnection.java` | 编译已过 | `net/administration.rs`<br>`net/net_connection.rs` | 17：连接、踢出及日志，以玩家句柄和连接替代 ID，待验同 ID 替换 |
| `NetworkIO.java` | 已补待验 | `io/network_io.rs`<br>`net/network_io.rs`<br>`@desktop/native_network.rs` | 18c 已验原版服进入、跳波及首核心，另核 16 距离阈值、800 字节拆包与双点名，待验静态雾 |
| `Packet.java` | 已核部分 | `net/packet.rs`<br>`net/rpc.rs` | 基本结构、流式进度和消息分发 |
| `Packets.java` | 已补待验 | `net/packets.rs`<br>`modding/script_host/packets.rs` | 消息结构已核；补握手事件中的可变字段及原地模组列表 |
| `ServerGroup.java` | 已补待验 | `net/server_group.rs` | 名称或首地址取键，隐藏及收藏即时读写真设置，点击不改原排序，待验社区服 |
| `SteamAdmin.java` | 编译已过 | `net/steam_admin.rs`<br>`@desktop/native_network/steam_admin.rs` | 15：原生管理入口和开房定时刷新，未实连 Steam |
| `Streamable.java` | 已核部分 | `net/streamable.rs` | 基本结构、流式进度和消息分发 |
| `ValidateException.java` | 已补待验 | `net/validate_exception.rs`<br>`net/net.rs` | 日志 Player#id 与原版一致；保留当次 ID 而非 Player，补直接及一层包装错误识别 |
| `WorldReloader.java` | 编译已过 | `net/world_reloader.rs` | 11、17：重载前重置、回调和分队，接连接保留的实际玩家 |

### core-service

#### `core/src/mindustry/service/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Achievement.java` | 已核部分 | `service/achievement.rs` | 90 成就、25 统计门槛、完成缓存、控制台例外及撤销，待验平台写入 |
| `GameService.java` | 编译已过 | `service/game_service.rs`<br>`service/service_runtime.rs`<br>`core/simulation_events.rs` | 17：通用触发、单位建筑和战役统计，成就对象集合；研究重查仍异步，待验平台写入 |
| `SStat.java` | 已核部分 | `service/s_stat.rs` | 21 键、32 位回绕、先清待写再存、两秒刷新和成就联动；待验平台回写 |

### core-type

#### `core/src/mindustry/type/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Category.java` | 整体验收 | `type_/category.rs`<br>`ui/fragments/placement_fragment.rs`<br>`modding/patch_meta.rs` | 10 项及名称、前后回绕，建造栏跳空回选与模组解析一致 |
| `CellLiquid.java` | 已补待验 | `type_/cell_liquid.rs`<br>`entities/comp/puddle_comp.rs` | 中心保留原地块，周围取当前世界；扣液、扩散及移除按实际对象 |
| `ErrorContent.java` | 已补待验 | `type_/error_content.rs`<br>`modding/mods.rs` | 未产生新内容的加载失败改注册真实错误对象，关联错误来源、文件和 ID；待验延迟解析 |
| `Item.java` | 编译已过 | `type_/item.rs`<br>`core/world.rs`<br>`world/retained_objects.rs` | 18：按对象身份保留旧物液，实际存档及逻辑读取，待核重号、跨图及末引用回收 |
| `ItemSeq.java` | 编译已过 | `type_/item_seq.rs` | 12：按原版键名和数值规则读写 |
| `ItemStack.java` | 编译已过 | `type_/item_stack.rs` | 12：按原版键名和数值规则读写 |
| `Liquid.java` | 编译已过 | `type_/liquid.rs`<br>`core/world.rs`<br>`world/retained_objects.rs` | 18：按对象身份保留旧物液，实际存档及逻辑读取，待核重号、跨图及末引用回收 |
| `LiquidStack.java` | 编译已过 | `type_/liquid_stack.rs` | 13：序列化省略初始水和零，读取浮点；另核比较和乘法 |
| `MapLocales.java` | 编译已过 | `type_/map_locales.rs` | 18：读写复制及回退；系统默认只取语言，显式保留地区，待验外置包 |
| `PayloadSeq.java` | 已核部分 | `type_/payload_seq.rs` | 新旧格式及计数 |
| `PayloadStack.java` | 已核部分 | `type_/payload_stack.rs` | 默认项与排序 |
| `Planet.java` | 已补待验 | `type_/planet.rs`<br>`core/sector_loader.rs` | 行星生成器可读写及赋回，脚本别名保留原对象；小行星仍为值，默认蓝图补丁未接 |
| `Publishable.java` | 已补待验 | `type_/publishable.rs` | 接口默认值已核；接地图、蓝图和模组订阅及发布，未实连 Steam |
| `Sector.java` | 编译已过 | `ui/dialogs/research_dialog.rs`<br>`type_/sector.rs` | 11、15：默认队资源；另补基地、投影、光照和图标选择 |
| `SectorDifficulty.java` | 整体验收 | `type_/sector_difficulty.rs`<br>`maps/sector_submissions.rs`<br>`type_/sector_model.rs` | 0、3、5、8、10、13；46+3 个预设及威胁分级到星球面板一致 |
| `SectorPreset.java` | 编译已过 | `type_/sector_preset.rs`<br>`modding/patch_campaign.rs` | 13：两端统一通过模组文件树解析预设及投稿地图 |
| `StatusEffect.java` | 编译已过 | `type_/status_effect.rs` | 15：实时伤害、反应、死亡 RPC、破盾、解锁、回调重入及撤销首个匹配项 |
| `TeamEntry.java` | 已补待验 | `type_/team_entry.rs`<br>`ui/dialogs/content_info_dialog.rs` | 模组阵营条目共享、默认成本、字符串目标、存档名、解锁和研究 |
| `UnitType.java` | 已补待验 | `type_/unit_type.rs`<br>`content/runtime_context.rs` | 贴图数组和 pathCost 可空；补 sample 和单位读写保留实际对象，待验替换、退役及创建次序 |
| `Weapon.java` | 编译已过 | `type_/weapon.rs`<br>`graphics/unit_renderer.rs` | 18：实时读取升空能力；主图、热、格及轮廓贴图，待验重载和射击 |
| `Weather.java` | 已验局部 | `type_/weather.rs`<br>`entities/weather_world.rs`<br>`io/world_entity_sync.rs` | 19c 已验原版档天气补丁及六项名称，待验动态渲染、卸载和旧定义引用 |

#### `core/src/mindustry/type/unit/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ErekirUnitType.java` | 整体验收 | `type_/unit/erekir_unit_type.rs`<br>`content/unit_types.rs`<br>`type_/unit_requirements.rs` | 轮廓 2d2f39、禁太空、研究成本 ×10；15 个内置单位、坦克父类及模组模板同构造 |
| `MissileUnitType.java` | 整体验收 | `type_/unit/missile_unit_type.rs`<br>`content/block_missiles.rs`<br>`entities/unit_creation.rs` | 全部模板字段含定时实体、导弹 AI、102 tick、拖尾 7 和循环音；三种单位导弹、四种方块导弹和模组同构造 |
| `NeoplasmUnitType.java` | 整体验收 | `type_/unit/neoplasm_unit_type.rs`<br>`content/unit_types.rs`<br>`entities/abilities/ability.rs` | 轮廓及治疗色、燃烧熔化免疫、环境和标志，70 秒自愈、泼洒和液体再生顺序；两内置及模组同模板 |
| `TankUnitType.java` | 整体验收 | `type_/unit/tank_unit_type.rs`<br>`content/unit_types.rs`<br>`entities/units/ai_controller.rs` | 继承 Erekir；方形、非全向、先转、转速 1.3、不禁环境、速度 0.8；五种坦克及模组同构造 |

#### `core/src/mindustry/type/weapons/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BuildWeapon.java` | 已核部分 | `type_/weapons/build_weapon.rs` | 光束瞄准与前向空闲 |
| `MineWeapon.java` | 已核部分 | `type_/weapons/mine_weapon.rs` | 光束瞄准与前向空闲 |
| `PointDefenseBulletWeapon.java` | 已补待验 | `type_/weapons/point_defense_bullet_weapon.rs` | 原挂架和延迟回调、炮管及同步槽，另补 data 目标覆盖 |
| `PointDefenseWeapon.java` | 编译已过 | `type_/weapons/point_defense_weapon.rs`<br>`ui/dialogs/content_info_dialog.rs` | 17：挂架实时引用、延迟射击及回调重入，按实际挂架恢复炮管和同步槽 |
| `RepairBeamWeapon.java` | 已补待验 | `type_/weapons/repair_beam_weapon.rs`<br>`ui/dialogs/content_info_dialog.rs` | 实时读取升空能力；补激光及末端、上层及上层末端贴图，待验重载和同步 |

#### `core/src/mindustry/type/weather/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `MagneticStorm.java` | 已核部分 | `type_/weather/magnetic_storm.rs` | 原版仅 super；模组分派至基础天气，不画粒子；脚本及 ABI 未保留具体类身份 |
| `ParticleWeather.java` | 已补待验 | `type_/weather/particle_weather.rs`<br>`type_/weather/render.rs`<br>`@desktop/map_assets_icons.rs` | 19c 雪的无头区域为空；补 noise 可空及撤销，待验客户端及重载 |
| `RainWeather.java` | 已验局部 | `type_/weather/rain_weather.rs`<br>`type_/weather/render.rs`<br>`@desktop/map_assets_icons.rs` | 19c 原版补丁档飞溅区域由 12 变 3 个空项；未验客户端有效图块及撤销 |
| `SolarFlare.java` | 已核部分 | `type_/weather/solar_flare.rs` | 原版仅 super；模组分派至基础天气，不画粒子；脚本及 ABI 未保留具体类身份 |

### core-ui

#### `core/src/mindustry/ui/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Bar.java` | 已核部分 | `ui/bar.rs` | 构造、重设、下降闪动、插值、描边、过窄裁剪与文字 |
| `BorderImage.java` | 已补待验 | `ui/border_image.rs`<br>`graphics/draw.rs`<br>`@desktop/renderer.rs` | 9 个调用点、边框内描、居中舍入、底纹裁剪及最近邻采样后还原 |
| `CoreItemsDisplay.java` | 编译已过 | `ui/core_items_display.rs` | 15：每次更新至多新增一项，按内容注册序排四列；补小图标、文字命中和数值提示 |
| `Displayable.java` | 已核部分 | `ui/fragments/placement_fragment.rs` | 悬停时判定单位、建筑和矿层显示资格，实时取值 |
| `Elems.java` | 已核部分 | `ui/dialogs/settings_menu_dialog.rs` | 设置项样式、边距、图标和文字高度 |
| `FileChooser.java` | 已补待验 | `ui/file_chooser.rs`<br>`@ios/ios_launcher.rs` | 文件扩展与多选、7 tick 导出、取消和异常；iOS 分享及安卓 URI 依赖宿主 |
| `Fonts.java` | 已补待验 | `ui/fonts.rs`<br>`@desktop/native_cursor.rs` | 特殊字形及变换、未载入时空值；loadSync 载入真实图标，两字号、脚本预取图标表待验 |
| `GridImage.java` | 已核部分 | `ui/grid_image.rs` | 10 像素最小跳格、取整和末竖线加 1；地图视图调用 |
| `IntFormat.java` | 已补待验 | `ui/int_format.rs` | 首次极小值及缓存，单参保留转换字符串，双参改传整数，待验地区分组 |
| `ItemsDisplay.java` | 编译已过 | `ui/items_display.rs` | 15：按本地化名称、数字、箭头及行高排版，补折叠背景和滚动面板 |
| `Links.java` | 编译已过 | `ui/links.rs` | 13：12 个链接及缺省标题 |
| `Menus.java` Δ | 已补待验 | `ui/menus.rs`<br>`ui/menu_builder.rs` | 定向或广播提示、公告、信息框及 HUD 文本经 JNI；待验真实多人接收与可靠性 |
| `Minimap.java` | 编译已过 | `ui/minimap.rs`<br>`@desktop/native_minimap.rs` | 13：标记文字、按键、边界、触摸及焦点；已核局部坐标、UV 和缩放 |
| `MobileButton.java` | 编译已过 | `ui/fragments/menu_fragment.rs`<br>`@desktop/native_mobile_ui.rs` | 13：主菜单图标、文字、DPI 和双轴手势滚动 |
| `MultiReqImage.java` | 已核部分 | `ui/multi_req_image.rs`<br>`ui/fragments/building_consumption.rs` | 先更新可见项、显示首个有效项或按 delta / 60 轮转 |
| `ReqImage.java` | 已核部分 | `ui/req_image.rs`<br>`ui/fragments/building_consumption.rs` | 勾销颜色、线偏移及建筑消费显示调用 |
| `Styles.java` | 已补待验 | `ui/styles.rs`<br>`@desktop/native_ui_scene.rs` | 已核布局属性；补控件命中、裁切、光标切换和 Small 字体选择 |
| `WarningBar.java` | 已核部分 | `ui/warning_bar.rs` | 斜纹、边线及加载界面调用 |

#### `core/src/mindustry/ui/builder/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `MenuBuilder.java` | 编译已过 | `ui/menu_builder.rs` | 17：按玩家真实连接定向发送；已核样式、滚动、惯性及焦点，续验嵌套捕获 |
| `MenuResult.java` | 编译已过 | `modding/script_host/menu_result.rs`<br>`ui/menu_builder.rs`<br>`io/type_io.rs` | 13：按 Arc 原序读写、默认值、共享修改及文本呈现 |
| `UiBuilder.java` | 已补待验 | `ui/menu_builder.rs` | 节点构造、ID 引用、增量更新、字段和控件尺寸；续核触摸滚动 |
| `UiDslParser.java` | 已补待验 | `ui/menu_builder.rs` | 按 Java 空白、浮点格式及 ASCII 条件分词 |
| `UiDslWriter.java` | 已补待验 | `ui/menu_builder.rs` | 按 Java 空白、浮点格式及 ASCII 条件分词 |
| `UiHotReload.java` | 已补待验 | `ui/menus.rs`<br>`@desktop/ui_actions.rs` | 脚本调用选择 .msui 文件，变更后 100ms 刷新预览和报错 |
| `UiKey.java` | 整体验收 | `ui/menu_builder.rs` | 64 键顺序及 13 个节点边界；菜单构建和读写以 u8 传节点、u16 传属性 |
| `UiStyleLookup.java` | 已核部分 | `ui/menu_builder.rs` | 节点属性顺序及样式类型映射 |
| `UiTreeBuilder.java` | 已补待验 | `ui/menus.rs`<br>`ui/menu_builder.rs` | 已核样式和节点；接独立滚动表、惯性及更新后焦点，嵌套捕获待核 |

#### `core/src/mindustry/ui/dialogs/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AboutDialog.java` | 已补待验 | `ui/dialogs/about_dialog.rs` | 开关窗口重算焦点；补按下 100ms、拖出移回及滚动取消，待原生点击 |
| `AdminsDialog.java` | 编译已过 | `ui/dialogs/admins_dialog.rs` | 17：滚动、图标和确认；撤销管理员只遍历非本地玩家 |
| `BansDialog.java` | 编译已过 | `ui/dialogs/bans_dialog.rs` | 17：列表、命令、复制、滚动、图标、居中确认、取消权限及解封 |
| `BaseDialog.java` | 已补待验 | `ui/dialogs/base_dialog.rs`<br>`ui/dialogs/campaign_complete_dialog.rs`<br>`ui/dialogs/full_text_dialog.rs` | 原有菜单叠层与焦点；开关窗口后重算静止鼠标命中，不重放输入，待原生点击验收 |
| `CampaignCompleteDialog.java` | 已核部分 | `ui/dialogs/campaign_complete_dialog.rs`<br>`@desktop/ui_actions.rs` | 最终星区初占后非客户端延迟 120 tick；图标、两段动画、存退和继续，待实测 |
| `CampaignRulesDialog.java` | 编译已过 | `ui/dialogs/campaign_rules_dialog.rs` | 13、15：提示及横竖屏；已核可见条件和难度，另补实际滚动面板 |
| `CanvasEditDialog.java` | 已补待验 | `ui/dialogs/canvas_edit_dialog.rs`<br>`@desktop/native_building_config.rs` | 画线、填充、取色、导入、2 秒同步与关闭保存已核；补图标、命中及悬停 |
| `ColorPicker.java` | 编译已过 | `ui/logic/statement_editor.rs`<br>`ui/dialogs/color_picker.rs` | 12：逻辑图形字段实际层次与颜色选择 |
| `ContentInfoDialog.java` | 已补待验 | `ui/dialogs/content_info_dialog.rs`<br>`@desktop/native_building_config.rs` | 图鉴嵌套弹及属性、能力值按 Java 区分整数浮点和已转字符串，待验语言分组 |
| `CustomGameDialog.java` | 已补待验 | `ui/dialogs/custom_game_dialog.rs`<br>`ui/mod.rs` | 行星、来源及预览已核；另补三图标和独立帮助框，宽 400、双向滚动及 110×50 确认，待低屏 |
| `CustomRulesDialog.java` | 已补待验 | `ui/dialogs/custom_rules_dialog.rs`<br>`ui/dialogs/weather_dialog.rs` | 接持久编辑、剪贴板、IME、Tab 和规则说明，移动横屏单设按钮，待低屏、布局及脚本 |
| `DatabaseDialog.java` | 编译已过 | `ui/dialogs/database_dialog.rs`<br>`ui/dialogs/database_context.rs` | 17：资料页提示监听和裁剪 |
| `DiscordDialog.java` | 已补待验 | `ui/dialogs/discord_dialog.rs` | 开关窗口重算焦点；补按下 100ms、拖出移回及滚动取消，待原生点击 |
| `EditorMapsDialog.java` | 已补待验 | `ui/dialogs/editor_maps_dialog.rs`<br>`@desktop/editor_maps.rs` | 18c 已验新建 Terrain18 回车，见双光标；另补唯一绘制焦点和本地化校验，待验 |
| `EffectsDialog.java` | 编译已过 | `ui/dialogs/effects_dialog.rs`<br>`@desktop/effect_preview.rs`<br>`@desktop/render_lines.rs` | 13：效果范围预览使用统一的折线接缝 |
| `FileChooserDialog.java` | 已补待验 | `ui/dialogs/file_chooser_dialog.rs` | 15 编译过滤及回车；另接关闭音效及移动选择，文件名按最后一点切，待验 .hidden |
| `FullTextDialog.java` | 编译已过 | `ui/dialogs/full_text_dialog.rs` | 15：安全边距、模态暂停、关闭键、居中正文及分隔线，待验目标和战役档入口 |
| `GameOverDialog.java` | 编译已过 | `@desktop/ui_actions.rs`<br>`ui/dialogs/restart_dialog.rs` | 17：180 tick 后锁定标题、统计及原星区，时间分步、HUD 恢复及返回，续核难度指南 |
| `HostDialog.java` | 编译已过 | `ui/dialogs/host_dialog.rs`<br>`ui/dialogs/network_widgets.rs` | 18：窗口开关后重算静止鼠标命中，不重放输入，待验原生点击 |
| `IconSelectDialog.java` | 已核部分 | `ui/dialogs/icon_select_dialog.rs` | 31 个图标、5 类内容、锁定隐藏、0 清空和按处理器原引用更新 |
| `JoinDialog.java` | 已补待验 | `@desktop/native_network.rs`<br>`ui/dialogs/join_dialog.rs` | 补版本数字、社区服隐藏收藏及服务器重启每秒重连，待验点击和取消 |
| `KeybindDialog.java` | 编译已过 | `ui/dialogs/controls_dialog.rs` | 18：窗口开关后重算静止鼠标命中，不重放输入，待验原生点击 |
| `LanguageDialog.java` | 已补待验 | `@desktop/main.rs`<br>`ui/dialogs/language_dialog.rs` | 400×50、两侧 24、居中滚动；默认只写设置，点击后提示重启并改玩家地区，待验语言重载 |
| `LaunchLoadoutDialog.java` | 已补待验 | `ui/dialogs/launch_loadout_dialog.rs`<br>`@desktop/native_campaign.rs` | 12 已编译核心容量；另补滚动、四列、按钮、空方案、移动换行和本地解锁 |
| `LoadDialog.java` | 已补待验 | `ui/dialogs/load_dialog.rs`<br>`@desktop/native_ui_scene.rs` | 19c Logic731 保存、重启载入已验；另改日期、标签及底层焦点，待设备 |
| `LoadoutDialog.java` | 编译已过 | `ui/dialogs/loadout_dialog.rs` | 17：原生数字输入 10 码元、非空和容量、延迟关闭、最大值免回调和移动单列 |
| `MapListDialog.java` | 已补待验 | `ui/dialogs/map_list_dialog.rs`<br>`ui/dialogs/map_filters_dialog.rs` | 17 编译来源、星球、模式和检索；补缺省标签随当前语言，待验切换及空白名 |
| `MapPlayDialog.java` | 已补待验 | `ui/dialogs/map_play_dialog.rs` | 行星和预览，另补三图标、独立双轴帮助框与最高分按地区分组，待低屏和语言验收 |
| `ModBrowserDialog.java` | 编译已过 | `ui/dialogs/mod_browser_dialog.rs`<br>`@desktop/mod_catalog.rs` | 15：安装、重装、依赖、HTTP 分类、检索、错误和图标；移动、模拟和桌面缓存分开 |
| `ModsDialog.java` Δ | 编译已过 | `@desktop/mod_catalog.rs`<br>`ui/dialogs/mods_dialog.rs` | 17：导入读取点击时 lastmod、64 字并修剪空格和 GitHub URL，改原生输入 |
| `PaletteDialog.java` | 已补待验 | `ui/dialogs/palette_dialog.rs` | 建服、加入共用玩家色，4×4 色板及回调同步设置，待验重进读回 |
| `PausedDialog.java` | 已补待验 | `ui/dialogs/paused_dialog.rs`<br>`@desktop/native_building_config.rs` | 18c 已验鼠标静止时“创建联机游戏”高亮；另改取整、Steam、短按和滚动取消 |
| `PlanetDialog.java` | 已补待验 | `ui/dialogs/planet_dialog.rs`<br>`@desktop/native_campaign.rs` | 13 已验零号，18c 首选埃里克尔后同会话存退再开误回塞普罗，手选始发可重进，待修复复验 |
| `ResearchDialog.java` | 已验局部 | `ui/dialogs/research_dialog.rs`<br>`type_/sector.rs` | 15d 机械钻头研究扣 10 铜，退出再入保留解锁、进度及剩余资源；续验多星球和模组 |
| `SaveDialog.java` | 已补待验 | `ui/dialogs/save_dialog.rs`<br>`@desktop/native_ui_scene.rs` | 19c Logic731 保存、重启载入已验；另改日期、标签及底层焦点，待设备 |
| `SchematicsDialog.java` | 已补待验 | `ui/dialogs/schematics_dialog.rs`<br>`ui/dialogs/schematic_tags.rs`<br>`ui/dialogs/schematic_preview.rs` | 17b 已验详情与图库暂停差异；另补数量本地化和父子叠绘、各自滚动，待验过渡 |
| `SectorSelectDialog.java` | 编译已过 | `ui/dialogs/sector_select_dialog.rs` | 15：接开发选项下的星区右键选择、搜索、阵营切换、时间、网格重建及保存 |
| `SettingsMenuDialog.java` Δ | 已补待验 | `ui/dialogs/settings_menu_dialog.rs`<br>`@desktop/native_mobile_input.rs` | 安全区、真实滑条和文本框、双轴滚动、脚本图标和父透明度，另改数字传参，待验 |
| `TraceDialog.java` | 已补待验 | `ui/dialogs/trace_dialog.rs` | 17 编译列表和滚动；追踪次数改整数，待验多位分组及玩家离开 |

#### `core/src/mindustry/ui/fragments/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockConfigFragment.java` | 编译已过 | `ui/fragments/block_config_fragment.rs` | 11、12、17：计划配置、载荷连线、物品桥选中和配置保留原引用 |
| `BlockInventoryFragment.java` | 已补待验 | `ui/fragments/block_inventory_fragment.rs` | 转移和提取、原建筑引用；补菜单及换图强制隐藏，待验按住取货切图 |
| `ChatFragment.java` | 已验局部 | `ui/fragments/chat_fragment.rs`<br>`@desktop/ui_actions.rs` | 11、18c 已验原版服聊天回显；续验 150 上限、替换图标、历史及移动输入 |
| `ConsoleFragment.java` | 已验局部 | `ui/fragments/console_fragment.rs`<br>`@desktop/native_console.rs` | 11 已验历史和滚动；15d 实测 F8、脚本与界面同对象、打开事件两次、日志过滤和清空 |
| `FadeInFragment.java` | 已验局部 | `ui/mod.rs`<br>`ui/notifications.rs` | 11：启动遮罩结束后第 90 帧可见中文主菜单；40 次更新为代码对照 |
| `HintsFragment.java` | 已验局部 | `ui/fragments/hints_fragment.rs`<br>`@desktop/native_hints.rs` | 11 已验 WASD；15d 已验采铜、建造、机械钻头产铜后转传送带提示；续验后续任务 |
| `HudFragment.java` Δ | 已补待验 | `ui/fragments/hud_fragment.rs`<br>`ui/fragments/hud_fragment/status_info.rs`<br>`@desktop/native_ui_scene.rs` | 18c 已验波次和始发库存；另补 HUD 层序、移动安全区及 12 处数字文本，待复验 |
| `LoadingFragment.java` | 编译已过 | `ui/fragments/loading_fragment.rs` | 15：遮罩、进度和淡出已核；补取消按钮独占焦点、安全边距与图集按钮 |
| `MenuFragment.java` | 已补待验 | `@desktop/native_mobile_ui.rs`<br>`ui/fragments/menu_fragment.rs` | 18c 中文六行中心约 263、368、473、578、683.5、788.5；另补短按和滚动取消 |
| `MinimapFragment.java` | 已补待验 | `ui/fragments/minimap_fragment.rs`<br>`@desktop/native_minimap.rs` | 大地图请求键盘焦点，桌面绘制和移动输入共用遮挡，待验缩放和手势 |
| `PerformanceFragment.java` | 编译已过 | `ui/fragments/performance_fragment.rs`<br>`core/perf_counter.rs` | 13：14 项计时、9 条分时、120 帧均值和 100ms 刷新 |
| `PlacementFragment.java` | 已补待验 | `ui/fragments/placement_fragment.rs`<br>`@desktop/native_command_selection.rs` | 命令事件立即重建、快捷键移至 UI 阶段，补点击音和按压，待验同帧切换及移动长按 |
| `PlanConfigFragment.java` | 编译已过 | `ui/fragments/plan_config_fragment.rs` | 11：未开工原计划的配置选项、搜索、滚动、写回与悬停 |
| `PlayerListFragment.java` | 编译已过 | `ui/fragments/player_list_fragment.rs`<br>`@desktop/ui_actions.rs` | 17：原玩家句柄投票，原生 32 字输入，取消不发；待验断线与重连 |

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
| `Block.java` | 已补待验 | `world/block.rs`<br>`world/block_regions.rs`<br>`modding/patch_objects.rs` | 三标量和三独立数组；脚本按实际图集身份改主图、队伍及变体，待验旧数组脱离和缓存重建 |
| `Build.java` Δ | 编译已过 | `world/build.rs`<br>`net/construction_calls.rs` | 08、10、15：开拆及升级；补原地块开工、占用、清障、快速旋转、实际核心和行星 |
| `CachedTile.java` | 已补待验 | `world/cached_tile.rs`<br>`io/map_io.rs` | 18 编译独立建筑；另用 BuildPayload 承载真实子类，默认不入组，预览初始化才建电网 |
| `ColorMapper.java` | 已补待验 | `world/color_mapper.rs`<br>`@desktop/client_atlas.rs`<br>`editor/map_editor.rs` | 已核活动方块顺序、精确 RGBA 覆盖及黑色和未命中为空气；改为首脚本前建表，待验图集和 PNG 倒 Y 查色 |
| `DirectionalItemBuffer.java` | 编译已过 | `world/directional_item_buffer.rs` | 18：四向容量和满时返回，长整型队列不预映射，旧字节物品与时间位迁移，待验大容量旧图 |
| `Edges.java` | 编译已过 | `world/edges.rs` | 12：1–16 四边按角度排序及夹取，24 档半格半径多边形；方块边为独立 Vec，非共享静态数组 |
| `ItemBuffer.java` | 编译已过 | `world/item_buffer.rs` | 18：整队大端读写，索引取长度减一与原值较小者，保留原队列 ID，待验时间回绕 |
| `Tile.java` | 已补待验 | `world/tile.rs`<br>`world/retained_objects.rs` | 15d 已验脚本 block() 查询核心和传送带；另核原地块引用、矿物及相对位置 |
| `TileGen.java` | 整体验收 | `world/tile_gen.rs`<br>`maps/generators/planet_generator.rs`<br>`maps/planet/serpulo_planet_generator.rs` | 构造和重置为石地与两层空气；逐格重置后按地面、覆盖、建筑传实际引用 |
| `Tiles.java` | 已核部分 | `world/tiles.rs` | 行主序、遍历、临时层及火焰液池引用；新数组原版为 null，Rust 预填空气，待核空格 |
| `WorldContext.java` | 已补待验 | `io/map_io.rs`<br>`io/save_runtime.rs` | 17 编译地图、存档及编辑器上下文；预览起止置实时生成位，不替换网格及发加载事件 |
| `WorldParams.java` | 整体验收 | `world/world_params.rs`<br>`core/sector_loader.rs`<br>`maps/generators/file_map_generator.rs` | 种子偏移和核心覆盖默认 0，saveInfo 为 true；核编辑器、星区保存和文件地图入口 |

#### `core/src/mindustry/world/blocks/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Attributes.java` | 编译已过 | `world/blocks/attributes.rs`<br>`game/rules_json.rs` | 11：注册顺序、键过滤和 Arc 值转换 |
| `Autotiler.java` | 已补待验 | `world/blocks/autotiler.rs`<br>`world/blocks/plan_autotiler.rs` | 预览查计划按来源树和实时 hitbox，先树后选择；待验同帧拖动跨区及蓝图 |
| `ConstructBlock.java` | 已验局部 | `world/blocks/construct_block.rs`<br>`core/world.rs` | 11、18c 已验建拆；18 编译 RPC 后读取原施工进度，待拆除阈值及事件搬迁 |
| `ControlBlock.java` | 已核部分 | `world/blocks/control_block.rs`<br>`world/blocks/defense/build_turret_context.rs` | 控制单位、玩家、允许控制及自动瞄准；路由器、炮塔和建造炮塔，待验代理单位及感知 |
| `ExplosionShield.java` | 已核部分 | `world/blocks/explosion_shield.rs`<br>`world/blocks/defense/runtime.rs`<br>`world/blocks/defense/force_projector.rs` | 唯一力场投影实现；坠毁及动态爆炸逐波索引敌盾，首个吸收即停，待验叠盾 |
| `ItemSelection.java` | 编译已过 | `ui/item_selection.rs`<br>`@desktop/native_tooltips.rs` | 11：选项筛选、滚动和缩放裁剪后的悬停 |
| `LaunchAnimator.java` | 编译已过 | `@desktop/launch_render.rs`<br>`@desktop/native_ui_scene.rs` | 11：起降白色过场在 HUD 后、载入层前绘制 |
| `RotBlock.java` | 已补待验 | `world/blocks/rot_block.rs`<br>`entities/effect.rs`<br>`core/logic.rs` | 修理炮、各炮塔、建造炮塔、质量及载荷驱动共用真实对象角度，待验借出、拾取和退役 |
| `TileBitmask.java` | 整体验收 | `world/blocks/tile_bitmask.rs`<br>`graphics/floor_renderer.rs`<br>`graphics/block_renderer.rs` | 256 个值与 47 种拼接图名，含从 1 起的变体号；渲染端内联取表并拼名 |
| `UnitTetherBlock.java` | 已核部分 | `world/blocks/units/cargo_runtime.rs`<br>`@desktop/native_network.rs` | 货运与靶机共用 spawned 入口；先特效后进度，客户端保留 ID，待验网络派发 |

#### `core/src/mindustry/world/blocks/campaign/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Accelerator.java` | 已补待验 | `world/blocks/campaign/accelerator.rs`<br>`@desktop/launch_render.rs`<br>`@desktop/native_ui_scene.rs` | 战役配置样式、禁用提示和取消选择，修正加速器进入目标星区来源 |
| `LandingPad.java` | 已补待验 | `world/blocks/campaign/landing_pad.rs`<br>`world/consumers/landing_pad_liquid.rs` | 预览构造仅取一次随机优先级，待验事件及存档 |
| `LaunchPad.java` | 已补待验 | `world/blocks/logic/runtime.rs`<br>`world/blocks/campaign/launch_pad.rs` | 战役配置样式、禁用提示和取消选择，修正加速器进入目标星区来源 |

#### `core/src/mindustry/world/blocks/defense/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AutoDoor.java` | 已补待验 | `world/blocks/defense/auto_door.rs`<br>`net/call.rs` | 连锁和广播已核；补计时器补丁、变体和图标 |
| `BaseShield.java` | 已补待验 | `world/blocks/defense/base_shield.rs`<br>`world/blocks/defense/leaf_context.rs` | 吸弹、近处瞬杀、边缘停推及 v1 读档；静态轮廓改四边形和查表角，待验叠盾 |
| `BuildTurret.java` | 已补待验 | `world/blocks/defense/build_turret.rs`<br>`world/blocks/defense/build_turret_context.rs` | 计划及存档已核；补内部单位注册时机、主变体与图标 |
| `Door.java` | 已补待验 | `world/blocks/defense/door.rs`<br>`world/blocks/defense/door_context.rs` | 连锁和广播已核；补计时器补丁、变体和图标 |
| `ForceProjector.java` | 已补待验 | `world/blocks/defense/force_projector.rs`<br>`modding/patch_defense.rs` | 冷却后热值、相织和坠毁爆炸共用吸收，补静态轮廓；待验失电与叠盾 |
| `MendProjector.java` | 已补待验 | `world/blocks/defense/mend_projector.rs`<br>`modding/patch_defense.rs` | 补先筛受伤且未抑制的实际建筑再修本体和邻楼，生命批次、索引、方形线条及贴图待验 |
| `OverdriveProjector.java` | 已补待验 | `world/blocks/defense/overdrive_projector.rs`<br>`modding/patch_defense.rs` | 15 编译相织增益及消耗周期；补实际建筑索引、数学及贴图，待验范围和顺序 |
| `Radar.java` | 已补待验 | `world/blocks/defense/radar.rs`<br>`world/blocks/defense/leaf_context.rs` | 雾区半径和存档已核；补主变体与图标加载 |
| `RegenProjector.java` | 已补待验 | `world/blocks/defense/regen_projector.rs`<br>`world/blocks/defense/leaf_context.rs` | 地块变化重建范围缓存、受压制早退、更新序号共用最大治疗和服务端通知，待验多塔 |
| `ShieldWall.java` | 已补待验 | `world/blocks/defense/shield_wall.rs`<br>`modding/patch_defense.rs` | 八邻、破盾冷却、余伤及盾值保存；补方填充和叠加绘制，待验实弹 |
| `ShockMine.java` | 已补待验 | `world/blocks/defense/shock_mine.rs`<br>`world/blocks/defense/leaf_context.rs` | 已核触发及弹体；补闪电数量、伤害、颜色及 timerDamage |
| `ShockwaveTower.java` | 已补待验 | `world/blocks/defense/shockwave_tower.rs`<br>`world/blocks/defense/leaf_context.rs` | 12 已编译同 ID 拦截；另补 timerCheck |
| `TargetDummy.java` | 已补待验 | `world/blocks/defense/target_dummy.rs`<br>`ui/fragments/block_config_fragment.rs` | 放置、移动、建造及蓝图叠加所选单位图标，补 dpsUpdateTime |
| `Thruster.java` | 已补待验 | `world/blocks/defense/thruster.rs` | 八邻同队同块位图、图标变体及旋转，续核后改 suffix |
| `Wall.java` | 已补待验 | `world/blocks/defense/wall.rs`<br>`modding/patch_defense.rs` | 邻墙缓存和旋转、反射及毁坏几率按原版随机源，待验受击与爆炸 |

#### `core/src/mindustry/world/blocks/defense/turrets/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BaseTurret.java` | 已验局部 | `world/blocks/defense/turrets/base_turret.rs`<br>`modding/patch_turrets.rs` | 18c 已验有水 Duo 战斗，待验朝向、迷雾取整及多炮塔 |
| `ContinuousLiquidTurret.java` | 编译已过 | `world/blocks/defense/turrets/continuous_liquid_turret.rs` | 18：四帧液量、锁定液种、比例连续扣液和射程变化重叠半径 |
| `ContinuousTurret.java` | 编译已过 | `world/blocks/defense/turrets/continuous_turret.rs` | 18：转向、点激光长度及伤害、保活，核 owner 和 v3 长度，待联机 |
| `ItemTurret.java` | 已验局部 | `world/blocks/defense/turrets/item_turret.rs`<br>`modding/patch_turrets.rs` | 18c 投铜 15 得 30 发；补地面重叠半径，待验作弊补弹、换栈及旧弹种 |
| `LaserTurret.java` | 编译已过 | `world/blocks/defense/turrets/laser_turret.rs` | 18：转速、寿命、冷却、进度及倒装填，待验连续激光 |
| `LiquidTurret.java` | 编译已过 | `world/blocks/defense/turrets/runtime.rs`<br>`world/blocks/defense/turrets/liquid_turret.rs` | 18：冷却、灭火避开自身及敌建筑、逐发扣液，补射程变化重叠半径 |
| `PayloadAmmoTurret.java` | 编译已过 | `world/blocks/defense/turrets/payload_ammo_turret.rs` | 18：按实际单位类型和对象表取首个装载项，待验多弹种、旧档 Other 和同步 |
| `PointDefenseTurret.java` | 已验局部 | `world/blocks/defense/turrets/point_defense_turret.rs`<br>`modding/patch_turrets.rs` | 18c 已验 Segment 转向、拦截束及特效；待验高伤弹部分削减及联机 |
| `PowerTurret.java` | 已核部分 | `world/blocks/defense/turrets/power_turret.rs`<br>`modding/patch_turrets.rs` | 断电转向、弹量及热量感知、双端加载和模组必填弹种，待验运行 |
| `ReloadTurret.java` | 已验局部 | `world/blocks/defense/turrets/reload_turret.rs`<br>`modding/patch_turrets.rs` | 18c 有水时 Duo 弹数差 22 约 345 tick；未单测耗液，点防可选冷却待验 |
| `TractorBeamTurret.java` | 编译已过 | `world/blocks/defense/turrets/tractor_beam_turret.rs` | 18：持续伤害跳甲不跳盾；状态、牵引及冷却上限，RTS 估算不纳入 |
| `Turret.java` Δ | 已验局部 | `world/blocks/defense/turrets/runtime.rs`<br>`world/blocks/defense/turrets/turret.rs` | 11、18c 已验 Duo 索敌击杀；续验寿命、射程、逻辑门槛、迷雾和循环声 |

#### `core/src/mindustry/world/blocks/distribution/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ArmoredConveyor.java` | 编译已过 | `content/blocks.rs`<br>`world/blocks/distribution/armored_conveyor.rs` | 08：速度 0.0801；另核侧入限制 |
| `BufferedItemBridge.java` | 编译已过 | `world/blocks/distribution/buffered_item_bridge.rs`<br>`world/blocks/distribution/transport_update_refs.rs` | 18：桥定时器先行，按当前物品数解析原队列，无效 ID 留队首，待验旧图 |
| `ChainedBuilding.java` | 编译已过 | `world/blocks/distribution/chained_building.rs` | 12：传送带取 nextc，管道按 nearby 取下一格 |
| `Conveyor.java` | 已验局部 | `world/blocks/distribution/transport_update_refs.rs`<br>`world/blocks/distribution/conveyor.rs` | 17b 已验硅源传输，18c 已验原版服建拆；堵塞、休眠、禁用及载荷待实测 |
| `DirectionBridge.java` | 编译已过 | `world/blocks/distribution/direction_bridge.rs`<br>`graphics/building_selection.rs` | 18：实体、预览及图标取实际主贴图，保留专用后缀，待验热替换 |
| `DirectionLiquidBridge.java` | 编译已过 | `world/blocks/production/runtime.rs`<br>`world/blocks/distribution/direction_liquid_bridge.rs` | 18：实体、预览及图标取实际主贴图，保留专用后缀，待验热替换 |
| `DirectionalUnloader.java` | 编译已过 | `content/blocks.rs`<br>`world/blocks/distribution/directional_unloader.rs` | 18：实体、预览及图标取实际主贴图，保留专用后缀，待验热替换 |
| `Duct.java` | 编译已过 | `world/blocks/distribution/duct.rs`<br>`world/blocks/plan_autotiler.rs` | 12：多格相邻寻址及移动状态，修正负向偶数尺寸边界 |
| `DuctBridge.java` | 编译已过 | `world/blocks/distribution/duct_bridge.rs`<br>`world/blocks/distribution/transport_update_refs.rs` | 18：实体、预览及图标取实际主贴图，保留专用后缀，待验热替换 |
| `DuctJunction.java` | 已核部分 | `world/blocks/distribution/duct_junction.rs`<br>`world/blocks/distribution/render.rs` | 四向缓冲、读档和取出 |
| `DuctRouter.java` | 编译已过 | `content/blocks.rs`<br>`world/blocks/distribution/duct_router.rs` | 18：实体、预览及图标取实际主贴图，保留专用后缀，待验热替换 |
| `ItemBridge.java` | 编译已过 | `world/blocks/distribution/item_bridge.rs`<br>`world/blocks/distribution/bridge_render.rs` | 18：预览查来源计划树和实时 hitbox，先树后选择，待验同帧拖动跨区及蓝图 |
| `Junction.java` | 编译已过 | `world/blocks/distribution/junction.rs`<br>`world/blocks/distribution/metadata.rs` | 17、18：每侧容量，更新按容量截队、再以当前物品表取 ID，待验无效队首 |
| `MassDriver.java` | 编译已过 | `entities/combat_world/mass_driver.rs`<br>`world/blocks/distribution/mass_driver.rs` | 13、18：射程、配置及收发队列，阴影和炮塔用同一主图，待验替换 |
| `OverflowDuct.java` | 编译已过 | `world/blocks/distribution/overflow_duct.rs`<br>`world/blocks/distribution/plan_render.rs` | 18：实体、预览及图标取实际主贴图，保留专用后缀，待验热替换 |
| `OverflowGate.java` | 已核部分 | `world/blocks/distribution/overflow_gate.rs`<br>`world/blocks/distribution/transfer_refs.rs` | 溢出与反转 |
| `Router.java` | 已核部分 | `world/blocks/distribution/router.rs`<br>`world/blocks/distribution/router_control.rs` | 按物品轮询与人工控制 |
| `Sorter.java` | 编译已过 | `world/blocks/distribution/sorter.rs`<br>`ui/fragments/block_config_fragment.rs` | 18：实体、预览及图标取实际主贴图，保留专用后缀，待验热替换 |
| `StackConveyor.java` | 编译已过 | `world/blocks/distribution/stack_conveyor.rs`<br>`world/blocks/construct_overwrite.rs` | 12：多格相邻寻址及移动状态，修正负向偶数尺寸边界 |
| `StackRouter.java` | 编译已过 | `content/blocks.rs`<br>`world/blocks/distribution/stack_router.rs` | 18：实体、预览及图标取实际主贴图，保留专用后缀，待验热替换 |

#### `core/src/mindustry/world/blocks/environment/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AirBlock.java` | 已补待验 | `world/blocks/environment/air_block.rs` | 仅边缘绘制已核；按原版不运行通用初始方法 |
| `CharacterOverlay.java` | 编译已过 | `world/blocks/environment/character_overlay.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 13：配置共享及拾取；已核字符位域、符文和 UTF-16 |
| `Cliff.java` | 已核部分 | `world/blocks/environment/cliff.rs` | 凸缘图层及地图着色 |
| `ColoredFloor.java` | 已补待验 | `world/blocks/environment/colored_floor.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 主体绘制已核，改为统一末端初始化 |
| `ColoredWall.java` | 已核部分 | `world/blocks/environment/colored_wall.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 完整 extraData 标志比较 |
| `EmptyFloor.java` | 已核部分 | `world/blocks/environment/empty_floor.rs`<br>`graphics/floor_renderer.rs` | 实心、不可放置、无阴影，不绘本体，仍绘边缘及非空气覆盖层 |
| `Floor.java` | 编译已过 | `world/blocks/environment/floor.rs`<br>`graphics/floor_renderer.rs` | 18：环境各层取实际贴图和独立变体，缓存与图标联动失效，待验动态补丁 |
| `OreBlock.java` | 已补待验 | `world/blocks/environment/ore_block.rs` | 13 已编译物品名；末端初始化重取实际物品 |
| `OverlayFloor.java` | 编译已过 | `world/blocks/environment/overlay_floor.rs` | 18：环境各层取实际贴图和独立变体，缓存与图标联动失效，待验动态补丁 |
| `Prop.java` | 已核部分 | `world/blocks/environment/prop.rs` | 可破坏、瞬拆、始终允许替换；移动破坏和效果，按地块位置选变体 |
| `RemoveOre.java` | 已核部分 | `world/blocks/environment/remove_ore.rs`<br>`world/blocks/environment/plan_render.rs` | 清除与预览 |
| `RemoveWall.java` | 已核部分 | `world/blocks/environment/remove_wall.rs`<br>`world/blocks/environment/plan_render.rs` | 清除与预览 |
| `RuneOverlay.java` | 编译已过 | `world/blocks/environment/rune_overlay.rs`<br>`ui/dialogs/map_editor_dialog/block_selection.rs` | 13：配置共享及拾取；已核字符位域、符文和 UTF-16 |
| `SeaBush.java` | 编译已过 | `world/blocks/environment/sea_bush.rs` | 13：首变体基图、阴影中心、贴墙裁切及像素标尺 |
| `Seaweed.java` | 编译已过 | `world/blocks/environment/seaweed.rs` | 13：四角旋转、动态变形与 UV 顺序 |
| `ShallowLiquid.java` | 已核部分 | `world/blocks/environment/shallow_liquid.rs`<br>`world/blocks/environment/icons.rs` | 液体图标混合 |
| `SpawnBlock.java` | 已核部分 | `world/blocks/environment/spawn_block.rs`<br>`graphics/floor_renderer.rs` | 无变体、不要求地表；运行与地板路径均按编辑地块判断，仅编辑器可见，待实机 |
| `StaticProp.java` | 整体验收 | `world/blocks/environment/static_prop.rs`<br>`content/blocks.rs`<br>`graphics/block_renderer/index.rs` | 继承 Prop、关闭动态绘制并开启缓存；14 个内建石块和模组同构造，块渲染器按标识分流 |
| `StaticTree.java` | 编译已过 | `world/blocks/environment/static_tree.rs` | 13：首变体基图、阴影中心、贴墙裁切及像素标尺 |
| `StaticWall.java` | 编译已过 | `world/blocks/environment/static_wall.rs`<br>`graphics/block_renderer.rs` | 18：环境各层取实际贴图和独立变体，缓存与图标联动失效，待验动态补丁 |
| `SteamVent.java` | 编译已过 | `world/blocks/environment/steam_vent.rs`<br>`world/blocks/environment/runtime.rs` | 18：环境各层取实际贴图和独立变体，缓存与图标联动失效，待验动态补丁 |
| `TallBlock.java` | 编译已过 | `world/blocks/environment/tall_block.rs` | 18：环境各层取实际贴图和独立变体，缓存与图标联动失效，待验动态补丁 |
| `TiledFloor.java` | 已补待验 | `world/blocks/environment/tiled_floor.rs` | 最大拼接与旧根刷新，服务端跳过客户端缓存 |
| `TiledWall.java` | 已补待验 | `world/blocks/environment/tiled_wall.rs` | 最大拼接与旧根刷新，服务端跳过客户端缓存 |
| `TreeBlock.java` | 编译已过 | `world/blocks/environment/tree_block.rs` | 18：环境各层取实际贴图和独立变体，缓存与图标联动失效，待验动态补丁 |
| `WobbleProp.java` | 编译已过 | `world/blocks/environment/wobble_prop.rs` | 18：环境各层取实际贴图和独立变体，缓存与图标联动失效，待验动态补丁 |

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
| `LiquidBlock.java` | 编译已过 | `world/blocks/liquid/liquid_block.rs`<br>`modding/liquid_content.rs` | 15：液体切片保留小数 UV；显示尺寸按像素取整后缩放，透明度钳制 |
| `LiquidBridge.java` | 编译已过 | `world/blocks/liquid/liquid_bridge.rs`<br>`world/blocks/distribution/transport_update_refs.rs` | 18：液体切片保留小数 UV，显示尺寸按像素取整再缩放，透明度钳制 |
| `LiquidJunction.java` | 编译已过 | `world/blocks/liquid/liquid_junction.rs`<br>`modding/liquid_content.rs` | 18：递归出口及停用；单层图标取实际主图 |
| `LiquidRouter.java` | 编译已过 | `world/blocks/liquid/liquid_router.rs`<br>`modding/liquid_content.rs` | 18：混液阈值及倾倒；图标和实体取实际主图 |

#### `core/src/mindustry/world/blocks/logic/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `CanvasBlock.java` | 已补待验 | `world/blocks/logic/canvas_block.rs`<br>`@desktop/logic_gpu.rs` | 预览按来源计划树和实时 hitbox；清场仅释放有效纹理，不抹画布内容 |
| `LogicBlock.java` Δ | 已补待验 | `world/blocks/logic/logic_block.rs`<br>`world/blocks/logic/selection.rs`<br>`world/blocks/logic/lifecycle.rs` | 19c 已验微型处理器重启读回 731；另补长度提示数字，待跨图及长度边界 |
| `LogicDisplay.java` Δ | 已补待验 | `world/blocks/logic/logic_display.rs`<br>`@desktop/logic_payload_gpu.rs` | 普通及载荷首帧、拼接与颜色已核；补清场交换删除、FBO 释放及 Reset 前清索引 |
| `MemoryBlock.java` | 编译已过 | `world/blocks/logic/memory_block.rs`<br>`logic/value_io.rs` | 17、18：载入末尾解顶层单位及建筑，物液保留引用，待验旧对象及网络 |
| `MessageBlock.java` | 编译已过 | `world/blocks/logic/message_block.rs`<br>`@desktop/native_building_config.rs` | 17：移动端编辑保留原多行及长度上限，提交前读取实际建筑内容比较 |
| `SwitchBlock.java` | 已补待验 | `world/blocks/logic/switch_block.rs`<br>`ui/fragments/block_config_fragment.rs` | 10 已编译特权拆除；新增启用叠图、点击音效与交互判定 |
| `TileableLogicDisplay.java` | 已补待验 | `world/blocks/logic/tileable_logic_display.rs`<br>`world/blocks/logic/logic_display.rs`<br>`@desktop/logic_payload_gpu.rs` | 普通及载荷首帧、拼接与颜色已核；补清场交换删除、FBO 释放及 Reset 前清索引 |

#### `core/src/mindustry/world/blocks/payloads/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockProducer.java` | 编译已过 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/payloads/block_producer.rs` | 18：面板、载荷、主图和变体，待验模组和队色 |
| `BuildPayload.java` | 已补待验 | `entities/comp/payload_comp.rs`<br>`world/blocks/payloads/build_payload.rs` | 读取时共用世界、帧及随机数；新增先分配建筑 ID，再创建初始独立电网 |
| `Constructor.java` | 编译已过 | `graphics/building_selection.rs`<br>`world/blocks/payloads/constructor.rs` | 15：新加产物与装配范围高亮；前两类已核配置、消耗和计划 |
| `Payload.java` | 编译已过 | `world/blocks/payloads/payload.rs`<br>`@desktop/native_payload_draw.rs` | 11、15：销毁；另接多类载荷更新，已核类型、递归读写和空地块还原 |
| `PayloadBlock.java` | 已补待验 | `world/blocks/payloads/payload_block.rs`<br>`world/blocks/payloads/update.rs`<br>`world/blocks/logic/runtime.rs` | 17 编译卸载事件后清父槽、失败恢复；补实际变体及队伍贴图，待验联机和预览 |
| `PayloadConveyor.java` | 已补待验 | `world/blocks/payloads/payload_conveyor.rs`<br>`world/blocks/payloads/update.rs`<br>`world/blocks/logic/runtime.rs` | 17 编译卸载事件后清父槽、失败恢复；补实际变体及队伍贴图，待验联机和预览 |
| `PayloadDeconstructor.java` | 已补待验 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/payloads/payload_deconstructor.rs` | 13 已编译材料和进度面板；另补按地块释放液池，续核地图外的空地块 |
| `PayloadLoader.java` | 编译已过 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/payloads/payload_loader.rs` | 18：面板、载荷、主图和变体，待验模组和队色 |
| `PayloadMassDriver.java` | 已补待验 | `world/blocks/payloads/payload_mass_driver.rs`<br>`ui/fragments/block_config_fragment.rs` | 12、13 已编译连线、射手及延迟释放；另补等待队列验证和图标轮廓 |
| `PayloadRouter.java` | 已补待验 | `world/blocks/payloads/payload_router.rs`<br>`world/blocks/payloads/update.rs`<br>`graphics/building_selection.rs` | 面板及载荷更新；另补实际主贴图、变体及原版队色判断，待验模组 |
| `PayloadSource.java` | 已补待验 | `ui/fragments/plan_config_fragment.rs`<br>`world/blocks/payloads/payload_source.rs` | 配置、命令、缩放、读回及创建事件已核；新增动态补丁 |
| `PayloadUnloader.java` | 编译已过 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/payloads/payload_unloader.rs` | 18：面板、载荷、主图和变体，待验模组和队色 |
| `PayloadVoid.java` | 编译已过 | `world/blocks/payloads/payload_void.rs`<br>`world/blocks/payloads/render.rs` | 18：面板、载荷、主图和变体，待验模组和队色 |
| `UnitPayload.java` | 编译已过 | `world/blocks/payloads/unit_payload.rs`<br>`graphics/payload_renderer.rs` | 17：卸载沿用原单位及控制器，事件后清空一次，失败恢复偏移；待验同 ID 替换、父槽及双端 |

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
| `PowerBlock.java` | 整体验收 | `world/blocks/power/power_block.rs`<br>`modding/block_content/power.rs`<br>`io/building_save.rs` | 构造启更新、实体碰撞和电力，归电力组；节点、分配器、电力黑洞和模组入口均应用 |
| `PowerDiode.java` | 编译已过 | `world/blocks/power/power_diode.rs`<br>`ui/fragments/building_bars/diode.rs` | 15：地面行为已核；另接携带更新、反应堆伤害及二极管取向 |
| `PowerDistributor.java` | 整体验收 | `world/blocks/power/power_distributor.rs`<br>`world/blocks/power/power_generator.rs`<br>`modding/block_content/power.rs` | 继承电力块，禁用耗电且输出电能；电池、发电机及模组均应用，纯基类无附加保存字段 |
| `PowerGenerator.java` | 编译已过 | `world/blocks/power/power_generator.rs`<br>`@desktop/map_assets_icons.rs` | 15：已核效率、燃料、存档；延迟点火改用原地块 |
| `PowerGraph.java` | 编译已过 | `world/blocks/power/power_graph.rs`<br>`world/blocks/power/demand.rs`<br>`world/blocks/power/runtime.rs` | 15：独立更新者实体、组成员和顺序，载荷及放置、编辑器、合并拆分、重建和清场 |
| `PowerNode.java` | 已补待验 | `world/blocks/power/power_node.rs`<br>`graphics/building_selection.rs` | 预览按来源计划树及实时命中；另在地图预览复用 created，待验清场 |
| `SolarGenerator.java` | 已核部分 | `world/blocks/power/solar_generator.rs`<br>`world/blocks/power/payload.rs` | 禁用、环境光及太阳倍率 |
| `ThermalGenerator.java` | 编译已过 | `world/blocks/power/thermal_generator.rs`<br>`world/blocks/distribution/metadata.rs` | 15：液体、产热、特效及拾取已核；补实际占地范围 |
| `VariableReactor.java` | 已核部分 | `world/blocks/power/variable_reactor.rs`<br>`ui/fragments/building_bars/power.rs` | 热量、产出、爆炸、事件和绘制 |

#### `core/src/mindustry/world/blocks/production/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AttributeCrafter.java` | 编译已过 | `world/blocks/production/attribute_crafter.rs`<br>`ui/fragments/building_bars/crafters.rs` | 09：地形产量及效率面板，另核效率、产量及放置 |
| `BeamDrill.java` Δ | 编译已过 | `world/blocks/production/beam_drill.rs`<br>`world/blocks/production/render.rs` | 18：实体、载荷、计划及图标取实际主图，待验热替换 |
| `BurstDrill.java` | 编译已过 | `world/blocks/production/burst_drill.rs`<br>`ui/fragments/building_bars/mining.rs` | 18：实体、载荷、计划及图标取实际主图，待验热替换 |
| `Drill.java` | 编译已过 | `world/blocks/production/drill.rs`<br>`ui/fragments/building_bars/mining.rs` | 15d 已验零号建造、产铜、读档；18 编译实体、计划及图标，待验实际变体 |
| `Fracker.java` | 编译已过 | `world/blocks/production/fracker.rs`<br>`ui/fragments/building_bars/mining.rs` | 18：实体、载荷、计划及图标取实际主图，待验热替换 |
| `GenericCrafter.java` | 已补待验 | `world/blocks/production/generic_crafter.rs`<br>`ui/fragments/building_bars/crafters.rs` | 出入和容量已核；旋转、导管方向及按原建筑 0 号计时器倾倒 |
| `HeatCrafter.java` | 已核部分 | `world/blocks/production/heat_crafter.rs`<br>`ui/fragments/building_bars/heat.rs` | 热量、过热效率上限、状态提示和热源消费条件 |
| `Incinerator.java` | 编译已过 | `world/blocks/production/incinerator.rs`<br>`world/blocks/production/render.rs` | 18：复用默认位置变体和队伍层，保留后缀，待验补丁与开关 |
| `ItemIncinerator.java` | 编译已过 | `world/blocks/production/item_incinerator.rs`<br>`world/blocks/production/render.rs` | 18：复用默认位置变体和队伍层，保留后缀，待验补丁与开关 |
| `Pump.java` | 已核部分 | `world/blocks/production/pump.rs`<br>`ui/fragments/building_bars/mining.rs` | 地形及分数、油井耗材、满仓 |
| `Separator.java` | 已补待验 | `world/blocks/production/separator.rs`<br>`ui/fragments/building_bars/crafters.rs` | 地图预览及正式建筑共用位置种子，待验重复加载及生产 |
| `SingleBlockProducer.java` | 已核部分 | `world/blocks/production/single_block_producer.rs`<br>`modding/block_content/payloads.rs`<br>`world/blocks/payloads/runtime.rs` | 默认路由器，生产、接受、材料栏及进度取同一产物引用；动态空产物及读取待核 |
| `SolidPump.java` | 编译已过 | `world/blocks/production/solid_pump.rs`<br>`ui/fragments/building_bars/mining.rs` | 18：实体、载荷、计划及图标取实际主图，待验热替换 |
| `WallCrafter.java` | 编译已过 | `world/blocks/production/wall_crafter.rs`<br>`ui/fragments/building_bars/mining.rs` | 18：实体、载荷、计划及图标取实际主图，待验热替换 |

#### `core/src/mindustry/world/blocks/sandbox/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ItemSource.java` | 编译已过 | `content/blocks.rs`<br>`world/blocks/sandbox/item_source.rs` | 17b 已验硅源蓝图重启，18 编译实体及图标取实际主图 |
| `ItemVoid.java` | 已核部分 | `world/blocks/sandbox/item_void.rs`<br>`modding/block_content/logistics.rs` | 独立吞吐统计不入存档 |
| `LiquidSource.java` | 已验局部 | `content/blocks.rs`<br>`world/blocks/sandbox/liquid_source.rs` | 18c 已验蓝图水源供满 Duo；待验动态主图与卸载 |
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
| `Reconstructor.java` | 编译已过 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/units/reconstructor.rs` | 13、15、18：进度、计划、变体及队伍和主图，待验实际绘制 |
| `RepairTower.java` | 已核部分 | `world/blocks/units/repair_tower.rs`<br>`world/blocks/units/repair_tower_render.rs` | 索敌治疗时序、配置和渲染 |
| `RepairTurret.java` | 已补待验 | `world/blocks/units/repair_turret.rs`<br>`world/blocks/units/repair_turret_content.rs` | 主体及阴影共用区域；补底座和四束贴图可逆替换，待验图标及实际光束 |
| `UnitAssembler.java` Δ | 已补待验 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/units/unit_assembler.rs` | 13、15 编译进度及计划；补变体、队伍和主贴图，待验计划及实际绘制 |
| `UnitAssemblerModule.java` | 已补待验 | `graphics/building_selection.rs`<br>`world/blocks/units/unit_assembler_module.rs` | 13、15 编译进度及计划；补变体、队伍和主贴图，待验计划及实际绘制 |
| `UnitBlock.java` | 已补待验 | `world/blocks/units/unit_block.rs`<br>`net/call.rs` | 17 编译卸载事件后清父槽、失败恢复；补实际变体及队伍贴图，待验联机和预览 |
| `UnitCargoLoader.java` | 编译已过 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/units/unit_cargo_loader.rs` | 12、13：readUnitId、进度、上限和动态补丁 |
| `UnitCargoUnloadPoint.java` | 已核部分 | `world/blocks/units/unit_cargo_unload_point.rs`<br>`graphics/building_selection.rs` | 装卸、离线容量、配置和渲染 |
| `UnitFactory.java` | 编译已过 | `ui/fragments/building_bars/payload.rs`<br>`world/blocks/units/unit_factory.rs` | 13、15、18：进度、计划、变体及队伍和主图，待验实际绘制 |

#### `core/src/mindustry/world/consumers/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Consume.java` | 编译已过 | `world/consumers/consume.rs` | 13：逐对象保留可选性、倍率及触发顺序，续验需求格 |
| `ConsumeCoolant.java` | 整体验收 | `world/consumers/consume_coolant.rs`<br>`world/consumers/consume.rs`<br>`modding/patch_consumers.rs` | 三构造，默认仅液相、温度 ≤0.5、易燃度 <0.1，按实时冷却标志及相态过滤；炮塔和力墙共用 |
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
| `ConsumePower.java` | 编译已过 | `world/consumers/consume_power.rs`<br>`world/blocks/power/demand.rs`<br>`world/blocks/power/runtime.rs` | 15：逐消费对象保留可选性、倍率和触发顺序；续核需求格展示 |
| `ConsumePowerCondition.java` | 已核部分 | `world/consumers/consume_power.rs` | 按条件判断耗电及调用顺序 |
| `ConsumePowerDynamic.java` | 编译已过 | `world/consumers/consume_power.rs`<br>`world/blocks/payloads/stats.rs` | 13：逐对象保留可选性、倍率及触发顺序，续验需求格 |

#### `core/src/mindustry/world/draw/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `DrawArcSmelt.java` | 编译已过 | `world/draw/draw_arc_smelt.rs` | 15：图标、动画及预热已核；改用原角度查表、向量变换和长度步进 |
| `DrawBlock.java` | 已补待验 | `modding/patch_draw.rs`<br>`world/draw/draw_block.rs` | 12 已编译嵌套补丁；补绘制器校验、主变体、图标覆盖和区域身份，后改 suffix 待核 |
| `DrawBlockParts.java` | 编译已过 | `world/draw/draw_block_parts.rs` | 12、13：嵌套补丁，热光随贴图位置和缩放单次提交 |
| `DrawBlurSpin.java` | 已核部分 | `world/draw/draw_blur_spin.rs` | 预热过 0.7 换模糊图，按总进度自旋，图标取普通图 |
| `DrawBubbles.java` | 已核部分 | `world/draw/draw_bubbles.rs` | 按细节层和预热决定可见性，气泡位置与寿命按建筑 ID 取样 |
| `DrawCells.java` | 已核部分 | `world/draw/draw_cells.rs` | 中间液面、细胞随机时间偏移和色差，半径用 slope 插值 |
| `DrawCircles.java` | 已核部分 | `world/draw/draw_circles.rs` | 按时间错开多圈半径，描边由三次插值和预热控制 |
| `DrawCrucibleFlame.java` | 已核部分 | `world/draw/draw_crucible_flame.rs` | 中心两色火焰、加色混合和 30 粒子，逆进度控制粒子半径 |
| `DrawCultivator.java` | 已核部分 | `world/draw/draw_cultivator.rs` | 位置作随机种子，液面和气泡受预热影响，八边形轮廓 |
| `DrawDefault.java` | 编译已过 | `world/draw/draw_default.rs` | 17、18：计划、队色、炮台旋转、主图和变体实际引用，待验替换 |
| `DrawFade.java` | 已核部分 | `world/draw/draw_fade.rs` | 顶部图层按总进度 3 倍周期、0.6 幅度与预热控制透明度 |
| `DrawFlame.java` | 已核部分 | `world/draw/draw_flame.rs`<br>`world/blocks/production/render.rs` | 加载启用光源并扩裁剪半径；内外火焰、偏移与预热光照 |
| `DrawFrames.java` | 已核部分 | `world/draw/draw_frames.rs` | 总进度按正弦或循环选帧，图标取第 0 帧；内置未直接构造 |
| `DrawGlowRegion.java` | 已核部分 | `world/draw/draw_glow_region.rs` | 预热阈值、正弦透明度、图层及自旋与建筑朝向叠加 |
| `DrawHeatInput.java` | 编译已过 | `world/draw/draw_heat_input.rs` | 15：按实际热量消费者类型、四面需求绘制 |
| `DrawHeatOutput.java` | 编译已过 | `world/draw/draw_heat_output.rs` | 15：顶图常绘，仅真正供热者热量为正时发光 |
| `DrawHeatRegion.java` | 编译已过 | `world/draw/draw_heat_region.rs` | 15：仅受热制造机按需求及图层发光 |
| `DrawLiquidOutputs.java` | 编译已过 | `world/draw/draw_liquid_outputs.rs` | 12、15：嵌套补丁；追加和替换按实际方块校验绘制器类型，热光仅提交一次 |
| `DrawLiquidRegion.java` | 已核部分 | `world/draw/draw_liquid_region.rs` | 要求启用液体，指定液体或当前液体按容量缩放透明度 |
| `DrawLiquidTile.java` | 编译已过 | `world/draw/draw_liquid_tile.rs`<br>`world/blocks/liquid/liquid_block.rs` | 15：液体切片保留小数 UV；显示尺寸按像素取整后缩放，透明度钳制 |
| `DrawMulti.java` | 已补待验 | `modding/patch_draw.rs`<br>`world/draw/draw_multi.rs` | 12 已编译嵌套补丁；补绘制器校验、主变体、图标覆盖和区域身份，后改 suffix 待核 |
| `DrawMultiWeave.java` | 已核部分 | `world/draw/draw_multi_weave.rs` | 双速反向旋转叠加脉冲发光，淡入模式省略图标 |
| `DrawParticles.java` | 已核部分 | `world/draw/draw_particles.rs` | 按建筑 ID 生成相位、逆向开关、两种插值与多边形或圆形绘制 |
| `DrawPistons.java` | 编译已过 | `world/draw/draw_pistons.rs` | 17：图标、动画、预热、原角度查表、向量变换及长度步进 |
| `DrawPlasma.java` | 编译已过 | `world/draw/draw_plasma.rs` | 15：粒子和透明度已核；修正世界尺寸不二次缩放及反向插值 |
| `DrawPower.java` | 已核部分 | `world/draw/draw_power.rs` | 电量控制混色或空满图层，非混色且有空图时提供计划及图标 |
| `DrawPulseShape.java` | 已核部分 | `world/draw/draw_pulse_shape.rs`<br>`content/block_defenses.rs` | 按时钟变化描边，方形和四向闭合折线两个分支 |
| `DrawPumpLiquid.java` | 已补待验 | `world/draw/draw_pump_liquid.rs` | 限定抽取泵的 liquidDrop，排除制造机输出 |
| `DrawRegion.java` | 已核部分 | `world/draw/draw_region.rs` | 先按指定名否则按后缀取图，叠加偏移、自旋、朝向及预览旋转 |
| `DrawShape.java` | 已核部分 | `world/draw/draw_shape.rs`<br>`content/block_defenses.rs` | 随总进度旋转的实心多边形，可按预热缩放半径，恢复原图层 |
| `DrawSideRegion.java` | 已核部分 | `world/draw/draw_side_region.rs` | 按朝向切两套顶部图，预览同向，图标固定第一图；内置未直接构造 |
| `DrawSoftParticles.java` | 编译已过 | `world/draw/draw_soft_particles.rs` | 15：粒子和透明度已核；修正世界尺寸不二次缩放及反向插值 |
| `DrawSpikes.java` | 编译已过 | `world/draw/draw_spikes.rs` | 15：图标、动画及预热已核；改用原角度查表、向量变换和长度步进 |
| `DrawTurret.java` | 已补待验 | `modding/patch_draw.rs`<br>`world/draw/draw_turret.rs` | 18c 已见 Duo、Segment 战斗；重置和图标不经缓存，续验后改 suffix 与热光 |
| `DrawWarmupRegion.java` | 已核部分 | `world/draw/draw_warmup_region.rs` | 顶部图层使用预热和全局时间正弦透明度，计划为空 |
| `DrawWeave.java` | 编译已过 | `world/draw/draw_weave.rs` | 17：图标、动画、预热、原角度查表、向量变换及长度步进 |

#### `core/src/mindustry/world/meta/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Attribute.java` | 整体验收 | `world/meta/attribute.rs`<br>`content/registry.rs`<br>`modding/patch_fields.rs` | 七属性按序注册、按名查找、空状态环境值 0 和显示名；补丁字段与生产读取 |
| `BlockFlag.java` | 整体验收 | `world/meta/block_flag.rs`<br>`ai/block_indexer.rs`<br>`ui/logic/statement_editor.rs` | 18 项声明、全表和解析，逻辑编辑器十项可选集合及建筑索引消费一致 |
| `BlockGroup.java` | 整体验收 | `world/meta/block_group.rs`<br>`world/block.rs`<br>`modding/block_content_fields.rs` | 12 组含 8 个可互换组；同组、尺寸及子类替换条件和模组解析一致 |
| `BlockStatus.java` | 整体验收 | `world/meta/block_status.rs`<br>`graphics/block_renderer.rs` | 六状态顺序和颜色逐项对齐，绘制状态指示时取相应色值 |
| `BuildVisibility.java` | 已补待验 | `world/meta/build_visibility.rs` | 12 谓词含无状态、科技和高级发射台；核心区改查索引，待验墙遮盖和移除后保留 |
| `Env.java` | 整体验收 | `world/meta/env.rs`<br>`type_/planet.rs`<br>`entities/fires.rs` | 八个位值及 any、none；模组按名解析，星球默认环境和燃烧判断均使用 |
| `Stat.java` | 整体验收 | `world/meta/stat.rs`<br>`ui/dialogs/content_info_dialog.rs` | 88 项 ID、名称、分组、注册、顺序、显示及本地化键；资料面板取对应分类 |
| `StatCat.java` | 整体验收 | `world/meta/stat_cat.rs`<br>`ui/dialogs/content_info_dialog.rs` | 七分类顺序、注册、自定义追加和按 ID 比较；面板读取分类名及本地化 |
| `StatUnit.java` | 整体验收 | `world/meta/stat_unit.rs`<br>`ui/dialogs/content_info_dialog.rs` | 27 个单位的空格、五处着色图标、none 单例及自定义图标；面板逐项取值 |
| `StatValue.java` | 已补待验 | `world/meta/stat_value.rs` | 表格显示用枚举及资料页分格；待验动态值、非消费展示及自定义实现 |
| `StatValues.java` | 已补待验 | `world/meta/stat_values.rs`<br>`ui/dialogs/content_info_dialog.rs`<br>`world/meta/stat_value.rs` | 图鉴嵌套弹及属性、能力值按 Java 区分整数浮点和已转字符串，待验语言分组 |
| `Stats.java` | 已核部分 | `world/meta/stats.rs`<br>`ui/dialogs/content_info_dialog.rs` | 默认 −1、禁分类、按 ID 排序和百分比截断；原废弃 intialized 未暴露 |

#### `core/src/mindustry/world/modules/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `BlockModule.java` | 整体验收 | `world/modules/block_module.rs`<br>`world/building.rs`<br>`core/net_client.rs` | 抽象写入和两种读取由三模块实现；建筑传旧格式位，电力不取该位，网络读核心及空库存传 false |
| `ItemModule.java` | 编译已过 | `world/modules/item_module.rs`<br>`modding/script_host/game_objects.rs` | 07、12、13：脚本读写、整数环绕和动态消耗；已核复制及共享 |
| `LiquidModule.java` | 已核部分 | `world/modules/liquid_module.rs`<br>`world/modules/flow.rs` | 流量统计和旧档映射 |
| `PowerModule.java` | 已补待验 | `world/modules/power_module.rs` | 独立更新者实体、组成员和顺序，载荷及放置、编辑器、合并拆分、重建和清场 |

### android

#### `android/src/mindustry/android/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AndroidLauncher.java` | 已补待验 | `@android/android_launcher.rs`<br>`@android/jni_runtime.rs`<br>`@android/jni_host.rs` | 19c Windows 隔离类型通过；ART、地区和 GLES 已接，销毁前释放 GL 待真机 |
| `AndroidRhinoContext.java` | 编译已过 | `@android/android_rhino_context.rs`<br>`@android/jni_rhino.rs`<br>`@android/jni_runtime.rs` | 19：Windows 隔离 JNI 类型通过；工厂、DEX 合并和释放，游戏脚本仍 Boa，待 Android SDK |

### desktop

#### `desktop/src/mindustry/desktop/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `DesktopLauncher.java` | 已补待验 | `@desktop/desktop_launcher.rs`<br>`@desktop/gl_profiler.rs`<br>`@desktop/native_network/presence.rs` | GL 与文件选择、Steam 冷启及昵称和缺省地图名，待验账号和语言 |
| `ErrorDialog.java` | 已补待验 | `@desktop/error_dialog.rs`<br>`@desktop/startup_launcher.rs` | 启动及 GL 错误、退出码、隐藏模式和统一崩溃处理 |

#### `desktop/src/mindustry/desktop/steam/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `SNet.java` | 编译已过 | `@desktop/steam/s_net.rs`<br>`@desktop/steam/s_net_io.rs` | 17：冷启动大厅、同账号重连及旧会话识别；握手失败取消连接，覆盖邀请失败保留当前游戏，待实连 |
| `SStats.java` | 编译已过 | `@desktop/steam_stats.rs`<br>`service/random_uuid.rs` | 13：原生平台初始化、身份、资料、回调及统计；未实连 Steam |
| `SUser.java` | 编译已过 | `@desktop/steam_stats.rs`<br>`service/random_uuid.rs` | 用户接口取 SteamUser v023，用于身份、联机、工坊及 UUID；未验账号 |
| `SVars.java` | 整体验收 | `@desktop/steam_stats.rs`<br>`@desktop/main.rs`<br>`@desktop/steam_workshop/api.rs` | 应用号 1127400 用于重启及工坊；网络、统计、工坊和用户四引用由桌面应用及 SteamApi 持有 |
| `SWorkshop.java` | 编译已过 | `@desktop/steam_workshop.rs`<br>`@desktop/steam_workshop/api.rs`<br>`ui/dialogs/workshop_dialog.rs` | 15：UGC v021、订阅与发布、作者、EULA、400 字更新日志和回写；未实连 Steam |

### ios

#### `ios/src/mindustry/ios/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `IOSLauncher.java` | 已补待验 | `@ios/ios_launcher.rs`<br>`@ios/uikit.rs`<br>`@ios/startup.rs` | 18c Windows 类型通过；另补提示、原生输入、取消、软硬键去重及安全区，待 Apple 设备 |

### server

#### `server/src/mindustry/server/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `ServerControl.java` | 已补待验 | `@server/server_control.rs`<br>`@server/runtime.rs`<br>`@server/rule_file.rs` | 13c 已验命令存档，17b 已验插件命令；补初次开图和轮换失败分流、取消任务和手动终局重置 |
| `ServerLauncher.java` | 已验局部 | `@server/server_launcher.rs`<br>`@server/runtime.rs` | 15d、17b 已验 JVM 与专服启动；17 编译共享资源目录及帧、快照和脚本时钟，续验无资源环境 |

### annotations

#### `annotations/src/main/java/mindustry/annotations/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `Annotations.java` | 已核部分 | `net/rpc_schema.rs`<br>`io/entity_schema.rs` | 核远程调用、实体、组及同步默认注解；Rust 用静态表承接生成结果 |
| `BaseProcessor.java` | 已核部分 | `net/rpc_schema.rs`<br>`io/entity_schema.rs` | JDK 17 轮次与生成目录；Rust 用静态协议及实体表，不执行 Java 编译器 |

#### `annotations/src/main/java/mindustry/annotations/entity/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `EntityIO.java` | 编译已过 | `io/entity_schema.rs`<br>`io/entity_sync.rs`<br>`io/world_entity_save.rs` | 15：169 版、3386 字段已核；另改存档及同步共用读写实现，保留各自字段布局 |
| `EntityProcess.java` | 编译已过 | `io/world_entity_io.rs`<br>`io/entity_schema.rs` | 10：别名及类型；核稀疏编号、去重、旧版、10 组及混组；续核自定义类和组件优先级 |

#### `annotations/src/main/java/mindustry/annotations/impl/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `AssetsProcess.java` | 已补待验 | `ui/fonts.rs`<br>`editor/map_locale_icons.rs`<br>`@desktop/audio_backend.rs` | 205 项声音顺序与 138 图标，补双字号、Iconc 双向映射及内容字符，待验载入前后 |
| `StructProcess.java` | 编译已过 | `ai/control_pathfinder.rs`<br>`world/tile.rs` | 13：IntraEdge 浮点符号扩展及移位；另核 16 个结构位域 |

#### `annotations/src/main/java/mindustry/annotations/misc/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `LoadRegionProcessor.java` | 已核部分 | — | 67 类 137 字段：抽核编号、尺寸索引、符文、导管、拼接屏、炮塔底座 |
| `LogicStatementProcessor.java` | 已核部分 | `logic/l_statements.rs`<br>`logic/l_assembler.rs` | 53 语句、203 字段、25 特权、18 枚举 305 名称及继承、解析缺省和异常分派 |

#### `annotations/src/main/java/mindustry/annotations/remote/`

| Java | 状态 | Rust 切入点 | 已核范围 / 下一步 |
| :-- | :-- | :-- | :-- |
| `CallGenerator.java` | 编译已过 | `net/rpc_schema.rs`<br>`net/call.rs` | 15：本机先调用、双向 caller 和转发已核；9 个 Object 字段区分安全解码及原引用 |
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
| `Generators.java` | 已补待验 | `graphics/surface_icons.rs`<br>`graphics/unit_icons.rs` | 基础图集和图标生成改独立构造副本，镜像复用单位算法；待验实际内容和模组覆盖 |
| `HeadlessSetup.java` | 已补待验 | `@tools/headless_setup.rs` | 17b 已验两图读写；改先传递明确清单而不读默认图，待复验工具启动及资源释放 |
| `IconConverter.java` | 编译已过 | `@tools/icon_converter.rs` | 16：透明度、轮廓、半像素偏移和 SVG 已编译；未执行 Inkscape |
| `ImagePacker.java` | 已补待验 | `graphics/block_icons.rs`<br>`graphics/content_icons.rs` | 基础图集和图标生成改独立构造副本，镜像复用单位算法；待验实际内容和模组覆盖 |
| `ImageTileGenerator.java` | 已核部分 | `world/blocks/environment/tiles_generator.rs` | 方形整除 4、384×128 布局和 47 张切图 |
| `MapFixer.java` | 已补待验 | `@tools/map_fixer.rs` | 17b 已验两图；另补明确清单、对象同步改名、日志及波次→揭示块→名称次序，待复验 |
| `SchemaGenerator.java` | 已验局部 | `@tools/schema_generator.rs`<br>`@tools/schema_generator/content.rs` | 17b 隔离正式运行生成 416 份 Schema 和八类 681 项 allContent，待核全部字段 |
| `ScriptMainGenerator.java` | 已验局部 | `@tools/script_main_generator.rs`<br>`@tools/java_source.rs` | 隔离生成 99 包及 501 项类映射，逐行相符；17b 正式 updateScripts 退出 0 |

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
