# snapshot89a Router declaration semantics - native acceptance

## Result

All three declaration checks passed against the same frozen executable. These observations read the actual ContentRegistry, canonical World Blocks and LogisticsBlock payloads after ordinary Mod loading.

| Profile | PID / exit | Registry / World Block totals | Original `router` | New prefixed Block |
|---|---:|---:|---|---|
| No-Mod baseline | 45364 / 0 | 447 / 447 | ID 266, Router speed 8 | Both fixture names absent |
| No-`type` replacement | 54348 / 0 | 447 / 447 (delta 0) | ID 266, Router speed 11 | `port82-replace-router`: lookup None, both exact-name ID lists empty |
| Explicit-`type` redeclaration | 40840 / 0 | 448 / 448 (delta +1) | ID 266, Router speed 8 | `port82-redeclare-router`: ID 447, Router speed 13 |

The original Router requirement remains canonical copper ID 0 / amount 3. The newly declared Router has canonical copper ID 0 / amount 1, shown build visibility, always-unlocked true, size 1, health 40 and Distribution category. Registry and World item names agree in every requirement tuple.

The expected explicit-type warning is present in the redeclaration stderr log. No content error or panic appears in these three logs. Each run produced the native first-frame log at 1350 x 1050, reached menu traces at frames 20 and 40, and exited naturally. No process termination was needed.

## Fixed inputs and execution

- Executable: `target/verification/snapshot89a-bin/Mindustry.exe`
- Executable SHA256 before all runs and after the last run: `e8444789d43b617ea835fa61b172a6d70032f6aaaf037d0933f49807e696e069`
- Source manifest: `snapshot89a-src.json`, SHA256 `7858aa99370e2527d50373766009191f958e7b00e17729f699abfa0276b40b27`
- Fixture manifest: `native82-router-fixture-manifest.json`, SHA256 `e2cce2929241223ef3e166542014122a0dea0a6ce9425dc991aa72490397f05b`
- Runner: `run_native89a_router_declarations.py`, SHA256 `a891f220b243a05c85683ed562fa6d4dfac31f8afa3989ce3ce43991e833255e`
- Each event file SHA256: `0379323e414bba159795c2948465addf6eb1b769b3b88fa6daa206c22113ebe0`

Each `native89a-router-*-data` directory was newly created. Baseline contained no Mods. Replacement copied exactly its two manifest-listed ordinary inputs; redeclaration copied exactly its five. No previous settings, launch IDs, saves or runtime state were copied. Every copied file matched the existing fixture manifest before launch and again after its run. Exact input paths, byte lengths and hashes are recorded in the corresponding `-run.json`.

The event scripts perform only read-only `trace` and `block` observations:

```text
20 trace router-declaration-menu
25 block router
30 block port82-replace-router
35 block port82-redeclare-router
40 trace router-declaration-observed
```

No Cargo, game-source edit, test suite, Git operation, root EXE replacement, world injection or repeated Router build/transport/atlas scenario was performed. Existing primary Router gameplay and atlas evidence remains in `native82-router-result.md`. This report approves declaration state only; object numbers from separate processes are recorded but are not used as cross-process object identity evidence. Visual approval and warning-dialog interaction were not part of this narrow read-only run.

## Commands, raw observations and artifact hashes

### baseline

- Start UTC: `2026-12-03T12:15:09.057704+00:00`
- Finish UTC: `2026-12-03T12:15:14.823042+00:00`
- PID: `45364`; exit: `0`
- Working directory: `D:\MDT\mindustryrust`
- Command (exact argv is in `native89a-router-baseline-args.json`):

```powershell
& "D:\MDT\mindustryrust\target\verification\snapshot89a-bin\Mindustry.exe" "--assets" "D:\MDT\mindustryrust\target\assets" "--locale" "zh_CN" "-width" "900" "-height" "700" "-maximized" "false" "--data-dir" "D:\MDT\mindustryrust\target\verification\native89a-router-baseline-data" "--hidden" "--frames" "60" "--input-script" "D:\MDT\mindustryrust\target\verification\native89a-router-baseline.events"
```

Actual stderr observations:

