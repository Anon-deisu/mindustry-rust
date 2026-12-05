# Native wheel / Arc scene contract

Pinned upstream: Arc 7445105cd2683daf5b9ac7033ebb07265d3e814d; Mindustry 19a0f40d44514f4802a8b79770456e7e32e34da0.

## Cause
115t desktop/main.rs pointer_scroll forwards winit LineDelta.y (wheel up positive) directly as UiInput::Scroll. The pinned SdlInput.java:84 calls queue.scrolled(-sx,-sy), while ScrollPane.java:199 adds sy to the downward scroll amount. Rust dialog, editor and placement panes retain that original addition. Thus native-to-scene conversion is missing.

## Central correction
Native event creates UiInput::Scroll { amount: -amount } once. Per-event horizontal scene amount is -horizontal. InputState.scroll continues accumulating original native amount so world zoom/rotation retain their original polled-axis semantics. No event accumulation feeds per-event scene input.

Pinned KeyboardDevice.java:64 (downloaded exact revision into this review directory) stores axes.scroll = -amountY. ChatFragment.java:82 uses this axis rather than scene sy. Thus ChatFragment converts the scene event back to the original axis using -amount; up still reveals older messages. The OS performance overlay likewise subtracts scene amount to preserve wheel-up enlargement and consumes input before world accumulation.

## Native up (+1) results
| Consumer | Value / operation | Result |
|---|---|---|
| Scene lists, editors, placement, item-selection | -1; scroll += amount*step | scroll offset decreases, earlier/top rows |
| Research / wave graph | -1; zoom -= amount*factor | zoom increases as upstream |
| Planet | -1; zoom += amount/10 | camera distance decreases as upstream |
| World zoom/rotation | InputState.scroll += +1 unchanged | original polled behavior |
| Performance overlay | change_zoom(-(-1)*0.1) | grows, unchanged |
| Chat | scroll_pos -= -1 | older entries, unchanged |

## Required later-layer adapter
117c contains the 119 MenuTree ScrollPane adapter, which alone already converted native signs. Its scroll_native entry is renamed scroll_scene and removes both extra minus signs, with paired Menus/UI callers. MiniMap passes scene amount directly to zoomBy, matching Java Minimap.java:71. Full Minimap zoom uses minus scene amount, matching MinimapFragment.java:124. These five-file adapters are separate from the 115t patch because those providers do not exist in the shipped115t. Apply both layers when integrating onto117c or descendants.

No global atlas, DPI, scene scale, world zoom speed, keyboard bindings, slider values, touch drag/pan or network behavior changed. Source package only; no Cargo/native/tests executed.
