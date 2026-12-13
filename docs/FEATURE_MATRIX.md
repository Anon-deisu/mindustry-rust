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

> Latest115s: fixed Builder runtime dependency closure; actual loopback Maze construction, Evoke factory/release/continued runtime, both saved worlds and natural exits0/0. Complete AI behavior is not asserted; active-Quit Connection closed UI issue remains. Root/bundle115s, no new wrapper native. See [SNAPSHOT115S](SNAPSHOT115S.md); prior FPS and native scopes retain their original dates.

> Latest115r: two-file sprite-batching/cap-deadline correction; focused cap/VSync UI and real Wasteland scene accepted with natural exit0. Root/bundle115r; no new wrapper native. Cap120 observed78.5FPS. See [SNAPSHOT115R](SNAPSHOT115R.md); older scopes retain original dates.

> Latest115p: accepted presentation FPS during pause, title drag, +/- and wheel scaling, persistent geometry. Root and bundle115p; no repeated wrapper native. See [SNAPSHOT115P](SNAPSHOT115P.md). Older records retain original dates and scopes.

> Latest115c: fixed check/build, original build/save/reset/load plus cached CopperWall, and Planet/Research-return passed. Root EXE115c; bundle114c. No115c Launch. See [SNAPSHOT115C](SNAPSHOT115C.md); older records below retain their original dates and scopes.

> Latest114c: fixed check/build, actual Campaign-entry/Universe progression and existing build/save/reset/load baseline passed; installed root and bundle are114c. See [SNAPSHOT114C](SNAPSHOT114C.md) for exact evidence, preserved historical failures and remaining work. Older records below retain their original dates and scopes.

> 最新114b仅为源码进度检查点：workspace check通过，未build/native；根EXE与内嵌版保持112。具体新范围、历史失败和脚本缺口见 [SNAPSHOT114B](SNAPSHOT114B.md)。以下旧记录保留原时间及范围。

# 原版完整功能验收矩阵

> Historical document retained from snapshot05a. Its feature, ownership and approval statements describe that published snapshot, not diagnostic43. Current checkpoint limits and changed module-chain review status are documented in WIP43.md.

本矩阵面向 `upstream-lock.json` 固定版本的完整 Mindustry，不把已经写出的模块重新定义为最终范围。证据来自当前源码、模块实施记录和实际构建/运行结果；文件映射数量不是游戏功能完成率。

**前端目标是还原原版，而不是重新设计界面。** 原版的界面结构、布局、控件、字体、图标、语言、输入方式、状态切换与游戏行为均在范围内。打开窗口、绘制菜单或加载一张地图，不能证明全部 UI 或游戏已经正常。

## 证据口径

- **源码部分实现**：存在对应 Rust 代码，但行为完整性、跨模块连接或运行结果仍未验收。
- **无完整实现证据**：当前工作区没有足以证明原版该功能完整实现的代码/接线；不以名称或接口声明替代实现。
- **待运行验收**：必须检查真实运行行为，不能凭 `cargo check` 或文件存在批准。
- 单文件 `ported` 记录只覆盖该文件的已审行为，不自动传递到功能行或相邻模块。
- Rust 来源关联不等于文件被 Cargo 编译；未接入 `mod` 树的新文件也只记为 `partial`，工作区编译成功不涵盖这些未接线文件。

下表更新至 2026-12-03 的第五阶段实现快照；当前没有任何一行据此声明完整功能验收通过。构建与运行证据单独记录在文末，不用打勾或百分比掩盖缺项。

本次来源清单使用 `--source-snapshot target/verification/snapshot05a-src.json --source-root target/verification/snapshot05a-src`，覆盖不可变第五快照的 731 个源码与 Cargo 文件路径（727 个 Rust 文件）。它由 source05 加三项裂纹生成/注册 overlay 构成，逐项核对哈希。871 个 Java 来源中，549 项 partial、6 项 ported、316 项 unported；另三条包级 `*.java` 来源说明只列 `non_file_source_references`，不扩展为逐文件覆盖。后续工作树中的 Java 数字格式器、UnitRef 迁移和其它新增叶不混入本次来源统计。allowlist 与内容哈希保存在清单的 `rust_source_scope` 中；工作树未被回滚。

## 平台、内容与模拟

