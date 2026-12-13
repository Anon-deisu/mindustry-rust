# Actual native snapshot81c acceptance

Two actual native runs used fixed snapshot81c-bin/Mindustry.exe SHA256 dcdc6f0e971f7bff1eee9aeb8b33b1e776954984d54cb62f19178d0e8634438b. Source snapshot81c-src.json is snapshot81a plus only the read-only liquid_flow observation. Both processes naturally exited0, no panic or termination. No game source, Cargo, test program, Git, root EXE or preview-user-data changes. Actual commands/PIDs/input/EXE hashes and timestamps are in native81c-save-run.json and native81c-liquid-run.json. Log hashes and selected original trace lines are in native81c-acceptance.json.

## Maze build/save/reset/load regression: passed

PID62324 executed the successful native71-save input with only evidence/profile paths changed. Actual InputTrace proves Duo at114,84 team1 HP250 with copper165; actual SaveDialog save; demolition copper183; reset tick0 Menu with no units/buildings/inventory; load restores copper165 and Duo250HP; postload demolition returns183 with core and Alpha preserved. These assertions inspect actual state lists, not labels or exit alone.

Read-only native81c-save-metadata.json confirms version13 save, rules7303 modified-UTF bytes, all256 initialized team entries and save-0-autosave=false. Saved0.msav SHA256659afda32f867acaa0739938d8943217f8c6581e1e8ba9afd0a242f9871b8e93; backup is the pre-simulation automatic save.

## Liquid palette/configuration/actual sink flow: passed

PID51736 executed native81a-liquid.events with capture/profile prefixes only changed. Real menu Sandbox, Liquid palette, original source114,84/conduit115,84/void116,84 construction, scroll-1 east rotation and Water configuration all ran through actual input paths. The former liquid palette crash did not recur.

At frame620 the source has selected Water0 and amount9980; conduit and Void store0. Cursor moves to actual Void at frame625. Frame650 records that same Void module Water has_flow=true and rate-60, the original pending sample value rather than a fabricated zero. At frame800 it records has_flow=true and get_flow_rate=620.00006, while Void inventory remains0 and source remains configured Water. This directly establishes received liquid flow through the original sink module; zero stored liquid alone was not used as proof.

At frame940 the second real Water selection click has cleared source output toNone and its amount to0. After cursor returns to Void at960, frame1000 records Water has_flow=false and rate0, all three relevant stored liquid amounts0. No counter, inventory, hover state or sampling activation was injected by the observer; ordinary UI hover invokes the real shared sampling listener. The number620.00006 is the actual module's reported per-second sampled rate, not an independently calibrated benchmark or a claim about every tick/rotation/liquid.

## Scope

This accepts the specified no-mod save lifecycle and ordinary Water source/conduit/void hover-flow/config-clear route. It does not approve arbitrary saves, all subclasses/payloads/reentrant callbacks, all liquids, numerical performance, multiplayer or full UI fidelity. Screenshots exist but were not visually inspected; hashes only preserve evidence integrity. Root owns artifact replacement/publication.

Independent read-only source/units review: native81c-liquid-flow-source.md confirms the pending -60 value, actual shared-cache ownership, and this window's approximately620 u/s interpretation. No additional runtime run was performed.
