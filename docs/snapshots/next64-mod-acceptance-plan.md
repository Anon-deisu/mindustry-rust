# Minimal supported data-mod acceptance fixture

Prepared actual files only; no game, compilation, tests, Git or source modification. Do not reuse preview-user-data.

## Fixture and canonical content

Directory: target/verification/native64-mod-data/mods/port64-fixture. It contains only five ordinary mod inputs: mod.json; content/items/prism-token.json; bundles/bundle.properties; bundles/bundle_zh_CN.properties; sprites/prism-token.png. Exact SHA256/byte lengths: native64-mod-fixture-manifest.json.

Mod minGameVersion136 avoids the original data-mod outdated gate; java=false, dependencies=[], no scripts, Java classes, patch assets or unsupported content constructors. Metadata does not override settings. Item is genuinely declared by ContentParser into canonical World.items/ContentRegistry with name port64-fixture-prism-token. No existing content is overwritten and no ID is hardcoded. alwaysUnlocked=true is a normal Item content field and ensures a fresh profile can actually open this mod item; it is not a synthetic runtime unlock. hidden=false, color=f032be, hardness1 and cost1.25 provide ordinary typed fields. No schematic/research/audio claims are attached to this minimal fixture.

The Chinese name is U+68F1 U+6676 U+9A8C U+8BC1 U+77FF (?????), from item.port64-fixture-prism-token.name. JSON fallback name is intentionally different: Prism token fallback. Therefore successfully filtering by the Chinese query and opening that canonical item proves the actual locale bundle and content registration chain, not JSON fallback naming. The ASCII description sentinel is also different between base bundle, Chinese bundle and JSON.

## Real sprite

sprites/prism-token.png is a valid deterministic32x32 RGBA8 PNG, transparent exterior with a magenta/cyan diamond and yellow center cross. Decoded RGBA SHA256213cd728deaebf4cf52fb2723799c7baba13889b57a26e5217996c808a2fb574; compressed PNG SHA2563c207e0d12a274da061184e8d0a32bdcdc6bd9365ab925f1fd093be937d850d6. No placeholder atlas-region injection occurs. Native mod_atlas reads this file and normal prefixing yields port64-fixture-prism-token. Item.load_icon resolves the normal real content-name region.

Sprite-source hash plus content success DOES NOT prove GL atlas publication. Capture actual Database filtered row and ContentInfo during run. The expected magenta/cyan diamond/yellow cross distinguishes the fixture from missing/error/copper icons. A source-level region name is not a runtime observation. Inspect the captured image if view_image is actually visible; otherwise leave sprite visual acceptance unapproved or request a narrowly observational dump of the actual Renderer region page/UV/size and resolved CPU-region pixels. That dump must read the live atlas after repack, never produce an expected synthetic image. Linear filtering/bleed affects transparent RGB and displayed pixel sampling, so do not compare raw screenshot hash to source PNG.

## Actual physical input

native64-mod.events opens Database at physical307.5,367.5 then652.5,472.5; focuses search675,126; submits the exact UTF8 Chinese name via normal InspectionEvent::Text -> UI/IME route; clicks first filtered content154.5,336; returns and closes. Requested logical900x700 currently gives physical1350x1050 at UI scale1.5. These coordinates are the existing proven native52 Database route, not direct UI actions.

Trace requirements: database_shown=true at frame50; content_info_shown=true and content=Some("port64-fixture-prism-token") at frame100; at125 detail false/database true; at145 both false. Merely exit0, text input label or different PNG hashes is not route acceptance. Save filtered/detail PNGs and real startup errors/warnings; any content error modal must be recorded as failure, not bypassed by extra clicks.

## Launch handoff

native64-mod-args-template.json intentionally contains <ROOT_CONFIRMED_IMMUTABLE_EXE>; it is NOT runnable until the root selects a built and hashed frozen candidate containing the real mod startup/atlas code. Replace only that executable value into native64-mod-args.json. Run once through a native runner that supports no --map (the old run_native.py unconditionally indexes --map and must not be used unmodified for this menu run). Record command, exact source manifest and EXE/input/fixture hashes, actual PID, start/end and exit. Keep existing official target/assets unchanged; all new runtime settings/data go to native64-mod-data. No world map or fake data seeding is necessary.

## Source references inspected

modding/mods.rs ModMeta, is_outdated/is_supported and enabled dependency order; content_parser.rs declare_mod/declare_mod_with_bundle prefix and locale binding; patch_objects.rs Item typed fields; patch_fields.rs alwaysUnlocked/generateIcons; desktop/mod_atlas.rs normal prefix/full-name pack branch; type_/item.rs load_icon; native52-sand.events actual successful Database route.
