# Snapshot 125e

Item turrets now register the original ammo hover bar. The sole source change over published125d is `crates/mindustry/src/ui/fragments/building_bars.rs`; the fixed source still has1902 paths, with one modified and no added or removed files. [Exact manifest](snapshots/diagnostic125e-src.json), SHA256 `7a302b191ba992118affb4cc73233f7bb48104443186ac2596548d7151c8f021`. Workspace check, desktop and server builds all completed with zero errors. No126 API or diagnostic layer is part of this increment.

## Actual ammo-bar acceptance

[Root acceptance](snapshots/root-native125e-acceptance.json) and [native evidence](snapshots/user-turret-ammo127/native/acceptance125e.json) bind an actual960-frame Salvo run, PID12520, natural exit0. The real UI route built Salvo and a copper ItemSource, observed an empty bar at0ammo, filled the turret to30/30, cleared the source through its real configuration, fired four shots and observed26/30. Both controlled and ordinary hover showed the reduced orange fill. Full-to-consumed width decreased57 physical pixels, compared with56.8 expected; the0.2pixel difference is rasterization. The label remains the original localized `stat.ammo`, not a numeric counter.

- Empty Salvo (totalAmmo0) shows localized stat.ammo label and empty bar.
- Copper source supplies actual totalAmmo30/maxAmmo30 and the orange bar fills.
- Real same-source click clear leaves item_source=(None,...); supply stops before firing.
- At frame745 three live bullets/27ammo; after completed burst totalAmmo26; controlled and normal hover show reduced orange fill.
- The full to26/30 bar reduction is57physical pixels; expected56.8pixels, difference0.2pixel from rasterization.
- The label is original fixed stat.ammo, not a numeric ammo counter.
- Original user settings hash unchanged;960frames exited naturally0.

Recorded scope limits:

- Native coverage is Salvo as representative of the generic ItemTurret bar path; other turret types were not individually rerun.
- No broad gameplay completion or unrelated OOM regression claim.

Salvo represents the generic ItemTurret registration path; other turret kinds were not individually rerun. This delivery does not claim complete gameplay, all turret animations or unrelated memory/OOM fixes. Earlier125d campaign and API evidence retains its original scope and version.

## Delivery

Root EXE SHA256 `4a76cdd6258254f3a7b5139d5db1eacdac3247c9bc96be2ddae9aae1a7979fa8`; [installation](snapshots/root-artifact-125e.json). Embedded-assets EXE SHA256 `8f17355e5e6f1c7df93b2b5659dac927f6526846d15f945ab57aa5b4235e9bb3`; matching source ZIP SHA256 `21e9de31601bd2010462617421fd54cb0890b919f9be67a179938e47729d28e9`. [Bundle delivery](snapshots/bundled125e/delivery.json) and [manifest](snapshots/bundled125e/delivered-manifest.json) preserve exact launcher and acceptance scope.

Publication uses an independent index, non-force remote update and full path/mode/blob readback. The default index and moving source worktree remain unchanged.
