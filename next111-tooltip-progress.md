# next111 — Tooltip / 消费图案接线

## 原版依据

- `docs/upstream-lock.json` 锁定 Arc `7445105cd2683daf5b9ac7033ebb07265d3e814d`。
- 此版管理器为 `arc.scene.ui.Tooltip.Tooltips` 内嵌类，不存在独立 `TooltipManager.java`。完整原文另存 `docs/tooltip-source-7445105cd2.java`，未改 reference。
- 此版消费图案来自 `StatValues.stack` / `ReqImage`，并非 `ItemImage`。原 `StatValues.withTooltip` 仅在桌面注册 tooltip / HandCursor，点击保留原 `!content.isHidden()` 判断。

## 已落地路径

1. `crates/mindustry/src/arc/scene/ui/tooltip.rs`
   - actor 持有稳定 listener identity，clone 不按文本或 content ID 合并。
   - `instant=true`、`always=false`、`allowMobile=false`；显式 scene attachment 独立于可见性及外部句柄存活。
2. `crates/mindustry/src/arc/scene/ui/tooltip_manager.rs`
   - 原 `initial/subsequent/reset = 2/0/1.5` 秒调度；`enabled/always`、按住输入及移动端进入条件。
   - 原初始 alpha `.2` / scale `.05`；显示保留当前值、清旧动作。`animations=false` 仍 `.1` 秒显示，开启时 `.5/.15` 秒；隐藏追加 `.2` 秒 fade/scale，下一 act 执行 remove，保留原 SequenceAction 顺序。
   - 原 `Interp.fade`；边界顺序为先下方、低于 `7` 切上方，再左/右/上边界。偏移 `15/19` 不随 UI scale 放大。
   - origin 来自目标 actor 中心，显示期间不跟随鼠标；仅未挂父容器的 mouseMoved 重新定位。
   - 非可触摸 overlay 不参与 scene hit；原黑色 `.8` 背景、`4 × scale` margin、默认字体，Table 子 Label 局部 bounds 取整；沿既有 DrawList transform 缩放，不改 globalY。
   - pointer/button 分离的 touch focus；目标离场立即移除，与仅隐藏时的 hide 动画区分。
3. `crates/mindustry/src/arc/scene/event.rs`
   - 原 HandCursorListener 的 mouse pointer、enabled、target/from ancestor disabled 条件及 exit restore；scene 重命中覆盖父层隐藏/移除与 modal 出现。
4. `crates/mindustry/src/ui/fragments/building_consumption.rs`
   - `Requirement::with_content` 建立 listener，实际可见 link 发布同一 stack bounds；`Requirement::drop` 通知 detach。
   - 未给原无监听器的 raw liquid ReqImage 增加 tooltip；没有改变消费有效性谓词、数值、布局或 BuildingRef/ConsumerRef provider。
   - 按 production_playable 的授权窄接线，在 `make_static` 开头排除 `reference.is_item_explode()`：原 `ConsumeItemExplode.build` 为空，不能继承 ItemFilter 的需求展示。
5. `crates/mindustry/src/ui/fragments/placement_fragment.rs`
   - `consumption_tooltip_targets()` 输出已绘制 actor。
   - `consumption_hand_cursor_at()` 直接复用 `hit_at -> Hit::Consumption`；与内容点击使用同一图案/数量 stack hit，不是另画 label 命中区。
6. `crates/mindustry/src/ui/mod.rs`
   - 唯一 `Ui.tooltips` manager，`Ui.hand_cursor` listener；原 textProvider 样式。
   - `resize` 提供真实 viewport / UI scale；`update(delta_seconds)` 使用已有原生帧真实秒，暂停游戏仍更新。
7. `crates/desktop/src/native_tooltips.rs`、`main.rs`、`native_ui_scene.rs`
   - 现有 native `pointer_button` 分发五种鼠标键，`ui_input` 分发鼠标移动；现有 WindowEvent match 接 CursorLeft / FocusLost / Touch。
   - 真实触点先进入共同 pointer，再做 config/inventory/modal 覆盖判断。
   - 现有 `draw_context_ui -> draw_game_ui` 后发布真实布局 targets；最终 overlay 阶段提交 tooltip 容器。无另一个输入循环、计时器线程或 renderer。
   - 移动端不注册消费 tooltip；原内容点击代码不变。

## 当前实际可达性与范围

- **现有 building hover 面板不能持续在自身内部悬停。** `PlacementFragment::update_building_hover` 每帧清当前世界悬停目标；鼠标进入面板/UI 即阻止 world hover，随后隐藏消费 links。锁定 Java `PlacementFragment.hovered()` 同样在 `Core.scene.hasMouse` / `topTable.hit` 后返回 null。此轮保留该原算法：原生输入可命中已绘制 ReqImage、进入 manager 并提交其动画，但下一次父面板隐藏会发出 exit。没有伪造“固定位置字幕”或擅自把上次 Building 永久保留来制造持续悬停。
- manager 当前实现文本 provider；旧 database/mod/schematic 等局部 tooltip 绘制未迁移。消费是首个接入唯一全局 manager 的真实 provider。
- 通用多触点的 per-pointer hover 集合未完整移植；touch focus 已按 pointer/button 区分。消费入口按原版只在桌面注册，使用鼠标 hover。

## 审核 / 执行

- 默认子代理独立审核原源码、消费 provider 及 manager/native 窄接线；已按审核修正 SequenceAction 移除时机、显式 detach、触点坐标及 touch focus。
- 未运行 Cargo、tests、native 或 Git；未改快照。
- 尝试只格式化新增文件时 `rustfmt` 不在当前 PATH；未执行格式化。
