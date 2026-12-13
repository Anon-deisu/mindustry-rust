# ONE160a build handoff

ONE160a contains six selected packages on frozen final ONE159a. The source manifest covers 2,020 files. The incremental patch changes 17 paths. All three build stages used the same frozen source.

## Shared parser and runtime ownership

Both hosts construct Waves before mod preparation and retain the same instance. The campaign entry takes world, units, weather, campaign, waves, registry, bundle, effects, sounds and headless in that order. The non-campaign wrappers take waves after weather.

The Weather path in Mods receives the declaring mod, run, bundle, research queue and live status store. The generic deferred parser receives units, waves, changed_factories, registry and assets after world. The Unit branch appends plans, upgrades and wave groups. Each affected factory updates its capacities once after declaration. The DataPatcher path and global progression order remain intact.

## Other changes

- Mod Unit icons use the live MultiPacker and shared outlines before atlas publication and disposal.
- The configured asteroid generator remains the same object through sector generation. Named default loadouts refer to existing campaign schematics.
- The dedicated launcher resolves installed and Cargo asset layouts and retains the explicit MINDUSTRY_ASSETS override.
- TextArea select-all updates cursor visibility before the next pointer event.
- Desktop and server retain the final159 RPC changes. sector_shields160 is excluded.

## Verification and scope

The offline workspace check and desktop and server builds ran serially. receipt160.json records the stage exits and binary hashes. manifest160.json links the evidence, patch, package hashes and any compile repairs. ONE160a-final.json binds the source. changes160.patch, base160 and overlay160 contain the full incremental delta against ONE159a.

Parent owns runtime acceptance. The packaged provider supports the four named default loadouts. Inline Base64 and file-backed schematics remain outside that reader. A staged bin160 server run can supply the existing MINDUSTRY_ASSETS override. The installed path, generated icons, recipes, waves, weather statuses, map generation and caret behavior still require runtime acceptance. No native mobile work, GUI, tests, installation or Git operations were performed.

The independent ONE159a wrapper build used the previously compiled desktop executable. Its receipt is wrapper159-result.json.
