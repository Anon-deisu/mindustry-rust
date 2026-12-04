# UI 图案垂直错位：snapshot89a 坐标链只读审计

## 结论

**现有两张截图中的大幅相对偏移来自 UI 的不同绘制/布局契约，不来自公共 Camera、DPI 投影或 UV 顶底方向。不能给全部 Sprite、Glyph 或 NinePatch 加一个全局 Y 补偿。**

1. 主菜单把源 `Icon` 的 drawable 当成 `Text(FontKind::Icon)` 提交；它对齐的是 glyph-layout 高度，不是图案 bitmap 的中心。现有六行图案比相邻中文高 **16.5–17.5 物理像素**。源码已有正确 `GlyphDrawable` 消费路径。
2. 内容详情标题把 48×48 的图案和一行标题都按行顶端放置，而原 `ContentInfoDialog` 中二者属于默认垂直居中的同一 Table 行。截图图案中心比标题低 **25 物理像素**；图案实际中心与当前 Sprite 几何预测完全一致。
3. 独立发现三项较小/条件性源差：`Image.layout` 的局部整数取整未处处保留；NinePatch 线性采样缺原半 texel 内缩；Sprite 普遍套用 atlas trim，而原 `Draw.rect(TextureRegion)` 不套 trim。它们不能解释本次两张截图；详见后文适用条件。

本次只读源码、锁定上游、现有截图与运行记录；只新增此报告。未修改源码、运行游戏、Cargo、测试或 Git。

## 证据版本

- 审计源根：`target/verification/snapshot89a-src/`，下文 Rust 行号均相对此根。
- 安装记录：`root-artifact-89a.json`；EXE SHA256 `e8444789d43b617ea835fa61b172a6d70032f6aaaf037d0933f49807e696e069`。
- 源清单 SHA256：`7858aa99370e2527d50373766009191f958e7b00e17729f699abfa0276b40b27`。
- 固定 Mindustry：`19a0f40d44514f4802a8b79770456e7e32e34da0`；固定 Arc：`7445105cd2683daf5b9ac7033ebb07265d3e814d`。
- 截图不是本轮新运行：`native44a-menu.png` 来自 snapshot44a；`native82-router-corrected-details.png` 来自 diagnostic81。相关代码保留的证据如下，因此可用于本轮定位，不能称为本轮 snapshot89a 新视觉验收。

| 对比 | 结果 |
|---|---|
| snapshot44a 与 snapshot89a `ui/fragments/menu_fragment.rs` | 字节相同，SHA256 `75ef782f30cc819d91d9e588fb339e1a0537d54678a5930a3721f1e982155dbd` |
| snapshot44a 与 snapshot89a renderer 的 `glyph_drawable`、`text_glyphs` | 两个函数全文相同 |
| 两版 `desktop/font.rs` | 唯一差异为 `icon_glyph(name)` 改用 `icon_font(name)`；菜单本路径直接 `Text(FontKind::Icon)`，不调用该函数 |
| diagnostic81 与 snapshot89a `ui/dialogs/content_info_dialog.rs` | 字节相同，SHA256 `9458ff3db75aff9b1e6022e9d6adfeeb69936edda11e1b225a0bef279fea06ce` |
| diagnostic81 与 snapshot89a `desktop/renderer.rs` | 字节相同，SHA256 `325abe0661a29723f9485ef640fe631c5beb9b2964ec8abe7a478a543c5a36e7` |

## 1. logical → physical → clip → texture 的实际链

### 1.1 尺寸与投影

- `desktop/main.rs:492` 用 `LogicalSize(config.width, config.height)` 建窗口。
- `main.rs:686–690` 向 `Ui::resize` 传 **物理** `window.inner_size()`，并传 `s = window.scale_factor() × ui_scale`。
- UI 布局直接使用物理宽高；原 48、70 等 UI 尺寸在布局阶段乘 `s`。不是先绘制整个逻辑 UI 再额外做一次 DPI Camera 投影。
- `main.rs:1940/2117` 的 `Camera::project` 处理当时已经提交的世界/菜单背景命令；`main.rs:2157` 才调用 `draw_context_ui` 追加 UI。
- `native_ui_scene.rs:365–373` 在提交 UI 前重置 draw state、`transform = Mat::new()`、Z transform 和 blend。UI 不携带世界 Camera 位移。
- `renderer.rs:342` 顶点映射为 `p = M × position`，`clip = 2p / physical_viewport − 1`。对于 UI，`M = I`；没有附加半像素或常数 Y 位移。
- 光标入口 `main.rs:728` 只做一次 `y_bottom = physical_height − y_top`。截图 capture 对 framebuffer 做垂直翻转以保存 top-left PNG，这不会改变图案相对标签的位置。

例：逻辑 900×700、DPI 1.5，已有日志与 PNG 均为 1350×1050。70 UI 单位菜单行高为 105 物理像素；截图六行重复间距正是 105，而不是 70 或 157.5。没有 DPI 漏乘/重复乘造成这两种相对错位的证据。

