# ONE157a incremental delivery

Mindustry Rust - release build 160 (Rust port)
Internal snapshot: ONE157a

Launch Mindustry-Bundled.exe. Java is not required.
Assets extract to %LOCALAPPDATA%/MindustryRust/BundledCache.
Game data is stored under %APPDATA%/MindustryRust/user-data. Use --data-dir for another directory.

Matching source: Mindustry-Bundled-Source.zip, 2015 exact compiled source files.
Source manifest SHA256: 57496d7fc73b8ffff05d0f905cf90d2ef12107ce07283fdeb6833df9d8f51cde

Accepted scope:
- Fresh offline extraction launched the matched executable. Rebind Keys search displayed aZb after editing, then the menu returned.
- The Rust client entered Maze on an official Java 160 local server. The server reported one player while the client remained in Playing.
- Held power node range and link previews appeared. Two built nodes connected. Removing the second removed the line and the first remained through frame 915.

Remaining scope:
- Full feature, multiplayer and visual parity remain incomplete.
- The run did not cover OS drop events, multiline caret behavior, enemy placement checks or reactor payloads.
- Mobile work and startup memory investigation are deferred.
- The Rust server compiled. The multiplayer run used an official Java 160 server.
- The mod extensions in 158 and subsequent protocol changes are outside this release.

Build game: in game/, cargo build --locked -p mindustry-desktop.
Recover wrapper archive: in bootstrap/, python recover_archive.py <Mindustry-Bundled.exe>.
Then build wrapper: cargo build --release --locked.
Complete game/vendor source and license provenance are included.
The bundled launcher passed a fresh, isolated extraction and startup check.

This build integrates the following eight packages over its immediate build baseline. The published source changes 20 files from ONE155a.

desktop_drop_ready, power_next, arc_next, render_next, placement_query157, power_nodes157, text_key157, audio_storage157.
ONE158a and later work excluded.
