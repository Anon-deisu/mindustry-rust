# 原版完整功能验收矩阵

本矩阵面向 `upstream-lock.json` 固定版本的完整 Mindustry，不把已经写出的模块重新定义为最终范围。证据来自当前源码、模块实施记录和实际构建/运行结果；文件映射数量不是游戏功能完成率。

**前端目标是还原原版，而不是重新设计界面。** 原版的界面结构、布局、控件、字体、图标、语言、输入方式、状态切换与游戏行为均在范围内。打开窗口、绘制菜单或加载一张地图，不能证明全部 UI 或游戏已经正常。

## 证据口径

- **源码部分实现**：存在对应 Rust 代码，但行为完整性、跨模块连接或运行结果仍未验收。
- **无完整实现证据**：当前工作区没有足以证明原版该功能完整实现的代码/接线；不以名称或接口声明替代实现。
- **待运行验收**：必须检查真实运行行为，不能凭 `cargo check` 或文件存在批准。
- 单文件 `ported` 记录只覆盖该文件的已审行为，不自动传递到功能行或相邻模块。
- Rust 来源关联不等于文件被 Cargo 编译；未接入 `mod` 树的新文件也只记为 `partial`，工作区编译成功不涵盖这些未接线文件。

下表是 2026-12-02 的首轮实现快照；当前没有任何一行据此声明完整功能验收通过。构建与运行的后续证据单独记录在文末，不用打勾或百分比掩盖缺项。

## 平台、内容与模拟

| 原版要求 | 当前代码与证据范围 | 仍需完成 / 证明的行为 | 完整功能验收状态 |
| --- | --- | --- | --- |
| 桌面入口、生命周期、窗口与主循环 | `crates/desktop/src/{main,desktop_launcher,renderer}.rs` 已接 winit / OpenGL、核心状态与 UI；资源根参数为 `--assets`；已纳入首次工作区 check / build | 完整 ClientLauncher 初始化顺序、窗口/分辨率/全屏/重启与资源生命周期；原版所有入口路径 | 源码部分实现；check / build 通过，真实启动待验收 |
| 专用服务器与无头运行 | 固定上游 `server/` 文件全部保留在来源清单；当前 Cargo workspace 只有核心库与 desktop | 独立服务器入口、命令、配置、地图轮换、管理、保存、联机和无渲染主循环 | 无完整实现证据；未运行 |
| Android 与 iOS | 固定上游 `android/`、`ios/` 文件未从总范围排除 | 原生入口、触屏/手势、移动 UI、安全区域、文件/分享/权限、暂停恢复、平台发布包 | 无完整实现证据；未运行 |
| 所有内容类型、ID、顺序与注册 | `ctype/`、`core/content_loader.rs`、`content/{registry,items,liquids,status_effects,blocks,planets}.rs`；Blocks 保留官方 ID 顺序并挂部分运行时类型 | 单位/武器/子弹/天气/效果/科技等所有内容初始化；未翻译的 Blocks initializer；加载顺序、交叉引用和完整数值一致性 | 源码部分实现；不能以 ID 齐全等同内容行为齐全 |
| 游戏模式、队伍、规则、状态与事件 | `game/{rules,gamemode,teams,game_state,campaign_rules,...}.rs` 与 `core/logic.rs` | 所有规则生效路径、事件时序、暂停/失败/胜利、队伍数据和客户端/服务端状态一致性 | 源码部分实现；待真实状态转换验收 |
| 世界、地形、放置、建造、拆除与重建 | `core/world.rs`、`world/{block,building,tile,tiles,edges}.rs`、`input/` | 完整 Tile/Building 生命周期、邻接与事件、建造计划/队列、资源扣除、范围/队伍约束、拆除返还及多方块交互 | 源码部分实现；待游戏内完整流程验收 |
| 物品、液体、物流与存储 | `world/modules/`、`world/blocks/{distribution,liquid,storage}/`、`type_/{item,liquid,...}.rs` | 所有方块变种、方向/桥接/优先级、吞吐与容量边界、配置、过滤、环境/队伍交互和显示 | 源码部分实现；未证明完整物流链 |
| 电力、热量、消耗与生产 | `world/blocks/{power,heat,production}/`、`world/consumers/` | 电网合并/拆分、供需与电池、热传导、全部配方/效率/环境/液体/物品条件，以及 UI 与资源模块接线 | 源码部分实现；未证明完整生产链 |
| Payload、单位工厂、重构与运输 | 部分类型/序列存在于 `type_/payload_*`；Blocks 注册保留相关官方内容 | 完整 payload 方块与载荷生命周期、旋转/传输、装卸、单位生产/升级/释放、菜单配置和保存 | 无完整实现证据；未运行 |
| 单位、组件、移动、状态与碰撞 | `entities/comp/`、`entities/entity_group.rs`、`entity_collisions.rs`、`unit_world.rs`、`type_/unit_type.rs`、`asyncs/`；`ai/unit_command.rs`、`unit_stance.rs`、`item_unit_stance.rs` 已注册原版命令/姿态与物品姿态 | 全部原版单位内容、生成组件组合、飞行/地面/海军/多足等控制、命令/编队/载荷、实体同步与具体物理适配；未实装控制器的工厂身份不是运行行为 | 源码部分实现；未证明完整单位行为 |
| AI、寻路、波次与刷怪 | `ai/{astar,pathfinder,control_pathfinder,wave_spawner,...}.rs`、`game/{waves,spawn_group}.rs` | 全部 AI 控制器、寻路与地形/队伍规则、控制命令、波次组合、出生点、攻击模式和单位生命周期整合 | 源码部分实现；待真实波次运行验收 |
| 防御、武器、子弹、伤害与效果 | `world/blocks/defense/`、`entities/{bullet,pattern,damage,combat_world}/`、`content/fx.rs` | 全部炮塔/武器/子弹类型和官方参数、命中/穿透/溅射/状态、目标获取、弹药/供电/冷却、动画与反馈 | 源码部分实现；未证明完整战斗闭环 |

