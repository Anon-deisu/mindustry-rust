# native89 actual native acceptance

Fixed EXE: `snapshot89-bin/Mindustry.exe`  
SHA256: `d8863e4921cd79641b53c69ffeeb53697da38751e88331011bbb6257505cf5fe`  
Source: `diagnostic89-src.json`, SHA256 `713a0f45d5d36b7555880d869f8f97703c56e6fe8e8a22a41d8aa6a6ec908c42`.

## Maze build / save / demolish / reset / load / post-load demolish: passed

Actual PID 46964 naturally exited 0. Original native81c input was reused with fresh native89 evidence/profile paths. Actual state traces show Duo at (114,84), team 1, HP 250, copper 165; demolition returns copper to 183; reset is tick 0/Menu with empty units/buildings/inventory; load restores Duo HP 250 and copper 165; post-load demolition returns copper to 183. Core HP 1100 and Alpha HP 150 are preserved across the playing states.

Actual save metadata: version 13, rules 7303 modified-UTF bytes, 256 team entries, `save-0-autosave=false`. Main save SHA256 `04f6850e59e72e2ebb7c9754f6d4f033d056e1fb52d1cf709aa4e0e0fca49cb0`. Metadata is in `native89-save-metadata.json`.

## LiquidSource -> Conduit -> LiquidVoid actual hover flow: passed

Actual PID 62116 naturally exited 0. Input enters Sandbox through the real menu, builds source (114,84), conduit (115,84), Void (116,84), scrolls -1 for east-facing conduit, then configures Water through the actual configuration UI.

- Frame 620: source Water 0 selected, amount 9980; conduit and Void inventories 0.
- Frame 625: actual pointer moves onto the original Void.
- Frame 650: the same Void id 394 reports Water `has_flow=true`, rate -60 (pending six-sample window).
- Frame 800: Void id 394 reports Water `has_flow=true`, rate 620.00006 u/s; Void inventory is 0.
- Frame 940: the second real Water selection click has cleared source output to None and inventory to 0.
- Frame 960: pointer returns to Void.
- Frame 1000: original Void reports Water `has_flow=false`, rate 0; source, conduit and Void inventories all 0.

620.00006 is the original liquid module's sampled per-second report. The observer reads existing state; ordinary UI hover activates the original sampling listener. These actual states establish received liquid and subsequent cessation independently of zero inventory alone.

## Evidence

Both runs completed naturally without panic. `native89-acceptance.json` records original selected trace lines, parsed actual-state checks, source/build/run/log/save SHA256 values. Commands, PID, timestamps, input/EXE/map hashes and screenshot hashes are in `native89-save-run.json` and `native89-liquid-run.json`. Screenshots were retained; this acceptance uses actual runtime traces and save metadata. Accepted scope is the two specified native routes. No game source edits, compilation, Git operations or root EXE replacement were performed by this runner.

Independent read-only source review: native89-liquid-flow-source.md. Conduit changes its flow timer from block.timers - 1 to fixed TIMER_FLOW = 1. LiquidSource, LiquidVoid and the four reviewed sampling/listener files are byte-identical between frozen snapshots 81c and 89; actual reported flow for this route remains 620.00006 u/s.
