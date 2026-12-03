# Landing integration handoff

Actual shared Control pending state and native synchronous event entry have both been implemented and connected. Read next47-landing-state-result.md and next47-native-landing-result.md for precise files and behavior. Parent stage_parts and force_place_all_parts APIs are present; native NewGame/Host uses them through actual canonical Event listener. SaveWrite uses same Rc state. Original delay/config/effect ordering corrections from both independent reviews have been applied.

All edited files parsed; no Cargo/tests/game/Git. Root must run one immutable centralized check and targeted native launch/prebuild/save-host verification. Existing 60-tick player-spawn acceptance assumes missing animation and must shift to original 160-tick landing timing.

Not claimed closed: full production pickedUp override/state representation, original strong Tile object identity, Java configuration object aliases, global reentrant native event service scope, arbitrary mod reflection of land_music, visual fidelity. These are explicit upstream-port residuals, not fallback implementations.
