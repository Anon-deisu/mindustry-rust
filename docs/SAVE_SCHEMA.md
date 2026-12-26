# 固定版本实体存档格式审计

基准：Mindustry `19a0f40d44514f4802a8b79770456e7e32e34da0`。
本文记录生成器与原始组件定义的格式事实，**不把格式表、class ID 或文件存在当作存档功能已完成**。

## 来源与生成规则

官方依据均在 `reference/Mindustry/`：

- `annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java`：组件依赖闭包、生成类名、class ID、`EntityMapping`、读写方法与生命周期的组合。
- 同目录 `EntityIO.java`：字段筛选、按名称排序、历史 revision 与类型编码的生成。
- `annotations/src/main/java/mindustry/annotations/BaseProcessor.java`：最终生成字段按名称排序；这也决定 Java 构造时 initializer 的执行顺序。
- `annotations/src/main/resources/classids.properties` 与 `revisions/`：历史 ID 和格式记录。revision 文件使用 Arc relaxed JSON，不是标准 JSON。
- `core/src/mindustry/content/UnitTypes.java`：当前有效 `EntityDef` 和 legacy 定义。
- `core/src/mindustry/io/{SaveVersion,TypeIO}.java` 与 `entities/comp/`：实际保存对象选择、值编码及加载后处理。

`EntityProcess` 收集组件的非 `@Import` 字段；`EntityIO` 从生成字段中排除 transient/static/final，按字段名排序。`Revision.equal` 实际比较字段数量和排序后各位置的 **type**（先去掉 `mindustry.gen.` 前缀），不直接比较字段名；相同类型的重命名未必新增 revision。`@NoSerialize` 在实际 save 读写时跳过字段，不从 revision 元数据中删除字段，也不单独触发 revision 更新。

当前 Rust `io/entity_schema.rs` 枚举 **25 个有效单位类、169 个 class/revision 组合、44 组实际 save 字段布局**。这些数字描述格式表，不是已通过加载的存档数量。当前组件联合与下表最新 revision 的字段 name/type 一致。

## 当前单位类

生成名来自显式 `EntityDef` 组件简单名排序后去掉 `Comp` 并连接；与基类 `Unit` 冲突时先追加 `Entity`。legacy 再追加 `Legacy` 与声明单位名的首字母大写形式。

| 声明代表 | class ID | 最新 revision | 生成类名 |
| --- | ---: | ---: | --- |
| flare | 3 | 9 | UnitEntity |
| mace | 4 | 9 | MechUnit |
| mega | 5 | 7 | PayloadUnit |
| risso | 20 | 9 | WaterMoveUnit |
| corvus | 24 | 9 | LegsUnit |
| block | 2 | 9 | BlockUnitUnit |
| manifold | 36 | 3 | BuildingTetherPayloadUnit |
| missile | 39 | 3 | TimedKillUnit |
| stell | 43 | 2 | TankUnit |
| elude | 45 | 2 | ElevationMoveUnit |
| latum | 46 | 2 | CrawlUnit |
| dummy | 49 | 0 | TargetDummyUnit |
| alpha（legacy） | 0 | 5 | UnitEntityLegacyAlpha |
| beta（legacy） | 30 | 5 | UnitEntityLegacyBeta |
| gamma（legacy） | 31 | 5 | UnitEntityLegacyGamma |
| mono（legacy） | 16 | 8 | UnitEntityLegacyMono |
| poly（legacy） | 18 | 7 | UnitEntityLegacyPoly |
| nova（legacy） | 17 | 7 | MechUnitLegacyNova |
| pulsar（legacy） | 19 | 5 | MechUnitLegacyPulsar |
| quasar（legacy） | 32 | 5 | MechUnitLegacyQuasar |
| spiroct（legacy） | 21 | 8 | LegsUnitLegacySpiroct |
| arkyid（legacy） | 29 | 5 | LegsUnitLegacyArkyid |
| toxopid（legacy） | 33 | 5 | LegsUnitLegacyToxopid |
| quad（legacy） | 23 | 8 | PayloadUnitLegacyQuad |
| oct（legacy） | 26 | 7 | PayloadUnitLegacyOct |

同一现代组件组合的多个声明名称共用生成类，不共用独立的历史 legacy 类。例如 dagger/crawler/fortress/scepter/reign/vela 共用 `MechUnit`；renale 与 latum 共用 `CrawlUnit` 的 ID 46。`EntityMapping.nameMap` 登记生成简单类名、相关声明名称以及各自的 camel-to-kebab 别名，不自动登记所有历史 properties 键。

`classids.properties` 中的 atrax=1、vela=25、vanquish=40、renale=47、osc=44、timedDef=37、timed=38 是保留的历史记录，不是上述固定源码当前生成的独立类。当前没有 `WaterCrawl` 或 `Segment` 的 `EntityDef`，不能按 Rust 枚举或旧 ID 表推造保存映射。

### 最新公共字段

按 revision 元数据顺序：

```text
abilities, aimX, aimY, controller, elevation, flag, health,
isShooting, mineTile, mounts, plans, rotation, shield,
spawnedByCore, stack, statuses, team, type, updateBuilding, vel, x, y
```

`WeaponsComp.aimX/aimY` 带 `@NoSerialize`，**不占 save 字节**；同步字段路径没有因此跳过它们。

