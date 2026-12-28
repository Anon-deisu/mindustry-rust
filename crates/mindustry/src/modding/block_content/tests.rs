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
    world::{
        BlockStore,
        blocks::defense::runtime::DefenseBlock,
        meta::env,
    },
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
        if matches!(class, BlockClass::ConstructBlock | BlockClass::BlockProducer) {
            assert!(resolve_class(Some(name), false, &mut vec![]).is_err());
            continue;
        }
        let mut asset = ContentAsset::new(
            &format!("native-{name}.json"),
            ContentType::Block,
            format!(r#"{{"type":"{name}"}}"#),
        );
        let pending = ContentParser::declare(
            &mut asset, declared, &mut world, None, &mut loader.registry, Some(&mut combat),
        )
        .unwrap_or_else(|error| panic!("{name}: {error}"));
        let reference = loader.registry.block_reference(pending.key.id);
        assert_eq!(world.block_ref(pending.key.id), reference);
        assert_eq!(world.blocks.class(&reference), class);
        assert_eq!(world.resolve_block(&reference).subclass.as_deref(), Some(name));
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
    assert_eq!(resolve_class(Some(legacy), true, &mut warnings).unwrap(), BlockClass::LegacyMechPad);
    assert!(resolve_class(Some(legacy), false, &mut warnings).is_err());
    assert!(resolve_class(Some("UnitType"), true, &mut warnings).is_err());
    assert_eq!(resolve_class(Some("heatCrafter"), false, &mut warnings).unwrap(), BlockClass::HeatCrafter);
    let mut registry = ContentRegistry::new();
    let class = "mindustry.world.draw.DrawMulti";
    registry.set_current_mod(Some("dp".into()));
    assert_eq!(resolve_nested(class, "DrawDefault", &mut warnings, &registry), "DrawMulti");
    registry.set_data_patch_namespace(false, std::iter::empty());
    assert_eq!(resolve_nested(class, "DrawDefault", &mut warnings, &registry), "DrawDefault");
    assert_eq!(warnings.len(), 1);
}

#[test]
fn failed_constructor_releases_ordinal_and_build_turret_creates_its_own_proxy() {
    let mut registry = ContentRegistry::new();
    let mut blocks = BlockStore::new();
    let air = registry.register(ContentType::Block, "air").unwrap();
    registry.bind_block(blocks.declare(Block::new(air, "air"), BlockClass::AirBlock));
    let mut world = World::new(blocks, 0, 0);
    let mut asset = ContentAsset::new(
        "repair.json", ContentType::Block, r#"{"type":"MassDriver"}"#.into(),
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
        "buildSpeed":"2.5f,","size":3,"envEnabled":["space","oxygen"],"futureField":1}"#.into();
    let pending = ContentParser::declare(&mut asset, 0, &mut world, None, &mut registry, None).unwrap();
    let ContentValue::Block(reference) = &pending.target else { unreachable!() };
    assert_eq!(reference.id(), 1);
    let warnings = read_fields(&mut world, reference, &pending.fields, &registry, None).unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("futureField"));
    assert_eq!(world.resolve_block(reference).env_enabled, env::SPACE | env::OXYGEN);
    content_parser::initialize_init(
        &mut world, Some(&mut units), &pending.target, &mut registry, None,
    ).unwrap();
    let proxy = registry.id(ContentType::Unit, "turret-unit-dp-repair").unwrap();
    let definition = world.defense.blocks[&reference.object_id()].borrow();
    let DefenseBlock::BuildTurret(turret) = &*definition else { unreachable!() };
    assert_eq!(turret.unit_type, Some(proxy));
    assert_eq!(turret.elevation, 1.5);
    assert_eq!(units.unit_type(original).build_speed, original_speed);
    let unit = units.unit_type(proxy);
    assert!(unit.internal && unit.hidden);
    assert_eq!((unit.build_range, unit.build_speed), (77.0, 2.5));
}
