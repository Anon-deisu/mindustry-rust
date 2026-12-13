# 修正联机换控与逻辑处理器状态，改进存档预览和模组方块加载

联机玩家失去控制目标时，镜头和状态栏会更新，不再跟随已拆除或替换的建筑。

[查看 ONE187a 改动与验收范围](docs/SNAPSHOT187A.md)

## 历史版本记录

# 修正读档计时和建造队列接续，补齐地图标记与编辑器过滤器操作

读档后的游戏时间从下一帧开始计算，暂停菜单会显示当前存档对应的退出操作。

[查看 ONE185a 改动与验收范围](docs/SNAPSHOT185A.md)

## 历史版本记录

# 修正自定义地图的开局物资和预览，改进蓝图导入与建造队列

地图只调整已有物品时，玩家可以按自己修改的列表开局，也可以清空开局物资。

[查看 ONE183a 改动与验收范围](docs/SNAPSHOT183A.md)

## 历史版本记录

# 修正自定义地图开局规则和蓝图落点，改进研究、存档和库存界面

选择自定义地图并切换模式时，开局应用选中的规则和地图配置。

[查看 ONE181a 改动与验收范围](docs/SNAPSHOT181A.md)

## 历史版本记录

# 改进地图搜索、蓝图预览和编队操作，修复逻辑内存读档丢失内容引用

在自定义游戏中可输入或粘贴地图名，并按模式、来源和行星筛选。打开模组详情后，可从内容图标直接跳到对应的图鉴条目。

[查看 ONE179a 改动与验收范围](docs/SNAPSHOT179A.md)

## 历史版本记录

# 修复单位工厂出口受阻时提前放行和多耗电的问题，改进编队与蓝图操作

单位工厂出口正在建墙时，成品会留在厂内等待。成品滞留或取消生产计划后，工厂不再额外耗电。

[查看 ONE177a 改动与验收范围](docs/SNAPSHOT177A.md)

## 历史版本记录

# 修复联机首次建造时的小地图崩溃、拆除倒扣库存和失守区块重建中断

初版客户端进服后首次建造时，小地图尚未创建像素图，刷新地块导致游戏崩溃。修复版在联机读图时就初始化小地图，随后再处理建造和拆除更新。

[查看 ONE175b 改动与验收范围](docs/SNAPSHOT175B.md)

## 历史版本记录

# 修复拖线建造顺序和核心升级重复扣料，改进地图编辑与读档筛选

拖出一排传送带后，建造从起点开始，松手处的末格不再排到最前。默认按 E 暂停或继续建造，按 Q 清空队列。用拆除键框选可预览并取消单项计划。

[查看 ONE173a 改动与验收范围](docs/SNAPSHOT173A.md)

## 历史版本记录

# 补上桌面关窗存档和联机玩家列表，改进地图编辑与模组方块加载

当前存档开启自动保存时，桌面端正常关窗会保存进度。联机客户端、已结束的对局和没有当前存档的游戏会跳过写档。

[查看 ONE171a 改动与验收范围](docs/SNAPSHOT171A.md)

## 历史版本记录

# 修复存档恢复、满仓耗电和物流卡料，改进地图编辑与联机重连

战役切换区块后，旧存档保留原地图的预览。研究面板打开期间新生产的材料，重开面板后才计入可用余额。

[查看 ONE169a 改动与验收范围](docs/SNAPSHOT169A.md)

## 历史版本记录

# 将版本修正为 160.8，补齐模组和地图补丁读取，改进服务器列表与名称规则

玩家可以在主菜单确认修订号。模组最低版本检查会将 160.8 和 160 区分开来。

ONE167a 基于上次公开版 ONE166a，新增 1 个源码文件，修改 16 个源码文件。

[查看 ONE167a 的完整改动、实际验收和未覆盖范围](docs/SNAPSHOT167A.md)

## 历史版本记录

# 修复区块统计文字重叠、警告图标和选图错位，改进发射蓝图、蓝图管理与联机列表

