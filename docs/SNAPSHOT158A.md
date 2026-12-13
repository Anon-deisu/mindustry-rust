# ONE158a incremental delivery

Mindustry Rust - release build 160 (Rust port)
Internal snapshot: ONE158a

Launch Mindustry-Bundled.exe. Java is not required.
Assets extract to %LOCALAPPDATA%/MindustryRust/BundledCache.
Game data is stored under %APPDATA%/MindustryRust/user-data. Use --data-dir for another directory.

Matching source: Mindustry-Bundled-Source.zip, 2020 exact compiled source files.
Source manifest SHA256: c83199bf89d75facf96752c54cf6312e277896cb3823a9f25735d647433109c7

Accepted scope:
- Desktop and dedicated server both initialized Field Survey 158 from identical unmodified mod inputs. The Rust server listed the mod as enabled and exited normally.
- The Chinese database displayed localized item, flying unit, planet and sector content. The planet filter selected the expected sector. The unit had health 815, armor 3, speed 9 and capacity 50.
- Fresh bundled extraction launched the matching Rust executable. The mod icon, Chinese unit name and calculated capacity appeared in the packaged database.

Remaining scope:
- Gameplay, multiplayer and UI parity remain incomplete.
- The scoped mod run covered content startup and the database. Planet landing, live weather, modded multiplayer and unit spawning remain unverified.
- The unit used an existing local sprite with internal=true. Other unit icon generation paths need verification.
- Mobile development and startup memory work are deferred.
- Subsequent RPC work is outside this snapshot.

Build game: in game/, cargo build --locked -p mindustry-desktop.
Recover wrapper archive: in bootstrap/, python recover_archive.py <Mindustry-Bundled.exe>.
Then build wrapper: cargo build --release --locked.
Complete game/vendor source and license provenance are included.
The accepted runtime scope and its evidence are included in game-native-acceptance.json.

This build integrates the following six packages over ONE157a. The source update adds five files and changes 22.

mod_unit_next, mod_weather_next, mod_planet_next, mod_sector_next, planet_rules157, server_campaign157.
Later snapshots are excluded.
