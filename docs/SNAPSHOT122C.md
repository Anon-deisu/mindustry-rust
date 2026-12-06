# Snapshot 122c

This increment integrates the Ability reference/hover layer, mod-atlas load-before-createIcons correction, original shield shader composition, retained Host/Menu/Schematic event owners and schematic save UI on published 117e. The fixed source has **1859 paths**, with **3 added and 39 modified**, no removals. [Manifest](snapshots/diagnostic122c-src.json), SHA256 `95f080a90a6d3860540919685c38bcc8ffa72193e0f05d506823c6203e656589`. Workspace check, desktop and server builds completed with zero errors. This count describes source inventory, not complete-game progress.

## Actual 122c acceptance

[Root acceptance](snapshots/root-native122c-acceptance.json) binds the exact executable and source manifest. The [native manifest](snapshots/native122c-ability/manifest.json) records the actual 620-frame Quasar run (PID8632) and 220-frame Join run (PID41020), both exit0. Transparent shield interiors expose terrain and units while outlines and wave bands remain visible; hovering Quasar shows health and shield capacity. The main-menu Join page opens without crashing. Community HTTP requests ended with os10054, so this run does not accept successful server-list retrieval or a server connection. Shield absorption/depletion and alternate animation/pixelator settings remain unverified. Host/Menu/Schematic changes compiled; schematic saving and event listener mutation semantics were not exercised.

The root's accepted observations are:

- Real PayloadSource configuration creates Quasar units; live hover displays health and shield capacity.
- Shield interiors now expose terrain, buildings and units with gold outlines and wave bands instead of opaque polygons;620frames exited0.
- Actual main-menu Join page opened with unchanged copied user settings and community servers enabled/default;220frames exited0.
- Workspace check,desktop and server builds completed with zero errors; no test suite added or run.

Recorded scope limits:

- Community server HTTP requests were closed by remote endpoints(os10054); server-list retrieval and connecting to servers were not accepted by this run.
- Shield damage absorption/depletion and alternate animation/pixelator settings were not runtime-verified here.
- Host/Menu/Schematic source changes compiled; this run does not verify schematic saving or listener mutation semantics.
- Whole-game feature and turret animation parity remains incomplete.

## Historical visual supplements

[Root visual review](snapshots/root-visual-supplement122.json) preserves the original run versions. Existing 115t core-panel movement captures measured zero relative integer-pixel displacement. Four ordinary-Conveyor copper captures from 115u/117e fit the original 5-world-unit/20-pixel quad; the colored art covers 17 rows because of sprite transparency. This does not extend the item-size acceptance to ArmoredConveyor, Duct or DuctJunction.

The [117e turret observation](snapshots/user-turret-fidelity/native122/acceptance.json) confirms Duo's barrels and Salvo's side/barrel parts while idle, and five published atlas regions match their official sprite pixels. It does not establish every turret, firing, recoil, warmup or heat animation, nor validate the separate mod-atlas order fix. These records are not relabeled as 122c runs.

## Delivered artifacts

Root EXE SHA256 `ffb50027caf10b0e8f7d78deb31652fc4b967766873719b26a5f43d52e326b03`; [installation](snapshots/root-artifact-122c.json). Embedded-asset EXE SHA256 `7eb3da05f47d29a68fc70cc7aa9bcf4249efd813e592a9358018e7a197a12c3f`; matching source ZIP SHA256 `77ff4dd971847242d1ee56c841b950a3b315463d32b30d982d4361530133487c`. [Bundle delivery](snapshots/bundled122c/delivery.json) and [manifest](snapshots/bundled122c/delivered-manifest.json) state the exact launcher composition and execution scope.

Publication uses an independent index and a non-force remote update, with complete path/mode/blob readback. Historical records remain unchanged.
