# Snapshot115c exact source scope

Parent114c: `f385ab7de5b2ea658ead3514c445ca0927fb423b`. Frozen source manifest SHA256: `44d2badee7c4713972e0e227db4dfb547891a2c25f358e0485b914a7b1d373b9`.

Physical source paths and all hashes match: **1790 paths**, **1224 Rust files**.
Compared directly with the published114c tree: **10 added, 64 modified, 0 removed, 1716 unchanged**.
Exact path lists are in [snapshot115c-source-scope.json](snapshot115c-source-scope.json).

The inherited wave115 integration contains nine lanes: editor, planet graphics, world renderer, logic, unit chassis, network, world cache, logistics drawing and defense drawing. Its original merge report is retained. Subsequent compile-lifetime/type corrections and the115c ResetEvent resource-scope correction are bound by the fixed manifest's layer records. The final115c source differs from failed115b in `crates/mindustry/src/io/save_runtime.rs` only. Complete116/117/118 work is excluded.

Check/build passed on this immutable1790-path source. Native scopes are the original840-frame baseline plus a same-process CopperWall cache segment (1100frames total), and a separate160-frame Planet/Research/return route without Launch. See [../SNAPSHOT115C.md](../SNAPSHOT115C.md). Prior114c Campaign evidence retains its original time and scope;115b's first-frame startup panic remains a failure.

This publication review read fixed source and existing records; it ran no Cargo, tests or native process and changed no live source/default index.