查看区块统计时，可以读完多行说明，再看时间、尝试次数和已发现的资源。资源图标反映当地有哪些资源，不代表基地库存。

与上次公开版 ONE163a 相比，ONE166a 共变更 35 个源码文件。本次一并发布内部快照 ONE164a、ONE165a 的改动。本轮编译直接基于 ONE165a，相对该快照变更 7 个源码文件。

[查看 ONE166a 的完整改动、实际验收和未覆盖范围](docs/SNAPSHOT166A.md)

## 历史版本记录

# 改进地图编辑器提示并保留列表位置，修复桥类载荷更新、消耗器配置和服务端内嵌天气

地图作者能从补丁列表定位出错的配置，查看原因后可以从原位置继续排查。语言包出错也不会挡住后续条目。

[查看 ONE163a 的完整改动、实际验收和未覆盖范围](docs/SNAPSHOT163A.md)

## 历史版本记录

# 支持小行星自定义开局蓝图，取消选文件时保留表单，修复逻辑变量同步错位

模组作者可以直接把开局蓝图写入星球配置，或随模组分发蓝图文件。地图作者取消选文件后可以继续填写，无需重新输入名称或选择类型。

[查看 ONE162a 的完整改动、实际验收和未覆盖范围](docs/SNAPSHOT162A.md)

## 历史版本记录

# 支持地图内嵌单位和天气，修复单项定义出错导致整批卸载的问题

玩家加载地图时，即使某个单位或天气定义有误，仍能使用同一批中加载成功的内容。

[查看 ONE161a 的完整改动、实际验收和未覆盖范围](docs/SNAPSHOT161A.md)

## 历史版本记录

# Build 160 (Rust port), ONE160a

2020 exact compiled source files and matching desktop/server/bundled artifacts. [Accepted behavior and remaining scope](docs/SNAPSHOT160A.md).

# Historical delivery records

# Build 160 (Rust port), ONE159a

2020 exact compiled source files and matching desktop/server/bundled artifacts. [Accepted behavior and remaining scope](docs/SNAPSHOT159A.md).

# Historical delivery records

# Build 160 (Rust port), ONE158a

2020 exact compiled source files and matching desktop/server/bundled artifacts. [Accepted behavior and remaining scope](docs/SNAPSHOT158A.md).

# Historical delivery records

# Build 160 (Rust port), ONE157a

2015 exact compiled source files and matching desktop/server/bundled artifacts. [Accepted behavior and remaining scope](docs/SNAPSHOT157A.md).

# Historical delivery records

## Earlier release: build 160 (Rust port), ONE155a

2015 exact compiled source files and matching desktop/server/bundled artifacts. [Accepted behavior and remaining scope](docs/SNAPSHOT155A.md).

# Historical delivery records

## Earlier release: build 160 (Rust port), ONE154b

1980 exact compiled source files with matching root/server EXEs, bundled assets and source ZIP. [Accepted behavior, artifacts and remaining scope](docs/SNAPSHOT154B.md).

# Historical delivery records

## Earlier release: build 160 (Rust port)

Internal snapshot149a delivers fixed1973-file source and matched embedded-assets/source packages. Accepted observations cover149a Sound object identity and normalized desktop input, retained141b Loadout editing and148a DesktopSurface startup. Java160 construction evidence remains explicitly versioned138a. [Scope, artifacts and limits](docs/SNAPSHOT149A.md). The complete game port remains in progress; direct visual approval is false.

## Earlier release: build 160 (Rust port)

Internal source snapshot136a delivers placement previews, animated LiquidSource graphics and bounded Fi APIs. The real same-version local desktop/server join and one construction are accepted; this does not establish Java-server or complete multiplayer compatibility. All1955 fixed source files have a matched embedded-assets build/source ZIP. [Exact scope and delivery](docs/SNAPSHOT136A.md). The complete game port remains in progress.

## Earlier checkpoint: 134c

