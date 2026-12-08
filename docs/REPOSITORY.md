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

# 仓库重建与同步

目标：<https://github.com/Anon-deisu/mindustry-rust>，默认分支 `main`。

## 从零开始

- 重建前远端提交：`09ad3de2723cd3edb33a8da45872014bd3e3a40b`
- 重建前远端树：`fe69981ddcd35d8dd6071201667e57715c22fa33`
- 原跟踪文件：3,635 个，全部从新索引移除。

新实现只以官方 Mindustry / Arc 为依据，不参考、不复用残仓代码。初始化没有检出或读取旧源码 blob；仅保留通过 SHA 验证的原提交和 157 个树对象，用于记录删除范围、衔接 Git 历史和非强制同步。新的 `crates/`、清单及工具从空工作树创建。

## 已完成的独立清空提交

用户要求先清空远端，已单独完成，不混入新移植文件：

- 清理时远端 `main`：`9807e23be02c947028d2e9ac0ec9e0afd4c2962e`
- 父提交：`09ad3de2723cd3edb33a8da45872014bd3e3a40b`
- 树：`4b825dc642cb6eb9a060e54bf8d69288fbee4904`，Git 标准空树，文件数 **0**。
- 核实时间：2026-12-02 22:26:45（Asia/Shanghai）。

GitHub API 以 `force: false` 更新；随后回读远端引用和提交，并通过 `git ls-remote` 核对一致。清理完成时，本地 `main`、`origin/main` 和索引对齐空树，新移植文件保留在工作区；首次 Rust 进度提交单独衔接此清理提交。

GitHub 的创建树接口拒绝空条目列表；清空提交直接引用标准空树 SHA。创建提交接口保留消息末尾换行，常规同步工具按本地原始消息提交以保持 SHA 一致。

## 首次 Rust 阶段快照（partial）

2026-12-02 完成首次冻结源码集成，工具链为 Rust / Cargo 1.94.0：

- `cargo check --workspace --offline --locked`：退出码 0。
- `cargo build --workspace --offline --locked`：退出码 0，构建耗时 33.06 秒。
- 未运行测试；本快照不代表完整游戏功能、UI 或运行行为验收通过。
- 506 个 Rust 源文件与 Cargo 清单/锁文件在 check 和 build 后逐个核对 SHA256 一致。
- 源文件路径 → SHA256 映射的规范 JSON SHA256：`0f1c99b711d9f2448309e89251d71f967fb18a6d1d11423c92ef7b4ecf8fb954`。
- check 日志 SHA256：`80e467fe91f538338c2d66725176cb19f9562c4f43cfb479eb00e6410d5549c5`。
- build 日志 SHA256：`9a237b62181baf5e503a1380f931974d31e924c526c7909ce4d793fc44bb8e46`。

本地证据位于 `target/verification/first-rust-source-snapshot-02.json`、`workspace-check-10.log`、`workspace-build-02.log`。这些构建输出不提交；实际源文件、`Cargo.lock`、逐文件状态清单随阶段提交保存。编译证据只覆盖加入 Cargo 模块树的代码，来源映射不等于编译或功能验证。

首次阶段已于 2026-12-02 23:08:20（Asia/Shanghai）回读远端核实：提交 `16051693ac722bc13ddb347aee82d1edf42668e7`，树 `c06f2176016dd20ab3e037bf87c31cb2ed1004a6`，526 个文件，父提交是独立清空提交。首次阶段提交未被修改。

## 第二阶段快照（partial）

- 最终构建：`cargo build --workspace --offline --locked`，`workspace-build-06.log`，37.70 秒、退出码 0。
- `workspace-check-14.log` 的 check 为退出码 0；其后的模块导出调整以最终 build06 的源码快照为准。
- 579 个源码/Cargo 文件逐个核对，与 `target/verification/snapshot-02.sha256` 一致。该清单 SHA256：`8e2c563e37a004ffb0665b8a232a6c45e5afe809916d6f65d14257cc14de2cb0`。
- build06 日志 SHA256：`49542f3bf910d28328ea9565d30ff435fe2b541fc02fccba37b8336e5482abc8`。
- 原生可执行文件 SHA256：`dbd586c0cfd136a20c92c0d80edae31dcb25d3537a599f7a0bbca72c09273151`。
- 同一可执行文件的 `menu-en-07`、`map-fork-08`、`map-maze-09` 隐藏窗口三帧运行均退出 0，并生成对应 PNG。日志记录实际 CPAL 设备与第一帧渲染；这仅证明这些启动/绘制路径，不证明完整交互、战役或所有游戏功能。
- 较早 `map-fork-05` 失败记录保留，不能将其改写为成功。

该阶段包含隐藏窗口 redraw 修复、真实单位 RGBA 图标和所有权边界文档等新增工作；完整范围仍以提交树及逐文件状态为准。Weapon 三个专用子类尚未接入本快照，不把待实施功能计入已完成。后续仍单独提交，不重写此前历史。

第二阶段远端已核实：`c269082a8fd5cb15322fdd9f8044cda92ace8833`，树 `5d3068d103f35670f0946ac059c288e152ff40ce`，602 文件，父 `16051693ac722bc13ddb347aee82d1edf42668e7`；核实时间 2026-12-02 23:34:09（Asia/Shanghai）。

