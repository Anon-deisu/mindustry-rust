# Puddles / PuddleComp 逐分支只读审计

## 后续源码修正记录（2026-12-03）

以下是后续增量，不改写下文历史审计，也不新增 `ported` 批准。

- 第四不可变快照 `snapshot04-src.json`（SHA256 `ce796fd06b4292a3c7543fb75481dbb3315a0b4d5ace465f62f26c0fed1c399b`）已包含 P2 的实际接线：`Puddle.update` 使用 `UnitWorld.units_in_rect(None, rect)`，查询唯一 `Groups.unit` 对应的 fill 四叉树，不再按 BTreeMap 的 ID 顺序枚举。grounded / hovering / hitbox 条件仍保留；ripple 的速度、位置和类型字段在 `apply_status` 之后读取，与原调用顺序一致。已移除对象的空间引用生命周期仍由统一实体机制继续补齐。
- 同一第四快照修正 fresh Puddle 的随机数顺序。`BaseProcessor.write` 在生成 Java 前按字段名称排序，所以顺序是 `effectTime=random(50)`、`id=nextId()`、`lastRipple=Time.time+random(40)`，不是组件源码中的声明顺序。文首旧审计哈希不覆盖此修正；第四快照 `puddle_comp.rs` SHA256 为 `efe59b56eff792033aa96750e4748e97fb273fee4e5f43fa625ce38c3b9afca4`。
- 第四快照之后，按 TypeIO 的 null 内容值加入 `liquid=-1` 状态：update 首先移除、afterSync 不注册、deposit 把既有 null-liquid 对象视作需新建、reactPuddle(null) 返回 0。这些均有原 Java 分支，不使用液体 0 替代未知值。afterRead 的 tile 注册仍保持原版无 null 检查的行为。
- 第四快照之后，Puddle 新增稳定 allocation identity，并接 `World.entity_free_queue` 的跨实体 deferred free。`Puddles.obtain` 使用每类 LIFO 池；`free_puddle` 在共享 pool phase 执行原字母序 reset，effectTime → ID → lastRipple；pool 容量 5000，满池仍 reset。若仅通过保存加载的 `Class::new` 建立实例、从未创建该类 pool，`Pools.free` 不 reset，这一原条件被保留。队列派发及全局 Groups.clear 的混合顺序由对应 owner 统一接线，不在 Puddles 另建批量 reset。
- 新增存档 schema 的源审计见 `SAVE_SCHEMA.md`。完整同步、存档重复 tile / ID 注册次序、RPC、实际液体画面和同步事件时机仍需各真实 provider 闭合。

上述源码增量不等同已完成液体场景验收；第四快照后的修改不计入第四快照的构建或运行结果。

### 第五快照后的强引用与同步调用增量

以下是当前工作树增量，不在已发布 `snapshot05a` 中，也不以其构建或 Battle18 验收：

