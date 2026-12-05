# 115s real network and Builder factory acceptance

Accepted limited scope: one server (PID30520) and one desktop (PID2016), both fixed115s; actual127.0.0.1 TCP peers, player net115s, original Maze sandbox, completed construction, real Evoke factory/release/update path, two actual saved worlds, and natural exits0/0.

- World reader: all8 checks pass. Three floor/overlay grids match; server-after/client full block grids match exactly.
- Actual completed Duo tiles: (112,73) through (112,79). The comparison target is (112,79), air before and completed after/on client. The planned(114,84) target is not claimed.
- PayloadSource416 at(117,90): emitted save records unit58/Evoke; after/client record configuration cleared.
- Released Evoke: emitted has3 entities IDs28-30; after/client have8 IDs28-35, all type58/team1/controller tag2.
- Tag2 is generic factory serialization, not live Builder internal state. Fixed115s Evoke factory is Builder(true,500,false); real configuration, release and continued runtime pass the original failure chain. This is not complete flee/assist/turret/plan behavioral acceptance.
- Client Save UI wrote network115s, map Maze. Server observed player count1 then0; both owned processes exited naturally with code0.

Known issue retained: active Quit showed a red Connection closed notice while the server was still running. Confirming it allowed normal menu exit. It is assigned to network_quit_notice120 and not labeled clean-disconnect UX. Client stderr also retained Minimap pixmap is not initialized.

Input/desktop changes were recorded. Some screen labels are not successful-state assertions: initial-menu was desktop-occluded; remote-loopback-card already showed the world; duo-built was partly terminal-occluded. Authoritative player/socket/save observations, not those labels, establish the accepted state. Existing failed115r evidence, root115r executable and user data were not changed by the native owner.

Readbacks: network115s-world-readback.json and network115s-builder-readback.json. No additional native, FPS, campaign or editor scenario was run for packaging.
