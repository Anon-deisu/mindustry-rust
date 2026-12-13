# Snapshot89a: unfinished Rust port, fixed Windows source checkpoint

Date: 2026-12-03. Parent source checkpoint: snapshot81c, commit `a6fb437c2666e75ffa4b1f0d81179d919ea4e7f7`.

## Exact source and build

- [snapshot89a source manifest](snapshots/snapshot89a-src.json): SHA256 `7858aa99370e2527d50373766009191f958e7b00e17729f699abfa0276b40b27`; 1,664 exact source/vendor/Cargo files.
- Base diagnostic89 [workspace check](snapshots/check89-command.json) passed. Its [desktop build](snapshots/build89-evidence.json) also passed. Base source manifest SHA256: `713a0f45d5d36b7555880d869f8f97703c56e6fe8e8a22a41d8aa6a6ec908c42`.
- Snapshot89a differs from diagnostic89 only in `desktop/src/inspection.rs` and `desktop/src/main.rs`: actual read-only canonical Block-definition observation and dispatch. Its own [desktop build](snapshots/build89a-evidence.json) passed; no separate89a workspace check is claimed.
- Base89 EXE SHA256: `d8863e4921cd79641b53c69ffeeb53697da38751e88331011bbb6257505cf5fe`.
- Exact89a EXE SHA256: `e8444789d43b617ea835fa61b172a6d70032f6aaaf037d0933f49807e696e069`.
- [Independent source audit](snapshots/snapshot89a-source-audit.json): no missing/extra source files, 28 modified and3 added relative to parent. Vendor and five licensed-source records retain audited parent bytes; no moving-worktree source or new vendor snapshot was substituted.

## Actual base89 native acceptance

[Native89 report](snapshots/native89-result.md) and [hashed acceptance](snapshots/native89-acceptance.json) retain the two actual runs, original EXE/source hashes and logs.

- Real Maze construction/save165 copper, demolition183, reset to empty world, load restores Duo250HP and165 copper, post-load demolition183. Actual save metadata is included; original core/Alpha state remains present in playing states. Process naturally exited0.
- Real Sandbox LiquidSource(114,84) -> east Conduit(115,84) -> LiquidVoid(116,84), selected Water by actual UI. Hover-owned original Void sampling reports pending-60 at650 and620.00006 sampled units/second at800 while Void inventory is0. Actual source-clear input leads to has-flow false/rate0 and empty chain at1000. Process naturally exited0.
- These are base89 runs, not renamed89a runs. They exercise the fixed Conduit flow-timer implementation on the original vanilla content. The new declarative Mod families have separate89a evidence below.

## Exact89a Mod-family native evidence

[Final native report](snapshots/next89a-transport-result.md), [hashed actual traces](snapshots/next89a-transport-acceptance.json), [original liquid semantics review](snapshots/next89a-transport-liquid-read.md) and [CPU atlas review](snapshots/next89a-transport-atlas-read.md) record two natural exit0 processes using exact89a. All105 original runtime inputs retain their original hashes.

- Seven actual canonical Mod definitions have the correct true Logistics variants, distinct fields and one matching World/registry ID each. Requirements resolve forward to the subsequently declared prefixed Item in both canonical owners. Conduits retain fixed flow timer1 despite public capacities5/6.
- ItemSource -> mod Conveyor -> ArmoredConveyor -> ItemVoid is physically built and configured for Copper through ordinary input. Actual belt arrays advance across frames775/776. The hovered original Void reports5.5 items/second at900 and4.9999995 at1100.
- LiquidSource -> north mod Conduit -> ArmoredConduit -> LiquidJunction -> LiquidRouter -> LiquidVoid is physically built and configured for Water. Actual Void reports347.42615 sampled units/second at1200 and326.37 at1360. Water beyond the empty Junction establishes genuine destination forwarding.
- The original fixture's expectation that a consumer-free plain LiquidBlock would accumulate Water was wrong. It inherits original consumer-filtered acceptLiquid, and correctly retains0 Water despite configured capacity31.25. The original plan remains intact with an appended correction; runtime inputs were not changed to manufacture a different result.
- After source clearing, frame1620 reports Void has_flow=true/rate0 and actual small residual Water: Conduit0.000060212362, armored0.00009707314 and Router0.00006894703. These match the original0.0001 transfer threshold; they are not relabeled exact-empty/false.
- Seven actual published CPU atlas crops retain every source alpha and visible RGBA byte; complete RGBA matches ordinary two-iteration transparent-RGB bleed. This verifies the sampled CPU regions and their resident texture association, not GPU framebuffer fidelity.

The [original fixture plan with appended correction](snapshots/next89-transport-fixture-plan.md), [input manifest](snapshots/next89-transport-fixture-manifest.json) and deterministic ordinary PNG/JSON producer are included. No runtime profile or generated PNG output is committed.

## Included implementation

This fixed tree adds genuine declarative Conveyor/ArmoredConveyor and LiquidBlock/Conduit/ArmoredConduit/LiquidRouter/LiquidJunction constructors to the existing canonical Block and Logistics subtype owners. It includes corresponding field/default/init dispatch, genuine LiquidBlock state/render/icon/save/payload dispatch, Conduit nullable replacement references, canonical Under cache layer, and constructor-captured flow timer slot1 independent of later public timer capacity changes. Four vanilla Conduit allocations include that slot.

Immediate active-editor patch reconciliation now has a synchronous actual World/UnitWorld/CombatWorld lifecycle host, preserving definitions during original Tile removal and passing current registry/services to the actual Application adapter. The visible MapAssets editor route and broader deferred same-object content reload are not part of this fixed checkpoint. Later live MapAssets/Placement/HeaterGenerator/LongPowerNode/BoostAI implementation work is excluded; its later result reports are not used to approve this tree.

Exact89a read-only `block` inspection prints actual registry/World matches, original content identity, real Logistics variant/configuration, requirement Item names, capacities/timers and flags. It does not create definitions, change runtime state or start flow sampling.

## Scope and outstanding work

Full original gameplay/UI fidelity, general ClassMap and reflected-field coverage, Java/Rhino/native scripting compatibility, canonical mutable/retired content identity, deferred editor content reload, reentrant graph/entity cases and full platform/scene/layout behavior remain unfinished. New fields do not themselves establish automatic bridge placement: this checkpoint lacks the later shared Placement bridge/replace implementation. LiquidJunction bar changes and later common UI work are not included here. Native FreeType remains pinned C.

Association counts remain Mindustry747 partial/124 unported and Arc94 partial/503 unported, with zero current file approvals. These are source associations, not feature-completion percentages. Earlier snapshot77a Item-chain and snapshot81 Router-mod evidence remains separately dated in the inherited snapshot documents.

## Reproduce and artifact policy

Use Cargo.lock and `docs/upstream-lock.json`. Stage official assets with `python tools/port_inventory.py --stage-assets target/assets`, including generated basepartnames/locales. Build with `cargo build -p mindustry-desktop --locked`; the recorded builds used already-installed offline dependencies. `Play-Mindustry.cmd` launches the separately maintained local binary.

`current-build.json` describes the root-confirmed installed artifact independently of this source checkpoint. A newer source checkpoint is not evidence that the installed binary was replaced. No EXE, generated atlas/assets, runtime user profile or credential is committed. Raw historical command records retain their original absolute paths; repository evidence links are local to `docs/snapshots`.
