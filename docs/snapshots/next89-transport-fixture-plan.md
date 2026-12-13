# next89 transport Mod fixtures: prepared, not run

Only `target/verification/next89-transport-*` inputs and reports were written. No game-source edit, Cargo, test suite, native game, Git operation or EXE replacement occurred. The separate source review is `next89-transport-source-routes.md`.

## Ready inputs

- `next89-transport-item-data/mods/port89-item-transport`: two genuine typed Blocks, one ordinary Item, bundles and 57 PNGs.
- `next89-transport-liquid-data/mods/port89-liquid-transport`: five genuine typed Blocks, one ordinary Item, bundles and 29 PNGs.
- `next89-transport-{item,liquid}.events`: real menu, mouse, key, scroll and source-config input, plus read-only `trace`, `block` and `atlas` observations.
- `next89-transport-{item,liquid}-args-template.json`: exact argv arrays except the first executable token.
- `next89-transport-fixture-manifest.json`: SHA256 of all 105 runtime inputs; 86 PNGs with raw RGBA hashes, dimensions and opaque-pixel counts; expected definitions and geometry.
- `next89-transport-prepare.py`: deterministic producer; no runtime state or acceptance output is synthesized.

The definition event was confirmed with its owner and is implemented as `FRAME block CANONICAL_NAME`; see `next89-mod-observation-result.md`. These runs require a new root-confirmed immutable EXE containing next84 constructors and next89 observation. Installed snapshot81c predates these additions.

## Forward references and actual definitions

Both metadata files explicitly order every Block BEFORE `prism-ore`. Every requirement uses ordinary short reference `prism-ore/N`; actual observation must resolve it to the same profile's prefixed canonical Item. No hardcoded Item ID, scripts, dependencies, Java code, custom map or world-state input is supplied.

| Canonical name | Actual type | HP | Requirement amount | Distinguishing fields |
| --- | --- | --- | --- | --- |
| port89-item-transport-prism-conveyor | Conveyor | 131 | 1 | speed 0.055, displayedSpeed 7.5, pushUnits true |
| port89-item-transport-prism-armored-conveyor | ArmoredConveyor | 137 | 2 | speed 0.035, displayedSpeed 4.5, pushUnits false |
| port89-liquid-transport-prism-liquid-block | LiquidBlock | 139 | 1 | liquidCapacity 31.25 |
| port89-liquid-transport-prism-conduit | Conduit | 149 | 2 | capacity 13.5, pressure 1.25, timers 5, botColor 465766 |
| port89-liquid-transport-prism-armored-conduit | ArmoredConduit | 151 | 3 | capacity 17.25, pressure 1.1, timers 6, botColor 64516e; inherited leaks false |
| port89-liquid-transport-prism-liquid-junction | LiquidJunction | 157 | 4 | capacity 11.5; actual destination forwarding |
| port89-liquid-transport-prism-liquid-router | LiquidRouter | 163 | 5 | capacity 21.5, liquidPadding 1.25 |

All use size1, the actual category, ordinary requirements and alwaysUnlocked. Chinese names are real UTF-8 bundle values distinct from JSON fallback labels. Only checked supported fields are used; the Conduit source property is `botColor`, not `bottomColor`.

## Item route: one run, 1140 frames

Reuse the established Play -> Custom -> Maze -> Sandbox UI route. Geometry: requested900x700 logical, actual1350x1050 physical, scale1.5, 32 physical pixels/tile. Original core is tile(111,84), screen(675,525).

`ItemSource(114,84) -> Conveyor(115,84) -> ArmoredConveyor(116,84) -> ItemVoid(117,84)`

1. Distribution category, first vanilla Conveyor. Four Left presses visit armored -> custom conveyor -> Void -> Source. Each actual selected ID is traced and matched to canonical definition observations; event labels are expectations, not evidence.
2. Build Source(771,525). Right selects Void; build(867,525). Right selects mod Conveyor; move(803,525), actual scroll -1 changes original rotation1/north to0/east, then build. Right selects armored; build(835,525), retaining east rotation.
3. Right mouse cancels construction, then click the actual Source and Copper cell(681,575). No inventory/configuration injection.
4. Hover actual Void continuously from715. Observe conveyor arrays/inventories/actual Void rate at740,775,776,900,1100. Consecutive775/776 exposes real belt positions; positive sampled Void flow through both physical new conveyors establishes this scene's end-to-end movement.
5. Capture1100 and live atlas crops1120/1121. Both conveyors supply all 7 blend variants x4 animation frames. CPU atlas crops are not GPU framebuffer-fidelity approval.

## Liquid route: one run, 1660 frames

This is a NORTH-facing chain retaining original default rotation1; no scroll occurs. Keeping the sink left of the right-side information panel avoids interference with actual hover-owned flow sampling.