| 家族 | 公共字段之外的保存字段 |
| --- | --- |
| Mech（含 legacy） | baseRotation |
| Payload（含 legacy） | payloads |
| BuildingTetherPayload | building、payloads |
| TargetDummy | building |
| TimedKill | lifetime、time |
| Legs / WaterMove / ElevationMove / Tank / Crawl / BlockUnit | 无 |

`BlockUnitComp.tile` 与 `ammo` 当前均为 transient；不能把旧 block revision 8 的 ammo 写进最新 revision 9。历史布局仍需按其实际版本消费旧字段。

## 非单位实体与世界实体选择

`SaveVersion.writeWorldEntities` 先写 `Groups.all` 中 `serialize()==true` 的实体，再写全部 `Groups.unit`。单实体 chunk 内容为：byte class ID、int entity ID，调用 `beforeWrite()` 后写实体数据；生成实体数据以 short revision 开始。

| 实体 | class ID / 最新 revision | 最新字段顺序 |
| --- | --- | --- |
| Fire | 10 / 1 | lifetime, tile, time, x, y |
| Puddle | 13 / 1 | amount, liquid, tile, x, y |
| WeatherState | 14 / 2 | effectTimer, intensity, life, opacity, weather, windVector, x, y |
| LaunchPayload | 15 / 0 | lifetime, stacks, team, time, x, y |

`PosTeamDef` 生成 `PosTeam`，ID 28；它声明 serialize=true，但 genio=false，是技术辅助类，不应据 revision 文件声称已有标准生成实体 IO。

Building（6）为 serialize=false、genio=false，且从 all 组排除。Bullet（7）、Decal（8）、EffectState（9）、LaunchCore（11）、Player（12）、WorldLabel（35）、PowerGraphUpdater（42）均为 serialize=false；其中 PowerGraphUpdater 也为 genio=false。WorldLabel 的保存走 markers，而不是上述世界实体循环。

LargeLaunchPayload（34）、ForceDraw（22）、LocationPing（48）的旧 ID 或 revision 资源不构成当前有效 `EntityDef` 证据，不自动作为运行时支持项。

## fresh load 的 mounts 与 abilities

`EntityMapping.idMap` 使用 `Class::new`；生成构造函数为空，组件字段 initializer 负责初始值。`SaveVersion` 取得新实体后设置保存的 ID，直接调用 read，没有提前 `setType` 或 setupWeapons。

1. `WeaponsComp.mounts` 初始为空数组。
2. 字段名排序使 mounts 先于 type 被读取。`TypeIO.readMounts(read, mounts)` 消费保存数据，但只修改已有 mount，不扩容。
3. 全部字段读取后，`EntityComp.read` 调用 `afterRead()`；`UnitComp.afterRead` 此时才经 `setType` 建立武器 mount。

因此原版 fresh load 不恢复每个 mount 的 shoot/rotate/aim 状态。不能为了看起来更完整，提前创建 mount 后保留这些值。`Payload.read` 新建 Unit 再 read 的路径也有此行为。

mount 编码：有符号 byte 数量；每项 byte flags（shoot=1、rotate=2），随后 aimX、aimY 两个 float。这里没有 reload 等其它武器字段。

abilities 编码：有符号 byte 数量，每项仅 float `data`。长度不同会先建立 `EmptyDataAbility` 占位并读入 data；随后 `setType` 创建实际能力并复制 data，因此它与 mounts 的加载行为不同。

## 当前实现边界

基础单位与建筑 codec 已进入 `snapshot04-src`；第五不可变 `snapshot05a-src` 已导出 metadata、非单位实体、UBJSON 与 `save_runtime.rs` 运行时后端。该模块树已随第五阶段实际 build 编译；完整保存/加载行为仍以实际 provider 和往返结果为准。Battle18交战不证明存档互操作，格式映射也不是运行验收。

- 第五快照之后，LaunchPayload class15 的真实 canonical 实体与 revision0 codec 已落，待下一次统一编译/实际运行；不能倒计为第五快照已支持。`Seq<ItemStack>` 长度是 int，每项 short item + int amount，不是 `ItemStack[]` 的 short 长度。新建 ItemStack 的原构造器在 item 为 null 时选择 copper；已有对象 mutator 的 set 路径不同。
- 第五快照之后，同 tile 重复 Fire/Puddle 的最终注册已用真实 EntityHandle 记录 read 顺序，在重复 ID 重分配后恢复；allBuildings 已用强引用记录每个中心的原创建对象，跨 filter 保持身份，并在 afterReadAll 阶段访问同一 live/retired/carried 对象。上述新接线待集中编译；旧格式6–9的重复 ID 和 LaunchPayload reset/remove 账目仍由对应 owner 收口。
- 当前 UnitCommand 继承 MappableContent；TypeIO.writeObject 的 Content 分支优先，因此新写入使用 tag5 + content kind16，不能仍写旧 tag23。旧 tag23 的读取保留并归一为同一 UnitCommand 对象。
- 单位 controller、payload、建筑子状态、内容映射、自定义 class 名称、区域/标记/补丁等完整 v13 路径均须由真实 provider 贯通。
- Puddle 的 null liquid 使用精确的 `-1` 内容 ID 状态；不能换成液体 0。原 afterRead 的 tile 注册不带 null 检查，不能凭空改为默认 tile。
- 池化 fresh/reset、全局 entity ID、随机数消耗和混合实体的 deferred free 顺序属于加载后的真实行为，不由 wire schema 自动保证。

本审计没有新增测试，没有新增 `ported` 批准，也没有把上述未完成路径写成已兼容原版存档。
