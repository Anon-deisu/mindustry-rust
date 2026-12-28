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
    assert_eq!(block.destroy_sound_choices, ["click", "door"]);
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
