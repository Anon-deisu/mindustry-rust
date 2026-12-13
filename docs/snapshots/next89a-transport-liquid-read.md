# Next89a liquid transport: independent read-only evidence review

Evidence: `next89a-transport-liquid.stderr.log` and `next89a-transport-liquid-run.json` in this directory. Run owner executed `snapshot89a-bin/Mindustry.exe`, SHA256 `e8444789d43b617ea835fa61b172a6d70032f6aaaf037d0933f49807e696e069`, against `snapshot89a-src`; natural exit code **0**. This reviewer read frozen source, pinned Java, fixture and output only; no source/input changes, compilation, processes, Git or extra tests.

## Actual canonical definitions

Every canonical name begins `port89-liquid-transport-`. Each has exactly one matching World and registry ID (stderr lines 4, 6, 8, 10, 12). Requirements in both World names and typed-registry names resolve to **Item 22, `port89-liquid-transport-prism-ore`**; amounts are 1 through 5 respectively. This is actual registry evidence of the fixture's forward Item references.

| Canonical suffix | ID | Actual declared / logistics subtype | HP | Capacity | Pressure | Timers / flow timer | Evidence line |
| --- | --- | --- | --- | --- | --- | --- | --- |
| prism-liquid-block | 447 | LiquidBlock / LiquidBlock | 139 | 31.25 | 1 | 1 / None | 5 |
| prism-conduit | 448 | Conduit / Conduit | 149 | 13.5 | 1.25 | 5 / Some(1) | 7 |
| prism-armored-conduit | 449 | ArmoredConduit / ArmoredConduit | 151 | 17.25 | 1.1 | 6 / Some(1) | 9 |
| prism-liquid-junction | 450 | LiquidJunction / LiquidJunction | 157 | 11.5 | 1 | 1 / None | 11 |
| prism-liquid-router | 451 | LiquidRouter / LiquidRouter | 163 | 21.5 | 1 | 1 / None | 13 |

All five: size 1, Liquid category, shown, always unlocked, `has_liquids=true`, `outputs_liquid=true`. Ordinary Conduit has leaks=true and RGB=(0.27450982, 0.34117648, 0.4), matching `465766`; ArmoredConduit has leaks=false and RGB=(0.39215687, 0.31764707, 0.43137255), matching `64516e`. Router has actual liquid_padding=1.25. Frozen `crates/mindustry/src/world/blocks/liquid/conduit.rs:9` defines flow slot 1; `update_refs.rs:135,143` uses it. Printed metadata and source dispatch establish the fixed slot despite capacities 5/6; the trace does not record every timer invocation.

## Actual physical route and flow

Frame 940 InputTrace, stderr line 122, shows completed buildings at all intended tiles with their intended canonical names and HP, with no unfinished construction/plans. Source is (114,84), east LiquidBlock (115,84), north Conduit (114,85), ArmoredConduit (114,86), Junction (114,87), Router (114,88), Void (114,89). Same buildings remain at frame 1360 (line 162).

| Frame | Void id 383 Water sample | Other actual observations | Evidence lines |
| --- | --- | --- | --- |
| 1010 | false / -1 (not observed) | Source id 380 selects Water, inventory 9989.472 | 134-140 |
| 1040 | true / -60 (pending window) | Both conduits and Router already contain Water | 144-150 |
| 1200 | true / 347.42615 units/s | Continuous north-chain delivery | 154-160 |
| 1360 | true / 326.37 units/s | Conduit 2.9719353; armored 6.7219353; Junction 0; Router 21.05613 | 164-170 |
| 1450 | false / -1 (observation moved to Source) | Source selection None and inventory 0; conduits 0.017126877 / 0.029527668, Router 0.04473088 | 174-180 |
| 1620 | true / 0 units/s | Source still None/0; conduits 0.000060212362 / 0.00009707314, Router 0.00006894703 | 184-190 |

Junction id 395 inventory remains 0 while Router and Void beyond it receive Water: real straight-through destination forwarding succeeds. Frozen `world/blocks/liquid/transfer_refs.rs:125-127` dispatches Junction destination lookup; `liquid_junction.rs:9-23` follows the incoming direction to the accepting downstream building, matching Java `LiquidJunction.java:44-52`.

Frame 1620 is **not exact empty inventory**: all three transport residuals are below 0.0001. Frozen `world/blocks/liquid/update_refs.rs:137-143` stops Conduit forwarding at that threshold; `transfer_refs.rs:292-293` does likewise for Router dumping. These match Java `Conduit.java:251` and `BuildingComp.java:894`. Void has=true with rate=0 means some residual input was observed in the new observation session after returning at frame 1460, while the latest ready window has zero throughput. Flow's seen bit is set on positive sampled input and persists until observation reinitialization (`world/modules/flow.rs:103,117,142-143`); it is not a current-rate boolean. The fixture label containing ?drained? is not evidence of exact numeric zero.

## LiquidBlock zero inventory: fixture expectation corrected, not a Rust acceptance defect

Passive LiquidBlock id 386 remains **0 / 31.25 Water** throughout supplied checkpoints (stderr 136, 146, 156, 166, 176, 186). The prepared fixture plan's expectation of accumulation/retention is incorrect for this declaration.

- Pinned Java `reference/Mindustry/core/src/mindustry/world/blocks/liquid/LiquidBlock.java:20-28` enables `hasLiquids` but its LiquidBuild only overrides drawing; it does **not** override `acceptLiquid`.
- Inherited Java `reference/Mindustry/core/src/mindustry/entities/comp/BuildingComp.java:873-874` accepts only `block.hasLiquids && block.consumesLiquid(liquid)`. `Block.java:791-792` reads liquidFilter, initialized false at `:1472` and changed by declared consumers at `:1474-1475`.
- The actual fixture `next89-transport-liquid-data/mods/port89-liquid-transport/content/blocks/prism-liquid-block.json:1-12` declares capacity but **no liquid consumers**. Therefore Water is not accepted in original Java semantics.
- Rust preserves this inheritance: frozen `crates/mindustry/src/world/blocks/liquid/transfer_refs.rs:122` calls `world/building.rs:247-248`; `world/block.rs:431-432,524-528` uses the same consumer-derived filter. Base LiquidBlock has the expected empty update (`world/blocks/distribution/runtime.rs:763`), but empty update is unrelated to accepting incoming liquid.
- Source dump uses output_dir=-1 (`world/blocks/sandbox/liquid_source.rs:63-64`); `transfer_refs.rs:354-357` imposes no directional restriction for -1. Transfer still asks acceptance at `:234-242`. Thus the zero east branch is explained by inherited consumption filtering, not a missing typed dispatch or wrong dump direction.

**Result:** five actual Mod types/requirements/parameters load correctly; Conduit + ArmoredConduit + Junction + Router deliver real Water to Void; clearing the source ends sampled throughput after the residual tail. Base LiquidBlock correctly rejects this consumer-free fixture's Water. Do not change its acceptance rule to satisfy the erroneous fixture expectation.
