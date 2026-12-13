# Bundled114c isolated startup: passed

One bootstrap launched from initially empty `bundled114c-native-isolated`, with process-only LOCALAPPDATA=`local` and APPDATA=`roaming` below it. No external assets/reference directory was supplied in that cwd, and no user --assets or --data-dir argument was passed.

- Candidate EXE: `bundled114c/candidate/Mindustry-Bundled.exe`, **73457152 bytes**, SHA256 `78d107358a5ac17fec080d759b4673d59edbafd9d0ed07c2d659a1e53347949e`.
- Bootstrap PID **27948**, actual embedded-game child PID **940**, both natural **exit0**.
- Child SHA256 `f91bc40dbf4258542c7ecaca2ac7d589ed06273c617b6a6571f2cf741d06fda8`: byte-identical to the already campaign/baseline-accepted114c game.
- Actual Chinese OpenGL menu rendered at **2560x1494**, loading **3960ms**; `bundled114c-native-menu.png` was viewed.
- Start `2026-12-05T06:31:42.428461+00:00`, end `2026-12-05T06:31:48.570913+00:00`. No logged panic, stack overflow or GL error.

## Real extraction and independent user data

The actual bootstrap installed its managed cache at `local/MindustryRust/BundledCache`; the child used the embedded runtime/Mindustry.exe and assets. All **2922 indexed files plus the index itself** match original payload lengths/SHA; **2881 assets** match the bundle index and **2874 official assets** independently match the original official manifest. Extracted child and index hashes match build evidence.

Settings and previews were actually created under `roaming/MindustryRust/user-data`, outside the managed resource cache. Only subprocess environment was overridden; system environment and the ordinary user profile were untouched.

## Evidence and unchanged delivered artifacts

`bundled114c-native-run.json` records exact command/cwd/environment, bootstrap PID, raw child-PID/exit lines and all runtime hashes. `bundled114c-native-acceptance.json` records child identity, extracted index verification, original official-manifest verification and generated user-data paths.

Root Mindustry.exe stayed at114c `f91bc40dbf4258542c7ecaca2ac7d589ed06273c617b6a6571f2cf741d06fda8`. Delivered dist/Mindustry-Bundled.exe stayed at112 `f9470e0983af978b4725521f8f14bb0e0b3b2668569e975ef67e48f1fd2ffd71` before and after. No candidate install, source edit, Cargo/tests/Git, campaign/save rerun or retry occurred. The native slot is released; root retains final dist replacement approval.
