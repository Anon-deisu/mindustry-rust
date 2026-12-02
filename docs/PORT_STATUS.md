# 逐文件移植状态

由 `python tools/port_inventory.py` 生成；本表不是游戏功能验收报告。

- 上游：https://github.com/Anuken/Mindustry
- 固定提交：`19a0f40d44514f4802a8b79770456e7e32e34da0`
- 上游跟踪文件：4265
- 本地源码状态：{'matching': 4265}
- Java 源文件：871（包括平台入口、工具和上游测试源码）
- Rust 源文件：727
- Rust 盘点范围：`explicit_snapshot`（`target/verification/snapshot05a-src.json`）
- 未移植：316；部分移植：549；逐文件验收通过：6

`partial` 仅表示 Rust 文件通过 `// Source: ...` 声明了对应实现，不代表完整功能或编译通过。
Rust 文件来源关联不等于被 Cargo 编译：未接入 `mod` 树的文件也只记录为 `partial`。
`ported` 必须有绑定上游及 Rust 文件 SHA256 的人工验收记录；不由文件存在、编译或映射数量推断。
非 Java 文件保留为 `reference_only`，不计入 Rust 源码完成率。
包级/通配来源说明：3 条，单列为 `non_file_source_references`，不展开为逐文件映射。

| 上游模块 | Java 文件 | 未移植 | 部分移植 | 验收通过 |
| --- | ---: | ---: | ---: | ---: |
| android | 2 | 2 | 0 | 0 |
| annotations | 18 | 14 | 4 | 0 |
| core/ai | 30 | 4 | 26 | 0 |
| core/async | 4 | 0 | 4 | 0 |
| core/audio | 5 | 0 | 5 | 0 |
| core/content | 15 | 1 | 14 | 0 |
| core/core | 13 | 4 | 9 | 0 |
| core/ctype | 4 | 0 | 4 | 0 |
| core/editor | 28 | 23 | 5 | 0 |
| core/entities | 139 | 51 | 88 | 0 |
| core/game | 21 | 0 | 21 | 0 |
| core/graphics | 40 | 24 | 14 | 2 |
| core/input | 6 | 1 | 4 | 1 |
| core/io | 28 | 17 | 11 | 0 |
| core/logic | 36 | 4 | 32 | 0 |
| core/maps | 34 | 3 | 31 | 0 |
| core/mod | 24 | 11 | 13 | 0 |
| core/net | 15 | 8 | 7 | 0 |
| core/root | 2 | 1 | 1 | 0 |
| core/service | 3 | 0 | 3 | 0 |
| core/type | 34 | 4 | 28 | 2 |
| core/ui | 84 | 47 | 37 | 0 |
| core/world | 258 | 72 | 185 | 1 |
| desktop | 7 | 6 | 1 | 0 |
| ios | 1 | 1 | 0 | 0 |
| server | 2 | 2 | 0 | 0 |
| tests | 10 | 10 | 0 | 0 |
| tools | 8 | 6 | 2 | 0 |

完整逐文件路径、内容哈希、建议目标与实际 Rust 关联见 `port-manifest.json`。
建议目标只是分工导航，实际关联以源码注释为准。