## 第三阶段快照（partial）

- 精确来源：不可变 `target/verification/snapshot03-src/`，633 个源码与 Cargo 文件快照；不是“633 个文件全部已编译”。
- `snapshot03-src.json` SHA256：`431fd276b0df3dc07dbc0e845fb0f44a92fb96b57458b53efc7f2119d71a4edb`。
- 隔离 `cargo check --workspace --offline --locked` 14.21 秒，退出码 0；日志 SHA256：`810faf51b82b9dd8112b273bb7467538abf3d3b7e0214ac43a73c1dc01bee395`。
- 隔离 `cargo build --workspace --offline --locked` 50.99 秒，退出码 0；日志 SHA256：`882a10e4f02f684cc61394b5ea012fff2ae621d59602566f7f3eb68eb570d545`。
- 同一隔离可执行文件执行 `build-10` 的原版 `maze.msav` 真实输入事件：建成 4 个 conveyor、铜从 200 降至 196，拆除后回到 200；程序退出 0，过程截图及 InputTrace 留存在 `target/verification/`。可执行文件 SHA256 为 `4a9b0036abe7a6db9539a9794fcb96b25be3309b7063280f46dc9acb87e17a98`。

验收边界：这次没有捕获慢施工中间进度；Placement 的若干图标仍显示缺失资源；Duo 与 wave 战斗尚未验收；不代表 UI 或完整游戏已完成。后续 39-unit 内容扩展、BuildPlanRef 共享队列和新的 block icon 生成不属于本次快照，不能用本次运行证据证明它们。文件清单按明确 source snapshot/source root 生成，不读取之后继续开发的工作树版本。

同一隔离可执行文件的后续 `duo-11` 运行退出 101：trace 在 frame 9 记录 Duo 施工进度 `0.34285715` 与铜 188，随后 `RegionPart` 因尚未调用原加载流程而访问空 regions，触发减法溢出。该失败证据完整保留；它只补充捕获到一次施工中间状态，不证明炮塔/弹药/战斗链成功。缺失的 `load_drawers` 调用由后续实现修复，不倒记为第三快照已经修复。

`reference/` 是本地官方源码参考，`target/` 是构建输出，`dist/` 是打包输出，均不提交。`Cargo.lock` 随源代码提交。Python 缓存不提交。

原版资源通过 `python tools/port_inventory.py --stage-assets target/assets` 从锁定的官方资源准备，桌面启动器默认读取 `target/assets`，打包后通过 `--assets dist/assets` 指定资源目录。提交资源获取/校验工具、上游锁和授权说明，不提交这些生成目录里的大体积原版二进制。根目录没有需要提交的 `assets/`，不采用会误排除未来源码资源的全局 `assets/` 忽略规则。

## 第四阶段快照（partial）

主线程将本次 Git 发布唯一限域授权给 `inventory`；常规职责在本次发布完成后归还 `repository`，不新增第二个并行 Git owner。

- 精确来源为 `target/verification/snapshot04a-src/`，**686 个源码/Cargo 路径、682 个 Rust 文件**。元数据 SHA256：`4bac60c64ffb50b71dd3968ba9e55520e0d7dde24129a11ed5278b105b178180`。
- 基础 source04 的 check/build 均 exit0；最终 source04a 由此基础加 manifest 明列的四个 overlay 组成：`graphics/block_renderer.rs`、`desktop/src/renderer.rs`、`content/turret_drawers.rs`、`content/mod.rs`。除此之外逐项一致。
- 最终隔离 build：`snapshot04a-build.log`，60 秒，exit0，SHA256 `aa92de614afa93c51cf5d96ca0b16d887e3dded67ec2403acbc4c213a9c2c21e`。source04 check 不代称为 source04a 的 check。
- 最终 exe：11,458,048 字节，SHA256 `b63e345fda7236b54d12f53be0824a9b5e38bf6695619be199a17de517208d9f`。
- 原生 Duo14 使用此 exe 与原版 maze 地图，真实输入运行190帧、exit0。Duo 施工花费35铜；核心库存165后取出30到玩家、库存135；再投15到炮塔，玩家余15、炮塔ammo30。主线程已查看供弹和Conveyor选择画面并核对trace。
- Duo / Conveyor 图标已修；20个环境方块图标仍missing。运行中 enemies=0、bullets=0，未证明开火、伤害或波次。随机seed来自系统时间且未记录，不称确定性回放。
- 来源清单为525 partial / 6 ported / 340 unported；仍仅原六项批准。字段/类名/格式表不是功能完成证据。

提交使用独立 `GIT_INDEX_FILE`：从第三阶段父树保留非源码文件，所有源码/Cargo 路径严格取上述686项不可变字节，再纳入明确的阶段文档与清单。未执行 `git add .`、未 checkout、未回滚或删除工作树后续修改；`reference/`、`target/`、`dist/`、凭据和未批准工作区工具改动不进入提交。单父为远端第三阶段 `b3bd60da3185d11ad14e76302dfd4e397fe688d8`。最终同步以 `force:false` 更新并回读远端 ref、commit、完整 tree 的文件路径与 blob SHA。

