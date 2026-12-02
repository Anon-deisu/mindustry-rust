# 逐文件人工验收记录

审批人：主线程 `/root`。官方基准：`19a0f40d44514f4802a8b79770456e7e32e34da0`。当前仅批准以下两个文件；其余自动来源关联全部保持 `partial`。

| 官方源码 → Rust 实现 | 源码对照范围 |
| --- | --- |
| `core/src/mindustry/graphics/Layer.java` → `crates/mindustry/src/graphics/layer.rs` | 全部 35 个 `f32` 层级常量逐项核对；包括已校正的 `OVERLAY_UI = 120.0` 和原表达式偏移。 |
| `core/src/mindustry/graphics/Lod.java` → `crates/mindustry/src/graphics/lod.rs` | 初始值、`disable` 恢复、缩放比、1.4 / 0.8 阈值、0.2 淡变宽度、clamp 和 `1 / 255` 比较逐行一致。 |

主线程已确认 `crates/mindustry/src/lib.rs` 的 `pub mod graphics`，以及 `graphics/mod.rs` 的 `pub mod layer` / `pub mod lod`，不是仅在磁盘上存在未编译的文件。

必要编译证据：`cargo check --workspace --offline --locked`；日志 `target/verification/workspace-check-09.log`，`exit_code=0`。日志 SHA256：`463d3edb2b0563d1dbec89fed1b7cce86da5263a91eefa33365cbe4686f25284`。正式快照的验证记录由仓库同步负责人保存。

提交前最终快照追加通过同一 check 命令（`workspace-check-10.log`，SHA256 `80e467fe91f538338c2d66725176cb19f9562c4f43cfb479eb00e6410d5549c5`）和 `cargo build --workspace --offline --locked`（`workspace-build-02.log`，SHA256 `9a237b62181baf5e503a1380f931974d31e924c526c7909ce4d793fc44bb8e46`），两者均 `exit_code=0`。这次只更改桌面图标路径，已审批的 Layer / Lod 及模块链内容未变。

精确的官方源码、Rust 实现、模块链文件 SHA256 和审批证据保存在 `port-reviews.json`。扫描器核对当前内容与记录一致后才将对应条目标为 `ported`。

这两项只证明常量和纯 LOD 变换的逐文件移植，不证明整个图形模块、GPU 渲染、前端 UI 或游戏功能已经完成，也不证明尚未接入模块树的其他 Rust 文件通过编译。
