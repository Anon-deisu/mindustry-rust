# 官方资源与发行布局

资源来源限定为 `upstream-lock.json` 固定的官方 Mindustry 提交。旧的 `Anon-deisu/mindustry-rust` 实现不作为源码、资源或行为参考。

## 校验与暂存

`reference/mindustry-tree.json` 是该提交的完整 Git tree，`reference/mindustry-head.json` 是提交元数据。本地官方文件放在 `reference/Mindustry/`。清单生成器计算每个本地文件的 Git blob SHA-1，并与官方 tree 比对；缺失项或内容不符项在清单中分别标为 `missing`、`mismatch`，不会被从总数中排除。

把官方资源准备到桌面程序的资产根目录：

```powershell
python tools/port_inventory.py --stage-assets target/assets
```

全部 2,874 个受版本控制的官方运行资源已经齐备。暂存同时按固定上游 `build.gradle` 的 `generateLocales` 规则生成 `basepartnames` 和 `locales` 两个构建索引；它们不在官方 Git 资源树中，不能只复制跟踪文件而遗漏。当前 `target/assets` 使用完整 `all` 配置。仅打包 Windows 所需资源时可以显式选择：

```powershell
python tools/port_inventory.py --stage-assets target/assets --asset-platform windows
```

这个配置只排除 `core/assets/icons/icon.icns`（macOS 应用图标），并在包清单的 `excluded` 列表保留其官方路径、blob 哈希和排除原因；不会改变全量源码清单或将缺失的官方文件标为已获取。默认 `all` 配置保留该图标。

资源仅从本地已校验的官方文件复制，不重新下载，不从残留仓库取文件，不重新压缩图片或转码音频。资源中有缺失或不符项时，本次暂存直接报出这些路径。

| 官方位置 | 资产根下的位置 | 用途 |
| --- | --- | --- |
| `core/assets/` | 原相对路径 | 地图、关卡、地图部件、语言包、字体、着色器、声音、音乐与图片 |
| `core/assets-raw/sprites/` | `sprites-raw/` | Rust 渲染器使用的原始 sprites；保持官方目录结构 |
| 仓库 `LICENSE`、`NOTICE` | `LICENSE`、`NOTICE` | 源码及资源来源说明 |
| 仓库 `docs/licenses/` | `docs/licenses/` | Arc 许可全文及许可证来源、内容哈希 |
| 清单生成器输出 | `upstream-assets.json` | 每个发行资源的官方路径及 SHA256 |
| `build.gradle:generateLocales` | `basepartnames`、`locales` | 官方排序及换行规则生成的索引；清单 `generated` 保存输入名称、生成器源码哈希和输出哈希 |

`target/assets` 是开发暂存目录，不提交二进制资源到源码仓库。发行打包时改用独立目录，例如 `--stage-assets dist/assets`，将资产目录与二进制一同提供，并附带 `docs/licenses/` 中的第三方许可。

## 桌面接口

桌面入口和渲染器采用 `--assets <资产根>` 约定；未指定时先查找可执行文件旁的 `assets/`（发行布局），找不到则回退到开发目录 `target/assets`。开发资源参数是 `--assets target/assets`。具体可运行状态由构建与运行验收记录确定。

官方 `core/assets/sprites/` 不是完整的构建后图集；游戏方块和单位图片主要位于 `core/assets-raw/sprites/`。当前资源布局直接提供原始 sprites，图集构建、采样、动画、光照、着色器和声音播放仍由各 Rust 模块逐项移植与集成。

## 许可文件

根目录 `LICENSE` 与官方 Mindustry `LICENSE` 字节一致；Arc 固定版本的 Apache-2.0 全文位于 `docs/licenses/ARC-LICENSE`。资源文件自身的署名、字体元数据和贡献者信息保持不变。暂存不等同于完成全部资源渲染或发行许可验收。
