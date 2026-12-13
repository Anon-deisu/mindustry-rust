# UI 图案偏移：atlas / drawable 只读核查

## 范围

- 源码基准：`target/verification/snapshot89a-src/` 冻结副本。
- 资产基准：当前 `target/assets/`。
- 视觉证据：已存在的 `target/verification/ui-offset89a.png`，1350 × 1050；只读取，没有启动游戏。
- 对照：仓库 `reference/Arc`、`reference/Mindustry` 的现有 Java 源。
- 未改源码、未运行 Cargo、tests、游戏或 Git；仅写本报告。

## 结论

1. **当前普通 UI PNG 不经过 packed atlas trim：`target/assets/sprites/sprites.aatls` 实际不存在。** 冻结 renderer 的 `load_regions` 走 loose PNG 分支，`original = [width,height]`、`offset = [0,0]`、`uv = [0,0,1,1]`。对按钮背景、logo、checkbox、Discord 横幅，不能把共同的上下错位归因于 atlas `offsetY` 符号或重复 trim。
2. **菜单白图案不是 atlas sprite。** 它们由 `list.text(..., FontKind::Icon)` 提交，使用字体行高 / cap-height / baseline 路径；原版 `Fonts.getGlyph` 是按实际 glyph bitmap 在 Image bounds 中居中。此结论支持 `/root/ui` 的主定位，不需要改 PNG offset、全局坐标或普通文本基线。
3. **彩色内容标题有独立的同排布局问题。** ContentInfoDialog 把 48 × 48 图案与标题文字放在同一行，却只横向居中，文字 TOP 对齐行顶，图片中心为 `y - 24 * scale`。原版 Table 的两个 child 默认垂直居中。彩色图本身的 fit / UV 不是这里的错位来源。

## 1. 实际 atlas / PNG 元数据

冻结 `crates/desktop/src/renderer.rs`：

- 2202–2246：`load_regions`；2205 检查 `sprites/sprites.aatls`，不存在时读取 `sprites-raw` 与 `sprites`。
- 2236–2243：loose region 直接使用完整 PNG 尺寸，`original` 等于尺寸、`offset=[0,0]`、`raw_nine=sprite.nine_patch`。
- 2259–2269：`.9.png` 读取 border marker；剥掉四边 1 px 后宽高减 2，original 同步更新，UV 改为内圈，`raw_nine=false`。

以下数据由 Python 标准库解码实际 PNG 的 IHDR、IDAT（zlib 与 PNG filters），不是文件名推断。alpha bounds 是 alpha > 0 的闭开区间，坐标从图像左上起。

| asset | 原 PNG | 实际内容尺寸 | alpha bounds | 可见中心相对内容框中心 Y 偏移 |
|---|---:|---:|---|---:|
| `sprites/logo.png` | 768 × 107 | 768 × 107 | `[0,0,768,107)` | 0 |
| `sprites-raw/ui/logo.png` | 768 × 107 | 768 × 107 | `[0,0,768,107)` | 0 |
| `sprites-raw/ui/discord-banner.png` | 89 × 50 | 89 × 50 | `[0,0,89,50)` | 0 |
| `check-on.png` / `check-off.png` / `check-over.png` | 32 × 32 | 32 × 32 | `[0,0,32,32)` | 0 |
| `slider-knob.png` | 29 × 42 | 29 × 42 | `[0,0,29,42)` | 0 |
| `scroll-knob-horizontal-black.png` | 40 × 24 | 40 × 24 | `[0,0,40,24)` | 0 |
| `button.9.png` / `button-over.9.png` / `button-down.9.png` | 38 × 29 | 36 × 27 | `[0,0,36,27)` | 0 |
| `pane.9.png` / `wavepane.9.png` / `button-right.9.png` | 38 × 29 | 36 × 27 | `[0,0,36,27)` | 0 |
| `button-edge-4.9.png` / `flat-down-base.9.png` | 38 × 29 | 36 × 27 | `[0,0,36,27)` | 0 |

上述九宫格的黑色 marker（已经去掉角像素，从内容 0 开始计）均为：

