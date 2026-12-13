# ONE155a incremental delivery

Mindustry Rust - release build 160 (Rust port)
Internal snapshot: ONE155a

Launch Mindustry-Bundled.exe. Java is not required.
Assets extract to %LOCALAPPDATA%/MindustryRust/BundledCache.
Game data is stored under %APPDATA%/MindustryRust/user-data. Use --data-dir for another directory.

Matching source: Mindustry-Bundled-Source.zip, 2015 exact compiled source files.
Source manifest SHA256: 92e79428d9e8d88ed4f371484f060fdf6e1174c7e75cd9337c667a087294988a

Accepted scope:
- First click Join and Back returned normally. Controls search, cursor edit and reopen reset worked.
- Loaded the archived Serpulo campaign save, opened the planet screen and returned to the same player and core.
- Joined a local official Java build 160 Maze game. The server reported one player and the client stayed in Playing through frame 540.
- A fresh isolated extraction of the bundled executable launched the matching Rust game and rendered the Chinese menu.

Remaining scope:
- The full source port and visual parity remain incomplete.
- The Java server check covered admission and world transfer. Extended synchronization and the Rust server runtime still need verification.
- The menu sample showed 1,048.8 MiB of private commit. Startup memory remains open.
- Mobile targets are deferred. OS file drop, focus transitions, native chooser behavior and every gameplay path have not been validated.
- Snapshots 156 and later are outside this release.

Build game: in game/, cargo build --locked -p mindustry-desktop.
Recover wrapper archive: in bootstrap/, python recover_archive.py <Mindustry-Bundled.exe>.
Then build wrapper: cargo build --release --locked.
Complete game/vendor source and license provenance are included.
The bundled launcher passed a fresh, isolated extraction and startup check.

Included incremental packages: platform_next, lifecycle_next, mobile_controller_next, mobile_host_next, ui_next, editor_import_next, save_next, segment_next, android_next, ios_next, turrets_next, logistics_next, arc_scene.
ONE156a and later work excluded.