### 1.2 Sprite 与 UV

`renderer.rs:1586–1607` 对 Sprite 计算：

```text
sx = requested_width / original_width
sy = requested_height / original_height
x0 = center_x − requested_width/2 + offset_x*sx
y0 = center_y − requested_height/2 + offset_y*sy
quad_size = (packed_width*sx, packed_height*sy)
```

`renderer.rs:2150` 的矩形顶点按左下、右下、右上、左上排列；`renderer.rs:1991` UV 相应为 `(u,v2),(u2,v2),(u2,v),(u,v)`。`upload:2102` 上传图像原 RGBA 行序；源 PNG 第一行在 `v≈0`，因此顶部顶点取 `v`、底部取 `v2` 是相符的。无图案顶底倒置或几何中心平移项。

### 1.3 NinePatch

- `renderer.rs:1716–1760` raw `.9.png` 仅去掉 1px 控制框，UV `[1/W,1/H,(W−1)/W,(H−1)/H]`；原尺寸改为 `(W−2,H−2)`。
- `renderer.rs:1763–1810` 物理 Y 分割是 `[y, y+bottom*s, y+h−top*s, y+h]`；UV Y 顺序为 `[v2, v2−bottom/H, v+top/H, v]`，每行交给 `quad` 时再对应顶/底。
- 上下 split 没有颠倒。这个路径不施 Sprite 的 atlas trim 偏移。
- Scissor `renderer.rs:2160–2175` 仅 round 截取矩形，影响边缘可见性，不移动保留下来的像素。内容标题离 clip 顶边 15px，72px 图案完整，截图没有顶边裁掉的情况。

## 2. 截图定量：菜单图案高，而几何锚点正常

`native44a-menu.png` 为 1350×1050。读取原 PNG、用纯 Python `zlib/struct` 解码并计算亮白像素 bounding box（RGB 各通道 ≥220，最大最小差 <15）；坐标按 PNG top-left。图案 ROI 为 x145..200，标签 x210..349，各行独立取样：

| 行 | 图案 Y bbox | 图案中心 | 中文 Y bbox | 中文中心 | 图案−中文 |
|---|---:|---:|---:|---:|---:|
| 开始游戏 | 230..262 | 246.0 | 252..274 | 263.0 | −17.0 |
| 数据库 | 329..373 | 351.0 | 357..379 | 368.0 | −17.0 |
| 地图编辑器 | 435..478 | 456.5 | 462..484 | 473.0 | −16.5 |
| 模组 | 539..583 | 561.0 | 567..588 | 577.5 | −16.5 |
| 设置 | 644..688 | 666.0 | 672..694 | 683.0 | −17.0 |
| 退出 | 749..792 | 770.5 | 777..799 | 788.0 | −17.5 |

`ui/fragments/menu_fragment.rs:242–257` 的第一行数学中心是 PNG y=262.5，后续 +105。`menu_fragment.rs:445–466` 的图案与中文 **提交同一个 Y 中心**；区别是图案被提交成 `Text(FontKind::Icon)`。

原 `MenuFragment.java` 的按钮接收 `Drawable icon`；原 `Fonts.java:315–332` 的 `getGlyph` 将 bitmap 按如下契约画入 rectangle：

```text
bitmap_bottom = trunc(rect_y + rect_h/2 − bitmap_h/2)
```

snapshot89a 已有同样的 `GlyphDrawable` 实现（`renderer.rs:1840–1860`），`ui/styles.rs:72–78` 的 `Drawable::Icon` 正在用它。反之，当前菜单的 Text 路径经过 `renderer.rs:1931–1950`：

```text
top = input_center_y + glyph_layout_height/2
baseline = top − cap_height
bitmap_bottom = baseline − glyph_offset_y − bitmap_height
bitmap_center − input_center
    = glyph_layout_height/2 − cap_height − glyph_offset_y − bitmap_height/2
```

最后一式不是 0；字体图案的 glyph-layout box 与 bitmap 不同。该路径选择本身足以解释“所有菜单图案一致偏高”，不是修改中文 baseline 的理由。应由 UI owner 恢复图案 drawable 契约；无需调整投影。

## 3. 截图定量：内容标题缺同一行的垂直居中

原 `ContentInfoDialog.java:45–48`：

```java
title1.image(content.uiIcon).size(iconXLarge).scaling(Scaling.fit);
title1.add("[accent]" + content.localizedName + ...).padLeft(5);
```

Table/Cell 未指定 top；原 `Table.java:1257–1262` 将较矮 element 在 rowHeight 中居中。`Image.java:81–103` 对 fit 后图案在自己的 bounds 内居中并截断局部 offset。

snapshot89a `content_info_dialog.rs:2099–2101` 图案 size=48；`2889` 取得行顶 `Y`，`2985–3005` Text 用 `[x,Y] + TOP`；`3014–3023` Sprite 用中心 `[x+size/2,Y−size/2]`。`row_height=max(...)` 只影响下一行，不回头居中已经提交的本行元素。