- `Tiles.puddles`、`AllGroup`、`SyncGroup` 使用稳定 allocation handle。Puddle `by_id` 只是最新协议 ID 槽；被同 ID 新对象替换但仍被 tile / group / callback 引用的旧对象放入 retained，`resolve/resolve_mut` 始终按 allocation 身份访问，不按 ID 重新绑定。
- `store_unadded → register_ref → add_existing_ref` 保持 tile 注册先于 generated add；新增 `remove_ref/update_ref/after_read_ref/after_sync_ref`。force-detach 只摘 all、置 added=false，保留原 sync 身份与被替换 tile 的真实引用关系；完整混合 draw group 仍是 `FEATURE_MATRIX.md` 的 KG-05。
- freeQueue 按 handle 派发；未创建类池时不 reset，满池仍 reset；retained 只在存在外部强引用时保留。foundation 已确认每帧 `finish_update()` 后调用 collector；reset 的 tile 清理后末次 collector 顺序继续由 foundation 接通。`clear_sync_mapping` drain 最新 ID 槽后保留仍有真实引用的对象，不直接销毁。
- `deposit` 接收真实 `UnitCombatAccess`、`UnitFrameContext` 及可选 detached owner，返回 `io::Result<()>`。space-liquid 直接调用 `CombatWorld.create_with_detached`，化学火球直接调用 `create_net_with_detached`，移除旧 `CreateBulletRpc` 出站记录与本地 client gate；原参数 RNG 先求值，再进入统一 Call 语义。
- 新增 `deposit_with_detached`，把真实 detached Unit / Building 短借用一起传到上述创建调用；旧 `deposit` 仅用于无 detached Building 的调用方。物流泄漏、CombatContext 和 generator explosion 的调用方由各 owner 迁移。space 分支 `source.team()` 的 detached tile-building 查询仍待 canonical tile 引用合同，不能按同 tile / ID 猜测对象。
- CellLiquid 反应调用 `frame.fire_trigger(..., Trigger::NeoplasmReact)` 同步派发；建筑伤害使用原无 source-team 的直接伤害重载 `damage_building_direct_ref`。适配器及 `CellLiquid::update` 的 Result 沿原调用点传播；`PuddleEvent` 仅剩视觉 Effect，旧晚派发 NeoplasmReact 已移除。
- PuddleComp 内部提前返回只结束该组件分支；随后 generated SyncComp 在 client 下仍对同一个 allocation 执行 `interpolate_puddle(..., Time::millis())`，包括本次 update 已 remove 的对象。新增的 x/y last/target 同步字段不进入原 reset 字段列表；Java f32 min/max / clamp 语义接 canonical helper。
- 根 check33 是失败诊断快照（81 errors），其诊断分组未列 Puddles / PuddleComp；这不构成完整编译或运行通过。IO 强引用加载 / 同步迁移、draw group、实际液体场景与网络验收仍分别跟踪，不修改下方历史发现及旧文件哈希。

## 原始审计记录

第五阶段快照补充：`snapshot05a-src` 已包含上述第四快照后编写的 null-liquid 分支和跨实体释放队列/池化 provider，并通过正式隔离 build（元数据 SHA256 `b489b719060fa5529e521d6e84e9690b673baa8f7411ce23e79802ee27e47f82`）。它尚不包含之后的 UnitRef 空间引用消费、精确 Java min/max 迁移及三处池化审计修正：无消费者的 unpooled 永久留存、add 多余 checkNextId、force-detach sync 引用跨reset残留。这些新修正保留在工作树，不能使用第五快照的构建或Battle18替它们验收。Battle18未运行液体场景，Puddles保持partial。

基准：Mindustry `19a0f40d44514f4802a8b79770456e7e32e34da0`，Arc `7445105cd2683daf5b9ac7033ebb07265d3e814d`。审计读取固定官方源码、当前 Rust 实现和实际调用方，没有运行新测试。本报告**不批准 `ported`**。

本次主体源码快照：

- `entities/puddles.rs` SHA256：`ce9acb3bd46a7daf797345fabd758094bfe74c8c0b6c2cde70ec4677b7098eab`
- `entities/comp/puddle_comp.rs` SHA256：`29c59d35b5652c2c6a5bedc3f2197af0bf3dff0ec8404811a3fb42969819aa00`

路径均相对 `crates/mindustry/src/`。源码后续变化后应重新核对本报告，而不是沿用旧结论。

## Puddles.java 全方法 / 分支

