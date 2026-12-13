# Snapshot89a actual Mod transport acceptance

## Result

The original two Mod routes completed naturally with exit 0 and no panic. All 105 original runtime inputs were hash-verified before and after the runs; no event revision, source change, state injection, compilation, Git operation or EXE replacement was performed. The fixture plan's expectation that a consumer-free base LiquidBlock would accumulate Water is corrected by direct original-Java comparison: it must reject Water.

Fixed EXE `snapshot89a-bin/Mindustry.exe`: `e8444789d43b617ea835fa61b172a6d70032f6aaaf037d0933f49807e696e069`.
Source manifest `snapshot89a-src.json`: `7858aa99370e2527d50373766009191f958e7b00e17729f699abfa0276b40b27`.

## Actual definitions and forward references

Actual BlockDefinitionTrace records one matching registry/World ID per canonical name. The ordinary short requirements resolve to the same profile's canonical `port89-{item,liquid}-transport-prism-ore` Item 22 in both registry and World names. The Item was declared after the Blocks.

| Profile / subtype | ID | HP | Requirement | Observed distinguishing fields |
| --- | ---: | ---: | ---: | --- |
| item / Conveyor | 447 | 131 | 1 | speed .055, displayed 7.5, pushUnits true |
| item / ArmoredConveyor | 448 | 137 | 2 | speed .035, displayed 4.5, pushUnits false |
| liquid / LiquidBlock | 447 | 139 | 1 | capacity 31.25 |
| liquid / Conduit | 448 | 149 | 2 | capacity 13.5, pressure 1.25, timers 5, flow_timer Some(1) |
| liquid / ArmoredConduit | 449 | 151 | 3 | capacity 17.25, pressure 1.1, timers 6, flow_timer Some(1), leaks false |
| liquid / LiquidJunction | 450 | 157 | 4 | capacity 11.5 |
| liquid / LiquidRouter | 451 | 163 | 5 | capacity 21.5, liquidPadding 1.25 |

Actual physical construction checkpoints contain these same canonical names, intended tiles and HP, with empty unfinished construction/plans. The canonical timer observation and real liquid movement establish separate facts; runtime water amounts are not inferred from printed timer metadata.

## Item route: actual movement and sink flow

PID 64964, 1140 frames. Real menu -> Maze Sandbox -> Distribution -> Source and both new belts -> Void; actual mouse/scroll/configuration input selects Copper.

`Source(114,84) -> Conveyor(115,84) -> ArmoredConveyor(116,84) -> Void(117,84)`.

At frames 775/776, Conveyor id376 positions advance `[0.2701843, 0.6701843] -> [0.3402827, 0.7402827]`; Armored id379 changes from three Copper items at `[0.14028272, 0.5606202, 0.98050654]` to two at `[0.21074927, 0.6310867]`. The continuously hovered original ItemVoid id373 reports actual Copper flow: frame900 `true / 5.5 items/s`, frame1100 `true / 4.9999995 items/s`. This establishes real movement through both physical new belts and delivery to the original sink.

## Liquid route: quantities, forwarding and source clearing

PID 40132, 1660 frames. Real menu -> Maze Sandbox -> Liquid category -> actual seven-building layout. The north-facing route is Source(114,84) -> Conduit(114,85) -> ArmoredConduit(114,86) -> Junction(114,87) -> Router(114,88) -> Void(114,89); the base LiquidBlock is east at(115,84).

Actual Water configuration fills source to 9989.472 after its current output. Same hovered Void id383 reports frame1040 `true / -60` (pending window), frame1200 `true / 347.42615 units/s`, frame1360 `true / 326.37 units/s`.

At frame1360, actual Water amounts are Conduit 2.9719353, ArmoredConduit 6.7219353, Junction 0, Router 21.05613, Void 0. Water beyond the empty Junction establishes actual straight-through destination forwarding.

The second actual Water selection click clears source: frame1450 output None and amount 0. At frame1620 the original Void reports **has_flow=true, rate=0**; Conduit retains **0.000060212362**, ArmoredConduit **0.00009707314**, Router **0.00006894703**. These are real nonzero residuals below the original 0.0001 transfer threshold. The persistent seen bit records earlier residual input in the observation session, while the latest ready window has zero rate. The values are not rewritten as exact empty/false.

### Base LiquidBlock: correct rejection, not accumulation

Actual base inventory remains **0 / capacity31.25**. Original LiquidBlock does not override BuildingComp.acceptLiquid; acceptance is `hasLiquids && consumesLiquid`. This ordinary fixture has no liquid consumers, so its liquidFilter rejects Water. Frozen Rust dispatch preserves that original rule. The source has no directional restriction; consumer filtering explains the east branch's zero quantity. Exact Java/Rust paths and lines are recorded in `next89a-transport-liquid-read.md`.

## Actual sprite evidence

The two runs produced 12 images, including seven actual CPU atlas region crops. Independent review verifies all 86 original sprite PNGs against the manifest. All seven crops have the original 32x32 dimensions, unchanged alpha and unchanged visible RGBA. Full RGBA differs only through normal transparent-RGB bleed; applying the frozen loader's two-round bleed in memory matches all seven actual crops byte for byte. See `next89a-transport-atlas-read.md/json`. CPU atlas region-content acceptance is distinct from framebuffer appearance.

## Evidence files

- `next89a-transport-acceptance.json`: source/EXE/fixture hashes, original trace lines, parsed states, physical chain checks, log/run/image hashes and independent-review hashes.
- `next89a-transport-{item,liquid}-run.json`, `.stdout.log`, `.stderr.log`: actual commands, PIDs, timestamps and natural exits. The run records explicitly collect the original `next89-transport-` capture prefix (4 item images, 8 liquid images).
- `next89a-transport-liquid-read.md`: independent original-Java semantics and actual liquid evidence.
- `next89a-transport-atlas-read.md/json`: independent actual CPU crop comparison.

Accepted scope: seven real typed Mod definitions and forward requirements; both new belt transports; base liquid rejection; straight conduit/armored/junction/router transport; actual source clearing and residual cessation; the seven sampled published CPU atlas regions. Native runner is released.