| 原版要求 | 当前代码与证据范围 | 仍需完成 / 证明的行为 | 完整功能验收状态 |
| --- | --- | --- | --- |
| 桌面入口、生命周期、窗口与主循环 | `crates/desktop/src/{main,desktop_launcher,renderer}.rs` 已接 winit / OpenGL、核心状态与 UI；资源根参数为 `--assets`；check / build 通过；隐藏原生窗口菜单及两张地图均已运行 3 帧 | 完整 ClientLauncher 初始化顺序、窗口/分辨率/全屏/重启与资源生命周期；原版所有入口路径和长期交互 | 源码部分实现；原生启动已证明，完整平台生命周期未验收 |
| 专用服务器与无头运行 | 固定上游 `server/` 文件全部保留在来源清单；当前 Cargo workspace 只有核心库与 desktop | 独立服务器入口、命令、配置、地图轮换、管理、保存、联机和无渲染主循环 | 无完整实现证据；未运行 |
| Android 与 iOS | 固定上游 `android/`、`ios/` 文件未从总范围排除 | 原生入口、触屏/手势、移动 UI、安全区域、文件/分享/权限、暂停恢复、平台发布包 | 无完整实现证据；未运行 |
| 所有内容类型、ID、顺序与注册 | `ctype/`、`core/content_loader.rs`、`content/{registry,items,liquids,status_effects,blocks,planets}.rs`；Blocks 保留官方 ID 顺序并挂部分运行时类型 | 单位/武器/子弹/天气/效果/科技等所有内容初始化；未翻译的 Blocks initializer；加载顺序、交叉引用和完整数值一致性 | 源码部分实现；不能以 ID 齐全等同内容行为齐全 |
| 游戏模式、队伍、规则、状态与事件 | `game/{rules,gamemode,teams,game_state,campaign_rules,...}.rs` 与 `core/logic.rs` | 所有规则生效路径、事件时序、暂停/失败/胜利、队伍数据和客户端/服务端状态一致性 | 源码部分实现；待真实状态转换验收 |
| 世界、地形、放置、建造、拆除与重建 | 第三阶段真实输入建造/拆除 4 个 conveyor；第四阶段 Duo14 在原 maze 地图捕获施工 progress=0.34285715，随后真实建成 Duo，铜 200→165 | 其他方块/队伍/范围/队列/取消/重建流程及完整 Tile/Building 生命周期 | 已验证这些窄建造流程；不等同建造系统完整 |
| 物品、液体、物流与存储 | `world/modules/`、`world/blocks/{distribution,liquid,storage}/`、`type_/{item,liquid,...}.rs` | 所有方块变种、方向/桥接/优先级、吞吐与容量边界、配置、过滤、环境/队伍交互和显示 | 源码部分实现；未证明完整物流链 |
| 地面液体、火灾与细胞液体反应 | 唯一 World / Tiles / Groups.all / CombatWorld；CellLiquid 实时 amount、unit 四叉树查询、Puddle fresh 随机次序修正；第五快照包含跨实体 freeQueue 与 Puddle 池化 provider | 第五快照仍含后续审计发现的无用 unpooled 留存、add 多余 checkNextId、detached sync 清理缺口；后续工作树修正不倒计；完整同步/存档/RPC/液体场景仍待闭合，见 `PUDDLES_REVIEW.md` | 实际模块已编译，完整液体场景未验收 |
| 电力、热量、消耗与生产 | `world/blocks/{power,heat,production}/`、`world/consumers/` | 电网合并/拆分、供需与电池、热传导、全部配方/效率/环境/液体/物品条件，以及 UI 与资源模块接线 | 源码部分实现；未证明完整生产链 |
| Payload、单位工厂、重构与运输 | `world/blocks/payloads/` 的真实载荷模型、生产/路由/运输 provider 与部分运行调度已进入源码快照 | 完整载荷生命周期、旋转/传输、装卸、单位生产/升级/释放、菜单配置和保存 | 源码部分实现；完整载荷链未运行验收 |
| 单位、组件、移动、状态与碰撞 | `entities/comp/`、`entities/entity_group.rs`、`entity_collisions.rs`、`unit_world.rs`、`type_/unit_type.rs`、`asyncs/`；`ai/unit_command.rs`、`unit_stance.rs`、`item_unit_stance.rs` 已注册原版命令/姿态与物品姿态 | 全部原版单位内容、生成组件组合、飞行/地面/海军/多足等控制、命令/编队/载荷、实体同步与具体物理适配；未实装控制器的工厂身份不是运行行为 | 源码部分实现；未证明完整单位行为 |
| AI、寻路、波次与刷怪 | Battle18 中 Dagger 从原 maze 出生点接近防区、进入射程并还击；后续波次生成新敌人 | 全部 AI 控制器、寻路/地形/队伍规则、命令、波次组合、出生点、攻击模式与完整生命周期 | 已验证本场景的局部刷怪/接近路径；完整 AI/波次未验收 |
| 防御、武器、子弹、伤害与效果 | Battle18 原生4200帧 exit0：Duo 消耗弹药30→13，Dagger生命150→6后移除；Duo250→196、核心1100→974，证明真实双向伤害与一次击杀 | 全炮塔/武器/子弹、穿透/溅射/状态/伤害规则和长期战斗；spawnShockwave/casing1/dynamicExplosion效果仍明确缺实现 | 这个窄交战流程已验证；完整战斗系统未验收 |

