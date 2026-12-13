# 当前文件所有权与交接

> Historical document retained from snapshot05a. Its feature, ownership and approval statements describe that published snapshot, not diagnostic43. Current checkpoint limits and changed module-chain review status are documented in WIP43.md.

核对时间：2026-12-03 02:15（Asia/Shanghai）。本表来自各 owner 的直接确认及主线程分工；下方“51 并发恢复后的明确变更”覆盖此前批次的目录归属。它记录写入边界，不表示对应功能完成。路径省略前缀时，Rust 路径位于 `crates/mindustry/src/`。

## 协作约定

**第四阶段临时 Git 交接已结束（2026-12-03）：** `inventory` 已完成 `snapshot04a-src` 的独立索引审计、单父提交与非强制发布，远端 `f2917e2ef375d6f0f6d20b49da6020c1cfb3d274`，711 文件；主线程已独立核验。`inventory` 已确认归还 Git，现常规唯一 owner 为 `/root/repository`。下一次发布仍须主线程明确授权，不把 snapshot05 构建通过或 battle17 的局部命中当成发布授权。

- `/root` 负责分工、验收和同步授权，不与实现代理同时修改业务文件。
- 一个文件只有一个常规 owner。表中明确的限域授权只覆盖指定字段/方法；修改前和文件 owner 对齐，完成后归还。
- 模块声明由对应 `mod.rs` owner 添加；provider 交付后发接口和路径，不替他写共享入口，不添加空实现来消除编译错误。
- `/root/architecture` 唯一协调 Cargo 依赖、锁文件和全工作区 check/build。其他代理不另开 Cargo；`rustfmt` 只格式化自己拥有的文件，不递归格式化别人的模块。
- `/root/repository` 唯一操作根仓库 Git、暂存、提交和远端同步。每批先冻结源码、取得真实构建结果、核对源码与暂存 blob 的 SHA256，再保存独立提交；网络同步可在固定提交后和下一批开发并行。
- `reference/` 是锁定的官方源，不能将残仓旧实现作为参考。下载和清单统一由 inventory 管理。
- 新授权必须先通知旧 owner 和模块入口 owner，再更新本表；本表与刚确认的交接消息冲突时，先核实，不让两个代理同时编辑。

## 51 并发恢复后的明确变更

仅登记已发出的任务与 owner 直接确认；新增 leaf 不因为计划有 30 项就预占未确认文件。每项新 provider 的父模块入口仍交原 owner 接入。

