# 当前文件所有权与交接

核对时间：2026-12-02 23:27（Asia/Shanghai）。本表来自本轮各 owner 的直接确认及主线程分工；它记录写入边界，不表示对应功能完成。路径省略前缀时，Rust 路径位于 `crates/mindustry/src/`。

## 协作约定

**第四阶段临时 Git 交接（2026-12-03）：** 主线程明确将本次 `snapshot04a-src` 的 Git 审计、独立索引组装、单父提交与非强制远端同步唯一授权给 `/root/inventory`；`repository` 本轮已完成，其他代理不操作 Git。该授权仅限本次已验快照和对应文档，不包含工作树后续业务源码。发布完成后 Git 常规职责归还 `/root/repository`，下一次发布重新协调授权。

- `/root` 负责分工、验收和同步授权，不与实现代理同时修改业务文件。
- 一个文件只有一个常规 owner。表中明确的限域授权只覆盖指定字段/方法；修改前和文件 owner 对齐，完成后归还。
- 模块声明由对应 `mod.rs` owner 添加；provider 交付后发接口和路径，不替他写共享入口，不添加空实现来消除编译错误。
- `/root/architecture` 唯一协调 Cargo 依赖、锁文件和全工作区 check/build。其他代理不另开 Cargo；`rustfmt` 只格式化自己拥有的文件，不递归格式化别人的模块。
- `/root/repository` 唯一操作根仓库 Git、暂存、提交和远端同步。每批先冻结源码、取得真实构建结果、核对源码与暂存 blob 的 SHA256，再保存独立提交；网络同步可在固定提交后和下一批开发并行。
- `reference/` 是锁定的官方源，不能将残仓旧实现作为参考。下载和清单统一由 inventory 管理。
- 新授权必须先通知旧 owner 和模块入口 owner，再更新本表；本表与刚确认的交接消息冲突时，先核实，不让两个代理同时编辑。

## 当前常规 owner

