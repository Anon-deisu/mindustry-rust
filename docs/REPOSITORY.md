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

`reference/` 是本地官方源码参考，`target/` 是构建输出，`dist/` 是打包输出，均不提交。`Cargo.lock` 随源代码提交。Python 缓存不提交。

原版资源通过 `python tools/port_inventory.py --stage-assets target/assets` 从锁定的官方资源准备，桌面启动器默认读取 `target/assets`，打包后通过 `--assets dist/assets` 指定资源目录。提交资源获取/校验工具、上游锁和授权说明，不提交这些生成目录里的大体积原版二进制。根目录没有需要提交的 `assets/`，不采用会误排除未来源码资源的全局 `assets/` 忽略规则。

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
