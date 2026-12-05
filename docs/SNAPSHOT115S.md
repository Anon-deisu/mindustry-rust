# Snapshot115s - Builder runtime and actual network build/save

## Exact frozen increment

Parent115r: `c06a08326020ecb85321e8d0705c5c98cdd0921b`. The [fixed source manifest](snapshots/diagnostic115s-src.json), SHA256 `a29029c04be9d0370cff281d712cbc2caed751d15caca21bc76bf523a4a11c99`, contains **1791 source/Cargo/vendor paths**, including **1225 Rust files**. Direct parent comparison is **52 modified, 0 added, 0 removed, 1739 unchanged**. The complete Builder-runtime layer's dependency closure is included exactly; its name is not complete AI behavioral approval. [Exact scope](snapshots/snapshot115s-source-scope.json), [layer manifest](snapshots/user-builder-ai/manifest/complete-builder-runtime.json).

The original crash chain was `PayloadSource -> create_unit_payload_base -> UnitWorld::create_detached -> AiRuntime::loaded_controller`. The patch retains actual `ControllerState::Builder` identity and initializes it when bound to the original Unit. Standalone Builder and Command-embedded Builder share dispatch while preserving their distinct positioning/fire semantics. Nullable shared BuildPlan entries, real Unit/Building identities, turret indexes/live ranges and the active turret's short-lived execution context are propagated through frame/event/spawn/save/network and desktop/server callers. The52-file closure is **19 desktop,31 mindustry,2 server**. [Final patch replay](snapshots/user-builder-ai/manifest/complete-patch-replay.json) matches all52 frozen outputs. Accepted115r frame pacing and115p overlay remain included. **115q instrumentation and116/117/120 source are excluded.**

Fixed workspace [check](snapshots/check115s-evidence.json), desktop [build](snapshots/build115s-evidence.json) and server [build](snapshots/build115s-server-evidence.json) passed with exit0/errors0. Desktop EXE SHA256: `0197ccdfb5681fdcc59c007d2eec6ac6bd22f4a7e0a43bac92e7ccdebb729724`. Server EXE SHA256: `c2dfee0a86c02081f2ab055d5144c6713b96cff5aa6b04848cefe88ac75a30dc`.

## Actual server/client acceptance

One owned server (**PID30520**) and desktop (**PID2016**) used fixed115s. Actual reciprocal established **127.0.0.1** sockets, server player `net115s` and the official **Maze sandbox** world were observed. The client used Join UI, not injected world data. Both processes naturally exited **0/0**. [Acceptance](snapshots/native115s-network-acceptance.json), [run](snapshots/network115s-run.json), [commands](snapshots/network115s-commands.jsonl), [result](snapshots/native115s-network-result.md).

Actual Duo tiles were **(112,73) through (112,79)**. The comparison target **(112,79)** changed from air to completed Duo in the server and client saves. All floor/overlay grids match, and the server-after/client full block grids have **0 differences** across256x256 tiles. The earlier planned(114,84) coordinate is not claimed. [Readback](snapshots/network115s-world-readback.json).

Actual **PayloadSource416 at(117,90)** was configured to **Evoke58**. Its emitted save records **3 released units, IDs28-30**; the later server and client saves contain **8, IDs28-35** after source configuration was cleared. Real client Save UI produced `network115s` on Maze. Serialized controller tag2 is the generic factory tag, not live Builder internals. The fixed Evoke factory is `Builder(true,500,false)`; real initialization, generation and continued running passed the original crash chain. **Complete flee/assist/turret/plan behavior is not asserted.** The [unit reader](snapshots/network115s-builder-readback.json) proves actual configuration/entity fields; runtime acceptance comes from the real native sequence, not that reader alone.

### Known observations retained

Active client Quit showed a red **Connection closed / 连接已关闭** notice while the server was still running. Confirming it allowed menu Quit and natural exit. This remains a known UI issue, separately assigned to `network_quit_notice120`;115s does not contain that later fix and is not labeled clean-disconnect UX. Client stderr's **Minimap pixmap is not initialized** is retained.

Original captures and correction notes remain: initial-menu was desktop-occluded, remote-loopback-card already showed the world, duo-built was partly occluded, and evoke-option-hover does not prove tooltip text. Socket/player/save observations establish the state. Extra Duo/zoom inputs are not attributed to an owner. Screenshots and user profiles stay local; their hashes remain in acceptance.

## Installed delivery

Root `Mindustry.exe` and [current-build.json](../current-build.json) identify the accepted115s game. [Actual root installation](snapshots/root-artifact-115s.json).

Delivered **Bundled115s** is **73596928 bytes**, SHA256 `4219f4f60ced14fee7709c6c8bd7b71b2dc54c55b5427075af1944f7cc3cb84b`, containing the same game. Complete corresponding-source ZIP: **5865365 bytes**, SHA256 `a82de6ddee91719aadc4b2c9a254e2b65806ea114bb28feb8797ed3077f9e427`; it contains1791 game paths plus bootstrap, packaging/recovery sources and licenses. [Delivery](snapshots/bundled115s/delivery.json), [manifest](snapshots/bundled115s/delivered-manifest.json), [composition](snapshots/bundled115s/composition-verification.json).

**No new wrapper native run occurred.** Historical bootstrap acceptance is reused for unchanged wrapper/assets composition with independently accepted115s game bytes; final embedded content is verified.

## Preserved history and publication

115r focused cap/VSync/Wasteland observations, including120 selected and78.5FPS displayed, remain their original run.115p drag/resize/persistence,115c build/save/cache/Planet and114c Campaign observations keep their original source versions and timestamps. Earlier113b Rules,113c spawnwave,115b startup and115r network failures remain preserved. This milestone is not full-game or complete-AI acceptance. Inventory mappings are source associations, not functional-completion percentages.

Git contains fixed source, progress and text evidence; no executable binaries, ZIPs, screenshots, generated assets or user profiles. Full compiler stdout remains local. Publication reruns no Cargo, tests or native process. An independent index builds the exact single-parent tree; non-forced remote update is followed by complete path/mode/blob readback and local compare-and-swap. The default index and moving worktree are not staged or reset.
