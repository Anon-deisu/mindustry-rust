# Snapshot45 native candidate acceptance

Actual run of immutable `target/verification/snapshot45-bin/Mindustry.exe`, SHA256 `5a1d4e0f9dde67e45081671a97500e21c0fb9cc00368c68a06a4802f36800a40`, bound to `snapshot45-src.json` manifest SHA256 `f62930b216309bc56aa5a5a88533b172c5d5bbe4b726a92e557f518bf8c157da`.

Evidence: `native45-candidate-run.json`, `native45-candidate.events`, `native45-candidate.stderr.log`, `native45-candidate.stdout.log`. The input events and frame ordering are identical to native44b-build-demolish.events; only the two screenshot output paths changed to preserve historical evidence. Isolated data directory: `native45-candidate-data`.

- Native map startup and first rendered frame succeeded, 1350 x 1050 physical output.
- Frame60: player Some(2), Alpha type35/team1, HP150, core-shard at(111,84), copper200.
- Frame75: real construction at(114,84), progress0.4, queued builder plan, copper186.
- Frame160: Duo at(114,84), team1, HP250, turret state exists; no remaining construction/plan; core copper165.
- Frame200: actual demolition plan and construct state, copper177.
- Frame320: Duo and turret state absent, construction/plans empty, core remains HP1100, copper183, original player unit remains HP150.
- Process PID6572 completed 340 frames with exit0; no panic.

This establishes candidate45 startup/spawn/physical construction/demolition with copper200->165->183. It does not claim new combat, save/load, visual fidelity, or complete gameplay acceptance. Screenshots were captured but not visually inspected. No source, root executable, launcher, Git state, preview user data or build outputs were modified. Root executable replacement remains the parent acceptance decision.
