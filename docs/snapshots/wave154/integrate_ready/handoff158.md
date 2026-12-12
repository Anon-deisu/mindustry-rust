# ONE158a integration and build

The six requested packages were applied to frozen ONE157a. The 27 changed paths include five new files. preflight158.json records the package hashes, shared-file decisions and changed paths.

## Shared contracts

- The parser registers unit_content and weather_content together. Unit declarations retain the existing registry and UnitWorld. Weather parsing uses the same WeatherWorld on both hosts.
- mod_planet_next supplies the combined Mods forwarding, desktop call and single local-init filter for Unit, Weather, Planet and Sector. The filter leaves progression to the existing global initialization pass.
- Both hosts pass weather third and the borrowed campaign context fourth. server_campaign157 supplies the headless call and runs local initialization once. Both campaign modules are registered.
- The mesh specification and live planet rules share Planet. SectorLoader retains the distinct preset and planet rule passes. Save hooks, campaign restore, UI and editor consumers use the registry and current JSON context.
- Existing desktop localization, atlas disposal, text-key input, WaveEvent registrations and Fire/Puddle save ownership remain in place.

## Delivery

The offline workspace check, desktop build and server build passed serially against target/diagnostic35. No compilation repairs were required. ONE158a-final.json identifies the compiled source. manifest158.json and receipt158.json bind stage evidence, file hashes and bin158 executables. changes158.patch and base158/overlay158 describe the complete incremental change from final157. The separate 157 packaging receipt is wrapper157-result.json.

Runtime acceptance remains with the parent. No GUI, test runs, native mobile builds, RPC changes, installs or Git operations were performed. The source packages document partial schema coverage, including unsupported special unit requirements and waves, inline status definitions and arbitrary JVM constructors. Full mod compatibility remains open.
