# Native editor DataPatch lifecycle host

## Implemented

- Added `crates/desktop/src/data_patch_editor.rs`.
- Added only `mod data_patch_editor;` to `crates/desktop/src/main.rs`.
- Added `Application::reload_editor_data_patches(Vec<PatchAsset>) -> io::Result<PatchReport>`.
- The synchronous `PatchWorldLifecycle` callback receives the current registry from DataPatcher and constructs RuntimeServices / UnitFrameContext from the original Application fields. This keeps the mutable patch registry borrow separate from each shared lifecycle registry borrow.
- Uses the original World, UnitWorld, CombatWorld, state, pathfinder, fog, players, effects, spawner, physics, renderer regions, minimap, network services, universe, settings and service. Only shared Rc service handles are cloned; no replacement state or World is created.
- Calls `World::set_block_on_tile` on the original TileRef with AIR, DERELICT and rotation 0, reproducing `Tile.remove() -> setBlock(Blocks.air)` through the real lifecycle.
- Calls the original state's DataManager `reload_patches`; returns its full PatchReport so warnings and unimplemented entries remain available.
- Uses actual editor visibility and camera viewport.

## Verification

- New file formatted successfully with rustfmt, edition 2024.
- Shared main.rs parsed successfully using rustfmt `--emit stdout --config skip_children=true`; it was not rewritten.
- No Cargo, tests, game execution, Git operations or EXE replacement performed. Compilation and runtime acceptance belong to the coordinated parent acceptance pass.

## Integration boundary

This is the native host API. The current repository has no MapAssets editor reload UI consumer; this implementation does not claim that UI invocation is connected.

Independent borrow/source review is assigned to `native_editor_host/borrow_review`; its findings will be recorded before final handoff.
