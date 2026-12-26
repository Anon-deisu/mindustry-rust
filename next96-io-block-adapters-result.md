# next96 IO Block adapters

## Scope

This task replaces Block ordinal use at IO/runtime boundaries with the retained `ContentRef` contract agreed with `next84_datapatch_lifecycle`. Serialized fields remain their original numeric IDs and byte layouts. No Cargo, tests, game launch, or Git commands were run.

## Implemented

- `crates/mindustry/src/io/save_version.rs`
  - Introduced `StoredTile` / `StoredTiles`, containing only undecoded map scalar fields and wire `ContentId`s. Reading a map no longer constructs live `Tile` objects without a content owner.
  - Introduced `WireBlockPlan`; decoded team plans retain `WireObject` until installation.
  - `ContentHeader::map_object` maps `WireObject` through the temporary save mapper. Team-plan runtime writing emits `plan.block.id()` only at the wire boundary.
- `crates/mindustry/src/io/save_legacy.rs`
  - Legacy and current entity-region team rows now contain `WireBlockPlan`, including legacy integer configs.
- `crates/mindustry/src/io/world_entity_io.rs`
  - Team-plan installation remaps raw IDs, binds Block objects through the actual `BlockStore`, resolves entity configs, and only then creates the runtime `BlockPlan` / `Rc<Object>`.
  - Team-plan writing retains the existing i16 wire representation.
- `crates/mindustry/src/io/building_save.rs`
  - Existing Building and BuildPayload serialization resolve `building.block` with `World::resolve_block`, never by `reference.id()` membership lookup.
  - Captured maps convert existing tile references into raw wire IDs; `save_data` comes from the original retained Block bodies.
  - Family codecs receive retained Block references (or their original base `&Block` when initialization requires it). Logic definitions use `object_id` and a short Definition borrow.
  - Payload content decoding uses the mapped current Block reference; Unit and other content preserve their existing numeric representation.
  - Logistics read/write/finalization use the captured BuildingRef (`read_state_for`, `write_state_for`, `finish_logistics_read_for`), and item/liquid remapping mutates that object's state.
  - Construction state creation receives the real air reference.
- `crates/mindustry/src/io/map_io.rs`
  - Map preview CachedTile construction uses real air references; minimap calls use retained references.
  - Map decode remains raw until World tile/placement APIs bind current content.
  - Map patch context shares the DataManager-owned `content_array_fix` handle.
- `crates/mindustry/src/io/save_runtime.rs`, `crates/mindustry/src/io/network_io.rs`
  - PatchContext uses the existing DataManager `Rc<Cell<bool>>` rather than a separate flag.
- `crates/mindustry/src/game/schematic.rs`, `crates/mindustry/src/game/schematics.rs`
  - `Stile.block` is a real `ContentRef`; construction requires one.
  - Schematic power/requirements/core queries accept `BlockStore` or retained-reference callbacks.
  - Read APIs accept `BlockStore` and bind mapped configs before runtime installation.
  - Write APIs resolve original Block names through the same store; only serialized IDs use `ContentRef::id()`.
  - Explicit schematic `contentMap` mapping affects Content / Block values and nested arrays, matching TypeIO's source distinction: TechNode and UnitCommand do not use that explicit mapper.
- Authorized shared-file narrow edits only:
  - `io/entity_save.rs`: BuildPayload wire Block ID emits `.id()`; no CommandTarget hunk changed.
  - `io/building_sync.rs`: turret definition membership uses original Block `object_id()`.

## Frozen API handoffs

- Schematic readers: registry followed by `&BlockStore`, then `Fn(&ContentRef) -> SchematicBlockKind`.
- Schematic writers: registry followed by `&BlockStore`.
- Schematic consumer migration is owned by `next84_datapatch_lifecycle/typeio_block` and the designated UI/runtime owners.
- Defense provider contract, agreed with its owner:
  - `write_state(&Building, output)`;
  - `state_revision`, `write_payload_state`, `read_payload_state_into` receive `&ContentRef`;
  - `create_payload_state` receives the original `&Block` alongside the Building;
  - `read_state_mapped` receives original `&Block`, an item-ID resolver, and a `PayloadContent` resolver.
- Payload codec provider contract: `&ContentRef` and `FnMut(ContentType, ContentId) -> Option<PayloadContent>`; implemented by the payload family owner.
- Cargo provider contract: `state_revision(&ContentRef)` and `create_state(&ContentRef)`; existing Building-based read/write APIs stay unchanged.
- Minimap provider contract: `block_minimap_color(..., &ContentRef)` and `map_color_for(..., &wall, &floor, &overlay, team)`.

Defense and Cargo provider implementations were still being migrated by their owning agents at this report's initial write; this adapter uses the frozen contracts above. The IO leaf does not edit their files.

## Source comparison

- `reference/Mindustry/core/src/mindustry/io/SaveVersion.java`
- `reference/Mindustry/core/src/mindustry/io/versions/LegacySaveVersion2.java`
- `reference/Mindustry/core/src/mindustry/io/versions/ShortChunkSaveVersion.java`
- `reference/Mindustry/core/src/mindustry/io/MapIO.java`
- `reference/Mindustry/core/src/mindustry/net/NetworkIO.java`
- `reference/Mindustry/core/src/mindustry/entities/comp/BuildingComp.java`
- `reference/Mindustry/core/src/mindustry/world/blocks/payloads/Payload.java`
- `reference/Mindustry/core/src/mindustry/game/Schematic.java`
- `reference/Mindustry/core/src/mindustry/game/Schematics.java`
- `reference/Mindustry/core/src/mindustry/io/TypeIO.java` (read-only comparison; owned by the TypeIO agent)

## Validation

Direct `rustfmt --edition 2024 --config skip_children=true` completed on the owned IO / Schematic files. Shared `entity_save.rs` and `building_sync.rs` were not whole-file formatted. Static searches verified the adapter's original Block lookups use retained references; remaining numeric lookups are decode boundaries.
