# Native89 liquid-flow source review

Compared frozen `snapshot81c-src` and `diagnostic89-src` directly. Read-only source/log review; no source edits, build, game launch, tests, or Git operations.

## Frozen-source delta

All source references below are relative to `target/verification/diagnostic89-src/crates/mindustry/src/`.

- `world/blocks/liquid/conduit.rs:6-9` introduces fixed `TIMER_FLOW: usize = 1`, preserving the Conduit timer slot when public block timer capacity changes. `world/blocks/liquid/update_refs.rs:135,143` uses that constant instead of snapshot81c's `block.timers - 1`. The one-tick interval and actual forward-transfer call (`:150`) are unchanged. Conduit also gains placement replacement fields; these do not alter the observed sampling calculation.
- DirectionLiquidBridge remains separate: `world/blocks/liquid/update_refs.rs:97-102` still derives its flow timer from block timer capacity.
- These six reviewed files are byte-for-byte identical between snapshots: `world/blocks/sandbox/liquid_source.rs`, `world/blocks/sandbox/liquid_void.rs`, `world/modules/liquid_module.rs`, `world/modules/flow.rs`, `ui/fragments/placement_flow.rs`, `core/logic.rs`.

## Unchanged semantics

- Source refills selected liquid to capacity and dumps (`world/blocks/sandbox/liquid_source.rs:61-65`); selection None clears stored liquid (`:66-67`).
- Void consumes by recording incoming flow only (`world/blocks/sandbox/liquid_void.rs:23-28`); zero inventory is expected even while receiving.
- Liquid sampling uses six samples (`world/modules/flow.rs:55-59`), polls each 10 simulation ticks (`:73`), refreshes the displayed value every 15 ticks (`:111`), and converts to units/second (`:121-124,134-139`). Attached but unready display is `-1 * 60 = -60`; absent flow is `-1` (`world/modules/liquid_module.rs:33-36`). Positive sampled input sets the seen bit (`world/modules/flow.rs:114-117`).
- Switching observed buildings stops previous sampling and starts the new reference (`ui/fragments/placement_flow.rs:41-48,78-82`). Reattaching clears the shared window sums and seen bits (`world/modules/flow.rs:98-105`), so `has=false` after a target switch does not mean the Void never received liquid.

## Actual native89 trace interpretation

Evidence: `target/verification/native89-liquid.stderr.log`; scripted selection changes: `target/verification/native89-liquid.events:60-71`.

| Frame | Evidence line | Observation and meaning |
| --- | --- | --- |
| 650 | 52 | Void object 4 / id 394: Water `true, -60.0`, inventory 0. Input has been sampled; the window is not ready yet. |
| 800 | 58 | Same Void: Water `true, 620.00006`, inventory 0. Ready sampled incoming throughput is approximately 620 units/s. |
| 940 | 63 | Source id 391 selection `None`, inventory 0 after clearing Water. |
| 1000 | 70-71 | Same Void: Water `false, 0.0`; Conduit inventory 0. The script returned observation to Void at frame 960 after source clearing; the new observation window records no flow. |

The measured frame800 rate matches native81c. Fixed timer-slot selection therefore has no measured throughput difference in this unchanged vanilla chain; it corrects slot selection when timer capacity changes. The 620.00006 value describes this actual sampled window, not a universal conduit throughput constant.