## 战役、地图、数据、网络与扩展

| 原版要求 | 当前代码与证据范围 | 仍需完成 / 证明的行为 | 完整功能验收状态 |
| --- | --- | --- | --- |
| Serpulo 与 Erekir 战役 | `content/planets.rs`、`type_/sector.rs`、`game/{campaign_rules,campaign_stats,objectives}.rs` | 两星球全部扇区/预设、解锁/发射/入侵/离线生产/扇区保存、教程、胜负与跨扇区资源 | 源码部分实现；无完整战役运行证据 |
| 星球、科技树与研究 | 第五快照已导出 Serpulo / Erekir 科技树和 Loadouts provider；星球参数与部分布局存在 | 全部研究消耗/前置/解锁、Erekir rebalance、星球交互与3D、研究/发射界面及战役状态接线 | 源码部分实现；未运行完整研究流程 |
| 地图与程序生成 | `maps/map.rs`、`maps/filters/`、`io/map_io.rs` | 全部原版生成器/行星生成、过滤器顺序与 RNG 语义、元数据、敌人出生、地图规则和真实 World 接线 | 源码部分实现；过滤器实现不代表全部行星生成器已移植 |
| 地图编辑器 | `editor/{map_editor,draw_operation,editor_tile,operation_stack,...}.rs` | 完整编辑工具、历史/撤销重做、选区/变换、规则/目标/波次/生成器编辑界面，以及导入导出 | 源码部分实现；完整编辑器 UI 待实现/验收 |
| 原理图与蓝图工作流 | 上游相关文件保留于 `port-manifest.json` | 格式编解码、配置保存、复制/粘贴/旋转、标签/预览/存储/导入导出和建造接线 | 无完整实现证据；未运行 |
| 存档、地图与原版兼容 | Java endian / MUTF-8、区域与地图读取、单位/建筑 codec 与历史实体 schema；第五快照已导出 save_runtime / metadata / non-unit / UBJSON 接线，来源审计见 `SAVE_SCHEMA.md` | 全部 v13 provider、所有版本/区域/实体/建筑数据、原版互操作和保存后继续运行；本轮战斗不是存档往返验收 | 源码部分实现；完整存档兼容尚未证明 |
| 网络协议、发现、连接与实体同步 | `net/{packet,packets,streamable,network_io,arc_net_provider,...}.rs` 有协议与部分传输结构 | 实际 socket 传输、全部 RPC/序列化、连接/断线/重连、地图与实体同步、权限、版本一致性 | 源码部分实现；端到端联机未验收 |
| 合作、PvP、管理与专服互通 | 规则与协议类型已有部分实现 | 多客户端同步、合作建造、PvP 队伍/胜负、聊天/管理/投票、作弊与服务器规则的原版行为 | 无完整端到端实现证据；未联机运行 |
| mlog、处理器与世界交互 | `logic/{l_parser,l_assembler,l_executor,l_statements,...}.rs`、`world/blocks/logic/` | 全部语句/变量/指令时序、传感/单位控制/链接/内存/显示/消息、编辑器交互与真正运行时适配 | 源码部分实现；解析器存在不代表全部处理器行为已验证 |
| 模组、脚本、补丁与资源覆盖 | `modding/{mods,mod_listing,data_asset_cache,data/}` 有元数据、依赖排序及部分数据资产 | 脚本运行、Java 模组能力对应迁移、内容解析与补丁、资源覆盖/图集、依赖/禁用/重载、完整模组 UI | 源码部分实现；完整模组加载未验收 |
| 成就、统计与平台服务 | `service/{s_stat,achievement,game_service}.rs` | 游戏事件到成就/统计的完整装配、平台服务/Steam 对接、云同步与原版平台条件 | 源码部分实现；backend trait 不代表平台功能完成 |