| 官方行为 | Rust 对应 | 审计结果 |
| --- | --- | --- |
| `maxLiquid = 70f` | `Puddles::MAX_LIQUID` | 常量一致。 |
| 三种 `deposit` 简写重载和完整 `initial/cap` 重载 | 一个完整显式参数 `deposit(world, combat, target, source, liquid, amount, initial, cap, context)` | 核心入口存在；调用方明确传 flags，没有额外简写 API。物流、能力、扩散的 flags 分别由真实调用方提供。 |
| `get(null)` / 无实体返回 null | `get` 通过 World tile → Tiles ID → 唯一 `by_id` | 不另建 tile → puddle 索引；不存在 tile 或槽位返回 `None`。Rust `TilePosition` 不表示 Java null；解码阶段的可空 tile 语义未完整接入。 |
| 空目标直接返回；位置为目标/来源中心 | 完整 `deposit` 首分支与坐标计算 | 原计算顺序一致；来源 tile 必须存在。 |
| 沸腾液体：`chanceDelta(0.16f)`、vaporEffect / gasColor，然后返回 | `will_boil(environment_heat)` 与 `PuddleEvent::Effect` | 真实读取环境热属性。`0.16f` 已改为先 f32 再提升 f64；当前为 c269082 之后的 2 行修正，不能假称旧 build06 已包含。效果最终显示派发仍见下方缺口。 |
| 太空：先 `chanceDelta(0.11f)` 再判断不同 tile；角度/速度/寿命随机 | `env::SPACE` 分支 | 同一求值顺序；直接通过唯一 CombatWorld 创建原 `space_liquid`，并传 `data_liquid`，不以队列代替子弹。`0.11f` 提升同上已修。 |
| 液体地板、canStayOn、floor liquid reaction、40 tick 涟漪间隔 | floor 分支、`react`、`last_ripple` | 原条件、位置、颜色和间隔实现；canStayOn 读取真实 Liquid 内容。 |
| 实心地板不积液 | `floor.block.solid` 分支 | 一致。 |
| 新 puddle 只服务端/离线建立，初始 amount 取 min(70) | `network_client` gate、`Puddle::new`、`add` | 真实 ID / store / Tiles / all group 已连接。Java 的“已有对象但 liquid 为 null”额外分支，当前非空 Liquid ID 结构不能表达。 |
| 同种液体 `accepting=max(amount,accepting)`，半满且超40 tick 才 ripple | existing 相同 liquid 分支 | 非累加 accepting，和源码一致。 |
| 不同液体反应与 cap | existing 不同 liquid 分支 | `cap` 使用原 `Math.max(Math.min(value,max),min)` 的次序，负 added 时不使用会 panic 的 Rust inverted clamp。 |
| `hasLiquid`：同种且 amount ≥ 0.5 | `has_liquid` | 正常非空内容条件一致。 |
| `remove(tile)` 仅清 tile 槽 | `remove_tile` | 与完整实体 `remove` 明确分离。 |
| `register(puddle)` | `register` | 使用原 tile 的 array index 写唯一槽位。 |
| 热/易燃反应 | `react` 首分支 | 即时 `Fires::create_for_environment`，其随机初始化先于火球概率，避免延迟事件打乱 RNG。 |
| 火球 `chance(0.006 * amount)` / `createNet` | `react` 中真实 `combat.create` 和 `CreateBulletRpc` | 概率使用原 double 乘法；角度参数先求值，再按客户端 gate 决定本地创建。网络发送、接收与 BulletCreateEvent 仍未全部接入，RPC 记录不是完成证据。 |
| 冷液浇热液 -0.1×amount、热液浇冷液 -0.7×amount 与蒸汽概率 | `react` 两个 else-if | 原分支优先级、f32 乘法后提升概率、减量实现。 |
| 默认 `dest.react` / CellLiquid override | `cell.react` 或原默认0 | 内建 Liquid 与 CellLiquid 对应；模组自定义 Java liquid override 尚无完整动态机制。 |

## PuddleComp.java 全方法 / 分支