Menu/Call bridges, text editing, editor terrain rendering and Chat focus have exact versioned130a?134c acceptance. This one1952-file fixed-source delivery has a matched embedded-assets build/source ZIP. Final desktop134c builds successfully; byte-identical non-desktop sources reuse134a workspace/server evidence. [Exact scope and delivery](docs/SNAPSHOT134C.md). Full game compatibility remains in progress.

## Earlier checkpoint: 129a

Production/defense bars and logic editing retain their accepted128a/128b observations; the bounded GlobalVars script bridge and startup have actual129a records. This single delivery has1946 fixed-source paths, a matched embedded-assets build and source ZIP. [Exact versioned scope and delivery](docs/SNAPSHOT129A.md). The complete game port remains in progress.

## Earlier checkpoint: 126c

Unit Boost/selection, GroundZero Objective and supported-mod content-error menu gates passed actual126c runs. Historical126b GC/API and126a desktop/network scopes retain their versions. The fixed1937-file source includes the locked Boa GC patch and both upstream licenses. [Exact acceptance and delivery](docs/SNAPSHOT126C.md). Root and embedded-assets builds are126c.

## Earlier checkpoint: 125e

The original ItemTurret ammo hover bar is restored. Actual Salvo ammo0/30/26 and proportional orange fill passed the960-frame run. One source file changed over125d. [Scope, evidence and delivery](docs/SNAPSHOT125E.md). Root and embedded-assets builds are125e.

## Earlier checkpoint: 125d

The fixed1902-file desktop/server source integrates campaign lifecycle UI and shared Console APIs. [Actual versioned acceptance and delivery](docs/SNAPSHOT125D.md) distinguishes125d campaign observations from125a API/schematic and125c Sector runs. Root and embedded-assets builds are125d; this checkpoint does not claim full campaign or API parity.

## Earlier checkpoint: 124b

Six actual native Console expressions read live objects and confirmed reversible Rules, Content id and retained Unit mutations. The fixed1890-file source includes shared objects, child paths and ordinary F8 dispatch. [Exact acceptance and delivery](docs/SNAPSHOT124B.md). Prior123g Console NOT_SENT and save/load/Join records retain their original scopes. Root and embedded-assets builds are124b.

## Earlier checkpoint: 123g

The fixed1884-file desktop/server source integrates shared runtime objects and PayloadSource continuation. Actual save/quit/load restored Quasar IDs297..301, with new production distinguished; the Join page opened without a click crash. [Exact runtime acceptance and delivery](docs/SNAPSHOT123G.md). Console read/write commands were NOT_SENT; no native Console pass is claimed. Root and embedded-assets builds are123g.

## Earlier checkpoint: 122c

Quasar shield interiors are transparent with working hover bars, and the main-menu Join page stayed open in actual122c runs. The fixed1859-file desktop/server source includes Ability references, shield composition, mod-atlas load order and Host/Menu/Schematic owners; event/save semantics and successful server connections remain unverified. [Actual runtime acceptance, delivery and remaining scope](docs/SNAPSHOT122C.md). Root and embedded-asset builds are 122c.

## Earlier checkpoint: 117e

Fixed 1856-file source built for desktop and server. Actual Maze construction/copper transport, minimap and developer performance display passed the recorded 760-frame run. A subsequent review of existing 115t movement captures measured zero core-panel drift; 117e retains that repair. Root and embedded-asset builds are 117e. [Scope, evidence and remaining work](docs/SNAPSHOT117E.md).

## Earlier checkpoint:115u (wheel direction; conveyor item geometry)

Exact6-file increment over115t. Graphics-list wheel down/up verified by actual framebuffer/OCR. Conveyor item size restored to original5 world units; carried-item visual acceptance remains pending. Hover-preview dimensions, core anchor drift and turret fidelity remain unresolved. Root/bundle115u. See [scope and evidence](docs/SNAPSHOT115U.md).

## Earlier checkpoint:115t (Join crash fix; core projection correction)

Exact3-file increment over115s. Join first-click with actual settings reaches the server browser and exits normally. Core projection source fix is included, but visual acceptance is pending; turret-detail work is not included. Root/bundle115t. See [scope and evidence](docs/SNAPSHOT115T.md).