本节记录发布内容与验收依据；实际发布 SHA 由对应提交和远端分支确定。本地精确审计/回读结果保存在 `target/verification/fourth-rust-{source-audit,published}.json`，不将提交自身 SHA 硬编码进自身形成循环。

## 第五阶段快照（partial）

- 父提交：`f2917e2ef375d6f0f6d20b49da6020c1cfb3d274`，第四次进度发布已由主线程独立核验。
- 精确来源：不可变 `target/verification/snapshot05a-src/`，731 个源码/Cargo 路径（727 个 Rust 文件）。元数据 SHA256：`b489b719060fa5529e521d6e84e9690b673baa8f7411ce23e79802ee27e47f82`；每一项按元数据 SHA256 核对，不读取继续开发中的根工作树源码。
- 基础 snapshot05 的 `workspace-check-28.log` 为 exit0；最终 05a 由基础 730 路径加元数据列出的裂纹生成/模块声明/renderer 三项 overlay 组成。基础 check 不代称为 overlay 后的 check。
- 最终隔离构建 `snapshot05a-build.log`：71 秒，exit0。先前 `snapshot05a-build-aborted.log` 是中止尝试，不纳入通过证据。
- 最终 exe SHA256：`f8f0d77a0b51b6eee2fb7c553d2a8b535db485be9941e1ccf52e0108da25160f`，12,165,632 字节。
- `battle-18-run.json` 使用同一 exe、原版 maze 地图和真实输入运行 4,200 帧，exit0；主线程已看 3850 帧 PNG 并核对关键日志，确认 Duo 真实击杀以及双方伤害这一窄战斗链。
- `battle-17` 首次 HP 150→141 的命中后因缺裂纹资源退出，失败记录保留，不改写为完整通过。05a 与 battle18 是后续独立修复证据。
- 仍有 20 项原图标缺失；未完成全部功能或 UI 验收。运行 seed 来自系统时间且未记录，不声称确定性回放。

此次使用独立 `GIT_INDEX_FILE` 固定不可变源码，再纳入明确的 snapshot-scoped 文档/清单；不会 `git add` 根移动树、checkout 或回滚其他代理的修改。后续 OpenJDK formatter 及其他新 leaf 不在此源码快照，新增的 OpenJDK 许可与 NOTICE 工作树改动留待对应源码发布，不能提前混入本次已验实现。提交与远端同步仍为单父、`force:false`，发布后核对 ref/commit/完整 tree 路径及 blob SHA。

## 验收删除范围

使用路径级信息核对原文件删除与新文件加入，不读取旧实现：

```powershell
git diff --cached --name-status --no-renames
git ls-tree -r --name-only HEAD
```

不要对重建前提交执行内容 diff 或 `--stat`：本地没有旧源码 blob，这类命令会触发 Git 按需下载。

## 同步流程

1. 主线程完成源码和必要构建验收后，统一暂存并建立单父提交；父提交必须是远端当前 `main`。
2. 使用未签名提交和 UTC 作者/提交者时间，以便 Git Data API 精确复现提交对象。
3. `python tools/sync_repository.py` 只读检查本地提交、远端 `main` 和替换树。
4. `python tools/sync_repository.py --publish` 上传完整新树，不使用旧 `base_tree`；树与提交 SHA 必须和本地一致，随后以 `force: false` 更新 `main`。需要显式代理时可附加 `--proxy http://127.0.0.1:10808`，不修改全局网络配置。
5. 再读远端 `main`，核对实际提交 SHA；只有这一步通过才记录“已同步”。

同步工具仅访问目标仓库的 `api.github.com` 接口。认证从 Git Credential Manager 读入内存，不输出或写入凭据。远端分支有新进展时，先核对并重新整理父提交，不覆盖远端历史。

当前同步结果以远端分支和验收记录为准；初始化完成不代表完整游戏移植完成。

## Proposed unfinished source checkpoint diagnostic43

This checkpoint is prepared from fixed diagnostic43 bytes, not the moving working tree. Workspace check failed (13 errors); no new native executable is approved. See `WIP43.md`. Publication SHA must be recorded only after root approval and remote tree verification.

Root runnable-artifact policy: keep `Mindustry.exe` and its launcher on the local workspace, excluding the binary from Git. Only replace it after a successful new build and verified native startup; retain the old executable otherwise. Startup alone does not prove complete game/UI fidelity.


## Snapshot89a fixed source checkpoint

Parent is published snapshot81c `a6fb437c2666e75ffa4b1f0d81179d919ea4e7f7`. Candidate source is the exact1,664-file snapshot89a manifest; non-source history and unchanged licensed/vendor metadata are inherited from that parent. Base89 workspace check and desktop build passed, and its actual Maze save/liquid routes passed. Exact89a adds only two read-only inspection overlays and has a successful desktop build. Its new Mod-family results are separately recorded, never inferred from base89. See `SNAPSHOT89A.md`. This preparation uses a separate Git index and does not itself commit, update refs or push. Publication is established only by root approval and complete remote-tree verification.