- 顶边横向 stretch `[12,24)`；左边纵向 stretch `[12,15)`。
- `splits = [left=12,right=12,top=12,bottom=12]`。
- 底边 / 右边无 padding marker，因此 `pads=None`；renderer `MenuAssetSource::drawable_padding`（2041–2051）使用 splits。
- UV 为 `[1/38,1/29,37/38,28/29]`，即约 `[0.0263158,0.0344828,0.9736842,0.9655172]`。

这不是 1 px 上下多裁一行：有效纵向像素正好是原 PNG 行 1..27，两侧 border 各剥 1 px。

## 2. Sprite / NinePatch 数值路径

### 普通 sprite

冻结 renderer 1586–1604：

```text
sx = requested_width / original_width
sy = requested_height / original_height
x = center_x - requested_width/2 + offset_x*sx
y = center_y - requested_height/2 + offset_y*sy
draw_width  = packed_width*sx
draw_height = packed_height*sy
```

当前 loose UI metadata 有 packed=original、offset=0，所以化简为普通中心矩形，**没有额外 Y 平移，没有尺寸二次缩小**。

具体：`check-on` 放入 48 × 48 框，`sx=sy=48/32=1.5`，左下为 `(cx-24,cy-24)`，最终大小 48 × 48；中心仍是 `(cx,cy)`。Discord 横幅与 logo 同理。

`Drawable::Region`（冻结 `ui/styles.rs:32–46`）传入 bounds 中心与 bounds 尺寸，未自行重复应用 region.offset。原版 `TextureRegionDrawable.java:42–50` 同样把 bounds 中心与尺寸交给 Draw.rect；它的 `scale` 在 `setRegion`（63–67）影响 minimum layout size，不是每次 draw 的第二次 Y 缩放。

### UV 上下方向

冻结 renderer `quad`（1991–2008）把左下 / 右下映射到 `v2`，左上 / 右上映射到 `v`。PNG 的上行对应上传数组开始、UV=0；上述映射把 PNG 上行放在屏幕上边，正确。若这里上下反了会整张图片翻转，不是当前所有图案约十几像素向上平移。

### NinePatch

冻结 renderer `nine_patch`（1763–1812）：

```text
ys = [y, y + bottom*scale, y + h - top*scale, y+h]
vs = [v2, v2 - (v2-v)*bottom/height, v + (v2-v)*top/height, v]
```

以 `button` 放入 100 × 60 框、scale=1 为例，纵向边界 `[y,y+12,y+48,y+60]`。scale=1.5、框 150 × 90 时为 `[y,y+18,y+72,y+90]`。只有 border 厚度乘 scale，外框不再乘 scale；上下 border 对称。代码没有把 top/bottom 交换，也没有把 UI scale 乘两次。

`Drawable::Atlas` / `Tinted` / `FlatDown`（冻结 `ui/styles.rs:47–76`）提交同一 bounds 加一个 border scale。原版 `NinePatchDrawable.java:35–42` 只把 bounds 交给 patch，35–68 保留 patch padding/min-size 语义。

### Packed atlas 与旋转边界

- Rust `graphics/atlas.rs:43–71` 实现 UV flip 与 offset flip；packed metadata 进入 renderer 时未做第二次 top/bottom 转换（renderer:2212–2224）。
- 原版 `TextureAtlas.java:333–359` 的实际 AATLS reader 没有读取 rotate 字段；Rust 对这个二进制格式也没有读 rotate。
- 原版类本身确有 `AtlasRegion.rotate`、packed/original 字段（419–510），不能仅因为该字段在类里存在就认定当前资产有 90° packed rotation。
- 当前没有 AATLS，也没有被测 UI 的 trim/rotation，故旋转分支不解释 baseline 图。
- `MenuImage::Region`（冻结 `ui/menu_builder.rs:897–927`）用非九宫格 `nine_patch` 提交普通 region；其无 splits 分支直接拉伸 UV，不应用 trim metadata。当前 offset=0 时与 sprite 路径等价。**若另审带 trim 的 mod atlas，这两个通道须单独比对；不把这一潜在通道差异冒充当前问题。**

