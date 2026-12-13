# 逐文件人工验收记录

> Historical document retained from snapshot05a. Its feature, ownership and approval statements describe that published snapshot, not diagnostic43. Current checkpoint limits and changed module-chain review status are documented in WIP43.md.

审批人：主线程 `/root`。官方基准：`19a0f40d44514f4802a8b79770456e7e32e34da0`。当前仅批准以下六个文件；其余自动来源关联全部保持 `partial`。

| 官方源码 → Rust 实现 | 源码对照范围 |
| --- | --- |
| `core/src/mindustry/graphics/Layer.java` → `crates/mindustry/src/graphics/layer.rs` | 全部 35 个 `f32` 层级常量逐项核对；包括已校正的 `OVERLAY_UI = 120.0` 和原表达式偏移。 |
| `core/src/mindustry/graphics/Lod.java` → `crates/mindustry/src/graphics/lod.rs` | 初始值、`disable` 恢复、缩放比、1.4 / 0.8 阈值、0.2 淡变宽度、clamp 和 `1 / 255` 比较逐行一致。 |
| `core/src/mindustry/type/Category.java` → `crates/mindustry/src/type_/category.rs` | 10 个枚举的顺序、`ALL`、prev/next 环绕、名称与原名 serde 表示全部核对。 |
| `core/src/mindustry/input/PlaceMode.java` → `crates/mindustry/src/input/place_mode.rs` | 5 个枚举的原顺序与语义全部核对。 |
| `core/src/mindustry/world/meta/BlockGroup.java` → `crates/mindustry/src/world/meta/block_group.rs` | 12 个枚举的原顺序和 `anyReplace` 中恰好 8 个 true 分支全部核对。 |
| `core/src/mindustry/type/SectorDifficulty.java` → `crates/mindustry/src/type_/sector_difficulty.rs` | 6 个难度值及 0 / 3 / 5 / 8 / 10 / 13 阈值逐项一致，已确认公开模块纳入 build06。 |

主线程已确认 `crates/mindustry/src/lib.rs` 的 `pub mod graphics`，以及 `graphics/mod.rs` 的 `pub mod layer` / `pub mod lod`，不是仅在磁盘上存在未编译的文件。

三个新增枚举的模块链与 re-export 也由主线程实际核对；并经 `git show 16051693` 确认与首次 check10 / build02 已编译快照逐字节一致。Layer / Lod 的实现哈希未改变；主线程再次核对 graphics 模块新增其他子模块后，这两个模块的纳入路径仍保持不变，并批准仅更新模块链哈希。

必要编译证据：`cargo check --workspace --offline --locked`；日志 `target/verification/workspace-check-09.log`，`exit_code=0`。日志 SHA256：`463d3edb2b0563d1dbec89fed1b7cce86da5263a91eefa33365cbe4686f25284`。正式快照的验证记录由仓库同步负责人保存。

提交前最终快照追加通过同一 check 命令（`workspace-check-10.log`，SHA256 `80e467fe91f538338c2d66725176cb19f9562c4f43cfb479eb00e6410d5549c5`）和 `cargo build --workspace --offline --locked`（`workspace-build-02.log`，SHA256 `9a237b62181baf5e503a1380f931974d31e924c526c7909ce4d793fc44bb8e46`），两者均 `exit_code=0`。这次只更改桌面图标路径，已审批的 Layer / Lod 及模块链内容未变。

第二阶段快照采用 check14（SHA256 `9ca08c1792eaad01eac52835ab8ca7992431aa3755040452372d077730a3cd3b`）和 build06（SHA256 `49542f3bf910d28328ea9565d30ff435fe2b541fc02fccba37b8336e5482abc8`），均 `exit_code=0`。579 个源码与 Cargo 文件的快照记录 `target/verification/snapshot-02.sha256` 哈希为 `8e2c563e37a004ffb0665b8a232a6c45e5afe809916d6f65d14257cc14de2cb0`；它包含未接入模块树的文件，不声称 579 个路径全被编译，实际编译范围以 build06 的 Cargo 模块树为准。

精确的官方源码、Rust 实现、模块链文件 SHA256 和审批证据保存在 `port-reviews.json`。扫描器核对当前内容与记录一致后才将对应条目标为 `ported`。

第三阶段沿用同六项审批，没有新增 `ported`。已在不可变 `snapshot03-src` 核对六个实现文件 SHA256 全部与原审批一致；按主线程授权检查新增子模块后的原公开路径仍存在，仅更新模块链哈希。633 个源码与 Cargo 文件快照元数据 SHA256 为 `431fd276b0df3dc07dbc0e845fb0f44a92fb96b57458b53efc7f2119d71a4edb`；它不代表所有路径均被编译。隔离 `snapshot03-check.log` SHA256 为 `810faf51b82b9dd8112b273bb7467538abf3d3b7e0214ac43a73c1dc01bee395`，`snapshot03-build.log` 为 `882a10e4f02f684cc61394b5ea012fff2ae621d59602566f7f3eb68eb570d545`，两者均 exit0；命令使用 `--manifest-path target/verification/snapshot03-src/Cargo.toml --workspace --offline --locked --target-dir target/snapshot03`。

第四阶段仍仅沿用上述六项批准。按主线程本次明确授权，已核对不可变 `snapshot04a-src` 中六个实现文件的原 SHA256 均未变化，公开模块与 re-export 路径仍成立，仅更新模块链哈希。最终以实际 `cargo build --manifest-path target/verification/snapshot04a-src/Cargo.toml --workspace --offline --locked --target-dir target/snapshot04a` 的成功结果为编译证据（60 秒，exit0）；日志 SHA256 `aa92de614afa93c51cf5d96ca0b16d887e3dded67ec2403acbc4c213a9c2c21e`。686 路径快照元数据 SHA256 `4bac60c64ffb50b71dd3968ba9e55520e0d7dde24129a11ed5278b105b178180`；不是所有路径均被 Cargo 编译，也没有把基础 source04 的 check 冒称为 source04a 的独立 check。

这六项只证明上述常量、纯 LOD 变换与枚举的逐文件移植，不证明整个图形模块、输入、建造、战役、前端 UI 或游戏功能已经完成，也不证明尚未接入模块树的其他 Rust 文件通过编译。

第五阶段仍无新增批准。不可变 `snapshot05a-src` 中六个原实现SHA256全部未变，已按主线程授权核对公开模块链，只更新链文件哈希。最终实际 build 使用 `--manifest-path target/verification/snapshot05a-src/Cargo.toml --workspace --offline --locked --target-dir target/snapshot05a-final`，`snapshot05a-build.log` exit0、1m11s，SHA256 `fbd00af4bb9e5a143607ee92a2a6a0f6fe915f051448a6d8fe159c5f923da319`。731路径快照元数据SHA256 `b489b719060fa5529e521d6e84e9690b673baa8f7411ce23e79802ee27e47f82`。Battle18的实际交火证据只更新功能矩阵，不自动把武器/实体/地图等文件标成 `ported`。