| Owner | 唯一范围 | 明确例外 / 入口 |
| --- | --- | --- |
| `architecture` | 根 `Cargo.toml`、`Cargo.lock`；`crates/{mindustry,desktop}/Cargo.toml`；`lib.rs`；`docs/architecture.md`；`input/{input_handler,desktop_input,placement,mod}.rs`；`entities/units/build_plan.rs`；`entities/comp/player_comp.rs`；`world/build.rs` | `world/mod.rs` 仅获准添加 `pub mod build`，其余仍 world。实体模块声明交 entities。 |
| `desktop` | `crates/desktop/src/{main,renderer,font,camera,desktop_launcher}.rs`；`core/{world,content_loader,version,perf_counter,file_tree,mod}.rs` | `core/logic.rs` 已交 foundation；`desktop/src/audio_backend.rs` 归 platform_services；`desktop/src/fog_gpu.rs` 归 graphics。真实 input 链已交 architecture。 |
| `foundation` | `arc/**`；`core/logic.rs`；`entities/comp/weather_comp.rs`；`entities/weather_world.rs` | `arc/settings.rs` 归 repository。`arc/util/strings.rs`、`arc/graphics/colors.rs` 原由 maps_editor 实施，见下方交接。实体导出交 entities。 |
| `ai` | `content/blocks.rs`；`tools/generate_blocks.py`；`docs/blocks-port-open.json`；`ai/{astar,pathfind_queue,pathfinder,wave_spawner,unit_wave_spawn_host,world_adapter,mod}.rs` | AI 控制器、command 路径、命令定义分别已交 upstream、其子代理和 inventory。Blocks 生成器已从 `reference/` 迁入可提交 `tools/`。 |
| `upstream` | `ai/types/**`；`entities/units/{ai_controller,unit_controller}.rs` | `ai/types/command_ai.rs` 归其 `command_ai` 子代理；`ai/types/logic_ai.rs` 归 logic。`ai/types/mod.rs` 由 upstream 接导出；`ai/mod.rs` 仍 ai。旧 Blocks 工作和官方源获取已移交。 |
| `upstream/command_ai` | `ai/types/command_ai.rs`；`ai/control_pathfinder.rs`；`ai/unit_group.rs`；`world/blocks/payloads/{payload,unit_payload,build_payload}.rs`；`entities/comp/payload_comp.rs` | payload carrier pickup/drop 与运行状态保存刚由 world 正式移交并接受。Arc Intersector 的 `intersect_segment_rectangle_fast` 追加授权已完成并归还 foundation。 |
| `io_net` | `io/**`；`net/**`；`content/unit_types.rs` | `content/mod.rs` 交 types_content。Item/Liquid/Building 映射读取及 Fx 临时授权均已归还；Rules JSON 的天气字段修改须与 game 对齐。 |
| `inventory` | `tools/port_inventory.py`；`docs/{PORTING,PORT_STATUS,ASSETS,BOOTSTRAP,FEATURE_MATRIX,REVIEWS}.md`；`docs/{port-manifest,arc-manifest,upstream-lock,port-reviews}.json`；README、NOTICE、LICENSE、`docs/licenses/**`；`entities/puddles.rs`；`entities/comp/puddle_comp.rs`；`ai/{unit_command,unit_stance,item_unit_stance}.rs` | 官方源按需获取、资源 staging 与固定 blob 核对归 inventory。`docs/{REPOSITORY,OWNERSHIP}.md` 归 repository；`docs/architecture.md` 归 architecture；Blocks 缺口 JSON 归 ai。实体/AI 模块声明交各入口 owner。 |
| `world` | world 根 Block/Building/Tile/Tiles/Edges 及 `world/meta/**`；`entities/comp/{unit,status,vel,legs,builder}_comp.rs`；`entities/{unit_world,unit_abilities,unit_combat_access}.rs`；world 模块入口 | Payload 三模型已交 upstream/command_ai，其余 payload block 族与 mod 已交 production。`world/build.rs` 归 architecture；`world/world_params.rs` 新唯一授权 types_content。`world/draw/**` 已交 production/drawers；消费者和 ItemModule 归物流；Building/Block 限域消费方法见下。`core/world.rs` 从来属于 desktop，不属于此 owner。 |
| `blocks_production` | `world/blocks/{production,environment,heat}/**`；`world/blocks/construct_block.rs`；`world/blocks/payloads/` 的全部 block 子类/runtime/mod | `world/draw/**` 唯一委派其 drawers 子代理；payload 的三模型 `payload/unit_payload/build_payload.rs` 和 PayloadComp 属 upstream/command_ai，不在此授权内。`world/blocks/mod.rs` 声明交 defense。 |
| `blocks_production/drawers` | `world/draw/**`；`entities/part/**` | 获 production、world、entities 明确授权。DrawPart 数据接入仍由相应类型 owner 承接，不写 UnitType/Weapon 或 renderer。 |
| `blocks_logistics` | `world/blocks/{distribution,liquid,power,storage}/**`；`world/{directional_item_buffer,item_buffer}.rs`；`world/consumers/**`；`world/modules/item_module.rs` | Building 与 Block 只拥有下面列出的消费/更新组方法。ItemModule 的 `read_mapped` 临时 IO 修改已经归还。其他 modules（包括 LiquidModule）仍 world。 |
| `blocks_defense` | `world/blocks/defense/**`；`world/blocks/{attributes,tile_bitmask,mod}.rs`；`type_/weapon.rs`；`entities/units/weapon_mount.rs` | `world/blocks/logic/**` 已交 logic，payload 模型已交 world；Construct 归 production。 |
| `entities` | `entities/**` 的其余基础实体、Bullet、Damage、碰撞、射击 pattern/bullet 子类与注册；`content/bullets.rs`；实体根/comp/units 模块导出 | 具体例外列于下一节。目录内专属子模块由该子模块 owner 管理。 |
| `types_content` | `ctype/**`；`type_/**`；`content/**`；`entities/abilities/**`；新 `graphics/g3d/planet_grid.rs`、`maps/generators/file_map_generator.rs`、`world/world_params.rs` | 例外：Weapon→defense，三 Weapon 子类→repository，UnitTypes→io_net，Blocks→ai，Fx→graphics，Bullets→entities。对应 type_/content 根导出仍由 types_content 添加。FileMapGenerator 获主线程授权可创建 generators/mod 并只在 maps/mod 添加该声明；g3d/mod 仍 graphics。 |
| `graphics` | `graphics/**`；`entities/effect.rs`、`entities/effect/**`；`content/fx.rs`；`crates/desktop/src/{fog_gpu,light_gpu,construct_gpu,effects}.rs` | `graphics/{unit_icons,block_icons}.rs` 归 repository；后者为第三快照之后新增缺图修复，不能计入该快照。纯拓扑 `graphics/g3d/planet_grid.rs` 已唯一授权 types_content，g3d/mod 仍 graphics。effects 桥先作为 provider 交付，是否导出/消费看当前 desktop 接线，不用文件存在推断运行完成。GPU main/renderer 集成由 desktop。Fx 的 IO 临时修改已归还。 |
| `logic` | `logic/**`；`world/blocks/logic/**`；`ai/types/logic_ai.rs` | 不写 AI 父入口或 Controller 文件；LogicAI 导出交 upstream。处理器更新与 UnitWorld 的签名变更需要 foundation/desktop/architecture 同批接入。 |
| `ui` | `ui/**`，包括 `ui/mod.rs`、`ui/dialogs/mod.rs`、PlacementFragment、ContentInfoDialog | `ui/dialogs/settings_menu_dialog.rs` 归 repository；desktop 实现 TextMetrics，graphics 拥有 DrawList schema。UiAction/UiInput 联动先协调，不加空 stub。 |
| `platform_services` | `asyncs/**`、`audio/**`、`modding/**`、`service/**`；`crates/desktop/src/audio_backend.rs`；`entities/fires.rs`；`entities/comp/fire_comp.rs`；`entities/bullet/{fire_bullet_type,space_liquid_bullet_type}.rs` | 不写 desktop main/renderer；实体模块/战斗注册归 entities；World.fires 与 Logic 调度分别归 desktop、foundation。 |
| `repository` | 根仓库 Git/远端同步；`.gitignore`；`tools/sync_repository.py`；`docs/{REPOSITORY,OWNERSHIP}.md`；`arc/settings.rs`；`ui/dialogs/settings_menu_dialog.rs`；`graphics/{unit_icons,block_icons}.rs`；`type_/weapons/{repair_beam_weapon,point_defense_weapon,mine_weapon,build_weapon,mod}.rs` | types_content/defense 已确认专用 Weapon 子类交接；第四 BuildWeapon 已接 world 公共 BuilderComp 绘制 provider，基类由 defense 接，不复制其语义。`weapon.rs` 的基类/behavior enum 仍 defense。Arc/UI/graphics/type_ 顶层导出仍由入口 owner 添加。block_icons 当前为后续 batch 专属任务。 |

