# ONE167a 构建交接

## 集成范围

以冻结的 ONE166a 为基线，合入 version_release167、patch_object_fields167、consume_liquid_base167、patch_turret_coolant167、dns_srv167 和 java_name_regex167 六个包。快照共 2,021 个源文件；相对基线有 17 个新增或修改路径，无删除。六包的清单、补丁及交接哈希见 manifest167.json 和 preflight167.json。

版本信息遵循官方 v160.8：Version 的 build=160、revision=8，界面版本字符串为 160.8。ConnectPacket 与服务端 Host 的网络 build 仍为 160，不修改线上协议。下一版 delivery 的 current-build 元数据应使用 release build 160.8；ONE166a 的历史验收记录保持不变，菜单显示仍待父任务验收。

## 冷却包与上下文

patch_object_fields167、consume_liquid_base167、patch_turret_coolant167 构成完整的 coolant 字段声明、读取和炮塔调用链。data_patcher.rs 以 5f97 最终 overlay（SHA-256 `15c69c55d8ce75c0eee7708b6082740b025dfca74a9c60ba6db31d8eacd08e70`）为基础，仅叠加 Field::TurretCoolant(_) caller 分支；没有以旧基线 overlay 覆盖该文件。其余 Bullet、动态属性和卸载还原逻辑均保留。

dns_srv167 修复 SRV 响应压缩名称边界；java_name_regex167 修复 ConnectPacket name-ban 路径中的 Java 正则子集处理。具体限制及存档加载差异见各包 handoff。

## 构建、修复与证据

首次 workspace check 因 DeclaredReadAssets 缺少 bullets 字段而失败，共报告 13 个相关错误。隔离快照仅在 crates/mindustry/src/modding/declared_assets.rs 增加该字段；唯一修复记录于 compile-repair167.json，补丁为 compile-fixes167.patch。首次失败日志和错误清单保留在 167-check-20261212T235721-* 文件中。

修复后按 `--offline --locked` 顺序执行 workspace check、desktop build、server build，三阶段均退出码 0，且逐文件 source_hashes 与本冻结快照完全一致。成功证据分别为 167-check-20261213T000052-evidence.json、167-desktop-20261213T000125-evidence.json、167-server-20261213T000458-evidence.json；没有重跑已通过阶段。成功 desktop SHA-256 为 `7147c2e95e8700e98f84b7cf70d15d45412a731ecd2b4c901b23c58bb9029342`，server 为 `bb00480dee34880cee9eb030bb18177b062b78a78937413d28228759274d835c`。

修复后已重生成 ONE167a-freeze.json、ONE167a-final.json、changes167.patch、preflight167.json、manifest167.json、receipt167.json。changes167-frozen.patch 保留首次构建前的历史冻结版本；最终补丁 changes167.patch 对应当前快照，compile-fixes167.patch 单独记录唯一编译修复。补丁已回放校验。根源码未漂移。未运行测试或 GUI，未安装、启动或发布。