```text
[BlockDefinitionTrace] frame=25 requested="router" registry_block_count=447 world_block_count=447 registry_lookup=Some(266) registry_match_ids=[266] world_match_ids=[266]
[BlockDefinitionTrace] frame=25 requested="router" id=266 object=363 name="router" declared_subclass=Some("Router") logistics=Some(Router(Router { speed: 8.0 })) requirements=[(0, "copper", Some("copper"), 3)] health=40 size=1 category=Distribution build_visibility=Shown always_unlocked=false has_items=true item_capacity=1 has_liquids=false outputs_liquid=false liquid_capacity=10 liquid_pressure=1 timers=1 flow_timer=None display_flow=true building_cache_layer=Normal no_side_blend=false rotate=false update=true ambient_sound="none" ambient_sound_volume=0.05
[BlockDefinitionTrace] frame=30 requested="port82-replace-router" registry_block_count=447 world_block_count=447 registry_lookup=None registry_match_ids=[] world_match_ids=[]
[BlockDefinitionTrace] frame=35 requested="port82-redeclare-router" registry_block_count=447 world_block_count=447 registry_lookup=None registry_match_ids=[] world_match_ids=[]
```

Evidence SHA256:

- `native89a-router-baseline-run.json`: `89f5b07b6a5fc754fa2b9c6d7e548c3243b3e5a929fbac6e99473f19b99ce922`
- `native89a-router-baseline-args.json`: `316fe50843be705ebebf4ed476198fe7cf234d8d56ced18fdd0877af2618a942`
- `native89a-router-baseline.events`: `0379323e414bba159795c2948465addf6eb1b769b3b88fa6daa206c22113ebe0`
- `native89a-router-baseline.stdout.log`: `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`
- `native89a-router-baseline.stderr.log`: `70fc7f3e50bd1905f9bfd255ec56e54ab7b6c3e080037304db4d5acdd797ae81`

### replace

- Start UTC: `2026-12-03T12:15:20.051861+00:00`
- Finish UTC: `2026-12-03T12:15:25.800055+00:00`
- PID: `54348`; exit: `0`
- Working directory: `D:\MDT\mindustryrust`
- Command (exact argv is in `native89a-router-replace-args.json`):

```powershell
& "D:\MDT\mindustryrust\target\verification\snapshot89a-bin\Mindustry.exe" "--assets" "D:\MDT\mindustryrust\target\assets" "--locale" "zh_CN" "-width" "900" "-height" "700" "-maximized" "false" "--data-dir" "D:\MDT\mindustryrust\target\verification\native89a-router-replace-data" "--hidden" "--frames" "60" "--input-script" "D:\MDT\mindustryrust\target\verification\native89a-router-replace.events"
```

Actual stderr observations:

```text
[BlockDefinitionTrace] frame=25 requested="router" registry_block_count=447 world_block_count=447 registry_lookup=Some(266) registry_match_ids=[266] world_match_ids=[266]
[BlockDefinitionTrace] frame=25 requested="router" id=266 object=363 name="router" declared_subclass=Some("Router") logistics=Some(Router(Router { speed: 11.0 })) requirements=[(0, "copper", Some("copper"), 3)] health=40 size=1 category=Distribution build_visibility=Shown always_unlocked=false has_items=true item_capacity=1 has_liquids=false outputs_liquid=false liquid_capacity=10 liquid_pressure=1 timers=1 flow_timer=None display_flow=true building_cache_layer=Normal no_side_blend=false rotate=false update=true ambient_sound="none" ambient_sound_volume=0.05
[BlockDefinitionTrace] frame=30 requested="port82-replace-router" registry_block_count=447 world_block_count=447 registry_lookup=None registry_match_ids=[] world_match_ids=[]
[BlockDefinitionTrace] frame=35 requested="port82-redeclare-router" registry_block_count=447 world_block_count=447 registry_lookup=None registry_match_ids=[] world_match_ids=[]
```

Evidence SHA256:

- `native89a-router-replace-run.json`: `3fe425658f8aa7c95b9b09e67d4bbbb57ea2d0ee0a7853e64a290e09315f9b4b`
- `native89a-router-replace-args.json`: `58f50bba0b0b189c8ec52362275f8cef2843240a0ee6fc09376a44056af5222c`
- `native89a-router-replace.events`: `0379323e414bba159795c2948465addf6eb1b769b3b88fa6daa206c22113ebe0`
- `native89a-router-replace.stdout.log`: `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`
- `native89a-router-replace.stderr.log`: `e4ef43c08d5e4130024926835f802691dc6e2b824d7c2292066184ffef17866b`