| 官方行为 | Rust 对应 | 审计结果 |
| --- | --- | --- |
| transient 默认值与随机 lastRipple / effectTime | `Puddle::new` | 初次创建字段已实现；池化/复用重置时序未完整等价，见缺口 P3。 |
| `getFlammability` | `get_flammability` | 真实 liquid.flammability × amount。 |
| null liquid / null tile 时删除 | `update` tile 不存在时 remove | tile 不存在路径有；nullable liquid / tile 的同步中间态尚未表达。 |
| 蒸发、accepting 加速与清零、min70 | update 第一段 | `(1-viscosity)/(5+addSpeed)`、先减后加、cap 时序逐项一致。 |
| 满度 ≥70/1.5 后 d4 扩散，只有 air 或 moveThroughBlocks 可达 | update 扩散段 | 方向顺序 `(1,0),(0,1),(-1,0),(0,-1)`；逐目标真实 deposit、随后扣 `deposited * targets`；新实体同帧由共享 all group 遍历。 |
| 可选 capPuddles 与非正 amount 删除 | update clamp/remove | 已接真实生命周期；NaN 等非法同步数值的 Java `Math.min/max` 与 Rust f32 行为尚未作完整兼容证明。 |
| tile 槽被替换但本实体仍 added：从 all / draw 强制摘除，不 pool free | `detach_displaced` | 从共享 all group 删除，added=false，保留 by_id 实体供后续同步；draw 过滤 added。真正 Groups.sync 和网络生命周期仍缺。 |
| 半满且 updateTime≤0 时矩形附近单位状态 | `update` + `UnitWorld::apply_status` | grounded / !hovering / hitbox overlap / 120 tick 状态均为真实单位调用；候选遍历由 BTreeMap 排序，和原四叉树顺序不等价，见 P2。 |
| 移动单位涟漪 | 同状态循环 | vel.len² >0.1²、rippleScale、液体颜色均保留，视觉队列派发待补。 |
| 热液在建筑上 chance0.5 创建火 | `Fires::create_for_environment` | 真实 Fire 实体同步创建，不是日志。 |
| updateTime=40；building.puddleOn | 计时已实现 | 固定官方 `BuildingComp.puddleOn` 是空体，扫描原树没有 override，因此未伪造建筑反应；CellLiquid 建筑伤害通过实际 adapter 执行。 |
| 非headless粒子间隔与随机位置 | effect_time 累计、PuddleEvent | 位置随机和间隔实现；事件是否被真实 EffectWorld 消费仍需证据。 |
| updateTime-=delta，liquid.update | 末段与 CellLiquidWorld adapter | 原调用位置已保留；CellLiquid amount 延迟回写差异见 P1。 |
| draw：debris-1 后 liquid.drawPuddle | `draw` | 普通液体与细胞液体绘制均为真实 DrawList / LightRequest，非静态占位。 |
| `clipSize=50` | `clip_size` | 一致。 |
| remove / afterRead / afterSync | 静态方法及真实 tile 槽 | 基本登记/移除已接；Java afterSync 的 liquid!=null 保护、中间态及生成序列化仍待 IO/net 完成。 |

## 绘制与共享顺序

普通液体的伪随机图形使用 **Liquid ID**，细胞图形使用 **Puddle Entity ID**；没有混为一个随机种子。圆形按固定 Arc `Fill.circle` 使用原 `circle` atlas texture，而不是近似多边形。色值偏移、液体地板漂动、3 个小圆、细胞层级、Color 插值、absin 半径及 LightRequest 均对照原方法实现。

`World.all_entities` 是同一个 `EntityIdGroup`，Puddles / Fires / Weather 创建和删除都操作它。`Logic::update_all_entities` 使用共享游标逐 ID 派发，swap_remove 调整游标，能观察本帧追加实体；不存在 Puddles 批量更新完再 Fires 批量更新的不同顺序。原 `Logic.updateEntities` 在 unit / power / building / bullet 前执行 `Groups.all`；现对应位置已接。

## 尚未闭合的具体缺口