| Role | Tile | Physical click |
| --- | --- | --- |
| LiquidSource | (114,84) | (771,525) |
| LiquidBlock, passive east branch | (115,84) | (803,525) |
| Conduit | (114,85) | (771,493) |
| ArmoredConduit | (114,86) | (771,461) |
| LiquidJunction | (114,87) | (771,429) |
| LiquidRouter | (114,88) | (771,397) |
| LiquidVoid | (114,89) | (771,365) |

1. Liquid category, first entry. Seven Left presses visit router -> junction -> armored conduit -> conduit -> base -> Void -> Source. Explicit contentOrder fixes the five appended liquid definitions; actual selected IDs still decide correctness.
2. Build Source, then walk Right through Void, LiquidBlock, Conduit, ArmoredConduit, Junction and Router, placing at the table coordinates. Original north rotation is correct for both conduits; construction checkpoints are separated by70 frames.
3. Cancel construction, open Source(771,525), select Water(681,575). Source feeds the passive base eastward and the full north chain.
4. Hover Void from1015. Read real pending/active samples1040,1200,1360. Negative pending values are preserved. Junction may store no liquid while downstream receives Water, matching original destination forwarding.
5. Reopen Source1400 and click the same Water cell1430 to clear. Hover Void1460, observe/capture1620. Passive LiquidBlock may retain received Water: original LiquidBlock has empty inherited update and is not expected to pump or empty itself.
6. Public timer capacities5/6 must coexist with `flow_timer=Some(1)` on both canonical observations. That is definition/source-dispatch evidence; actual water movement is a separate operational fact. Printing a constant does not record every runtime timer invocation.

## Required evidence

- Block traces: one actual World/registry match per new canonical name, true LogisticsBlock variant/subtype fields, base capacities/timers, and the same prefixed Item in World/typed-registry requirement names.
- Input traces: actual coordinates, block names and HP match physical builds; real source configuration is observed.
- Building traces: actual quantities/positions and live hovered-sink samples decide movement, not JSON values or menu names. No fixed throughput is asserted for altered speeds/capacities.
- Base LiquidBlock: report actual accumulated Water against capacity31.25. Junction: report downstream delivery, not merely its empty inventory.
- All required sprite families are supplied, including conduit top/bottom0..4 and caps. Fixture code does not inject replacement regions.
- No save/load, automatic bridge placement, cross-axis junction routing, invalid-Mod handling, script compatibility or full visual fidelity is covered by these two flows.

## Exact execution handoff

Root replaces only argv[0] in each template with the immutable candidate EXE and records its hash/source manifest using the existing native-run recorder. Cwd is `D:\MDT\mindustryrust` because in-script capture destinations are relative. Preserve stdout/stderr, exit code and actual argv in new run JSON.

Common arguments: `--assets D:\MDT\mindustryrust\target\assets --locale zh_CN -width 900 -height 700 -maximized false`.

- Item: `--data-dir D:\MDT\mindustryrust\target\verification\next89-transport-item-data --hidden --frames 1140 --capture D:\MDT\mindustryrust\target\verification\next89-transport-item-final.png --input-script D:\MDT\mindustryrust\target\verification\next89-transport-item.events`
- Liquid: `--data-dir D:\MDT\mindustryrust\target\verification\next89-transport-liquid-data --hidden --frames 1660 --capture D:\MDT\mindustryrust\target\verification\next89-transport-liquid-final.png --input-script D:\MDT\mindustryrust\target\verification\next89-transport-liquid.events`

Templates contain complete absolute paths. The literal `<ROOT_CONFIRMED_IMMUTABLE_EXE>` token is not executable.

Prepared-file sanity only: JSON and UTF-8 reread, PNG signatures/dimensions checked, event frame order checked, input SHA256 values verified. No game run was performed.

## Actual89a correction, appended after native execution

The earlier passive-LiquidBlock accumulation expectation above was incorrect. All105 original runtime inputs and their manifest hashes remain unchanged; this appendix records the corrected interpretation rather than rewriting that prediction.

The genuine plain LiquidBlock does not override the original Building acceptLiquid behavior. This fixture declares no liquid consumers, so its actual liquidFilter is entirely false and it rejects Water. Its observed zero inventory is correct for this definition, even though the canonical configured capacity is31.25. Capacity metadata is not acceptance eligibility. The original Java BuildingComp acceptLiquid and actual Rust building/transfer-ref path were independently checked by the native runner's source reviewer. This scene verifies the genuine default rejection, not accumulation or an implicit Router substitute.

After clearing the source, actual frame1620 still has small Conduit/ArmoredConduit/Router residual amounts (approximately6e-5 to1e-4), and the real Void reports has_flow=true with rate0. Do not turn these observations into empty inventories or has_flow=false. The full native report records exact values and hashes. Both new Mod native processes naturally exited0; gameplay acceptance is determined by those actual traces, not this preparation's earlier predicted state.
