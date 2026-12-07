# Development source checkpoint 140b

Recorded 2026-12-08. Branch: wip/source-140b. This describes development source, not a release approval or completion percentage.

## Delivered versus compiled

| State | Snapshot | Evidence scope |
| --- | --- | --- |
| Latest accepted executable delivery | 136a | Root executable, embedded-assets executable and matching source ZIP; published commit d8e4d6f51a37de20c9259f16b5ac71dec788abe3 |
| New WIP source checkpoint | 140b | 1959 source/Cargo files; workspace check and desktop/server builds all exit 0 |
| Later private work, not included | 141 / 142 | Shared-client boundary, MobileInput, GLES adaptation and Loadout quantity text editing are separate packages |

140b source manifest SHA256: e5c735eb2da0686422c34438eb49a6eef4a6f5ff1f367f27c6952af6e4e6b4cb.

140b desktop SHA256: 4488cab803e16f396f25ace921232743d398d9ddbae64e08662063025e79c930.

140b server SHA256: 87a983ebae9aad04a3387dd07ea58e5ed89f8b7f73bc958deddf31916fc1edb2.

Executable hashes identify local build evidence only; this WIP update does not distribute or install those binaries. Local authoritative handoff: target/verification/diagnostic140b-handoff.json.

## Accepted, bounded runtime observations

- 136a: actual placement previews, Water/Hydrogen LiquidSource animation, same-version Rust desktop-to-Rust server entry and Duo construction, and the specified Fi API cases. Each keeps its recorded scope.
- 137a: actual editor mode popup selection/cancellation and Load/Rename cursor/selection editing. Cancelling rename preserved save bytes.
- 138a: held Duo and Overdrive range geometry and translation were recorded; representative coverage is not all range families.
- 138a Java interoperability: a real Rust desktop joined the official Java v160 server through normal UI, built a Duo at tile (115,84), then removed it. Client and server read duo then air, the client remained Playing, and both processes exited 0. This proves that repaired construction chain, not every protocol or multiplayer behavior.

Local Java root acceptance: target/verification/root-java138a-acceptance.json.

## Remaining acceptance and implementation

- **138 visual review remains open.** Real Bloom/Animated Water/Pixelate settings, construction and shots ran, with local pixel and runtime records. Direct visual fidelity approval was not recorded because image delivery was unavailable. Root review: target/verification/root-effects138a-review.json.
- **139 necessary UI acceptance remains in progress.** Payload bars, objective clipboard feedback, logic layout/playtest access and campaign bindings compile; not all four are runtime accepted. The existing hidden-input parser lacks physical C/V shortcuts and uses the system clipboard, so that clipboard route remains unexecuted under the current isolated-input rules.
- **140 CustomRules native acceptance remains pending.** Search, numeric and music TextFields and their three consumers compile in 140b. The preceding 140a borrow error is retained in its failed-build record; 140b contains the one-line correction.
- Android/iOS still require actual native application/runtime, platform services, GLES presentation and mobile input consumers. Compiled launcher policy libraries are not playable mobile applications.
- Full original game behavior, all UI, effects, campaign playthroughs and complete original-server data synchronization remain within the goal. Narrow checks do not establish whole-system parity.

## Version and optimization policy

Display/protocol version remains build 160 with the explicit Rust port label. Fixed upstream revision 19a0f40d44514f4802a8b79770456e7e32e34da0 is not identical to the v160 tag.

General performance optimization is deferred until the full port is confirmed. It must preserve original UI, game behavior and synchronization. Startup-memory findings remain retained evidence, not a completed optimization or measured saving.

Historical PORT_STATUS.md and FEATURE_MATRIX.md retain their dated snapshot statistics. This document does not convert file mappings or successful compilation into a full-game completion rate.
