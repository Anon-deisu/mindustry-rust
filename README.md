# Mindustry Rust

> **Current source is an unfinished checkpoint, not a runnable release.** diagnostic43 workspace check failed with 13 errors. See [WIP43](docs/WIP43.md) for exact scope and [compiler evidence](docs/snapshots/diagnostic43-check.json). The previously verified executable remains snapshot05a.

以 [Anuken/Mindustry](https://github.com/Anuken/Mindustry) 为基准的逐文件 Rust 移植。目标包含全部游戏功能和前端 UI；当前处于移植阶段，不是已完成的游戏发行版。

远端 `main` 已先单独清空：清理提交 `9807e23be02c947028d2e9ac0ec9e0afd4c2962e` 对应 Git 空树（0 个文件），保留原提交作为历史父节点。此后从零开始的新实现只参考官方 Mindustry 和 Arc，不复用残留实现。清理与后续同步记录见 `docs/REPOSITORY.md`。

## 工作区

- `crates/mindustry`：按上游包组织的核心实现。
- `crates/desktop`：原生桌面入口。
- `docs/PORT_STATUS.md`：自动生成的逐模块移植状态。
- `docs/port-manifest.json`：上游全部文件及 Java → Rust 关联清单。
- `docs/arc-manifest.json`：固定 Arc 依赖的完整文件与实现关联清单。
- `docs/PORTING.md`：来源标记和逐文件验收约定。
- `docs/FEATURE_MATRIX.md`：原版完整功能范围、现有证据与尚未完成/验证的行为。
- `reference/`：本地固定版本的上游参考与资源，不提交到此仓库。

Rust 工具链要求见根目录 `Cargo.toml`。必要构建检查：

```powershell
cargo check --workspace
```

编译通过只证明当前代码可编译，不代表游戏功能或 UI 已完成。运行与资源要求见 `docs/ASSETS.md`；实际完成范围以逐文件状态和验收记录为准。

首批进度已同步到 `16051693ac722bc13ddb347aee82d1edf42668e7`（check10 / build02）。第二阶段已通过 check14 / build06，原生隐藏窗口的英文菜单、`fork.msav` 和 `maze.msav` 均完成 3 帧运行并生成截图；此前 build03 的英文、中文菜单也已运行并经主线程查看画面。完整游戏与全部原版 UI 仍在实现和验收中。

第三阶段固定源码目录已隔离 check / build 成功。实际输入在原版地图上建造并拆除4个传送带，铜资源200→196→200；尚未捕获慢施工中间进度，方块选择 UI 存在缺失图标，Duo 战斗和波次未验收。这些局部结果不代表完整游戏已可玩。

同一快照的后续 Duo 运行捕获到一次施工中间进度，但因尚未调用原部件加载流程而退出101；该失败未被计作战斗功能通过，修复属于之后的工作。

第四阶段固定 `snapshot04a` 已构建成功：686 个源码/Cargo 路径中有 682 个 Rust 文件；871 个 Java 来源为 525 项部分移植、6 项验收通过、340 项未移植。真实输入已完成 Duo 施工（35 铜）、从核心取出30铜并向炮塔投入15铜（ammo=30）；Duo / Conveyor 图标已修复。仍有20个环境方块图标缺失，开火、波次与完整战斗尚未验收。

第五阶段固定 `snapshot05a` 已构建并完成4200帧原生窄交战：Duo真实开火击杀一名Dagger，炮塔与核心也受到还击。此前因缺少裂纹图退出的Battle17失败记录保留，裂纹生成修复后Battle18退出0。本次清单为727个Rust文件、549项Java部分移植、6项验收通过、316项未移植；包级通配注释不计逐文件覆盖。20个环境图标和3个效果实现仍缺，完整游戏与UI未完成。

仅 `Layer`、`Lod`、`Category`、`PlaceMode`、`BlockGroup`、`SectorDifficulty` 六个文件获逐文件验收；其他来源关联保持部分移植，且包含尚未接入编译模块树的文件。具体构建/运行结果见 `docs/FEATURE_MATRIX.md`，远端同步状态以 `docs/REPOSITORY.md` 和实际分支为准。

新工作目录获取固定官方源码和资源的步骤见 `docs/BOOTSTRAP.md`。

## 更新移植清单

```powershell
python tools/port_inventory.py
```

需要 Python 3.10+、固定官方提交的完整 Git tree/提交元数据及本地官方源码。清单覆盖全部上游路径，未下载的文件明确标为缺失。清单只盘点来源与实现关联，不执行测试；自动关联标为 `partial`，完整移植需要逐文件人工验收。

## 许可与来源

本项目移植自 Anuken 及 Mindustry 贡献者的原始实现，沿用上游 GPL-3.0 许可；完整文本见 `LICENSE`。第三方资源保持各自许可和归属，见 `NOTICE` 及资源中的说明文件。项目不是 Anuken 官方发行版。