`game` 保留 `game/**` 唯一所有权，GameState 的实际文件为 `game/game_state.rs`，由 core re-export；`maps_editor` 保留 `maps/**`、`editor/**`。不因代理暂时完成回合而重分配目录。game 已再次确认：主线程局部授权 io_net 修改 `game/rules_json.rs` 天气条目的两个函数已完成并归还；下一批战役 provider 尚未导出，不是当前完成项。

## 共享文件的限域交接

- `world/building.rs`：常规 owner 为 world；`consume`、`update_consumption`、`update_group` 及 sleep/no_sleep hooks 由物流维护。IO 的 mapped-read 修改已完成归还，后续先问 world。
- `world/block.rs`：常规 owner 为 world；物流只维护 `init_consumers` 的真实内容 slice 和 `set_stats` 的 consumer context。
- `world/modules/item_module.rs`：world 最终确认常规 owner 为物流。SharedInventory 的 `Rc` 实现已交付；IO 的 `read_mapped` 临时授权已释放，不再是第三个写入者。
- `world/modules/liquid_module.rs`：IO 临时 mapped-read 完成后回到 world。
- `core/world.rs`：desktop 唯一 owner；foundation 的 building_group 增删与 `set_building_updates_enabled` 限域修改已完成释放。新的 construction 字段由 architecture/production 提需求，desktop 接入。
- `arc/math/geom/intersector.rs`：command_ai 的局部追加已完成，回归 foundation。
- `arc/util/strings.rs`、`arc/graphics/colors.rs`：maps_editor 原实施记录保留；当前 foundation 确认维护 Arc 接口。涉及改动时由 foundation 协调，不激活两个并行写入者。
- `content/blocks.rs`：types_content 的旧记录还指向 upstream；本轮 upstream 与 ai 双方已确认正式交给 ai，按最新交接执行。
- `world/blocks/payloads/`：主线程扩展为 production 独占全部 block 子类/runtime/mod，world 已确认交出所有该目录实现；三 Payload 模型仍 upstream/command_ai。
- `entities/units/weapon_mount.rs`：常规 owner 为 defense；repository 的 `WeaponTargetId::Bullet`、`WeaponMount.heal` 和 BeamEffect/BlockEffect 数据事件限域追加已完成归还。PointDefense 的真实弹体删除 provider 已由 entities 实现，调用 `Bullet.remove` 保留 despawn/removed/frag，不直接删 map 代替生命周期。

## 重要公开 API 与待接边界

