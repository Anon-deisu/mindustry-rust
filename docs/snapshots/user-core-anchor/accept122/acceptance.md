# Core inventory anchor: retrospective native acceptance

The existing 115t captures **do show the inventory panel**. Direct image inspection on 2026-12-06 found the copper icon and `200` label in every `before`, `moving`, `after`, and `returned` capture from both `native115t-core-visible` (PID 2432) and `native115t-core-edge` (PID 16228). Both original runs exited 0. Earlier OCR extracted only the wave HUD and was insufficient to establish whether this panel existed. The historical partial records remain unchanged.

The existing native Win32 input records document D then A movement, with key down/up separated by real hold intervals. The player visibly leaves the core. The core moves left on screen as the camera follows; its inventory panel remains attached to its upper-right corner. `measure_existing.py` reads the original PNGs and independently matches a core-art patch and a copper-icon patch against the first capture. Coordinates are physical pixels with PNG y pointing down.

| Original run | Capture | Core translation | Inventory translation | Relative displacement |
|---|---|---|---|---|
| visible | moving | (-3, 0) | (-3, 0) | (0, 0) |
| visible | after | (-240, 0) | (-240, 0) | (0, 0) |
| visible | returned | (-261, 0) | (-261, 0) | (0, 0) |
| edge | moving | (-3, 0) | (-3, 0) | (0, 0) |
| edge | after | (-241, 0) | (-241, 0) | (0, 0) |
| edge | returned | (-261, 0) | (-261, 0) | (0, 0) |

Every template match has a unique best integer translation; equal-channel counts are retained in `existing-frame-measurement.json`, without claiming every shaded or interpolated pixel is identical. The `returned` label names the original capture after A input and does not mean the camera returned to its initial position. `native115t-core-pan` also shows the panel, but that sequence did not move the camera and is not dynamic anchor evidence.

## Source and interaction comparison

- Original `reference/Mindustry/core/src/mindustry/ui/fragments/BlockInventoryFragment.java:233` projects `(build.x + block.size * tilesize / 2, build.y + block.size * tilesize / 2)` into the screen. For ordinary cores, the panel's upper-left corner attaches to that point. The panel is attached to the core in the world, not to a constant screen coordinate.
- Original `InputHandler.java:2025` and Rust `diagnostic117e-src/crates/mindustry/src/input/desktop_input.rs:1006` require an interactable synthetic building with nonempty items. The core satisfies these conditions: the prior trace explicitly contains a team 1 core-shard with 200 copper.
- `BlockInventoryFragment.showFor`/Rust `show_for` toggles an already selected core off on a second click. A single click is the correct action.
- The player-click branch precedes the building branch. It only consumes the action within 11 world units if the player's carried item amount is greater than zero and no block is selected. The recorded `core-pan` trace has amount 0, and both native capture sets show that the click reached the inventory successfully.
- Rust `diagnostic117e-src/crates/mindustry/src/ui/fragments/block_inventory_fragment.rs:200` computes that same projected upper-right corner and places ordinary-core table y at projected-y minus table height.
- Rust `diagnostic117e-src/crates/desktop/src/main.rs:2467` retains the 115t repair: after camera follow/zoom/shake/pixelator establish `world_view`, it calls inventory `layout` using that exact projection, without a second inventory update or withdrawal timer pass.
- The scene draws this panel at `diagnostic117e-src/crates/desktop/src/native_ui_scene.rs:1439`. The method call spans lines; a search for the single-line text `inventory.draw` misses it.

## Disposition

Accept the **115t native movement scope**: on the two captured real player-movement sequences at 1350×1050, the visible 200-copper panel retained its relative anchor to the core at integer-pixel measurement precision. The correction is retained in 117e by source inspection. This retrospective record is not a new 117e native run and does not extend coverage to unrecorded zoom, shake, or pixelator configurations.

No game was launched, no production source was changed, and no extra build or test suite was run. There is no additional production patch to apply for this task.
