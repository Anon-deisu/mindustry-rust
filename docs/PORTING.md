# 逐文件移植与验收约定

目标是把固定版本的 Anuken/Mindustry 逐文件完整移植为 Rust，保留全部游戏功能、桌面前端 UI、数据格式和平台行为。局部模块实现或可运行的演示不等于完成。

## 源码基准

官方源码位于本地 `reference/Mindustry`，不提交进本仓库。固定版本见 `upstream-lock.json`。原远端只作为非强制推送的 Git 历史父节点，其残留实现不作为移植参考。`port-manifest.json` 以官方完整 Git tree 为准，包含每个文件的路径、大小和 Git blob SHA-1；本地内容与官方 blob 匹配后再附 SHA256。缺失或内容不符的本地文件明确记录，不从清单中排除。Java 文件另列建议 Rust 路径、实际关联文件与移植状态。

工作区主库为 `crates/mindustry`，桌面入口为 `crates/desktop`。核心包名与上游目录对应；Rust 关键字目录改为 `asyncs`、`modding`、`type_`。各模块可以拆分 Rust 文件，但必须保存逐文件来源。

## 实现来源

实现文件使用精确的上游仓库相对路径；合并实现可以写多行：

```rust
// Source: core/src/mindustry/game/Rules.java
// Source: core/src/mindustry/game/Gamemode.java
```

来源注释必须对应实际实现，不用于提前占位。生成清单：

```powershell
python tools/port_inventory.py
```

脚本只读取源码并更新清单，不执行测试、下载资源或改变 Git 状态。输入为 `reference/mindustry-tree.json`、`reference/mindustry-head.json` 和 `reference/arc-tree.json`；提交必须匹配已固定版本。Arc 依赖单列在 `arc-manifest.json`，不混入 Mindustry 的完成数量；Arc 来源注释使用 `// Source: Arc/arc-core/src/arc/...java`，目前只自动记录 `partial`，不自动批准任何依赖移植。可用 `--stage-assets <目录>` 额外复制已经校验的本地资源，详见 `ASSETS.md`。

只有显式传入 `--fetch-arc` 时，脚本才通过官方 GitHub API 补取指定依赖源码，例如：

```powershell
python tools/port_inventory.py --fetch-arc arc-core/src/arc/Settings.java
```

该命令使用 Git 配置的 GitHub 凭据，经标准输入传给 `curl.exe`，不写入文件或命令行；源文件按固定 Arc tree 的 Git blob SHA 校验后保存。默认清单扫描不访问网络。

`curl.exe` 不自动读取 Windows 注册表中的系统代理。需要使用系统代理时显式传入 `--proxy <代理URL>`；不修改 Git 或系统的全局网络配置。

发布快照有未提交的后续工作时，使用显式构建快照限制来源关联：

```powershell
python tools/port_inventory.py --source-snapshot target/verification/second-rust-source-snapshot.json
```

`--source-snapshot` 读取 JSON 的 `files`（路径 → SHA256），先逐项核对工作树内容，再只扫描这些路径中的 Rust 文件。清单内保留完整路径/哈希 allowlist 和快照标识；不会删除、修改或统计其他代理尚未提交的新文件。默认不传该参数时盘点当前工作树。

若当前工作树已有编译后续改动，使用仓库负责人保存并逐项核对的源码快照目录：

```powershell
python tools/port_inventory.py --source-snapshot target/verification/second-rust-source-snapshot.json --source-root target/verification/snapshot02-src
```

`--source-root` 只改变 Rust/Cargo 内容和验收哈希的读取位置；官方来源、锁定文件、验收记录及输出仍位于当前仓库。扫描不覆盖或回滚当前工作树。

## 状态

- `unported`：没有关联的 Rust 实现。
- `partial`：有声明对应来源的 Rust 实现，但未完成逐文件验收。
- `ported`：人工验收记录覆盖该源文件的全部行为，并且记录中的上游与 Rust 文件 SHA256 和当前内容完全一致。
- `reference_only`：非 Java 文件仅已盘点；不代表资产已发布或构建配置已迁移。

来源关联不等于文件被 Cargo 编译：尚未接入 `mod` 树的 `.rs` 同样可以有 `partial` 映射，但不能据工作区某次编译成功推断该文件通过编译。

`Source` 注释中的包级通配表达式（例如 `world/blocks/production/*.java`）只表示范围说明，不等于逐文件实现。扫描器将其显式记录在 `non_file_source_references`，不展开、不给这些 Java 文件增加 `partial` 映射。具体文件路径仍必须存在于固定官方树，拼写错误会使生成失败。第五阶段按此规则处理三条包级说明，没有修改不可变源码快照。

`port-reviews.json` 由验收负责人维护。每个完成项以完整 Java 路径为键，记录 `upstream_sha256`、`rust_sha256`（Rust 路径到 SHA256 的映射）、`module_tree_sha256`（确认纳入编译的模块链文件）、`reviewed_by` 和 `evidence`。`evidence` 应引用具体行为对照、必要构建或运行验收结果，不能仅写“文件存在”或“编译通过”。实现或模块链变动后旧哈希失效，应重新验收。

## 完成标准

1. 清单覆盖固定上游的全部源文件与资源，不把未移植模块排除出总范围。
2. 游戏规则、世界/方块、内容、实体/AI、逻辑、地图/战役、存档、网络、模组及各平台入口逐文件移植。
3. 渲染、输入、音频和全部前端 UI 与真实游戏状态相连，不以静态界面代替可用功能。
4. 数据与协议互操作依据固定上游实现核对，资源与许可证随发行物正确提供。
5. 必要的编译和实际运行验收完成后，才对完整游戏功能作完成结论。不运行无必要测试。
