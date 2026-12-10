# ONE154b incremental delivery

Mindustry Rust - release build 160 (Rust port)
Internal snapshot: ONE154b

Launch Mindustry-Bundled.exe. Java is not required.
Assets extract to %LOCALAPPDATA%/MindustryRust/BundledCache.
Game saves/settings/mods: %APPDATA%/MindustryRust/user-data.
Explicit --data-dir selects another game data directory.

Matching source: Mindustry-Bundled-Source.zip (1980 files).
Source manifest SHA256: ecf5358b3a00ed48a68ae4702ac95800ff2715fd4e4a5995000a540b3376d51c

Accepted scope:
- Join dialog first click/open and Back return through ordinary UI without crash
- Archived saved campaign entry, planet UI and return to Playing; natural exit0
- Real official Java160 Maze server admission/world entry; paired live player/status and rendered client; both exit0
- Bundled fresh extraction with isolated paths launches exact accepted EXE and embedded assets; exit0

Remaining scope:
- Full original game/UI port remains incomplete
- No claim all30 package behaviors or full multiplayer protocol have runtime acceptance
- Private committed memory remains about1.1GiB in these observed Windows runs; attribution/fix pending
- Native Android/iOS, pending155a platform/UI/mobile changes excluded
- No full visual parity or audible sound assertion
- Rust server compiled; interoperability run used official Java server, not this Rust server
- Build160 identity retained on pinned upstream19a0f40d; complete equality to official v160 source tag not established

Build game: in game/, cargo build --locked -p mindustry-desktop.
Build wrapper: in bootstrap/, python recover_archive.py <Mindustry-Bundled.exe>
then cargo build --release --locked.
Complete game/vendor source, licenses and source-lock are included.
Wrapper built once by integrate_ready; root ran fresh isolated extraction once and reviewed the menu. Delivery verified embedded payload by byte readback.

Included packages: abilities, audio, bullets, campaign, damage, drawparts, editor, environment, factories, filters, fog, fonts, generators, heat, join_ui, liquids, logic, network, pathfinding, payloads, physics, production, research, save, schematics, server, settings, universe, weapons, weather.
Next packages are excluded.
