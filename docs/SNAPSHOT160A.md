# ONE160a incremental delivery

Mindustry Rust - release build 160 (Rust port)
Internal snapshot: ONE160a

Launch Mindustry-Bundled.exe. Java is not required.
Assets extract to %LOCALAPPDATA%/MindustryRust/BundledCache.
Game data is stored under %APPDATA%/MindustryRust/user-data. Use --data-dir for another directory.

Matching source: Mindustry-Bundled-Source.zip, 2020 exact compiled source files.
Source manifest SHA256: f3dc28e4602051b2d1b26d544c06373abeff8de7072c1b8c1dcc60449815b715

Accepted scope:
- A new ordinary flying unit was visible in the Chinese database. Its generated outline matched the 32 by 32 pixel expectation. Its description, statistics and recipe quantities 43 and 7 appeared in the detail view.
- The modified air factory capacity reached 86. In an isolated install layout the Rust server found the staged assets without an override and reported the same mod enabled.
- The packaged client extracted the matching executable and assets and displayed its Chinese menu.

Remaining scope:
- No actual unit production cycle, weather effects, asteroid generation or wave spawn was observed in this run.
- The server startup check used a hard link for the executable and a directory junction to staged assets. It did not host a network game.
- Full port, visual and multiplayer parity remain incomplete. Mobile work and memory investigation remain deferred.

Build game: in game/, cargo build --locked -p mindustry-desktop.
Recover wrapper archive: in bootstrap/, python recover_archive.py <Mindustry-Bundled.exe>.
Then build wrapper: cargo build --release --locked.
Complete game/vendor source and license provenance are included.
The accepted runtime scope and its evidence are included in game-native-acceptance.json.

This build integrates the following six packages over ONE159a. The source update changes 17 files.

unit_icons160, planet_generator160, server_assets160, text_area160, weather_status160, unit_recipes160.
Later snapshots are excluded.
