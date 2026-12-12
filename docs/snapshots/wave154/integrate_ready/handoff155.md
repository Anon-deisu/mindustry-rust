# ONE155a: checks and desktop/server builds passed

Exact parent baseline is immutable ONE154b bound by ONE154b-final.json. The new snapshot is ONE155a; no predecessor source, accepted executable or donor package is overwritten. Final source/build bindings are ONE155a-final.json and manifest155.json. All four stages passed with zero errors; 94 changed paths across 2015 snapshot files.

## Selected source

Thirteen packages: platform_next, lifecycle_next, mobile_controller_next, mobile_host_next, ui_next, editor_import_next, save_next, segment_next, android_next, ios_next, turrets_next, logistics_next, plus ONLY the reviewed wave153/arc/scene provider. Their exact manifest/patch hashes are preflight155.json. Prior154b changes remain included.

- One canonical selected controller and one injected service box; startup/lifecycle retains those owners. Shared hints use InputHandler directly.
- UI controls use the exact Arc TextField provider; hidden-dialog/Wiki behavior and placement UI are connected. Final Scl is applied once; physical native density/pointer coordinates remain unchanged.
- Native file completion acknowledges success only after provider commit. External map imports retain per-confirmation continuations and the imported map identity. Ordinary save import uses the same missing-mod confirmation and delayed load path.
- Mobile network migration comes from mobile_host_next/required-network-hook.patch, applied over154b RPC adapters and Join-success callback. Existing String-read lifetime corrections are retained.
- Save_next cumulative map_io supersedes only the earlier map_io delta; world_entity_io from154b remains unchanged. New StoredMap legacy/RLE behavior and preview use the same metadata.
- Segment update/link changes preserve physics local_player initialization. No unsupported generated Segment serialization class is invented.
- Android/iOS source provides real native owner/provider wiring. Their identical Android Cargo overlap is deduplicated. Native SDK/device gates remain open.
- Turret fire allocation identity and directional-liquid-bridge relative-edge corrections were explicitly admitted before freeze.

## Contextual resolution and compile repair

merge-resolutions155.json records six overlapping spans across lib.rs/native_ui_scene.rs. Independent startup mobile flags and placement synchronization were combined; selected-controller blocks retained final Scl; modal-pause sync and mobile event drain coexist. Schematics and campaign/server registrations remain singular.

Offline Cargo metadata resolution changed only Android/iOS package dependency lists in Cargo.lock (lock155.patch). The compile correction changes one remaining HintContext placing access from desktop.handler to shared handler. An intermediate mistaken input.block edit failed and was corrected; all attempts are retained in diagnostics. compile-fixes155.patch is the net source correction.

## Evidence / delivery

Only Windows x86_64-pc-windows-msvc is installed. The necessary pipeline is workspace check, host client --lib --no-default-features check, desktop build, then server build serially against target/diagnostic35. Manifest155 records exact success/evidence and artifact hashes. Target-scope155 documents absent native SDK/targets; host no-default success is not an Android/iOS compile claim.

changes155.patch with base155/overlay155 is the complete final incremental delta against exact final154b. ONE155a-freeze.json records pre-repair merge, ONE155a-final.json records exact compiled source. Executables remain bin155/mindustry-desktop.exe and bin155/mindustry-server.exe. Root performs runtime acceptance/release; no tests, GUI, install or Git actions were executed here.

## Exact exclusions and remaining scope

Do not include memory_next, memory_lifecycle_next, ai_next, effects_next, native_hide_next, android_hide_next, be_control_next or server_be_next in155a. Modding localization timing and actual GameService backend/update dependencies remain deferred. Other unfinished render/power/Arc packages are not implicitly imported.

Android true EGL-context-loss resurrection, separate Hide outcome, JVM-mod dispatch and chooser localization remain native handoff limitations. Apple SDK/framework availability, signing and device operation remain native acceptance work. Segment save/sync codecs are not applicable to the pinned generated family mapping and remain unchanged; save Fire/Puddle lifetime changes are not supplied by save_next. This integration does not assert full port or native runtime completion.