## 图形、原版 UI、输入与音频

| 原版要求 | 当前代码与证据范围 | 仍需完成 / 证明的行为 | 完整功能验收状态 |
| --- | --- | --- | --- |
| 世界渲染、图集、层级与相机 | `graphics/{atlas,draw,floor_renderer,block_renderer,layer,lod,cache_layer,...}.rs` 和 desktop OpenGL renderer | 所有方块/实体绘制、图集语义、缓存/裁剪、GPU mesh、镜头、世界 UI 与全部原版渲染顺序 | 源码部分实现；常量或 LOD 单文件通过不代表画面完整 |
| 光照、阴影、着色器、特效与星球 | `graphics/{light_renderer,drawf,trail,...}.rs`、`graphics/g3d/`、官方 shader 资源 | 完整光照/阴影/雾、FBO、bloom、surface shaders、全 FX/激光/建造效果、行星 3D 与性能路径 | 源码部分实现；完整 GPU 视觉效果待验收 |
| 原版主菜单、对话框、HUD 与游戏内 UI | 主线程查看 Duo14 供弹与 conveyor 选择截图并核 trace；Duo / Conveyor 图标已修复，库存点击与投放走真实输入 | 日志仍有 20 个环境方块 missing region；全部原版界面、布局、状态与交互仍需还原，不以重设计替代 | 局部画面和输入已确认；完整 UI 未验收 |
| 字体、图标、语言与文本 | `ui/{fonts,bundle,styles,...}.rs`、`desktop/src/font.rs`；原版 WOFF/TTF、语言包与 sprites 已暂存 | 字体渲染/字形范围、私用区图标、markup/换行/缩放、全部本地化、输入法/复制粘贴与文字编辑 | 源码部分实现；资源齐备不代表显示与输入正确 |
| 键鼠、触屏、控制器与快捷键 | `input/{binding,place_mode}.rs` 与 desktop 事件路径；官方 InputHandler 源码已取得 | 原版输入优先级、焦点/捕获、快捷键重绑、建造/选择/命令、手势/多点触控、控制器与平台差异 | 源码部分实现；完整输入行为未验收 |
| 设置、配置与持久化 | `ui/dialogs/settings_menu_dialog.rs` 与 `arc/settings.rs` 有参数、分类、滑块/复选框、部分文本输入、原生 settings.bin、UBJSON 数据容器、错误回调/异步备份及 ZIP 数据导入导出方法 | 全部设置实际生效、文件选择器/战役数据重置 UI、完整文本光标、Java 反射/类型注册和自定义控件构建语义 | 源码部分实现；只保存值不等于设置已生效 |
| 音乐、环境声、音效与音量控制 | `audio/` 状态层与 `desktop/src/audio_backend.rs` 原生 rodio / CPAL 已接；实际运行日志确认 48 kHz 双声道设备打开、16 music / 205 sounds 初始化 | 可听播放对照、生命周期/并发/混音/过滤器、循环/距离/衰减/环境声、音乐切换、静音与设置；全部游戏事件到声音装配、原 SoLoud 精确 voice stealing 规则 | 已确认真实设备初始化；未证明全部音频行为一致 |

## 独立验收证据记录

