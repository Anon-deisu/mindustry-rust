# Native 45 interaction acceptance (snapshot44b executable)

Executable: root Mindustry.exe, SHA256 50b0d0e56321144c8d7c2837f2d7ac0bc5106a6d83ad4c9b344bf55e77a8d1. This is snapshot44b, NOT newer snapshot45 source.

## Inventory run
- Evidence: native45-inventory-run.json, native45-inventory.events, native45-inventory.stderr.log. Exit 0, 270 frames.
- Existing duo-14 physical input script shifted 65 frames to respect actual spawn delay. Separate native45-inventory-data directory.
- Frame 185: real Duo at (114,84), core copper 165 (from 200).
- Frame 210: core copper 135, player carrying 30 copper.
- Frame 230: player carrying 15, Duo ammo 30 (15 copper x 2 ammo), core still 135.

## Combat run
- Evidence: native45-combat-run.json, native45-combat.events, native45-combat.stderr.log. Exit 0, 4270 frames.
- Existing battle-18 physical input script shifted 65 frames; actual HUD next-wave click, no synthetic world/unit injection. Separate native45-combat-data directory.
- Enemy unit 6 (Dagger) spawned and traversed official Maze.
- Frame 3805: Duo targets unit 6, ammo 24, 3 bullets; enemy HP 105.
- Subsequent traces show HP reduced by 9 per hit: 96,87,78,...,15,6.
- Frame 3915: ammo 13, unit 6 HP 6.
- Frame 3925: unit 6 gone, target None, bullets 0; ammo 13. Total 17 ammo spent, consistent with 150 HP and 9 damage.
- A later automatic wave spawned unit 120 before unit 6 died; remaining enemies=1 is that later unit, not failed removal.
- Core and Duo remain present at final trace. No panic.

Screenshots were captured but NOT visually inspected; this verifies actual runtime state and input path, not visual fidelity or all gameplay. No source files, root EXE, launcher, user data, Git state, or compilation artifacts were modified.