于是同顶对齐的两种尺寸中心差为：

```text
image_center_y = Y − 48s/2
label_layout_center_y = Y − label_height/2
image is lower by (48s − label_height)/2
```

现有 `native82-router-corrected-details.png`：

- 彩色标题图案 bbox `(555,123)..(626,194)`，中心 `(590.5,158.5)`。
- 标题金色像素 bbox `(636,122)..(793,145)`，中心 `(714.5,133.5)`。
- **图案低 25px**；按 visible height=24、image height=72 的半高差预测约24px，剩余1px是栅格/字体内部边界，不是大幅变换误差。
- 更直接的几何验证：`pane()`（1865–1883）使 pane 顶部为 `1050−72×1.5=942`（bottom-left）；`Y=942−10×1.5=927`；图案中心=`927−36=891`，即 PNG 几何 y=159。实际图案覆盖 top-left 像素 y123..194，像素中心平均158.5，正好是 `[123,195)` 的72px图案，没有向上/下额外漂移。
- `native82-router-corrected-region.atlas.txt` 给出 `size=[32,32] original=[32,32] offset=[0,0]`。源图 alpha bbox=完整32×32；UI fit=72/32=2.25。**该实例不存在 trim 差或上下透明留白造成的中心偏移。**

修复应先算整行高度，再以原 Cell/Table 中心契约放置图案和标题，包含 console 两行标题；不能以固定“图案上移25px”替代布局。

## 4. 其它源差的精确适用范围

### 4.1 Image fit 的整数位置：小于1物理像素

`ui/menu_builder.rs:897–925` 与 `native_ui_scene.rs:664–685` 居中 fit 使用浮点半差。原 `Image.layout` 用 `trunc((container_h−image_h)/2)` 再加 actor y。对于普通 fit（非负半差），两者误差为 `[0,1)` **物理像素**；不是16或25px。非整数DPI、奇偶图案尺寸会暴露清晰度差。原 Table 自身还会 `Math.round` actor bounds（Table.java:883–892）；这也属于个位像素级取整合同，不是全局Y校准。

### 4.2 Sprite 全局应用 trim：真实条件性差异

锁定 Arc `TextureRegionDrawable.java:42–45` 调 `Draw.rect(region,center,w,h)`；固定提交的 `Draw.java:377–378` 转发直接矩形；`SpriteBatch.java:375–465` 根据请求 width/height 和 region UV 构造顶点，**未读取 AtlasRegion.offsetY/originalHeight**。Rust Sprite 却统一采用第1.2节 trim 式。

若 atlas 有 packed height `Hp`、original height `Ho`、bottom offset `oy`，请求高 `h`，Rust 的实际 quad 中心偏移为：

```text
delta_y = h * (oy + Hp/2) / Ho − h/2
```

因此非对称 trim 确实会造成图案条件性偏上/偏下，也会改变实际大小。它与“不trim的普通 TextureRegion 绘制”和“显式 AtlasSprite 原尺寸恢复”应分清。当前 root 两个证据：菜单走字体 bitmap；router offset0且Hp=Ho，因此此项贡献均为0。应另有 trim 证据后单独验收，不能把它当本轮大偏移的解释。

### 4.3 NinePatch 半 texel：采样边缘差，不是中心平移

固定 Arc `NinePatch.java:286–296` 在线性过滤时对 **可拉伸的分片轴** 做半 texel 内缩。snapshot89a `nine_patch` 使用精确 split 边界 UV，缺该内缩。它可造成接缝/边缘混色，但9块几何仍覆盖同一个 bounds；不是全图案16/25px位移。应独立处理采样质量。

## 5. 最小验收路线（本轮未执行）

1. **菜单六行 route**：复用 `native44a-menu-run.json` 的900×700、zh_CN、相同DPI设置；由 root 运行待验EXE。对照六行图案中心与行中心，不靠字符 baseline 调图案。旧证据 `native44a-menu.png`。
2. **彩色Sprite+标题 route**：复用 `native82-router-corrected.events` 和原 fixture/data-dir，frame100取 `router-details`。保留同一32×32 Mod源图。验收相同header row的图案与标签居中、下方描述行不漂移；另开console两行标题验证不是固定dy补丁。
3. **微取整 route**：在已能打开的同一详情/菜单上复核1.0/1.5倍率及奇数尺寸窗口。主布局错位修复不应依赖某一倍率。只有此时再看 <1px Image trunc、NinePatch边缘采样，不与主问题混验。

原截图 SHA256：

- `native44a-menu.png`: `4c76482e8928d8128928dab35e2e7f55b9a1017e782695cf1d96e220b7646c2e`
- `native82-router-corrected-details.png`: `7f3813d07eaca7a0689b657dfd9b9847bf364bb5509dfc089715590e201a6a72`
- `native82-router-corrected-region.png`: `25f92688bc56f19bf4d45ad072a75851f1576951337b4fba4d8da4028ecd89c0`

最终修复 owner：`/root/ui`。本报告不修改字体、GPU投影或图案源资产。
