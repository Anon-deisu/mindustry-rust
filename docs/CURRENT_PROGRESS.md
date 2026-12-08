# Current progress — source 148a

The complete original port remains active. This page records the immutable `diagnostic148a-src` snapshot, with 1971 source/Cargo files and source-manifest SHA256 `74b93813d28e1dec79506b9de8e1cccdd602be8f7b216f8c124c2d42876ef2e3`.

## Formal delivery and this WIP branch

- Formal `main` remains commit `d8e4d6f51a37de20c9259f16b5ac71dec788abe3` (136a).
- `wip/source-148a` carries source progress only. Installed root EXE, bundled artifacts and user data are unchanged by this update.
- The displayed version remains `release build 160 (Rust port)`. The fixed upstream source is distinct from the v160 tag.

## Build and targeted runtime evidence

Workspace check, desktop build and server build completed with exit code 0. Exact binaries:

| Artifact | SHA256 |
| --- | --- |
| Desktop | `dbf7dee9ad796e05d5b4d668cddfa17bf9bf37bbfd1c57d83cec8c2cf8f018dc` |
| Server | `810cf8ebeff7a6f340af782c79836d47181427eb95499ea2f5cf31fdc531c10c` |

The actual 148a desktop Surface route reached menu, world Playing, rendered Planet Map Paused, then returned to world Playing. It rendered at 1350×1050 and exited naturally after 350 hidden scripted frames with code 0. Trace and Planet Map OCR establish these transitions. Nonblank captures and world/return pixel sampling establish rendered output; they do not establish original visual fidelity.

Authoritative local records are `target/verification/diagnostic148a-handoff.json` and `target/verification/native148/surface/acceptance.json`. These evidence paths describe local verification records; generated verification trees are outside this source publication.

## Current implementation and remaining scope

148a includes the real DesktopSurface, retained ClientRuntime loading future, actual HWND clipboard provider and desktop Surface consumers. It retains 147 configuration-sound commands and explicit GPU targets. The shared Loadout edit/reopen result, Java v160 construction/destruction and campaign-key evidence remain separately versioned with their original snapshots.

Still required:

- Actual resize, surface detach/reattach and Windows clipboard HWND operation acceptance.
- Full host input/frame and ControlLifecycle background pause integration.
- Concrete Android JNI/iOS UIKit hosts, target dependency split, actual GLES/nonzero mobile drawable execution and device lifecycle behavior.
- Direct visual review and complete original UI/game fidelity, broader multiplayer compatibility, and remaining gameplay branches.
- Configuration-sound audible output, spatial pan/UI-bus behavior and no-duplicate playback runtime evidence.

The 140b canonical PNG overwrite remains recorded under `native141/basic/historical-capture-contamination.json`; overwritten images are not presented as original 140b witnesses. Existing source inventory and functional matrix statistics retain their historical snapshot meanings.

General performance optimization remains deferred until complete original-port parity is confirmed. This WIP page does not approve release-artifact replacement.
