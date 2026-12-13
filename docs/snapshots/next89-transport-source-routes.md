# next89 transport fixture source routes (read-only)

No game source edits, Cargo, tests, native process or Git operation. This note records current actual Rust dispatch and the pinned original Java.

## Valid declaration fields

All seven classes are actual constructors in modding/conveyor_content.rs or liquid_content.rs. Common supported fields include health, size, category, requirements, alwaysUnlocked, liquidCapacity, liquidPressure and timers. Use category distribution for conveyors and liquid for liquid classes. Requirements should be ordinary strings such as prism-ore/2, with the Item after all Blocks in explicit contentOrder; Mods.content_load_runs honors that order and the parser declares all entries before deferred field reads.

- Conveyor / ArmoredConveyor: speed, displayedSpeed, pushUnits, nullable junctionReplacement and bridgeReplacement. Default speed is 0, so fixture MUST give a positive speed for transport.
- Conduit / ArmoredConduit: padCorners, leaks, **botColor** (not bottomColor), junctionReplacement, bridgeReplacement, rotBridgeReplacement. Capacity and pressure are common Block fields, not subtype speed. Armored defaults leaks=false.
- LiquidRouter: liquidPadding plus common Block fields.
- LiquidBlock / LiquidJunction: common Block fields, no fictional speed.

A useful fixed-timer declaration is timers=5 on a Conduit: actual public timer array capacity must be 5 while Conduit TIMER_FLOW remains 1. Both conduit::TIMER_FLOW and actual conduit update_ref use slot 1. The unrelated DirectionLiquidBridge above it still uses its own final slot; do not confuse these methods. A canonical-definition trace and actual flowing water verify separate facts: printed flow_timer=1 is metadata/source dispatch observation, not a sampled history of every timer invocation.

## Sprite families

Names below are unprefixed files inside the normal Mod sprites directory. The loader applies the canonical Mod prefix. All images should be genuine 32x32 RGBA PNG inputs, not output-atlas injection.

| Class | Source-required sprites for arbitrary normal orientations/blends |
| --- | --- |
| Conveyor / ArmoredConveyor | NAME-B-F.png for B=0..6 and F=0..3 (28 files). Icons use NAME-0-0. Plan render uses NAME-B-0; animated building and blended neighbor rendering use all F. |
| Conduit / ArmoredConduit | NAME-top-0..4.png; recommended NAME-bottom-0..4.png. Original Java explicitly allows inherited conduit-bottom-B for absent bottom sprites; cap NAME-cap.png is optional. Icon combines official conduit-bottom plus NAME-top-0. |
| LiquidBlock | NAME-bottom.png, NAME-liquid.png, NAME-top.png. Actual liquid overlay uses NAME-liquid; icon is bottom+top. |
| LiquidRouter | NAME-bottom.png, NAME.png. Actual water uses shared official animated fluid frames; icon is bottom+NAME. |
| LiquidJunction | NAME.png. It inherits LiquidBlock definition fields but uses original Building visual and single-region icon; no bottom/liquid/top needed for its actual draw. |

Normal sprites may include a NAME.png base for all new blocks to make the declaration explicit, but the subtype-specific icon/render families above must still exist. For conveyors, providing NAME.png alone cannot cover animated region lookup. For conduits, providing only NAME-top-0 cannot cover adjacency/corner blends.

## Selection ordering

PlacementFragment::by_category reads world.blocks in registration order. unlocked_by_category uses the same order, filtered by visible/unlocked, then stable sort by !placeable. In the actual Sandbox profile all enabled fixture blocks should be placeable and remain in declaration order, but the trace must confirm the selected canonical name at the actual frame.

Set contentOrder explicitly, for example Conveyor, ArmoredConveyor, LiquidBlock, Conduit, ArmoredConduit, LiquidRouter, LiquidJunction, Item. Within distribution the final two should then be the two new conveyors; within liquid the final five should be the five liquid definitions. From the FIRST category entry: Left wraps to the FINAL fixture entry; repeated Left walks backward through that category. Existing Source/Void offsets from native81c are changed by these additions and must be adjusted by the exact count. Separate profiles with one runtime class reduce input-route ambiguity, while a combined declaration-only profile can observe all seven at startup.

## Gameplay semantics important to scripts

- Source west of an east-facing armored conveyor/conduit is accepted by the ordinary back-input rule; the special side restriction is not a reason to use synthetic items/liquid.
- **LiquidBlock is a storage-like inherited empty-update class, not a router**. A Source -> LiquidBlock scene should show genuine accumulation; expecting it to pump onward to Void would be an incorrect acceptance criterion. Use separate Source -> Conduit/ArmoredConduit/LiquidRouter -> Void flowing scenes.
- LiquidJunction forwards destination lookup in the incoming direction. A straight Source/Conduit -> Junction -> Conduit/Void route tests real pass-through. Its inventory may remain empty while downstream receives water.
- Default placement rotation is north (1), so use the previously proven actual scroll -1 to face east (0). Do not use arrow keys as rotation; arrows select another block.
- Current live render, timer and field code exists; this note does not claim compilation or native behavior passed.