## 3. 菜单白色图案：现有截图的可见像素证据

冻结 `ui/fragments/menu_fragment.rs:446–453` 的桌面按钮图案使用 `list.text(glyph, center, scale, ..., FontKind::Icon)`。renderer 1900–1988 的文字路径使用 `layout_height` / `cap_height` 计算 baseline，再用 glyph.offset 放 bitmap；它不是 Image 的几何居中。

原版 `reference/Mindustry/core/src/mindustry/ui/Fonts.java:315–355`：

```text
cx = int(image_bounds.x + image_bounds.width/2 - glyph.width/2)
cy = int(image_bounds.y + image_bounds.height/2 - glyph.height/2)
Draw.rect(region, cx + glyph.width/2, cy + glyph.height/2, glyph.width, glyph.height)
```

冻结 renderer 已有对应实现：`glyph_drawable` 1840–1860。无需改变 atlas offset 或把普通文字基线整体下移。

对已有截图进行 RGB 各通道 >= 245 的白色可见区域统计，图案列 ROI x=[145,202)，标签列 x=[210,400)，每个按钮独立 y 区间：

| 按钮 | 图案白像素 bbox（左上坐标） | 白像素宽高 | 标签白像素 bbox | 图案中心相对标签中心 Y |
|---|---|---:|---|---:|
| play | `[162,231,184,262)` | 22 × 31 | `[215,252,315,274)` | -16.5 px |
| database | `[152,330,197,374)` | 45 × 44 | `[216,358,282,379)` | -16.5 px |
| editor | `[152,436,197,479)` | 45 × 43 | `[216,462,342,484)` | -15.5 px |
| mods | `[154,540,195,584)` | 41 × 44 | `[216,568,262,588)` | -16 px |
| settings | `[152,644,197,689)` | 45 × 45 | `[217,672,260,694)` | -16.5 px |
| quit | `[152,749,197,792)` | 45 × 43 | `[216,778,261,799)` | -18 px |

负值代表图案更高。这里明确是**可见白像素 bbox，不是完整 FreeType bitmap/cache 尺寸**；抗锯齿与不同字形会造成端点差异。六个按钮一致的方向和量级与 lead 的 glyph/Image anchor 定位一致，与当前 atlas offset=0 不相符。

## 4. 彩色内容标题：不要用白色 glyph 修法替代行布局

冻结 `ui/dialogs/content_info_dialog.rs`：

- 2094–2118：标题行依次包含 48 × 48 `Cell::Image` 与 `Cell::Text`。
- 2897–2907：只求 header_width 来横向居中。
- 2976–3005：文字 `[x,y]`，`LEFT|TOP`；并未先按行高给文字单独垂直居中。
- 3008–3035：图片按 fit 缩放，中心 `(x+size/2, y-size/2)`；48 高时是 `y-24*scale`。

原版 `ContentInfoDialog.java:45–47` 的 `title1.image(...).size(iconXLarge).scaling(fit)` 与 Label 是同一个 Table row；`Arc Cell.java:67` 默认 align=0，`Table.java:1257–1263` 无 top/bottom flag 时按 row height 垂直居中。

因此标题行高度 H=48*scale（文字更高时取两者较大），文字布局高度 L 时，原版的文字 top 应是 `row_top - (H-L)/2`；冻结实现却仍用 `row_top`。这会使彩色图案相对标题文字显得偏低。**图片自身 fit/offset/UV 均无需平移，修复责任是标题 row 的 child 垂直对齐。**

## 给 fix lead 的边界

- 白色独立 UI Icon：沿原版 GlyphDrawable / Image bounds 几何中心处理；不要用统一 magic Y 值。
- 彩色 atlas 内容图片：保留尺寸比例与原 anchor；检查同行 label 的 layout align，而不是强行改成字体图标。
- 普通文本、内嵌 emoji 仍属于文本排版，不把每个 `FontKind::Icon` / ContentIcons 使用点无条件替换。
- 本审计没有对普通字体基线提出改动，也没有提交源码修复。
