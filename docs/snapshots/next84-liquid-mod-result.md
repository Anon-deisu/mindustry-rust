# next84: genuine liquid Mod classes

## Delivered
- Declarative LiquidBlock, Conduit, ArmoredConduit, LiquidRouter and LiquidJunction resolve to their actual LogisticsBlock subtype and canonical World.blocks definition. No vanilla preset copying or LiquidRouter substitution.
- liquid_content.rs constructs original defaults and performs original base init before Conduit nullable replacement resolution. ItemBridge, BufferedItemBridge and LiquidBridge satisfy the original ItemBridge type check; DirectionLiquidBridge does not. rotBridgeReplacement remains nullable.
- Conduit exposes junctionReplacement, bridgeReplacement and rotBridgeReplacement through real OptionalContent fields. Its flow timer is the constructor-captured slot 1, independent of subsequent public timers capacity changes. Four built-in Conduit constructors now allocate that slot.
- Conduit constructor now sets buildingCacheLayer=Under. ArmoredConduit remains a distinct runtime subtype with original leaks=false.
- Genuine LiquidBlock state, inherited empty update, acceptance/handling, payload lifecycle on the same Building, save revision 0, retained-object dispatch, inherited plan render, original bottom/liquid/top drawing and bottom/top icons are implemented.

## Changed files
Paths relative to crates/mindustry/src:
- modding/liquid_content.rs (new)
- modding/block_content_init.rs
- modding/block_content.rs
- modding/mod.rs
- modding/patch_logistics.rs
- world/blocks/liquid/conduit.rs
- world/blocks/liquid/update_refs.rs
- content/blocks.rs
- world/blocks/distribution/runtime.rs
- world/blocks/distribution/state_io.rs
- world/blocks/distribution/payload_transfer.rs
- world/blocks/distribution/plan_render.rs
- world/retained_objects.rs
- world/blocks/payloads/payload.rs
- world/blocks/liquid/render.rs
- world/blocks/distribution/render.rs

Shared parser/runtime files also contain sibling Conveyor work; changes were narrow and preserve those branches.

## Validation
Main adapter and parser integration, Conduit fields/timer, built-in allocations and final runtime constructor change passed rustfmt parse-only (--emit stdout, skip_children=true). Runtime/render delegates parsed their nine changed files. No Cargo, tests, native game, Git or EXE operations were run by this task. Root owns typechecking and native acceptance.

## Remaining original behavior / integration boundaries
- Shared placement lacks the original getReplacement/handlePlacementLine call chain and bridge-placement DP. Replacement fields and defaults alone do not implement automatic junction/bridge placement.
- TextureRegion public-field reflection and original per-definition rotateRegions array identity remain unported representations; draw paths use the existing RegionSource representation.
- ContentId remains the engine representation of content references.
- Original LiquidJunction bar/stat suppression requires common-provider verification; see next84-liquid-final-audit.md when complete.
- Fixed built-in timer allocation changes real liquid runtime behavior and should be included in root's centralized liquid acceptance.

## Delegated evidence
- next84-liquid-source-audit.md
- next84-liquid-base-result.md
- next84-liquid-base-render-result.md