| 证据 | 已确认的范围 | 不能据此推出的结论 |
| --- | --- | --- |
| `docs/upstream-lock.json` 与 `docs/port-manifest.json` | 固定官方版本的全部 4,265 文件已获取且逐 Git blob 核对一致；清单保留全路径和 SHA256 | 不证明 Rust 已移植相应行为 |
| `docs/arc-manifest.json` | 固定 Arc 完整树与已取得依赖源码的对应关系 | 不证明 Arc 全部依赖或后端已移植 |
| `target/assets/upstream-assets.json` | 完整 `all` 配置暂存 2,874 个逐 blob 核对的官方运行资源，包含 macOS `icon.icns`，无省略项 | 不证明图像正确绘制、声音播放或平台发行包正确 |
| `docs/port-reviews.json` 与 `docs/REVIEWS.md` | 主线程仅批准 Layer / Lod / Category / PlaceMode / BlockGroup / SectorDifficulty 六项，绑定官方/实现/模块链哈希及具体审批 | 不外推到整个渲染器、输入、建造、战役、UI或游戏 |
| 工作区 check | `cargo check --workspace --offline --locked`，`target/verification/workspace-check-14.log`，`exit_code=0` | 只涵盖当前 Cargo 模块树，未接线 Rust 文件不在编译范围 |
| 第二阶段可执行构建 | `cargo build --workspace --offline --locked`，`workspace-build-06.log`，`exit_code=0`；579 个源码与 Cargo 文件的 `snapshot-02.sha256` 已核一致；完整哈希见 `REVIEWS.md` | 未接模块树的文件不因快照存在而算已编译；编译/链接通过不证明完整运行行为或游戏完成 |
| 第三阶段隔离构建 | 从 `snapshot03-src/Cargo.toml` 执行离线锁定 workspace check / build，目标目录 `target/snapshot03`；`snapshot03-check.log` 与 `snapshot03-build.log` 均 exit0，633 个源码与 Cargo 文件快照已核哈希 | 只覆盖该固定目录，不把当前工作树后续改动混进构建证据 |
| 第四阶段隔离构建 | source04 的 check/build 均 exit0；最终 source04a 按记录的 4 个 overlay 加入图标/炮塔 drawer 修正，686 个源码/Cargo 路径逐项核 SHA，`snapshot04a-build.log` exit0、60 秒 | source04 的 check 不冒称 source04a 的独立 check；最终依据是 source04a 实际 build；未导出文件不算已编译 |
| build03 菜单画面 | `menu-en-03-run.json`、`menu-zh-04-run.json` 均 exit0；对应 PNG 已由主线程查看，确认真实英文/中文菜单、logo、图标和生成背景 | 仅这些场景 3 帧，不代表所有语言、对话框、输入/设置或游戏功能正常 |
| build03 地图回归证据 | `map-fork-05-run.json` exit1，stderr 为 `Unknown weather snow`；`map-maze-06-run.json` exit0 并生成 PNG | 失败曾暴露天气解析差异，不隐藏失败；maze 启动不证明原版存档全兼容 |
| build06 修复后的原生运行 | `menu-en-07-run.json`、`map-fork-08-run.json`、`map-maze-09-run.json` 均 exit0、同一 exe，均生成 PNG；主线程已查看菜单和 fork 画面 | 只证明菜单 / 原生地形 / 核心 HUD 的 3 帧运行；不推断完整可玩、波次/网络/战役正确 |
| 第三阶段真实输入建造/拆除 | `build-10-run.json` exit0；原 maze 地图运行930帧，`build-10.events` 注入实际快捷键与鼠标拖动，由 InputHandler / BuilderPlan 路径处理，不直接修改 World；4个conveyor真实出现并拆除，铜200→196→200 | 名为 constructing 的截帧已完成施工，未捕获中间progress；Placement仍缺图；Duo战斗、波次、完整游戏未验收 |
| 第三阶段 Duo 失败记录 | `duo-11-run.json` exit101，同一 snapshot03 exe；frame9记录原Duo施工进度0.34285715、铜188，随后 `region_part.rs` 因未调用原 `load_drawers` / part load流程而空regions访问溢出 | 捕获一次施工中间进度不等同炮塔成功；炮塔装配、弹药与战斗仍失败待修，不能将此运行改写为通过 |
| 第四阶段 Duo14 真实输入 | `duo-14-run.json` exit0，190 帧；frame9 施工 progress=0.34285715；frame120 建成 Duo，消耗35铜；frame145 从核心取30铜；frame165 投15铜，炮塔 ammo30、玩家余15；主线程已查看供弹和 Conveyor UI PNG | 无敌人、无子弹，不证明战斗；20 个环境方块图标仍 missing；系统时间随机 seed 未记录，不称确定性回放 |
| 第五阶段基础构建与失败记录 | source05 的 check28 / 隔离 build 通过；`battle-17-run.json` exit1：已出现Duo发弹与Dagger150→141，随后 `Missing atlas region: cracks-1-0` 退出 | 这次早退不改写为成功；初次交火不代表4200帧完成 |
| 第五阶段最终隔离构建 | source05a 的731路径逐项核SHA；三项overlay为 crack_generator.rs、graphics/mod.rs、desktop renderer；正式 `snapshot05a-build.log` 1m11s、exit0 | 单独的 aborted build 日志不计成功；基础check28不代称最终overlay单独check；无Java格式器后续代码 |
| 第五阶段 Battle18 窄交战 | `battle-18-run.json` exit0，4200帧；frame3850敌人6生命降至6，3860该敌人移除；最终ammo13、Duo196、核心974，原生图像和trace已由主线程核对 | 20环境图标及3效果实现缺项仍在；不证明所有战斗、游戏功能、原版UI或存档完整；seed未记录不称确定性回放 |