## 战役、地图、数据、网络与扩展

| 原版要求 | 当前代码与证据范围 | 仍需完成 / 证明的行为 | 完整功能验收状态 |
| --- | --- | --- | --- |
| Serpulo 与 Erekir 战役 | `content/planets.rs`、`type_/sector.rs`、`game/{campaign_rules,campaign_stats,objectives}.rs` | 两星球全部扇区/预设、解锁/发射/入侵/离线生产/扇区保存、教程、胜负与跨扇区资源 | 源码部分实现；无完整战役运行证据 |
| 星球、科技树与研究 | 星球参数与部分树布局见 `graphics/g3d/planet_params.rs`、`ui/layout/` | 全部科技内容、研究消耗/前置/解锁、星球交互与 3D 渲染、研究/发射界面和战役状态接线 | 源码部分实现；未运行完整研究流程 |
| 地图与程序生成 | `maps/map.rs`、`maps/filters/`、`io/map_io.rs` | 全部原版生成器/行星生成、过滤器顺序与 RNG 语义、元数据、敌人出生、地图规则和真实 World 接线 | 源码部分实现；过滤器实现不代表全部行星生成器已移植 |
| 地图编辑器 | `editor/{map_editor,draw_operation,editor_tile,operation_stack,...}.rs` | 完整编辑工具、历史/撤销重做、选区/变换、规则/目标/波次/生成器编辑界面，以及导入导出 | 源码部分实现；完整编辑器 UI 待实现/验收 |
| 原理图与蓝图工作流 | 上游相关文件保留于 `port-manifest.json` | 格式编解码、配置保存、复制/粘贴/旋转、标签/预览/存储/导入导出和建造接线 | 无完整实现证据；未运行 |
| 存档、地图与原版兼容 | `io/{data,type_io,save_file_reader,save_io,save_version,map_io,json_io}.rs` 有 Java endian / MUTF-8、类型标签、保存区域与地图读取实现 | 每个版本/区域/实体/建筑自定义数据、读写往返与原版互操作、完整游戏继续运行，不能只解析头部或地图 | 源码部分实现；完整存档兼容尚未证明 |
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
| 原版主菜单、对话框、HUD 与游戏内 UI | `ui/fragments/menu_fragment.rs`、`ui/dialogs/{about,custom_game,map_list,map_play,settings_menu}_dialog.rs`，以及基础控件 | 全部原版对话框与 fragment、HUD/建造/配置/内容信息/逻辑/编辑器/研究/网络/模组界面；原版布局、状态和交互逐项还原，不以重设计替代 | 源码部分实现；未完成全 UI 对照与交互验收 |
| 字体、图标、语言与文本 | `ui/{fonts,bundle,styles,...}.rs`、`desktop/src/font.rs`；原版 WOFF/TTF、语言包与 sprites 已暂存 | 字体渲染/字形范围、私用区图标、markup/换行/缩放、全部本地化、输入法/复制粘贴与文字编辑 | 源码部分实现；资源齐备不代表显示与输入正确 |
| 键鼠、触屏、控制器与快捷键 | `input/{binding,place_mode}.rs` 与 desktop 事件路径；官方 InputHandler 源码已取得 | 原版输入优先级、焦点/捕获、快捷键重绑、建造/选择/命令、手势/多点触控、控制器与平台差异 | 源码部分实现；完整输入行为未验收 |
| 设置、配置与持久化 | `ui/dialogs/settings_menu_dialog.rs` 与 `arc/settings.rs` 有参数、分类、滑块/复选框、部分文本输入、原生 settings.bin、UBJSON 数据容器、错误回调/异步备份及 ZIP 数据导入导出方法 | 全部设置实际生效、文件选择器/战役数据重置 UI、完整文本光标、Java 反射/类型注册和自定义控件构建语义 | 源码部分实现；只保存值不等于设置已生效 |
| 音乐、环境声、音效与音量控制 | `audio/` 全部上游类已有状态层移植；官方音频资源已暂存，`desktop/src/audio_backend.rs` 原生 rodio / CPAL 后端已接主循环和 UI 按钮声音 | 真实设备输出验收、生命周期/并发/混音/过滤器、循环/距离/衰减/环境声、音乐切换、静音与设置；全部游戏事件到声音的装配、原 SoLoud 精确 voice stealing 规则 | 源码部分实现；实际播放与游戏内音频待验收 |

