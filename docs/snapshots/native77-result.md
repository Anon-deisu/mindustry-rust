# Actual snapshot77a sandbox transport acceptance

Fixed binary snapshot77a-bin/Mindustry.exe SHA256 fe9d18c3ad06ea7b25e080ad2e4fe3dabe71f6107af8e2e4b618d55531df5706; source snapshot77a-src.json. No game-source, Cargo, Git or root executable edits. All selection/build/configuration used actual mouse, physical arrows, real wheel and original menu Sandbox mode, never direct block/rule/inventory mutation.

## Item source/transport/void: passed

Root ran the prepared first stage native77-item-run.json: actual Distribution Conveyor257 -> physical Left ItemVoid413 -> Left ItemSource412; source built at114,84 HP40 and output None. Child then ran full chain in distinct profiles.

native77-item-east-run.json records PID62236, exact command/input hashes and natural exit0. Actual ItemSource114,84, Conveyor115,84, ItemVoid116,84 all built through normal plans. Copper selected through source configuration cell681,575. At frame620 and later the original source state reports Some(item0). Conveyor contains moving copper and its real y positions change over frames. Cursor hovering Void starts the actual shared flow sampling; frame800 and1000 reports ItemVoid copper has=true and rate5.5 items/second, while its storage remains empty. This proves the genuine three-block route and sink flow, not just building presence or process exit.

The preceding native77-item-chain-run.json (PID43656,exit0) correctly produced copper but stalled with Conveyor pointing north. Initial source-derived route incorrectly assumed rotation0; actual InputHandler default rotation1. Corrected script adds physical scroll -1 before placing belt, with pointer in world; no code fix or state mutation. That first run is retained as input-planning failure, not accepted throughput and not a game bug.

## Liquid route: blocked by actual palette rendering panic

native77-liquid-run.json records PID53080 and same fixed binary. Real Sandbox loaded/player spawned. On clicking Liquid category before frame245, main thread panicked at placement_fragment.rs689: Placement content icons are loaded (block.ui_icon None). No LiquidVoid/Source selection or liquid flow acceptance followed. RUST_BACKTRACE=1 was set by runner; recorded trace has the panic site but optimized stack omitted details.

CPAL kept process alive after panic. Exact PID path was checked against the recorded fixed binary, then only PID53080 was terminated. Final run record includes exit4294967295, end_reason terminated_after_recorded_panic and terminated_pid_path_verified=true. No second failed liquid run or fake icon substitution was performed. Root was notified immediately to assign canonical icon initialization repair.

## Scope

The successful Item route establishes source selected Copper, actual Conveyor transport and original Void sampling at5.5 items/sec. It does not approve all item types/rotations/capacity/load/reentrant cases or render pixels. Liquid chain remains unaccepted. Screenshots exist but were not visually inspected. Root alone decides artifact replacement/publication.
