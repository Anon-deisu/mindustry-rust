# Native109a startup and save acceptance: passed

Fixed EXE SHA256: `6c45b14d08813ee0e83278211356f1b251e9fd588340ddba35267ce068d4a12e`.  
Source manifest SHA256: `a602313481b0a578a7e72243b3bc07b65e75d7a78d0a5f990d6eb65ad8ca6c8f`.  
All 1742 fixed source files match the manifest. Build exit is 0.

## Actual runs

Two separate fresh profiles, two sequential game processes, both natural **exit 0**:

- Startup PID **48948**, 5 Application frames, real `--capture-loading` and final `--capture`; total loading time logged **4551 ms**.
- Save PID **5948**, 840 Application frames, unchanged native102 baseline input actions, new output/profile paths.

No panic, stack overflow or logged GL error occurred. Exact argv, fixed hashes, PIDs, timestamps, exits, screenshot/log/profile hashes are in `native109a-startup-run.json` and `native109a-save-run.json`.

## Real loading frames

11 naturally rendered stages produced PNG/JSON pairs under `native109a-loading/`. All are **1350 x 1050**, window scale **1.5**, UI scale **1**. Final completion is **31/31**, zero remaining tasks.

| Index | Stage | Completed | Remaining | Elapsed ms |
| --- | --- | --- | --- | --- |
| 0 | settings | 0/31 | 31 | 43 |
| 2 | tech | 2/31 | 29 | 196 |
| 7 | runtime | 7/31 | 24 | 311 |
| 14 | control | 14/31 | 17 | 2010 |
| 15 | renderer | 15/31 | 16 | 2570 |
| 16 | mod-atlas | 16/31 | 15 | 3084 |
| 23 | contentload | 23/31 | 8 | 3705 |
| 25 | modpatches | 25/31 | 6 | 4099 |
| 29 | map-previews | 29/31 | 2 | 4216 |
| 30 | launch | 30/31 | 1 | 4488 |
| 31 | complete | 31/31 | 0 | 4549 |

The fixed source executes actual GPU composition, reads the default framebuffer, then swaps the same surface (`startup_launcher.rs:184-190`, `load_renderer_gpu.rs:675-681`). PNG capture is **before swap**, not synthesized. The 50 ms natural update budget skips some intermediate stage images; ordinary `--frames 5` counts only the later Application frames.

Viewed menu/runtime/complete captures show the real Chinese main menu and original animated gold loading scene with tech-font task panels, bloom and chevrons. Final menu image: `native109a-startup-menu.png`.

## Actual save / build / demolish / reset / load

Trace values, not script labels, establish the baseline:

1. Build creates Duo at **(114,84), team 1, 250 HP**; core-shard remains **(111,84), 1100 HP**; copper **165**.
2. Real save leaves the same world and writes `native109a-save-profile/saves/0.msav`.
3. Demolition removes Duo and returns copper to **183**.
4. Reset yields tick 0, no player, no units, no inventory, no buildings.
5. Real load restores copper **165** and Duo **250 HP**, with core intact.
6. Post-load demolition again removes Duo and returns copper to **183**.

New selected-block trace contains `ContentRef` for Block id **349**, object identity **446**, and the build/save/load cycle retains expected behavior. `native109a-save-saved.png`, `-reset.png`, `-loaded.png`, `-final.png` preserve rendered outputs. The actual saved and backup files are hashed in the run and acceptance JSON.

## No stack-size workaround

Direct PE header reads of **both snapshot107 and snapshot109a** report:

- `SizeOfStackReserve = 1048576` bytes.
- `SizeOfStackCommit = 4096` bytes.

Only `main.rs` and `startup_launcher.rs` differ from 107: six source-line substitutions box the Application producer and owning values. Task order, 50 ms budget, GPU draw/capture/swap, metadata and completion behavior are unchanged.

## Evidence and ownership

`native109a-acceptance.json` contains checks, raw traces, all stage/image/log hashes, manifest verification and PE header evidence. `native109a-preparation.json` records fresh isolated profiles and baseline input provenance. Native107 failure artifacts remain untouched.

No source edits, Cargo/tests, Git, direct state injection or root EXE replacement occurred. No repeat attempts occurred. Native execution slot is released; artifact publication remains with root.