| 编号 | 证据与影响 | 对应 owner / 下一动作 |
| --- | --- | --- |
| P1：CellLiquid 实时 amount 可见性 | 审计发现原每次邻池转换直接 `puddle.amount += converted`，旧 Rust 使用局部量最后加差值，重入可见性与写入次数不同。随后获得 `types_content` 单点授权，新增强制 `add_puddle_liquid`，每步立即修改唯一 live amount，删除延迟回写。 | 已进入第三不可变源码快照并通过隔离 check / build；未据此自动批准完整 CellLiquid。 |
| P2：单位查询顺序 | 原 `Units.nearby(Rect)` 调 `Groups.unit.intersect`，即空间树；Rust 当前遍历 UnitWorld 的 BTreeMap。命中集合虽有相同矩形过滤，多个单位的 status transition 可能消耗 RNG，不能把遍历顺序当无关。 | `entities` 先提供唯一真实空间查询，再由 `inventory` 使用，不在 Puddles 另造单位 store。 |
| P3：生成池化生命周期 | `EntityProcess.java` 按字段名排序生成 reset，原 `Groups.updatePooling` 在后续更新开头执行 `Pools.free`；reset 会重新求 effectTime / lastRipple 随机和 Entity ID。Rust 当前 remove 删除、new 重新初始化，不保留原 deferred free / reset 时机。 | `entities` 统一全实体池化/ID/RNG 生命周期，Puddles 按该机制接入；本次未单独复制一套池。 |
| P4：同步/存档/网络事件 | Puddle 类型没有原生成 Syncc 全字段编解码、nullable 内容中间态、removed-entity 通知和完整插值；CreateBulletRpc 保留参数但尚未发包/收包/触发完整 BulletCreateEvent。 | `io_net` / `entities`，已提供唯一实体结构和 RPC 参数；不得另建第二数据源。 |
| P5：效果派发 | 初审发现 PuddleEvent 未消费。第三快照的 `desktop/src/effects.rs` 已逐项取出 Effect 并调用真实 emit，其他事件原样放回；不再缺少这一消费者。具体液体效果注册及画面仍需场景验收。 | `desktop` / `graphics` 已完成消费者源码接线并通过隔离编译；不以菜单/建造截图推断液体特效全部正确。 |
| P6：事件同步时机 | 原 `Events.fire(Trigger.neoplasmReact)` 同步调用监听者；现先保存在 puddle 队列，经本 all-entity 更新后转 LogicEvent。完整监听器运行时机尚未证明与原版一致。 | `foundation` / 服务事件 owner 完成中央事件派发后再审。 |
| P7：未知/模组内容与非有限数值 | Rust 非空 ContentId 与 `Liquid.cell` 只覆盖当前已注册内建分支；不表达全部动态模组 override。Java min/max NaN 语义与当前 f32 helper 对异常输入未统一。 | 内容/IO/模组 owner 明确允许状态与原版行为后处理，不添加无意义默认液体兜底。 |

## 当前验证边界

第二阶段 `workspace-check-14.log` 和 `workspace-build-06.log` 成功，Puddles / PuddleComp、World / Groups.all、能力、物流和特殊子弹接口已纳入实际模块树。随后仅修正了两个 chanceDelta 字面量提升细节，需随下一批统一编译。

审计后又按类型 owner 明确授权修正 P1 的即时 amount 更新；这个局部接口变更与唯一调用方同步完成，也等待下一批统一编译。文首哈希记录审计发现问题时的源码，不把后续修复伪称已经通过旧 build06。

后续验证：第三不可变 `snapshot03-src` 已包含上述概率和 P1 修复，`snapshot03-check.log` / `snapshot03-build.log` 均 exit0；同时已查到 P5 的真实消费者。文首历史审计哈希不作为新文件哈希，第三快照的精确内容以 `snapshot03-src.json` 为准。这些补充仍不构成 Puddles 完整游戏行为或网络验收。

菜单和官方地图的 3 帧启动证据没有覆盖“液体泄漏→扩散→单位状态→火灾→网络同步”的完整场景，因此不能据这些运行结果宣布液体系统完整正常。本次没有创建新测试套件，也没有将本报告写入 `port-reviews.json` 充当批准。
