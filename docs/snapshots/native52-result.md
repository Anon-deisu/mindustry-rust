# Native snapshot52 acceptance

Exact immutable source diagnostic52-src.json; EXE snapshot52-bin/Mindustry.exe SHA256 87dcba725cee9313dd7cbe90eb0bc2a95bcaf3db0434446235940f1d9116374f. No source, Cargo, Git, root executable or preview-data modifications. All three narrow runs exited naturally with code0; no panic and no process termination.

## Required Tile/reference regression: passed
native52-save-run.json records PID56480, exact command/map/input hashes and exit0. Native52-save.events differs from successful49a script only in capture paths. Actual traces show original landing/player spawn; Duo at114,84 team1 HP250 with copper165; save completed and actual resume Playing; demolition183/Duo absent; reset frame550 tick0 Menu with units/buildings/inventory empty; LoadDialog open; loaded frame670 Playing restores Duo250HP and copper165; post-load demolition frame820 copper183 with original core and Alpha150HP intact. This is actual saved-state restoration, not exit0 or label inference.

native52-metadata.json parses actual version13 save and settings. Rules7303 modified-UTF bytes/all256 team entries and save-0-autosave=false are retained. The save hash is recorded in that evidence.

## Database route and localized search: passed
native52-sand-run.json records PID19632, exact command/input hashes and exit0. Actual UiTrace first opens Database and Copper details from initial first position, closes details, physically focuses search and sends the UTF-8 Chinese sand query through InspectionEvent::Text -> actual UI/IME commit path. Clicking the same first position now opens content Some(sand), proving the filter changed the visible/selectable content; returning and closing both show expected actual flags. Query supplied is U+6C99; original zh_CN item.sand name and always_unlocked flag used.

First search attempt native52-search-run.json used localized Lead U+94C5 and naturally exited0, but Lead is initially locked, so its click correctly did not open details. That attempt is not claimed as successful search evidence. The one corrected Sand run uses a source-confirmed always-unlocked item distinct from unfiltered Copper. Its screenshot filename native52-sand-lead.png retains the earlier capture suffix but actual trace is Some(sand); filename is not used as evidence.

Scope: these runs establish this precise gameplay lifecycle and plain localized search route. They do not prove all joint-GC graph cases, callbacks, multiplayer, arbitrary saves, full text editing/clipboard/IME preedit, or original visual fidelity. Images were captured but not visually inspected. Root owns artifact replacement decision.