上述 run JSON、stderr 与 PNG 均位于 `target/verification/`。每个 run JSON 保存实际命令、exe SHA256、构建日志关联、帧数和退出码。build03 exe SHA256 为 `d9b1043029f4f493a0ed92d2e82233bf4d88e1e2fe94871e371e06660ee5751e`；build06 exe SHA256 为 `dbd586c0cfd136a20c92c0d80edae31dcb25d3537a599f7a0bbca72c09273151`。菜单使用 `--assets target/assets --locale en` 或 `zh_CN`，地图增加 `--map target/assets/maps/default/fork.msav` 或 `maze.msav`，均带 `--hidden --frames 3 --capture <PNG>`。首次远端提交 `16051693` 只包含 check10 / build02 快照；build03 及第二阶段运行证据属于后续改动，实际远端同步以 `REPOSITORY.md` 为准。

第三快照元数据 `snapshot03-src.json` SHA256：`431fd276b0df3dc07dbc0e845fb0f44a92fb96b57458b53efc7f2119d71a4edb`。build10 使用隔离生成的 `target/snapshot03/debug/mindustry-desktop.exe`，SHA256 `4a9b0036abe7a6db9539a9794fcb96b25be3309b7063280f46dc9acb87e17a98`；输入脚本 SHA256 `750e244a879bd950f049b9946d9a82ac5807988a0b78491fe7aacedc187a8f9f`。主线程已查看 `build-10-baseline.png`、`build-10-constructing.png`、`build-10-constructed.png`、`build-10-dismantled.png` 并核对同次 stderr trace；文件名不作为捕获到施工中间状态的证据。

第四快照元数据 SHA256 为 `4bac60c64ffb50b71dd3968ba9e55520e0d7dde24129a11ed5278b105b178180`；最终 build 日志为 `aa92de614afa93c51cf5d96ca0b16d887e3dded67ec2403acbc4c213a9c2c21e`。Duo14 exe SHA256 为 `b63e345fda7236b54d12f53be0824a9b5e38bf6695619be199a17de517208d9f`，输入脚本为 `695632fee3d8fd97d64a2c27f57d044d52a6fd9ca50ba4f570e8ea68909756b0`，run JSON 为 `9f8ba47865e2d0289e0320eaf642df72d555f1d1311e712004be349f01ab71e3`。截图、运行参数和 stderr 的精确记录留在 `target/verification/duo-14-*`，不提交二进制输出。

后续只补充与真实改动范围相匹配的必要构建、启动、交互、画面对照及协议/存档验证证据；不为这个矩阵制造测试套件，也不以窄检查替代完整验收。

第五快照元数据 SHA256：`b489b719060fa5529e521d6e84e9690b673baa8f7411ce23e79802ee27e47f82`；正式build日志：`fbd00af4bb9e5a143607ee92a2a6a0f6fe915f051448a6d8fe159c5f923da319`。Battle18 exe SHA256：`f8f0d77a0b51b6eee2fb7c553d2a8b535db485be9941e1ccf52e0108da25160f`；run JSON：`9b1c80f289482c6ea57ce453261ecb911c239cc3825a5e386244056460543c38`；stderr：`5fb9cd59d0aeaf0db91e789e30d7da019610d625bdba7bcaac2e19a2e34676a7`。失败Battle17的run JSON SHA256为 `50c46ff028f4da05e7cf3d75abfaed06d224d61742e6cc481fb9952e41def7e0`，证据保留。完整命令、输入脚本及截图哈希在对应run JSON，不提交构建输出。
