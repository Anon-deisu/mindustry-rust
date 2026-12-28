use super::*;
use crate::{
    content::Bullets,
    core::ContentLoader,
    ctype::{ContentType, ContentValue},
    modding::{
        block_class_map::CLASSES,
        block_content_fields::read_fields,
        content_parser::{self, ContentParser},
        data::ContentAsset,
    },
    type_::UnitType,
    world::{BlockStore, blocks::defense::runtime::DefenseBlock, meta::env},
};

#[test]
fn class_map_declares_each_string_constructor_and_routes_builtin_subclasses() {
    let mut loader = ContentLoader::new();
    let mut world = loader.create_base_content().unwrap().world;
    let mut combat = CombatWorld::default();
    Bullets::load(&mut combat);
    for block in world.blocks.active() {
        let reference = block.reference();
        if matches!(world.blocks.class(&reference), BlockClass::Anonymous(_)) {
            Family::of(&world, &reference).unwrap();
        }
    }
    let mut declared = 0;
    for &(name, qualified) in CLASSES {
        let Some(class) = BlockClass::from_java_name(qualified) else {
            continue;
        };
        if matches!(
            class,
            BlockClass::ConstructBlock | BlockClass::BlockProducer
        ) {
            assert!(resolve_class(Some(name), false, &mut vec![]).is_err());
            continue;
        }
        let mut asset = ContentAsset::new(
            &format!("native-{name}.json"),
            ContentType::Block,
            format!(r#"{{"type":"{name}"}}"#),
        );
        let pending = ContentParser::declare(
            &mut asset,
            declared,
            &mut world,
            None,
            &mut loader.registry,
            Some(&mut combat),
        )
        .unwrap_or_else(|error| panic!("{name}: {error}"));
        let reference = loader.registry.block_reference(pending.key.id);
        assert_eq!(world.block_ref(pending.key.id), reference);
        assert_eq!(world.blocks.class(&reference), class);
        assert_eq!(
            world.resolve_block(&reference).subclass.as_deref(),
            Some(name)
        );
        declared += 1;
    }
    // 155 named classes minus 4 legacy FQCNs, abstract BlockProducer and
    // ConstructBlock(int), neither of which ContentParser.make can construct.
    assert_eq!(declared, 149);
}

#[test]
fn class_resolution_distinguishes_data_patches_from_mods_even_named_dp() {
    let mut warnings = Vec::new();
    let legacy = "mindustry.world.blocks.legacy.LegacyMechPad";
    assert_eq!(
        resolve_class(Some(legacy), true, &mut warnings).unwrap(),
        BlockClass::LegacyMechPad
    );
    assert!(resolve_class(Some(legacy), false, &mut warnings).is_err());
    assert!(resolve_class(Some("UnitType"), true, &mut warnings).is_err());
    assert_eq!(
        resolve_class(Some("heatCrafter"), false, &mut warnings).unwrap(),
        BlockClass::HeatCrafter
    );
    let mut registry = ContentRegistry::new();
    let class = "mindustry.world.draw.DrawMulti";
    registry.set_current_mod(Some("dp".into()));
    assert_eq!(
        resolve_nested(class, "DrawDefault", &mut warnings, &registry),
        "DrawMulti"
    );
    registry.set_data_patch_namespace(false, std::iter::empty());
    assert_eq!(
        resolve_nested(class, "DrawDefault", &mut warnings, &registry),
        "DrawDefault"
    );
    assert_eq!(warnings.len(), 1);
}

#[test]
fn mod_sound_requests_share_the_file_tree_and_patches_cannot_start_new_loads() {
    use crate::{
        arc::settings::Settings,
        core::{FileTree, Logic, Version},
        modding::mods::{ModLoadOptions, Mods},
    };
    use std::{collections::HashMap, fs};

    let root = std::env::temp_dir().join(format!("mod-sounds-{}", uuid::Uuid::new_v4()));
    let folder = root.join("mods/audio");
    for directory in ["sounds/pack", "content/blocks", "content/units"] {
        fs::create_dir_all(folder.join(directory)).unwrap();
    }
    fs::write(
        folder.join("mod.json"),
        r#"{"name":"audio","minGameVersion":"136"}"#,
    )
    .unwrap();
    // FileTree resolves paths here; only the desktop audio owner decodes them.
    for file in [
        "effect-only.ogg",
        "pack/chime.ogg",
        "pack/chime.mp3",
        "ring.mp3",
        "unused.ogg",
    ] {
        fs::File::create(folder.join("sounds").join(file)).unwrap();
    }
    fs::write(
        folder.join("content/blocks/test.json"),
        r#"{"type":"Wall","ambientSound":"pack/chime","placeSound":"ring",
            "breakSound":["ring","click","ring"],
            "configureSound":"click","destroySound":["ring","pack/chime"],
            "breakEffect":{"type":"SoundEffect","sound":["effect-only","click"],"effect":"none"}}"#,
    )
    .unwrap();
    fs::write(
        folder.join("content/units/probe.json"),
        r#"{"deathSound":"pack/chime","loopSound":"missing","stepSound":[["ring"]],"mineSound":[]}"#,
    )
    .unwrap();
    for headless in [false, true] {
        let mut mods = Mods::new(root.join("mods"), root.join("cache"));
        let loaded = mods
            .load(
                &mut Settings::new(),
                &ModLoadOptions {
                    version: &Version::custom(),
                    headless,
                    failed_to_launch: false,
                    skip_mod_code: false,
                    workshop_files: &[],
                },
            )
            .unwrap();
        assert!(loaded.failures.is_empty(), "{loaded:?}");
        let mut tree = FileTree::new(Some(root.join("assets")));
        mods.build_files(&mut tree).unwrap();
        let mut registry = ContentRegistry::new();
        let mut blocks = BlockStore::new();
        let air = registry.register(ContentType::Block, "air").unwrap();
        registry.bind_block(blocks.declare(Block::new(air, "air"), BlockClass::AirBlock));
        let mut logic = Logic::new(World::new(blocks, 0, 0), vec![], 0);
        let report = mods
            .prepare_content_with_bundle(
                &mut logic.world,
                Some(&mut logic.units),
                &mut registry,
                None,
                Some(&mut logic.combat),
                &mut logic.weather,
            )
            .unwrap();
        assert!(report.failures.is_empty(), "{report:?}");
        let id = registry.id(ContentType::Block, "audio-test").unwrap();
        let block = logic.world.block(id);
        let unit = logic
            .units
            .unit_type(registry.id(ContentType::Unit, "audio-probe").unwrap());
        let source =
            crate::modding::patch_fields::inline_effect_source(&block.break_effect).unwrap();
        let crate::modding::patch_fields::InlineEffect::Sound { sounds, .. } =
            crate::modding::patch_fields::parse_inline_effect(&source).unwrap()
        else {
            unreachable!()
        };
        assert_eq!(unit.loop_sound, "none");
        let ring = tree.allocate_sound_object();
        let chime = tree.allocate_sound_object();
        let effect_only = tree.allocate_sound_object();
        let mut assets = HashMap::from([
            ("none".to_owned(), -1),
            ("click".to_owned(), 3),
            ("ring".to_owned(), ring),
            ("pack/chime".to_owned(), chime),
            ("effect-only".to_owned(), effect_only),
        ]);
        tree.bind_random_sounds(&assets);
        let group = tree.random_sound_id(&block.break_sound).unwrap();
        let children = tree.random_sound_children(group).unwrap();
        let effect = tree.random_sound_id(&sounds[0]).unwrap();
        let destroy = tree.random_sound_id(&block.destroy_sound).unwrap();
        assert!(block.destroy_sound_choices.is_empty());
        let empty = tree.random_sound_id(&unit.mine_sound).unwrap();
        assert_eq!(tree.sound_for_playback(empty, &assets), -1);
        if headless {
            assert!(report.warnings.is_empty(), "{report:?}");
            assert!(tree.requested_sounds().is_empty());
            assert_eq!(unit.death_sound, "none");
            assert_eq!(block.ambient_sound, "none");
            assert_eq!(block.configure_sound, "none");
            assert_eq!(tree.random_sound_children(effect).unwrap(), [-1; 2]);
            assert_eq!(tree.random_sound_children(destroy).unwrap(), [-1; 2]);
            assert_eq!(children, [-1; 3]);
            continue;
        }
        assert_eq!(report.warnings.len(), 1, "{report:?}");
        assert!(report.warnings[0].contains("sounds/missing"));
        assert_eq!(unit.death_sound, "pack/chime");
        assert_eq!(block.ambient_sound, "pack/chime");
        assert_eq!(block.place_sound, "ring");
        assert_eq!(block.configure_sound, "click");
        assert_eq!(tree.random_sound_children(destroy).unwrap(), [ring, chime]);
        assert_eq!(
            tree.random_sound_children(effect).unwrap(),
            [effect_only, 3]
        );
        assert_eq!(children, [ring, 3, ring]);
        // Existing groups retain the original child after an alias changes.
        let nested = tree.random_sound_id(&unit.step_sound).unwrap();
        let replacement = tree.allocate_sound_object();
        assets.insert("ring".to_owned(), replacement);
        let child = tree.sound_for_playback(nested, &assets);
        assert_eq!(child, ring);
        assert_ne!(child, nested);
        assert_eq!(
            tree.requested_sounds(),
            [
                ("effect-only".into(), "sounds/effect-only.ogg".into()),
                ("pack/chime".into(), "sounds/pack/chime.ogg".into()),
                ("ring".into(), "sounds/ring.mp3".into()),
            ]
        );
        registry.set_data_patch_namespace(false, ["@sfx-ring".into()].iter());
        let warnings = read_fields(
            &mut logic.world,
            &registry.block_reference(id),
            &[
                (
                    "ambientSound".into(),
                    Jval::String("sounds/pack/chime".into()),
                ),
                ("placeSound".into(), Jval::String("unused".into())),
                (
                    "breakSound".into(),
                    Jval::Array(vec![Jval::String("ring".into())]),
                ),
            ],
            &registry,
            None,
        )
        .unwrap();
        assert_eq!(warnings, ["Sound not found: unused"]);
        assert_eq!(logic.world.block(id).ambient_sound, "sounds/pack/chime.ogg");
        assert_eq!(logic.world.block(id).place_sound, "none");
        let new_group = tree
            .random_sound_id(&logic.world.block(id).break_sound)
            .unwrap();
        assert_eq!(tree.sound_for_playback(new_group, &assets), replacement);
        assert_eq!(tree.sound_for_playback(nested, &assets), ring);
        assert_eq!(tree.requested_sounds().len(), 3);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn sound_patch_replaces_and_restores_the_full_destroy_and_lightning_sound() {
    use crate::{
        content::Blocks, io::json_reader::parse_document, modding::patch_blocks::with_field,
    };

    let mut loader = ContentLoader::new();
    let mut world = loader.create_base_content().unwrap().world;
    let pad = world.block_ref(Blocks::LAUNCH_PAD);
    let accelerator = world.block_ref(Blocks::INTERPLANETARY_ACCELERATOR);
    let block = world.resolve_block_mut(&pad);
    block.destroy_sound = "unset".into();
    block.destroy_sound_choices = vec!["click".into(), "door".into()];
    let previous_lightning = match &*world.logistics.definition(&accelerator).unwrap() {
        LogisticsBlock::Accelerator(config) => config.lightning_sounds.clone(),
        _ => unreachable!(),
    };
    let registry = &mut loader.registry;
    registry.set_data_patch_namespace(false, ["@sfx-pulse".into()].iter());
    let patch = |world: &mut World, reference: &ContentRef, name: &str, value: &str| {
        let (headless, sounds) = registry.patch_audio().unwrap();
        with_field(world, reference, name, |field| {
            let previous = field.snapshot()?;
            let warning = field.assign_with_assets_and_combat(
                &parse_document(value).unwrap(),
                registry,
                None,
                sounds,
                headless,
                None,
            )?;
            assert!(warning.is_none());
            Ok(previous)
        })
        .unwrap()
    };
    let old_destroy = patch(&mut world, &pad, "destroySound", r#""pulse""#);
    let old_lightning = patch(
        &mut world,
        &accelerator,
        "lightningSound",
        r#"["pulse","door"]"#,
    );
    let block = world.resolve_block(&pad);
    assert!(block.destroy_sound_choices.is_empty());
    assert_eq!(block.destroy_sound, "pulse");
    assert!(
        matches!(&*world.logistics.definition(&accelerator).unwrap(),
        LogisticsBlock::Accelerator(config) if config.lightning_sounds == ["pulse", "door"])
    );
    with_field(&mut world, &pad, "destroySound", |field| {
        field.restore(old_destroy, registry)
    })
    .unwrap();
    with_field(&mut world, &accelerator, "lightningSound", |field| {
        field.restore(old_lightning, registry)
    })
    .unwrap();
    let block = world.resolve_block(&pad);
    assert_eq!(block.destroy_sound, "unset");
    assert_eq!(block.destroy_sound_choices, ["click", "door"]);
    assert!(
        matches!(&*world.logistics.definition(&accelerator).unwrap(),
        LogisticsBlock::Accelerator(config) if config.lightning_sounds == previous_lightning)
    );
}

#[test]
fn campaign_fields_use_the_subclass_sound_choices_and_live_patch_assets() {
    use crate::{
        arc::graphics::Color,
        content::{Blocks, Planets},
        io::json_reader::parse_document,
    };

    let mut loader = ContentLoader::new();
    let mut world = loader.create_base_content().unwrap().world;
    let accelerator = world.block_ref(Blocks::INTERPLANETARY_ACCELERATOR);
    let pad = world.block_ref(Blocks::LAUNCH_PAD);
    let block_light = world.resolve_block(&pad).light_color;
    loader
        .registry
        .set_data_patch_namespace(false, ["@sfx-pulse".into()].iter());
    let mut edit = |reference: &ContentRef, source: &str| {
        let Jval::Object(fields) = parse_document(source).unwrap() else {
            unreachable!()
        };
        read_fields(&mut world, reference, &fields, &loader.registry, None).unwrap()
    };
    assert!(
        edit(
            &accelerator,
            r#"{"lightningSound":["pulse","click"],"launchCandidates":["serpulo"]}"#,
        )
        .is_empty()
    );
    assert!(edit(&accelerator, r#"{"launchCandidates":{"add":["erekir"]}}"#).is_empty());
    let warnings = edit(
        &pad,
        r#"{"lightColor":"123456","launchSound":"absent","destroySound":["click","door"]}"#,
    );
    assert_eq!(warnings, ["Sound not found: absent"]);
    let definition = world.logistics.definition(&accelerator).unwrap();
    let LogisticsBlock::Accelerator(config) = &*definition else {
        unreachable!()
    };
    assert_eq!(config.lightning_sounds, ["pulse", "click"]);
    assert_eq!(
        config.launch_candidates,
        Some(vec![Planets::SERPULO, Planets::EREKIR])
    );
    let definition = world.logistics.definition(&pad).unwrap();
    let LogisticsBlock::LaunchPad(config) = &*definition else {
        unreachable!()
    };
    assert_eq!(config.launch_sound, "none");
    assert_eq!(config.light_color, Color::value_of("123456").unwrap());
    let block = world.resolve_block(&pad);
    assert_eq!(block.light_color, block_light);
    let tree = &loader.registry.mod_sound_tree;
    let group = tree.random_sound_id(&block.destroy_sound).unwrap();
    tree.bind_random_sounds(&std::collections::HashMap::from([
        ("click".to_owned(), 3),
        ("door".to_owned(), 4),
    ]));
    assert_eq!(tree.random_sound_children(group).unwrap(), [3, 4]);
}

#[test]
fn failed_constructor_releases_ordinal_and_build_turret_creates_its_own_proxy() {
    let mut registry = ContentRegistry::new();
    let mut blocks = BlockStore::new();
    let air = registry.register(ContentType::Block, "air").unwrap();
    registry.bind_block(blocks.declare(Block::new(air, "air"), BlockClass::AirBlock));
    let mut world = World::new(blocks, 0, 0);
    let mut asset = ContentAsset::new(
        "repair.json",
        ContentType::Block,
        r#"{"type":"MassDriver"}"#.into(),
    );
    assert!(ContentParser::declare(&mut asset, 0, &mut world, None, &mut registry, None).is_err());
    assert_eq!(world.blocks.len(), registry.count(ContentType::Block));
    let original = registry.register(ContentType::Unit, "original").unwrap();
    let mut units = UnitWorld::new(
        world.sync_entities.clone(),
        world.draw_entities.clone(),
        std::array::from_fn(|_| Default::default()),
        registry.count(ContentType::Unit),
    );
    let original_unit = UnitType::new(original, "original");
    let original_speed = original_unit.build_speed;
    units.unit_types.insert(original, original_unit.into());
    asset.data = r#"{"type":"BuildTurret","unitType":"original","range":"77f",
        "buildSpeed":"2.5f,","size":3,"envEnabled":["space","oxygen"],"futureField":1}"#
        .into();
    let pending =
        ContentParser::declare(&mut asset, 0, &mut world, None, &mut registry, None).unwrap();
    let ContentValue::Block(reference) = &pending.target else {
        unreachable!()
    };
    assert_eq!(reference.id(), 1);
    let warnings = read_fields(&mut world, reference, &pending.fields, &registry, None).unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("futureField"));
    assert_eq!(
        world.resolve_block(reference).env_enabled,
        env::SPACE | env::OXYGEN
    );
    content_parser::initialize_init(
        &mut world,
        Some(&mut units),
        &pending.target,
        &mut registry,
        None,
    )
    .unwrap();
    let proxy = registry
        .id(ContentType::Unit, "turret-unit-dp-repair")
        .unwrap();
    let definition = world.defense.blocks[&reference.object_id()].borrow();
    let DefenseBlock::BuildTurret(turret) = &*definition else {
        unreachable!()
    };
    assert_eq!(turret.unit_type, Some(proxy));
    assert_eq!(turret.elevation, 1.5);
    assert_eq!(units.unit_type(original).build_speed, original_speed);
    let unit = units.unit_type(proxy);
    assert!(unit.internal && unit.hidden);
    assert_eq!((unit.build_range, unit.build_speed), (77.0, 2.5));
}