### redeclare

- Start UTC: `2026-12-03T12:15:32.233293+00:00`
- Finish UTC: `2026-12-03T12:15:38.374581+00:00`
- PID: `40840`; exit: `0`
- Working directory: `D:\MDT\mindustryrust`
- Command (exact argv is in `native89a-router-redeclare-args.json`):

```powershell
& "D:\MDT\mindustryrust\target\verification\snapshot89a-bin\Mindustry.exe" "--assets" "D:\MDT\mindustryrust\target\assets" "--locale" "zh_CN" "-width" "900" "-height" "700" "-maximized" "false" "--data-dir" "D:\MDT\mindustryrust\target\verification\native89a-router-redeclare-data" "--hidden" "--frames" "60" "--input-script" "D:\MDT\mindustryrust\target\verification\native89a-router-redeclare.events"
```

Actual stderr observations:

```text
[Mods] D:\MDT\mindustryrust\target\verification\native89a-router-redeclare-data\mods\port82-redeclare\content\blocks\router.json: port82-redeclare-router re-declares a type and is interpreted as a new block; omit type to override an existing block
[BlockDefinitionTrace] frame=25 requested="router" registry_block_count=448 world_block_count=448 registry_lookup=Some(266) registry_match_ids=[266] world_match_ids=[266]
[BlockDefinitionTrace] frame=25 requested="router" id=266 object=363 name="router" declared_subclass=Some("Router") logistics=Some(Router(Router { speed: 8.0 })) requirements=[(0, "copper", Some("copper"), 3)] health=40 size=1 category=Distribution build_visibility=Shown always_unlocked=false has_items=true item_capacity=1 has_liquids=false outputs_liquid=false liquid_capacity=10 liquid_pressure=1 timers=1 flow_timer=None display_flow=true building_cache_layer=Normal no_side_blend=false rotate=false update=true ambient_sound="none" ambient_sound_volume=0.05
[BlockDefinitionTrace] frame=30 requested="port82-replace-router" registry_block_count=448 world_block_count=448 registry_lookup=None registry_match_ids=[] world_match_ids=[]
[BlockDefinitionTrace] frame=35 requested="port82-redeclare-router" registry_block_count=448 world_block_count=448 registry_lookup=Some(447) registry_match_ids=[447] world_match_ids=[447]
[BlockDefinitionTrace] frame=35 requested="port82-redeclare-router" id=447 object=775 name="port82-redeclare-router" declared_subclass=Some("Router") logistics=Some(Router(Router { speed: 13.0 })) requirements=[(0, "copper", Some("copper"), 1)] health=40 size=1 category=Distribution build_visibility=Shown always_unlocked=true has_items=true item_capacity=1 has_liquids=false outputs_liquid=false liquid_capacity=10 liquid_pressure=1 timers=1 flow_timer=None display_flow=true building_cache_layer=Normal no_side_blend=false rotate=false update=true ambient_sound="none" ambient_sound_volume=0.05
```

Evidence SHA256:

- `native89a-router-redeclare-run.json`: `a719c6a0d96c14c3af754b82771feb1c100fb6e1ae90dd9d61042728635a6858`
- `native89a-router-redeclare-args.json`: `c3ddba561629ea32fa8fab97466e63999d54de26cefd231727b297506c98ba4b`
- `native89a-router-redeclare.events`: `0379323e414bba159795c2948465addf6eb1b769b3b88fa6daa206c22113ebe0`
- `native89a-router-redeclare.stdout.log`: `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`
- `native89a-router-redeclare.stderr.log`: `ff10d6355d4ebccdeab8d5d9d18cd2c4273a76f18c10b4c0de9ca2e2c05c91bd`

## Parallel review

A separate read-only agent verified the existing ordinary fixture bytes against the manifest, `FRAME block NAME` grammar and output paths, official `ContentParser.java` existing-content selection versus explicit-type creation, and official `Router.java` default speed 8. No extra native run was delegated.

The same independent reviewer then verified this report against all three exact argv arrays, PIDs/exits, event scripts, raw stderr, the 15 per-run evidence hashes, shared input hashes and all seven copied Mod files. No substantive mismatch was found; two ASCII punctuation corrections were applied to this report.

Machine-readable extracted observations: `native89a-router-declarations-observations.json`.
