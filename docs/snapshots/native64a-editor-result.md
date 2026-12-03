# Native64a actual editor metadata acceptance

Two actual native runs used fixed snapshot64a-bin/Mindustry.exe SHA25620b2d82b28dec54ccec51fa87fc5be1168aa5aaedd05193a00c22cf002063904, original assets and isolated profiles. Root64 EXE and all game sources remained unchanged. Both runs naturally exited0, no panic, no terminated processes. No Cargo, tests or Git.

## MapLocales add/apply/editor save: actual persisted route established

native64a-locales-run.json records actual command/PID42604/exe/input hashes and captures. Physical menu clicks opened Editor, named Port64aLocales, opened Locales, typed key/value, Add, Apply, Back and editor Save. Actual generated maps/Port64aLocales.msav is version13 and200x200. native64a-locales-metadata.json contains its SHA256 and full actual tags. The saved locales object is zh -> 名称port64a-key -> 文本Port64aValue.

The source-derived plan incorrectly assumed empty new-property fields. Pinned MapLocalesDialog.java146/148 uses localized property name/text as INITIAL TEXT, not placeholder. Rust matches this at map_locales_dialog.rs1017-1020; physical typing therefore correctly appended to 名称 and 文本. This is not reported as the exact bare-key scenario passing, nor as a production defect. The actual typed suffixes persisted via Add/Apply into the original editor tags and real file, establishing that route. Actual selected locale is zh, not guessed zh_CN. No second run was needed to prove those real typed values persisted.

## WaveInfo clear/add/commit/editor save: passed

native64a-wave-run.json records actual command/PID7932/hashes and exit0. The actual flow opens Waves, Edit/Clear/Confirm, Add and first actual unit choice, Back commits, editor Save. Generated maps/Port64aWaves.msav is version13, name Port64aWaves, width/height200, and rules.spawns is exactly [{"type":"dagger"}]. Actual full rules/tags and file hash are in native64a-wave-metadata.json. This distinguishes edited/committed waves from the original defaults/empty list. No direct UI commands, state injection or forged map input were used.

## Scope

MapLocales/WaveInfo leaf and map_editor_dialog source bytes match diagnostic66 geometry plan. Native scene file differs only by the unrelated VariableReactor displayed-power branch; actual route worked on immutable64a. UiTrace has no editor/locales/wave flags, so labels were not used as proof. Actual emitted map metadata is authoritative. PNGs were captured but not visually inspected; pixel fidelity, full field editing/clipboard/undo, nullable locales, roundtrip reopening and all wave graph behavior are not accepted by these two minimal runs.