## 独立验收证据记录

| 证据 | 已确认的范围 | 不能据此推出的结论 |
| --- | --- | --- |
| `docs/upstream-lock.json` 与 `docs/port-manifest.json` | 固定官方版本的全部 4,265 文件已获取且逐 Git blob 核对一致；清单保留全路径和 SHA256 | 不证明 Rust 已移植相应行为 |
| `docs/arc-manifest.json` | 固定 Arc 完整树与已取得依赖源码的对应关系 | 不证明 Arc 全部依赖或后端已移植 |
| `target/assets/upstream-assets.json` | 完整 `all` 配置暂存 2,874 个逐 blob 核对的官方运行资源，包含 macOS `icon.icns`，无省略项 | 不证明图像正确绘制、声音播放或平台发行包正确 |
| `docs/port-reviews.json` 与 `docs/REVIEWS.md` | 主线程仅批准 `Layer.java`、`Lod.java` 两个文件，绑定当前官方/实现/模块链哈希、源码审批及 check10 最终快照证据 | 不外推到整个渲染器、UI、游戏或相邻源码文件 |
| 工作区 check | `cargo check --workspace --offline --locked`，最新 `target/verification/workspace-check-10.log`，`exit_code=0`；首次 check09 也已通过 | 只涵盖当前 Cargo 模块树，未接线 Rust 文件不在编译范围；不等同于链接成功或运行正常 |
| 工作区可执行构建 | `cargo build --workspace --offline --locked`，最新 `target/verification/workspace-build-02.log`，`exit_code=0`；已生成原生 `target/debug/mindustry-desktop.exe`；首次 build01 也已通过，源码快照由 `REPOSITORY.md` 记录 | 链接成功不替代实际启动、交互和画面验收，也不是功能完成 |
| 桌面运行与画面 | Windows 官方资源已交付 desktop 代理；本快照尚未收到启动/截图/交互结果 | 不以入口代码或资源目录存在宣称游戏/UI正常 |

后续只补充与真实改动范围相匹配的必要构建、启动、交互、画面对照及协议/存档验证证据；不为这个矩阵制造测试套件，也不以窄检查替代完整验收。
