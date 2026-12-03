# Read-only canonical Block definition observation

## Implemented

Only two source files changed:

- `crates/desktop/src/inspection.rs`: new `Block(String)` inspection event and `trace_block` reader.
- `crates/desktop/src/main.rs`: one event-dispatch arm passing the actual `self.logic.world` and `self.content`.

The new input-script command is:

```text
75 block router
75 block port82-router-prism-router
75 block port82-replace-router
75 block port82-redeclare-router
```

Each command requests the exact canonical name, not a fixture-specific alias. It executes at that frame in the existing native inspection event loop, before the ordinary frame update, matching the existing atlas-observation timing. It does not place/select a block, change inventory/configuration, perform initialization, start flow sampling, or create content.

## Actual output

`[BlockDefinitionTrace]` emits a summary row with:

- `frame`, `requested`;
- `registry_block_count` from `ContentRegistry.count(Block)`;
- `world_block_count` from the live `World.blocks.len()`;
- `registry_lookup` from the typed Block ID map;
- `registry_match_ids` from the actual typed registration-name sequence;
- `world_match_ids` from the canonical Block definitions with that exact name.

Every matching canonical Block then emits a definition row with:

- its actual `id`, `reference().object_id()`, and `name`;
- `declared_subclass` separately from **`logistics`**, which is the Debug representation of the actual `World.logistics.definitions.get(id)` enum/payload, not a class-name inference;
- `requirements`, each tuple `(item_id, canonical_world_item_name, typed_registry_item_name, amount)`;
- `health`, `size`, `category`, `build_visibility`, `always_unlocked`;
- `has_items`, `item_capacity`, `has_liquids`, `outputs_liquid`, `liquid_capacity`, `liquid_pressure`;
- `timers`, `flow_timer`, `display_flow`, `building_cache_layer`, `no_side_blend`, `rotate`, `update`;
- `ambient_sound`, `ambient_sound_volume`.

Router therefore exposes its real `speed`. Conveyor and ArmoredConveyor expose real `speed`, `displayed_speed`, `push_units`, and both replacement fields. Conduit and ArmoredConduit expose real `pad_corners`, `leaks`, `bottom_color`, and all three replacement fields. LiquidRouter exposes `liquid_padding`. LiquidBlock and LiquidJunction are observed as their real payload-free enum variants plus the same canonical Block properties.

Conduit `flow_timer` reads its actual `TIMER_FLOW` constant; it is not inferred from the `Block.timers` capacity. Non-Conduit definitions have no Conduit flow slot and report `None`.

An absent name emits real empty match sequences and a `None` typed lookup, with no fabricated/default definition. This is the needed observation for the no-type replacement profile's absent prefixed name. A present base Block may legitimately have `logistics=None`; the observer does not label that as Router or any other subclass.

## Acceptance use

For the main Router profile, request `router` and `port82-router-prism-router` in the same process. For the no-type replacement profile request `router` and `port82-replace-router`; for explicit-type redeclaration request `router` and `port82-redeclare-router`. Compare registration totals with a no-Mod run of the **same frozen executable** to measure zero/+1 registrations; a single absolute count does not establish a delta.

The actual subtype/field rows establish definition state at the observed frame, not transport throughput. Existing physical build/transport/save input remains necessary for those separate claims.

## Checks performed

Both edited source files passed rustfmt parsing using `--emit stdout --config skip_children=true`, exit 0. A parallel read-only field/API review confirmed public paths, exact enum payloads, canonical item-name resolution, and the fixed Conduit timer slot. No Cargo, tests, game, Git, snapshot or root EXE operation was run.
