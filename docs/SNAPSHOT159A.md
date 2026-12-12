# ONE159a incremental delivery

Mindustry Rust - release build 160 (Rust port)
Internal snapshot: ONE159a

Launch Mindustry-Bundled.exe. Java is not required.
Assets extract to %LOCALAPPDATA%/MindustryRust/BundledCache.
Game data is stored under %APPDATA%/MindustryRust/user-data. Use --data-dir for another directory.

Matching source: Mindustry-Bundled-Source.zip, 2020 exact compiled source files.
Source manifest SHA256: bd7d3051660c242b45e36c7db248950505dcaa7aed18a42493eee7ba1a12207c

Accepted scope:
- The client joined a local official Java 160 server. The server reported a live player in Maze during withdrawal.
- Opening the shard showed 200 copper. Taking 30 produced 170 at the shard and 30 on the unit. Returning the 30 restored 200 at the shard and 0 on the same unit. Counts remained stable through subsequent samples.
- The packaged client extracted the matching executable and assets and displayed its Chinese menu.

Remaining scope:
- Inventory values were observed on the connected Rust client. Stock server status reported the player and map only.
- This session did not exercise every message type, multiple clients or the Rust server runtime.
- Full port, visual and multiplayer parity remain incomplete. Mobile work and memory investigation remain deferred.

Build game: in game/, cargo build --locked -p mindustry-desktop.
Recover wrapper archive: in bootstrap/, python recover_archive.py <Mindustry-Bundled.exe>.
Then build wrapper: cargo build --release --locked.
Complete game/vendor source and license provenance are included.
The accepted runtime scope and its evidence are included in game-native-acceptance.json.

This build integrates the following nine packages over ONE158a. The source update changes 34 files.

rpc_block_snapshot, rpc_editor_team, rpc_markers, rpc_payload, rpc_popups, rpc_research, rpc_tiles, rpc_tile_single, rpc_items.
Later snapshots are excluded.