| Owner | 本轮确认的唯一文件 | 限域 / 交接状态 |
| --- | --- | --- |
| `repository` | Git 发布、`docs/OWNERSHIP.md`、`arc/settings.rs`、现有 SettingsMenuDialog 与专用 Weapon 子类 | 等主线程明确授权后，从不可变 source bytes 组装独立索引并逐 blob 核哈希；不 `git add` 全树。Settings/getJson/备份保持官方语义。UI 新 KeyEnter 在 SettingsMenuDialog 中显式不处理，原代码仅监听 Escape/Back。 |
| `graphics` | `graphics/unit_icons.rs`、`graphics/block_icons.rs` | root 已确认两文件正式交给 graphics，repository 不再修改。此前表格中的图标归属已由本次交接替换。 |
| `java_decimal` | `arc/util/floating_decimal.rs`、`arc/util/fd_big_integer.rs` | 从固定 OpenJDK17 源移植；公开 `double_to_java_string(f64)` / `float_to_java_string(f32)`，不改 mod/消费者、不跑测试或 Cargo。inventory 的旧 FDBigInteger 授权已由 foundation 撤回；formatter 消费接线归 foundation。 |
| `cracks_decals` | `graphics/crack_generator.rs`、`entities/comp/decal_comp.rs`、`entities/decals.rs` | 三 leaf 已交付；desktop 另明确授权 `core/world.rs` 仅添加 `pub decals` 与构造 Default 两处，已完成，不获得整个 World 文件所有权。comp/entities 模块和 entity_pool 枚举交 entities，核心生命周期消费交 foundation，Effect 封装交 graphics，GPU/draw 交 desktop。 |
| `net_transport` | `net/**`、新增 `core/net_client.rs`、`core/net_server.rs` | io_net 已正式确认整域交出；root 新批准例外 `net/administration.rs` 由 server_platforms 实现。net/mod 仍 net_transport，Cargo 与 core 父模块不归该 leaf。 |
| `unit_content` | `content/unit_types.rs`、`content/unit_types_naval.rs`、必要 `content/unit_types/*` 数据 helper | 新 owner 已直接确认；接 io_net 当前真实定义及尚未导出的 naval provider，后续初始化接线由该 owner 承接。content/mod 仍 types_content。io_net 此后保留 io/**，不再写 UnitTypes。 |
| `server_platforms` | 新增 `crates/server/src/**`、`crates/android/src/**`、`crates/ios/src/**`、`net/administration.rs` | root 已批准 Administration 管理持久化/过滤配置供 server 与 NetServer 共用；net/mod 仍 net_transport。各 crate manifests 由 architecture；移动 JNI/ObjC 缺口显式未完成，不能映射到 desktop 代替平台入口。 |
| `audio_assets` | `crates/desktop/src/audio_backend.rs`、`crates/desktop/src/asset_runtime.rs`、`audio/**` 按需 | desktop 另授权 renderer.rs 窄区 `PatchRegionSnapshot` / `replace_patch_region` / `restore_patch_region` 及必要私有资源字段/helpers；不碰 draw/project/prepare 主流程。 |
| `campaign_context` | `content/runtime_context.rs`、`crates/desktop/src/campaign_context.rs` | root 已批准真实 canonical 科技树上下文/初始化以及 SaveRuntimeHooks/MetaWriteHooks；content/mod 仍 types_content。 |
| `unit_factories` | `world/blocks/units/{unit_block,unit_factory,reconstructor,reconstructor_update,runtime}.rs`；新增 `units/{mod,unit_assembler,assembler_update,unit_assembler_module,content}.rs` | 从 blocks_logistics 明确接管该批文件；不改 CargoLoader / UnloadPoint。blocks/mod 仍原入口 owner。 |
| `planet_generators` | `maps/planet/{serpulo_planet_generator,erekir_planet_generator,tantros_planet_generator,asteroid_generator}.rs` | 四文件唯一实施，闭合原静态 air 设块与 network_client 接线；父模块由原 owner 维护。 |
| `editor_ui` | `editor/**`、`maps/filters/**`（排除 logic_filter.rs）；新 `ui/dialogs/{map_editor_dialog,map_generate_dialog}.rs` | 已交付 editor_tool/filter_option 与两个新对话框；UI 父模块仍 ui。不凭 editor 目录授权改排除的 LogicFilter。 |
| `ui`（本轮基座） | `ui/fragments/loading_fragment.rs` 与 Ui.loading 导出，原共享 UI/Input 枚举入口 | KeyEnter 分发由 ui 统一添加；SettingsMenuDialog 无监听分支由 repository 接。LoadingFragment/LoadSave 延迟调度已实施，未据此宣称整体 UI 或实际截图验收完成。 |
| `fx_content` | `content/fx.rs`、`content/fx/**`，新增 `combat.rs` / `block.rs` | 已从 graphics 接管 FX 定义族；通过 canonical Block/EffectData 消费，不复制 Block；图形系统本体与 desktop effects 桥仍各原 owner。 |
| `services_async` | `asyncs/physics_process.rs`、`asyncs/unit_physics.rs` 的本轮实际改动 | 已明确实际 UnitRef/worker 身份接线；service 继续实施时再登记确切文件，不从名称推断所有目录移交。 |
| `abilities` | 新 `entities/abilities/{energy_field_ability,suppression_field_ability,shield_arc_ability,move_lightning_ability,armor_plate_ability,unit_spawn_ability}.rs`；shared `ability.rs` / `mod.rs` | types_content 明确授权共享定义/导出；旧 repair_field/shield_regen_field/status_field 三文件仅 UnitRef API 适配，world 维护运行 adapter。 |
| `mod_scripting` | `modding/{mod_source,mods,mod_listing,content_parser}.rs`；计划 `scripts.rs`、`scripts_bootstrap.js`、`java_adapter.rs` | 计划文件未据此声明就绪；Java adapter 只映射明确的 Rust native interface，不声称 Rhino 字节码兼容。`data_bundle_loader.rs` 另归 audio_assets。 |
| `audio_assets`（追加） | `modding/data_bundle_loader.rs` | root 批准，platform_services 已确认交还；逐 asset try/log/continue 与 locale parent snapshot/restore 来自原源码，不增加另一路恢复。 |
| `cracks_decals`（第二内容 leaf） | `content/unit_types/conquer.rs` | root 新批准完整 Conquer 独立构造/parts/spawnBullets/effects，unit_content 保 mod/源顺序，与 tanks.rs 不重叠。 |
| `power_reactors` | `world/blocks/power/{nuclear_reactor,impact_reactor}.rs` | 物流 owner 确认新 leaf 独占；power shared mod/runtime/render、Logistics enums 仍 blocks_logistics。 |
| `logistics_remaining` | `world/blocks/campaign/launch_pad.rs` 与 campaign/mod；StackConveyor / MassDriver 新 leaf | 物流 owner 确认 LaunchPad 是 campaign 路径，不在 storage；distribution/power/storage/liquid shared runtime/state_io/render 仍 blocks_logistics 集成。 |
| `builder_cargo_ai` | `ai/types/{builder_ai,cargo_ai}.rs`；新 `world/blocks/units/{unit_cargo_loader,unit_cargo_unload_point,cargo_runtime}.rs` | leaf 已确认精确路径；Cargo 独立运行族，不塞入三工厂状态；World.cargo / BuildingRef / transfer / spatial 上下文接线尚未据此宣称完成。 |
| `collections` | `arc/structs/object_set.rs` | 此 leaf 已明确交付；foundation 维护 Arc 导出，architecture 集中编译，不据单文件推断整个集合库完成。 |
| `java_decimal`（追加 IO leaf） | `io/player_serialization.rs` | io_net 已正式确认；只负责 Player class12 revision0/1/2 与 sync，io/mod 仍 io_net，Player 模型仍 architecture，不重写 Unit169/44 布局。 |
| `bullet_specials` | `entities/bullet/{emp_bullet_type,sap_bullet_type,interceptor_bullet_type,multi_bullet_type,point_bullet_type,point_laser_bullet_type,mass_driver_bolt}.rs` | 七 leaf 已确认；shared BulletDefinition/runtime 由 entities 接，MassDriver 消费物流真实 payload provider。Damage helper 来源另有 Source 追溯，不据 helper 名称占有 Damage 整文件。 |
| `services_async`（服务追加） | `service/service_runtime.rs` 与 service/mod 导出 | StatState/AchievementBook 与原事件阈值 provider 已实施；ClientLoad/Timer/事件派发、其余监听和 Steam backend 仍未闭合，不能写成完整服务。 |
| `gpu_scene` | `world/blocks/units/render.rs` | root 从 unit_factories 接出唯一渲染 leaf；units/stats/mod/runtime 仍 unit_factories，BlockRenderer dispatch 仍 graphics。Assembler provider READY 后再接，不抢共享 payload 状态。 |
| `special_turrets` | `world/blocks/defense/turrets/{continuous_turret,continuous_liquid_turret,laser_turret,tractor_beam_turret,payload_ammo_turret}.rs` | 五独立叶；shared enum/mod/runtime 仍 blocks_defense，集成编译由 architecture。 |
| `ai` | `ai/rts_ai.rs`、`ai/base_builder_ai.rs`，原 Blocks/生成器/open/turret_drawers 范围保持 | root 重新确认 RTS 唯一归 ai，leaf 不据全 ai 目录误占此文件。官方 ID 数量不等于 initializer 全部完成。 |
| `cracks_decals`（追加内容 leaf） | `content/unit_types/erekir_air.rs` | root 追加 Obviate、Quell/其 missile、Disrupt/其 missile 五构造及匿名 effects；unit_content 保持入口、ID 顺序与既有构造，不重复改已有定义。 |
| `inventory` | 清单/来源文档与 Puddles/PuddleComp 原范围；`docs/SAVE_SCHEMA.md` | 第四阶段发布完毕，已归还 Git；未重生 snapshot05 清单。IntFloatMap 单文件限域实现已完成，Arc 导出仍 foundation；不再负责 FDBigInteger。 |
| `game` → `repository` | `arc/settings.rs` 的四个 UBJSON wrapper | game 已再次确认四 wrapper 完成并归还，没有修改原解析算法或 Settings methods。`io/ubjson.rs` 薄 adapter 是 IO owner 明确授权 game 创建，后续 IO 导出由 io_net。 |

当前证据边界：snapshot05 的 730 文件源码快照已构建；battle17 首次真实 Duo 命中使敌人 HP 从 150 降至 141，随后因缺少裂纹资源退出。snapshot05a 的裂纹修复与 battle18 4200 帧 exit0 是后续独立证据，不倒记为 battle17 全流程通过。主线程现已明确授权第五进度发布，只纳入该 731 源码/Cargo 路径的不可变字节与对应阶段文档；上方最新 leaf 分工不代表其实现进入该快照。

专用武器最新边界：普通单位与 MineWeapon 的采矿束共用 graphics 唯一 `UnitRenderer::draw_mining_beam`；repository 只维护 MineWeapon 转调与原 muzzle/Z 语义，不再保存第二份 beam 实现。PointDefense 只读目标查询已接 canonical bullet quadtree。`WeaponTargetId` 非 Copy / EntityHandle 的全图迁移由 architecture 在 Create/Item 窗口之后统一协调，shared enum 由 defense 改，repository 等该窗口改专用消费；不添加第二份目标状态绕过原引用语义。

## 当前常规 owner

| Owner | 唯一范围 | 明确例外 / 入口 |
| --- | --- | --- |
| `architecture` | 根 `Cargo.toml`、`Cargo.lock`；`crates/{mindustry,desktop}/Cargo.toml`；`lib.rs`；`docs/architecture.md`；`input/{input_handler,desktop_input,placement,mod}.rs`；`entities/units/build_plan.rs`；`entities/comp/player_comp.rs`；`world/build.rs` | `world/mod.rs` 仅获准添加 `pub mod build`，其余仍 world。实体模块声明交 entities。 |
| `desktop` | `crates/desktop/src/{main,renderer,font,camera,desktop_launcher}.rs`；`core/{world,content_loader,version,perf_counter,file_tree,mod}.rs` | `core/logic.rs` 已交 foundation；`desktop/src/audio_backend.rs` 归 platform_services；`desktop/src/fog_gpu.rs` 归 graphics。真实 input 链已交 architecture。 |
| `foundation` | `arc/**`；`core/logic.rs`；`entities/comp/weather_comp.rs`；`entities/weather_world.rs` | `arc/settings.rs` 归 repository。`arc/util/strings.rs`、`arc/graphics/colors.rs` 原由 maps_editor 实施，见下方交接。实体导出交 entities。 |
| `ai` | `content/blocks.rs`；`tools/generate_blocks.py`；`docs/blocks-port-open.json`；`ai/{astar,pathfind_queue,pathfinder,wave_spawner,unit_wave_spawn_host,world_adapter,mod}.rs` | AI 控制器、command 路径、命令定义分别已交 upstream、其子代理和 inventory。Blocks 生成器已从 `reference/` 迁入可提交 `tools/`。 |
| `upstream` | `ai/types/**`；`entities/units/{ai_controller,unit_controller}.rs` | `ai/types/command_ai.rs` 归其 `command_ai` 子代理；`ai/types/logic_ai.rs` 归 logic。`ai/types/mod.rs` 由 upstream 接导出；`ai/mod.rs` 仍 ai。旧 Blocks 工作和官方源获取已移交。 |
| `upstream/command_ai` | `ai/types/command_ai.rs`；`ai/control_pathfinder.rs`；`ai/unit_group.rs`；`world/blocks/payloads/{payload,unit_payload,build_payload}.rs`；`entities/comp/payload_comp.rs` | payload carrier pickup/drop 与运行状态保存刚由 world 正式移交并接受。Arc Intersector 的 `intersect_segment_rectangle_fast` 追加授权已完成并归还 foundation。 |
| `io_net` | `io/**` | net/** 已交 net_transport；UnitTypes/naval 已交 unit_content。Item/Liquid/Building 映射读取及 Fx 临时授权均已归还；Rules JSON 的天气字段修改须与 game 对齐。 |
| `inventory` | `tools/port_inventory.py`；`docs/{PORTING,PORT_STATUS,ASSETS,BOOTSTRAP,FEATURE_MATRIX,REVIEWS}.md`；`docs/{port-manifest,arc-manifest,upstream-lock,port-reviews}.json`；README、NOTICE、LICENSE、`docs/licenses/**`；`entities/puddles.rs`；`entities/comp/puddle_comp.rs`；`ai/{unit_command,unit_stance,item_unit_stance}.rs` | 官方源按需获取、资源 staging 与固定 blob 核对归 inventory。`docs/{REPOSITORY,OWNERSHIP}.md` 归 repository；`docs/architecture.md` 归 architecture；Blocks 缺口 JSON 归 ai。实体/AI 模块声明交各入口 owner。 |
| `world` | world 根 Block/Building/Tile/Tiles/Edges 及 `world/meta/**`；`entities/comp/{unit,status,vel,legs,builder}_comp.rs`；`entities/{unit_world,unit_abilities,unit_combat_access}.rs`；world 模块入口 | Payload 三模型已交 upstream/command_ai，其余 payload block 族与 mod 已交 production。`world/build.rs` 归 architecture；`world/world_params.rs` 新唯一授权 types_content。`world/draw/**` 已交 production/drawers；消费者和 ItemModule 归物流；Building/Block 限域消费方法见下。`core/world.rs` 从来属于 desktop，不属于此 owner。 |
| `blocks_production` | `world/blocks/{production,environment,heat}/**`；`world/blocks/construct_block.rs`；`world/blocks/payloads/` 的全部 block 子类/runtime/mod | `world/draw/**` 唯一委派其 drawers 子代理；payload 的三模型 `payload/unit_payload/build_payload.rs` 和 PayloadComp 属 upstream/command_ai，不在此授权内。`world/blocks/mod.rs` 声明交 defense。 |
| `blocks_production/drawers` | `world/draw/**`；`entities/part/**` | 获 production、world、entities 明确授权。DrawPart 数据接入仍由相应类型 owner 承接，不写 UnitType/Weapon 或 renderer。 |
| `blocks_logistics` | `world/blocks/{distribution,liquid,power,storage}/**`；`world/{directional_item_buffer,item_buffer}.rs`；`world/consumers/**`；`world/modules/item_module.rs` | Building 与 Block 只拥有下面列出的消费/更新组方法。ItemModule 的 `read_mapped` 临时 IO 修改已经归还。其他 modules（包括 LiquidModule）仍 world。 |
| `blocks_defense` | `world/blocks/defense/**`；`world/blocks/{attributes,tile_bitmask,mod}.rs`；`type_/weapon.rs`；`entities/units/weapon_mount.rs` | `world/blocks/logic/**` 已交 logic，payload 模型已交 world；Construct 归 production。 |
| `entities` | `entities/**` 的其余基础实体、Bullet、Damage、碰撞、射击 pattern/bullet 子类与注册；`content/bullets.rs`；实体根/comp/units 模块导出 | 具体例外列于下一节。目录内专属子模块由该子模块 owner 管理。 |
| `types_content` | `ctype/**`；`type_/**`；`content/**`；`entities/abilities/**`；新 `graphics/g3d/planet_grid.rs`、`maps/generators/file_map_generator.rs`、`world/world_params.rs` | 例外：Weapon→defense，三 Weapon 子类→repository，UnitTypes→io_net，Blocks→ai，Fx→graphics，Bullets→entities。对应 type_/content 根导出仍由 types_content 添加。FileMapGenerator 获主线程授权可创建 generators/mod 并只在 maps/mod 添加该声明；g3d/mod 仍 graphics。 |
| `graphics` | `graphics/**`（含 unit_icons/block_icons）；`entities/effect.rs`、`entities/effect/**`；`content/fx.rs`；`crates/desktop/src/{fog_gpu,light_gpu,construct_gpu,effects}.rs` | 新 leaf 的限域分配以上方最新确认表为准；纯拓扑 `graphics/g3d/planet_grid.rs` 曾授权 types_content，g3d/mod 仍 graphics。GPU main/renderer 集成由 desktop。Fx 的 IO 临时修改已归还。 |
| `logic` | `logic/**`；`world/blocks/logic/**`；`ai/types/logic_ai.rs` | 不写 AI 父入口或 Controller 文件；LogicAI 导出交 upstream。处理器更新与 UnitWorld 的签名变更需要 foundation/desktop/architecture 同批接入。 |
| `ui` | `ui/**`，包括 `ui/mod.rs`、`ui/dialogs/mod.rs`、PlacementFragment、ContentInfoDialog | `ui/dialogs/settings_menu_dialog.rs` 归 repository；desktop 实现 TextMetrics，graphics 拥有 DrawList schema。UiAction/UiInput 联动先协调，不加空 stub。 |
| `platform_services` | `asyncs/**`、`audio/**`、`modding/**`、`service/**`；`crates/desktop/src/audio_backend.rs`；`entities/fires.rs`；`entities/comp/fire_comp.rs`；`entities/bullet/{fire_bullet_type,space_liquid_bullet_type}.rs` | 不写 desktop main/renderer；实体模块/战斗注册归 entities；World.fires 与 Logic 调度分别归 desktop、foundation。 |
| `repository` | 根仓库 Git/远端同步；`.gitignore`；`tools/sync_repository.py`；`docs/{REPOSITORY,OWNERSHIP}.md`；`arc/settings.rs`；`ui/dialogs/settings_menu_dialog.rs`；`type_/weapons/{repair_beam_weapon,point_defense_weapon,mine_weapon,build_weapon,mod}.rs` | unit_icons/block_icons 已正式交给 graphics。`weapon.rs` 的基类/behavior enum 仍 defense。Arc/UI/type_ 顶层导出仍由入口 owner 添加。 |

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
| graphics → desktop（原 repository 已交接） | `unit_icons::generate(unit, read, has)` 返回命名 RGBA，自动遍历已落盘的 UnitType/Weapon.parts；输出含 `unit-{name}-full` / `unit-{name}-ui`。desktop 使用整批原始图像快照再批量注册，避免共享武器重复描边；当前图标及后续缺口由 graphics 维护。 |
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
