# Bundled112 isolated native acceptance: PASS

One actual bootstrap launch from initially empty `target/verification/bundled112-native-isolated`, with process-only LOCALAPPDATA=`local` and APPDATA=`roaming` below that directory. No user `--assets` or `--data-dir` argument was passed. No assets/reference directory was supplied in the working directory.

- Fixed bootstrap: `dist/Mindustry-Bundled.exe`, 73,061,376 bytes, SHA256 `f9470e0983af978b4725521f8f14bb0e0b3b2668569e975ef67e48f1fd2ffd71`.
- Bootstrap PID **53868**, natural exit **0**.
- Actual child game PID **53884**, natural exit **0**; parent waited and returned the same exit.
- Extracted child SHA256 `2fd61ce60784c0d183456e0d21ae2f0909319b0fe040f0eb95c339033623f72f`, exactly the independently verified112 EXE (45,805,056 bytes).
- Real OpenGL menu rendered at **2560x1494**, loading4212ms; `bundled112-native-menu.png` was viewed and shows the actual Chinese game menu, icons, logo and terrain backdrop.

## First-run extraction and independent writable data

The original bootstrap resolved its own assets to `local/MindustryRust/BundledCache/assets` and its child to `.../runtime/Mindustry.exe`. stderr records `extraction=installed`, child PID and `game_exit=0`.

All **2881** extracted asset files exist and match the bundle index. All **2874** original official-manifest asset entries independently match their SHA values. The official `upstream-assets.json` hash matches the build/index record.

Payload accounting is **2923 files = 2922 index entries + bundle-index.json itself**. Every indexed extracted file matches length/hash; the extracted index is byte-identical to the original. Cache inventory/stamp are generated bootstrap bookkeeping, not additional payload assets.

Actual user settings/previews were created only under `roaming/MindustryRust/user-data`, separately from the managed cache. Exact file hashes are in the acceptance record. System environment and the original user profile were unchanged.

## Evidence

- `bundled112-native-run.json`: exact argv/cwd/environment overrides, bootstrap PID, original build/index/EXE hashes and raw child log lines.
- `bundled112-native-acceptance.json`: child PID/exit/actual child hash, full extracted index verification, original official-manifest verification and user-data path evidence.
- `bundled112-native.stderr.log`, `.stdout.log`, `bundled112-native-menu.png`.

One bootstrap and one game process only; no retry/new suite. Root EXE remained112 before and after. No source edit, Cargo, Git or root replacement was performed by this runner. Native slot released.
