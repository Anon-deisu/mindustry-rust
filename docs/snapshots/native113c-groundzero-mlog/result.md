# GroundZero original processor readback — 113c

Read-only extraction of the actual official `target/assets/maps/serpulo/groundZero.msav`:

- SHA256: `6b9bc50213d1ff43a6fea0d340150874d3b4e572435fdad381779dfd1cbe903f`.
- MSAV v13, 256 × 256, 61 building chunks, exactly five logic buildings.
- All five are `world-processor` in the original content header (saved block ID 442), building revision 4, compressed logic version 1, zero links.
- The parser consumed all seven regions and all 65,536 tile entries exactly. Each logic compressed payload matched its stored i32 byte length and complete decompressed code/link layout.
- GroundZero's actual sector 170 comes from the official `planets/serpulo.json` preset mapping. `SectorPreset.initialize` applies that position override without changing the original `groundZero.msav` file binding.

## Actual map code versus the frozen 113c assembler

| World-processor tile | Missing opcode in 113c | Actual arguments |
| --- | --- | --- |
| (94, 42) | `spawnwave` | `natural 10 true` |
| (95, 42) | `setrule` | `waveSending true 0 0 100 100`; `waveTimer true 0 0 100 100` |
| (96, 42) | none | Existing fetch/op/sensor/jump/setflag/stop instructions |
| (94, 43) | `setrule`, `cutscene` | `mapArea 10 0 0 256 256`; `pan 135 230 0.03 0`; `stop 100 100 0.06 0` |
| (96, 43) | none | Existing fetch/op/sensor/jump/setflag/stop instructions |

The union of actual opcodes is `cutscene, fetch, getflag, jump, op, sensor, setflag, setrule, spawnwave, stop, wait`. The exact assembler-missing subset is **spawnwave, setrule, cutscene**. Full, unmodified UTF-8 code bytes are in the five coordinate-named `.mlog` files; chunk offsets, lengths and code hashes are in `evidence.json`.

The original map's genfilters are five ordinary scatter filters, not LogicFilters. `hasExternalAssets` is false, and the Rules metadata contains no code/logic/script field. The extracted five world processors are therefore the concrete mlog sources implicated by this map's load path.

## Why all three must be handled before rerunning

113c `LAssembler::assemble` builds every parsed instruction in order before loading the executor. Its unsupported branch is `l_assembler.rs:393`. A missing instruction in a future or currently unreachable branch still fails at map loading.

Actual load chain: `SectorLoader.load_sector → FileMapGenerator.generate → SaveRuntime.load_with_filter → map_io.install_document → LogicRuntime.after_read_all → LogicBuild.finish_read → update_code → LAssembler::assemble`. This occurs before completion of map load, matching native113c's exit before the frame-230 landing trace and before any sector save.

The assembler source review found 53 registered opcode names and 35 implemented build arms. Its full missing list is `query, spawn, bullet, weathersense, weatherset, spawnwave, setrule, message, cutscene, explosion, sync, clientdata, setprop, playsound, playmusic, setmarker, makemarker, localeprint`; only the three bolded above occur in these actual five processors.

No original map, World, source handler, 114 overlay or executable was changed. No game, Cargo, Git or test suite ran. `read_original.py` is a reproducible byte reader, not a synthetic gameplay test. All implementation work remains assigned to the logic owner.
