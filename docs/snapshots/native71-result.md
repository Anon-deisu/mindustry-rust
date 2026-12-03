# Native diagnostic71 acceptance

Fixed source diagnostic71-src.json, executable snapshot71-bin/Mindustry.exe SHA256 e7091c9a3f6e94f47ac981a15852c1ed8ab31f2a1bc25b5976532386274af26f. The actual no-mod run command/map/input hashes, PID28656, timing and natural exit0 are recorded in native71-save-run.json. No game-source/Cargo/Git/rootEXE or preview-user-data changes.

## Official Maze regression passed
Actual physical script is previously accepted native64-save.events with only evidence/profile prefixes changed. InputTrace confirms original landing/spawn, Duo114,84 team1 HP250 with copper165; SaveDialog write; demolition183 with Duo absent; reset frame550 tick0 Menu with units/buildings/inventory empty; load frame670 restores copper165/Duo250HP/Alpha150HP; post-load demolition frame820 returns183 with core/Alpha preserved. No panic/error. The labels alone were not accepted: actual world/UiTrace state and lists were inspected.

native71-metadata.json independently parses real version13 save/settings, rules7303 modified-UTF bytes/all256 team entries and save-0-autosave=false.

## Sandbox targeted acceptance
Actual custom-game/editor/config route is being inspected in parallel before the next native run. No sandbox source/transport/void behavior is approved from the no-mod Maze regression. Root artifact decision is separate. No full visual, payload, power or arbitrary-gameplay acceptance is claimed.