## Earlier checkpoint:115s (Builder runtime and real network build/save)

Exact52-file increment over115r. Fixed workspace check and desktop/server builds passed. Actual loopback Maze build, Evoke factory/release/continued runtime, both saved worlds and natural exits0/0 accepted. This is not complete AI behavior approval. Active-Quit Connection closed notice remains a known UI issue. Root/bundle are115s; no new wrapper native. See [115s scope and evidence](docs/SNAPSHOT115S.md). Earlier FPS/resize/native records retain their original dates and scopes.

## Earlier checkpoint:115r (sprite batching and frame pacing)

Exact two-file increment over115p: consecutive equal-state sprite batching and real cap deadlines. Fixed check/build and actual focused cap/VSync UI plus visible Wasteland world passed with natural exit0. Cap120 displayed78.5FPS, not120FPS; no unfocused-baseline speedup multiplier. Root and bundle are115r, with no new wrapper native. See [115r scope and evidence](docs/SNAPSHOT115R.md). Earlier records retain original dates/scopes.

## Earlier checkpoint:115p (performance FPS, drag and resize)

Fixed115p check/build and actual performance UI acceptance passed: true Developer enable, presentation FPS while simulation stays paused, +/- buttons, title dragging, wheel scaling and same-profile geometry restoration. Installed root and delivered bundle are115p. No new wrapper native or campaign run. See [115p scope and evidence](docs/SNAPSHOT115P.md). Earlier records retain original dates/scopes.

## Earlier checkpoint: 115c (fixed source and accepted native scopes)

Fixed115c check/build passed. The actual1100-frame original build/save/reset/load plus cached CopperWall route and separate160-frame Planet/Research-return route passed. Root EXE is115c; the delivered bundle remains114c. No115c Campaign Launch was run. See [115c scope and evidence](docs/SNAPSHOT115C.md). Earlier records below retain their original dates/scopes.

## Earlier checkpoint: 114c (source and accepted runtime milestone)

Fixed114c workspace check/build passed. The actual Campaign entry/Universe progression and existing840-frame build/save/reset/load baseline passed on the same EXE; root and bundled installations now match114c. SpawnWave, SetRule, Cutscene and darkness connections are implemented. See [114c scope, evidence and remaining work](docs/SNAPSHOT114C.md). Earlier checkpoint sections below retain their original dates and scopes.

## Earlier checkpoint: 114b (source-only)

固定114b源码已通过全工作区检查；未发布114b可执行版本。当前可运行产物仍为112。113c已到战役选择与科技树，但进入零号地区仍缺 `spawnwave`、`setrule`、`cutscene`，正在实现。见 [114b范围与证据](docs/SNAPSHOT114B.md)。

# Mindustry Rust port

**Unfinished full-port project: snapshot112 Windows source checkpoint.**

**Source implementation:** this fixed checkpoint integrates original-reference UnitGroup membership, shared ConsumerRef ownership, target/logic/weapon/payload references, actual-frame effect dispatch, transport initialization and placement/builder-plan/build-turret paths. Its full offline/locked workspace check and desktop build passed. [Fixed-source scope](docs/snapshots/snapshot112-source-scope.md) separates compiled implementation from actual behavioral coverage.

**Actual native acceptance:** one necessary 840-frame run passed the existing construction/save/demolish/reset/load/post-load-demolish route on112. Root inspected the restored Duo and subsequent demolition frames. The eight accepted109b UI files are byte-identical; earlier109b editor and109a staged-startup acceptance remain separately dated, not repeated or relabelled112. Specialized new-family behavior, full gameplay and original-UI fidelity remain unfinished.

See [exact checkpoint and evidence](docs/SNAPSHOT112.md), [source inventory](docs/PORT_STATUS.md), [asset staging](docs/ASSETS.md), and [licenses](NOTICE). File associations are not completion percentages. Executables and generated assets remain separate local deliverables.
