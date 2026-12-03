# Native81a Liquid palette and actual route acceptance

Two actual native runs used immutable snapshot81a-bin/Mindustry.exe SHA256497704157c7735225538b737ba7428a16e995e489bfee6dcdd43dd099d40788f. Source snapshot81a-src.json is diagnostic81 plus the two canonical production rendering files. Both processes naturally exited0; no panic, termination, game-source/Cargo/tests/Git/rootEXE/user-preview change. Exact commands/PIDs/times/input hashes/capture hashes are in each run JSON; selected original traces and log hashes are frozen in native81a-liquid-acceptance.json.

## Original failure reproduction path now passes

native81a-liquid-run.json PID65032 reused native77-liquid.events with output/profile prefixes only changed. Real menu Sandbox -> Liquid category no longer panics. Actual source114,84, conduit115,84 and void116,84 are built, each with canonical state. The existing real scroll -1 changes default north rotation to east; no state injection or direct selection was used.

At frame620/800, source selected Water0 and stores9980, conduit and Void store0. At frame940, a second actual Water-cell click clears source to None and its real liquid module to0; frame1000 remains drained. This proves palette/source configuration/clear behavior. Because BuildingTrace has no liquid flow-rate field, those zero target inventories alone were not treated as throughput proof.

## Minimal actual outlet comparison

native81a-liquid-outlet-run.json PID62528 repeats the same physical route but does not initially construct Void. At frames620/650/800 the source is configured Water0, source holds9986.667 and actual conduit holds6.666667 water with no outlet present. This establishes actual source-to-conduit transfer. Later real palette/Left selection chooses LiquidVoid415 and physically constructs it at116,84. At frames1030/1100 the same source remains configured/on and the same conduit is now empty, source9980, new Void empty. This observed before/after outlet difference establishes connection and drainage through the genuine source/conduit/void route. It does not establish a numerical liquid rate; the initial empty outlet permits original conduit leaking, and no counter/rate was invented.

The optional final script segment at1130-1200 mistakenly left Void selected while trying to reopen source configuration. It actually replaced source with Void and placed another Void; label source-cleared-after-outlet is NOT accepted as clear-configuration evidence. The successful source-clear observation is exclusively the first run above. The outlet comparison relies only on frames through1100 before that input mistake. No code change was made for this script error and no redundant third run was performed.

## Scope

Liquid palette crash fixed; ordinary LiquidSource Water configuration, actual conduit receipt, physical downstream Void placement/drainage and original clear configuration have direct runtime evidence. No liquid flow-rate/throughput number, all liquid types, all rotations, save/reload of this chain, carried payload behavior, reentrant callbacks, or screenshot visual fidelity is approved. Screenshots were captured but not visually inspected. The read-only source field review is native81a-liquid-trace-semantics.md. Root owns artifact replacement and publication.