| 提供者 → 消费者 | 现有接口 / 待接内容 |
| --- | --- |
| repository → desktop/UI | `SettingsMenuDialog.settings: arc::settings::Settings` 是同一真实持久化实例；`loaded()` 返回 `SettingsChange`。`UiAction::SettingsChanged` 的 `None` 表示移除覆盖值，desktop 应用窗口/音量参数并 `autosave()`；LanguageDialog 已由 UI 写同一 store。GameData 的 archive 方法存在，完整文件选择/确认和 campaign reset UI 尚待接。 |
| repository → desktop/graphics | `unit_icons::generate(unit, read, has)` 返回命名 RGBA，自动遍历已落盘的 UnitType/Weapon.parts；输出含 `unit-{name}-full` / `unit-{name}-ui`。`generate_with_parts` 也可接明确的 `IconParts`；`create_icons` 是不同的 runtime outline 规则。desktop 必须在整批生成前固定原始图像快照，再批量 `Renderer::register_rgba`，避免共享武器重复描边。wreck 噪声仍未完成。 |
| io_net → desktop/UnitWorld | `UnitTypes::register_names`、`UnitTypes::load(&Registry,&mut CombatWorld)`；返回稀疏 ID 的 `all: Vec<UnitType>`，由 UnitWorld 唯一 `defs` store 接收，不能另建重复单位库；`load` 唯一执行 `init_gameplay`。`load_effects` 注册匿名特效。 |
| ai → desktop | `Blocks::load(registry,items,liquids)`；`Blocks::load_turrets(world,combat)` 是 deferred 阶段，须在 UnitTypes 后接同一个 canonical CombatWorld，不使用独立战斗库。后者本轮仍在实施。 |
| upstream → foundation/world | `update_unit_ai(world, UnitWorld, state, WorldPathfinder, CombatWorld, FogControl, delta)`；`AIController::update_weapons_with` + `AITargeting` 策略；`UnitControllerKind::{from_factory,assign_kind,projectile_shooter}`。具体参数以 provider 当前源码为准。 |
| world → combat/AI/logic | UnitWorld 的 `units` / `defs` BTreeMap 与 `status` Vec 是唯一 store；`UnitCombatAccess` 通过拆分借用访问同一 map。不能复制一套单位执行伤害或逻辑控制。 |
| foundation → 各 runtime | Logic/Groups.build 按单楼更新，生产、防御、物流、处理器由各 runtime owner 提供 `update_one`，foundation 只接调度；避免移出 canonical map 导致递归发弹/消费找不到状态。 |
| platform_services → foundation/desktop | `Fires::update_one(world,units,combat,id,FireContext)` 立即创建真实 fireball；CPAL/NativeAudio 已有设备链，游戏声音事件仍需 desktop 消费，不能只改音量字段当成声音实现完成。 |
| graphics → desktop | FogGpu 实际 GL 调用、LightRenderer 帧提取、Display 增量 FBO 等由 desktop 接 main/renderer；graphics 不越界改它们。UnitRenderer 的 DrawPart dispatch 等 types_content 落真实字段后接。 |
| architecture → UI/world | InputHandler / DesktopInput / Placement、Player、BuildPlan、world::Build 属同一真实建造输入链；UI 借用 PlacementContext 和 `InputHandler.block`，不自行创建平行输入状态。 |
| types_content → simulation | ContentRegistry 的 `register/id/name/count`；Items/Liquids/StatusEffects/Weathers 的 typed `all`；UnitType scalar 与真实 weapon/bullet 初始化。abilities 由 world 的 unit provider 消费，不在定义加载阶段伪执行。 |

## 阶段快照

### 第四快照之后的 UBJSON 限域交接

`repository` 完成回合期间，root 授权 `game` 只在 `arc/settings.rs` 公开既有 UBJSON codec 的 wrapper，供 `io/ubjson.rs` 复用；不得复制 codec 或修改 Settings 的 getJson/default/backup 行为。已完成 `encode_ubjson_value`、`decode_ubjson_value`、`decode_ubjson_value_prefix`、`encode_ubjson` 四个 wrapper，没有改解析算法；维护归还 `repository`。新 `io/ubjson.rs` 由 `io_net` 授权 `game` 创建，模块入口仍由 `io_net` 导出。

首次 Rust 进度已固定并非强制同步：`16051693ac722bc13ddb347aee82d1edf42668e7`，树 `c06f2176016dd20ab3e037bf87c31cb2ed1004a6`，526 个文件；构建对应 check10/build02，仍是 partial。后续 hidden redraw 修复、单位图标及本表属于下一批，必须在下一次收口后单独提交，不能倒写为首次快照已经包含。

第二阶段已同步 `c269082a8fd5cb15322fdd9f8044cda92ace8833`，树 `5d3068d103f35670f0946ac059c288e152ff40ce`，602 文件；build06 对应 579 个源码与 Cargo 文件快照。快照包含未导出 Rust 文件，不意味着所有 579 文件均被 Cargo 编译；后续工作树内容通过显式 source snapshot 排除，未回滚或删除。专用 Weapon 子类属于其后新批。
