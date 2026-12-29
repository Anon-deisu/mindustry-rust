// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/units/*.java
use super::payloads::payload_field;
use crate::{
    ContentId,
    arc::util::strings,
    content::ContentRegistry,
    core::World,
    ctype::{ContentRef, ContentType},
    io::json_reader::Jval,
    modding::{
        block_content_fields::{declared_float, declared_int},
        patch_blocks::BlockPatch,
        patch_fields::{Field, PatchObject, content, payload_content, string},
        patch_plans::PlanField,
    },
    type_::PayloadStack,
    world::{
        Block, BlockClass, Definition,
        blocks::{
            defense::runtime::DefenseBlock,
            payloads::{PayloadContent, PayloadDefinition},
            units::{
                AssemblerUnitPlan, CargoDefinition, Reconstructor, UnitAssembler,
                UnitAssemblerModule, UnitBlock, UnitDefinition, UnitFactory, UnitPlan,
                repair_tower::RepairTower, repair_turret::RepairTurret,
                unit_cargo_loader::UnitCargoLoader, unit_cargo_unload_point::UnitCargoUnloadPoint,
            },
        },
    },
};

pub(super) fn install(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
) -> Result<ContentRef, String> {
    let construct: fn(&mut Block) -> UnitDefinition = match class {
        BlockClass::UnitBlock => |base| UnitDefinition::Block(UnitBlock::new(base)),
        BlockClass::UnitFactory => |base| UnitDefinition::Factory(UnitFactory::new(base)),
        BlockClass::Reconstructor => |base| UnitDefinition::Reconstructor(Reconstructor::new(base)),
        BlockClass::UnitAssembler => |base| UnitDefinition::Assembler(UnitAssembler::new(base)),
        BlockClass::UnitAssemblerModule => {
            |base| UnitDefinition::AssemblerModule(UnitAssemblerModule::new(base))
        }
        BlockClass::UnitCargoLoader | BlockClass::UnitCargoUnloadPoint => {
            let mut base = super::base(class, id, name);
            let definition = if class == BlockClass::UnitCargoLoader {
                CargoDefinition::Loader(UnitCargoLoader::new(&mut base))
            } else {
                CargoDefinition::UnloadPoint(UnitCargoUnloadPoint::new(&mut base))
            };
            let reference = world.blocks.declare(base, class);
            world.cargo.definitions.insert(
                reference.object_id(),
                Definition::new(reference.clone(), definition),
            );
            return Ok(reference);
        }
        BlockClass::RepairTower | BlockClass::RepairTurret => {
            let mut base = super::base(class, id, name);
            let definition = if class == BlockClass::RepairTower {
                DefenseBlock::RepairTower(RepairTower::new(&mut base))
            } else {
                DefenseBlock::RepairTurret(RepairTurret::new(&mut base))
            };
            let reference = world.blocks.declare(base, class);
            world.defense.register(&reference, definition);
            return Ok(reference);
        }
        _ => return Err(format!("Not a unit block class: {class:?}")),
    };
    let mut base = super::base(class, id, name);
    let definition = PayloadDefinition::Units(construct(&mut base));
    let reference = world.blocks.declare(base, class);
    world.payloads.definitions.insert(
        reference.object_id(),
        Definition::new(reference.clone(), definition),
    );
    Ok(reference)
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> Result<(), String> {
    let id = reference.object_id();
    let base = world.blocks.resolve_mut(reference);
    let items = &world.items;
    let liquids = &world.liquids;
    if let Some(handle) = world.payloads.definitions.get(&id) {
        let mut definition = handle.borrow_mut();
        let PayloadDefinition::Units(config) = &mut *definition else {
            return Err(format!("Not a unit production block: {}", base.name));
        };
        match config {
            UnitDefinition::Factory(factory) => {
                factory.init_capacities(base, items.len());
                base.initialize_content(items, liquids, true);
            }
            UnitDefinition::Reconstructor(reconstructor) => {
                reconstructor.init_capacities(base, items.len());
                base.initialize_content(items, liquids, false);
            }
            UnitDefinition::Assembler(assembler) => {
                assembler.prepare_init(base);
                base.initialize_content(items, liquids, false);
                assembler.init_capacities(base, items.len());
            }
            UnitDefinition::Block(_) | UnitDefinition::AssemblerModule(_) => {
                base.initialize_content(items, liquids, false);
            }
        }
    } else if let Some(handle) = world.cargo.definitions.get(&id) {
        let configuration = matches!(&*handle.borrow(), CargoDefinition::UnloadPoint(_));
        base.initialize_content(items, liquids, configuration);
    } else if let Some(handle) = world.defense.blocks.get(&id) {
        match &mut *handle.borrow_mut() {
            DefenseBlock::RepairTower(_) => base.initialize_content(items, liquids, false),
            DefenseBlock::RepairTurret(turret) => {
                turret.init(base, |base| base.initialize_content(items, liquids, false));
            }
            _ => return Err(format!("Not a unit repair block: {}", base.name)),
        }
    } else {
        return Err(format!("Missing unit block definition: {}", base.name));
    }
    Ok(())
}

pub(super) fn read_field(
    world: &mut World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    _: &mut Vec<String>,
) -> Result<bool, String> {
    let id = reference.object_id();
    if world.cargo.definitions.contains_key(&id) {
        return Ok(false);
    }
    if let Some(handle) = world.defense.blocks.get(&id) {
        // The shared DefenseBlock field reader handles the repair parameters.
        return match (&*handle.borrow(), name) {
            (DefenseBlock::RepairTower(_), "glow")
            | (
                DefenseBlock::RepairTurret(_),
                "baseRegion" | "laser" | "laserEnd" | "laserTop" | "laserTopEnd",
            ) => Err(region_error(name)),
            _ => Ok(false),
        };
    }
    let mut definition = world.payloads.definitions[&id].borrow_mut();
    let PayloadDefinition::Units(config) = &mut *definition else {
        return Err("Expected unit production block".into());
    };
    match (config, name) {
        (UnitDefinition::Factory(config), "plans") => {
            read_sequence(&mut config.plans, value, |v| factory_plan(v, registry))?;
        }
        (UnitDefinition::Reconstructor(config), "upgrades") => {
            read_sequence(&mut config.upgrades, value, |v| upgrade(v, registry))?;
        }
        (UnitDefinition::Assembler(config), "plans") => {
            read_sequence(&mut config.plans, value, |v| assembler_plan(v, registry))?;
        }
        (UnitDefinition::Assembler(_), "consPayload" | "consItem") => {
            if !matches!(value, Jval::Null) {
                return Err(format!("UnitAssembler.{name} is created by init"));
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

impl BlockPatch for CargoDefinition {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match self {
            CargoDefinition::Loader(config) => match name {
                "unitType" => Field::Content(&mut config.unit_type, ContentType::Unit),
                "unitBuildTime" => Field::F32(&mut config.unit_build_time),
                "polyStroke" => Field::F32(&mut config.poly_stroke),
                "polyRadius" => Field::F32(&mut config.poly_radius),
                "polySides" => Field::I32(&mut config.poly_sides),
                "polyRotateSpeed" => Field::F32(&mut config.poly_rotate_speed),
                "polyColor" => Field::Color(&mut config.poly_color),
                _ => return base.field(name),
            },
            CargoDefinition::UnloadPoint(config) => match name {
                "staleTimeDuration" => Field::F32(&mut config.stale_time_duration),
                "topRegion" => Field::Text(&mut config.top_region),
                _ => return base.field(name),
            },
        })
    }
}

impl BlockPatch for UnitDefinition {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        let field = match self {
            UnitDefinition::Block(config) => payload_field(&mut config.payload, name)?,
            UnitDefinition::Factory(config) => match name {
                "plans" => Some(Field::Plans(PlanField::Factories(&mut config.plans))),
                "capacities" => Some(Field::I32Vec(&mut config.capacities)),
                "createSound" => Some(Field::SoundName(&mut config.create_sound)),
                "createSoundVolume" => Some(Field::F32(&mut config.create_sound_volume)),
                _ => payload_field(&mut config.unit.payload, name)?,
            },
            UnitDefinition::Reconstructor(config) => match name {
                "upgrades" => Some(Field::Plans(PlanField::Upgrades(&mut config.upgrades))),
                "constructTime" => Some(Field::F32(&mut config.construct_time)),
                "capacities" => Some(Field::I32Vec(&mut config.capacities)),
                "createSound" => Some(Field::SoundName(&mut config.create_sound)),
                "createSoundVolume" => Some(Field::F32(&mut config.create_sound_volume)),
                "showAllCommands" => Some(Field::Bool(&mut config.show_all_commands)),
                _ => payload_field(&mut config.unit.payload, name)?,
            },
            UnitDefinition::Assembler(config) => match name {
                "plans" => Some(Field::Plans(PlanField::Assemblers(&mut config.plans))),
                "areaSize" => Some(Field::I32(&mut config.area_size)),
                "droneType" => Some(Field::Content(&mut config.drone_type, ContentType::Unit)),
                "dronesCreated" => Some(Field::I32(&mut config.drones_created)),
                "droneConstructTime" => Some(Field::F32(&mut config.drone_construct_time)),
                "capacities" => Some(Field::I32Vec(&mut config.capacities)),
                "createSound" => Some(Field::SoundName(&mut config.create_sound)),
                "createSoundVolume" => Some(Field::F32(&mut config.create_sound_volume)),
                "consPayload" | "consItem" => {
                    return Err(format!("Field '{name}' cannot be edited (protected)"));
                }
                "sideRegion1" | "sideRegion2" => return Err(region_error(name)),
                _ => payload_field(&mut config.payload, name)?,
            },
            UnitDefinition::AssemblerModule(config) => match name {
                "tier" => Some(Field::I32(&mut config.tier)),
                "sideRegion1" | "sideRegion2" => return Err(region_error(name)),
                _ => payload_field(&mut config.payload, name)?,
            },
        };
        match field {
            Some(field) => Ok(field),
            None => base.field(name),
        }
    }
}

fn region_error(name: &str) -> String {
    format!("Unit block TextureRegion '{name}' requires the sprite atlas")
}

// ContentParser's unit reader removes UnitReq before reflective UnitType
// fields. Its target is the already bound block, including anonymous originals.
pub(in crate::modding) fn read_unit_requirements(
    world: &mut World,
    id: ContentId,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<(), String> {
    let Jval::Object(fields) = value else {
        return Err("Unit requirements must be an object".into());
    };
    let mut block = None;
    let mut previous = None;
    let mut requirements = Vec::new();
    let mut time = 600.0;
    for (name, value) in fields {
        match name.as_str() {
            "block" => block = Some(content(value, ContentType::Block, registry)?),
            "previous" => previous = Some(content(value, ContentType::Unit, registry)?),
            "requirements" => Field::ItemStacks(&mut requirements).assign(value, registry)?,
            "time" => time = declared_float(value)?,
            _ => {}
        }
    }
    const INVALID_BLOCK: &str = "Missing a valid 'block' in 'requirements'";
    let reference = registry.block_reference(block.ok_or(INVALID_BLOCK)?);
    let definition = world
        .payloads
        .definitions
        .get(&reference.object_id())
        .ok_or(INVALID_BLOCK)?;
    match &mut *definition.borrow_mut() {
        PayloadDefinition::Units(UnitDefinition::Reconstructor(config)) => {
            if let Some(previous) = previous {
                config.add_upgrade(previous, id);
            }
        }
        PayloadDefinition::Units(UnitDefinition::Factory(config)) => {
            config.plans.push(UnitPlan::new(id, time, requirements));
            // An existing factory owns capacities even when a mod removed
            // all consumers. New factories compute them in the init pass.
            if !config.capacities.is_empty() {
                config.init_capacities(world.blocks.resolve_mut(&reference), world.items.len());
            }
        }
        _ => return Err(INVALID_BLOCK.into()),
    }
    Ok(())
}

// ContentParser.readFields reads the entire Seq before replacing or appending.
fn read_sequence<T>(
    target: &mut Vec<T>,
    value: &Jval,
    read: impl FnMut(&Jval) -> Result<T, String>,
) -> Result<(), String> {
    let add = match value {
        Jval::Object(fields) => fields
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case("add"))
            .map(|(_, v)| v),
        _ => None,
    };
    let Jval::Array(values) = add.unwrap_or(value) else {
        return Err("Expected an array of plans or upgrades".into());
    };
    let parsed = values.iter().map(read).collect::<Result<Vec<_>, _>>()?;
    if add.is_some() {
        target.extend(parsed);
    } else {
        *target = parsed;
    }
    Ok(())
}

fn plan_fields(
    value: &Jval,
    registry: &ContentRegistry,
    mut read: impl FnMut(&str, &Jval) -> Result<(), String>,
) -> Result<(ContentId, f32), String> {
    let Jval::Object(fields) = value else {
        return Err("Unit plan requires an object".into());
    };
    let mut unit = None;
    let mut time = 0.0;
    for (name, value) in fields {
        match name.as_str() {
            "unit" => unit = Some(content(value, ContentType::Unit, registry)?),
            "time" => time = declared_float(value)?,
            _ => read(name, value)?,
        }
    }
    Ok((unit.ok_or("Missing unit in unit plan")?, time))
}

pub(in crate::modding) fn upgrade(
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<[ContentId; 2], String> {
    let Jval::Array(pair) = value else {
        return Err("Reconstructor upgrade requires a pair of units".into());
    };
    let [from, to] = pair.as_slice() else {
        return Err("Reconstructor upgrade requires a pair of units".into());
    };
    Ok([
        content(from, ContentType::Unit, registry)?,
        content(to, ContentType::Unit, registry)?,
    ])
}

pub(in crate::modding) fn factory_plan(
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<UnitPlan, String> {
    let mut requirements = None;
    let (unit, time) = plan_fields(value, registry, |name, value| {
        if name == "requirements" {
            Field::OptionalItemStacks(&mut requirements).assign(value, registry)?;
        }
        Ok(())
    })?;
    Ok(UnitPlan::new(
        unit,
        time,
        requirements.ok_or("UnitPlan.requirements is required")?,
    ))
}

pub(in crate::modding) fn assembler_plan(
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<AssemblerUnitPlan, String> {
    let mut payloads = Vec::new();
    let mut items = None;
    let mut liquids = None;
    let (unit, time) = plan_fields(value, registry, |name, value| {
        match name {
            "requirements" => {
                payloads = match value {
                    Jval::Null => Vec::new(),
                    Jval::Array(entries) => entries
                        .iter()
                        .map(|entry| payload_stack(entry, registry))
                        .collect::<Result<_, _>>()?,
                    _ => return Err("AssemblerUnitPlan.requirements requires an array".into()),
                };
            }
            "itemReq" => Field::OptionalItemStacks(&mut items).assign(value, registry)?,
            "liquidReq" => Field::OptionalLiquidStacks(&mut liquids).assign(value, registry)?,
            _ => {}
        }
        Ok(())
    })?;
    let mut plan = AssemblerUnitPlan::new(unit, time, payloads);
    if let Some(items) = items {
        plan.item_req = items.into();
    }
    if let Some(liquids) = liquids {
        plan.liquid_req = liquids.into();
    }
    Ok(plan)
}

pub(in crate::modding) fn payload_stack(
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<PayloadStack, String> {
    let mut item = None;
    let mut amount = 1;
    match value {
        Jval::String(text) => {
            // This shorthand bypasses locate(): exact unit name, then exact
            // block name. Java uses Blocks.router and Strings.parseInt(..., 1).
            let mut parts = text.trim_end_matches('/').split('/');
            let name = parts.next().unwrap();
            amount = strings::parse_int(parts.next().ok_or("Expected payload/amount")?, 1);
            item = registry
                .id(ContentType::Unit, name)
                .map(PayloadContent::Unit)
                .or_else(|| {
                    registry
                        .id(ContentType::Block, name)
                        .map(|id| PayloadContent::Block(registry.block_reference(id)))
                });
        }
        Jval::Object(fields) => {
            for (name, value) in fields {
                match name.as_str() {
                    "item" => item = Some(payload_content(&string(value)?, registry)?),
                    "amount" => amount = declared_int(value, registry)?,
                    _ => {}
                }
            }
        }
        _ => return Err("PayloadStack requires an object or payload/amount".into()),
    }
    let item = match item {
        Some(item) => item,
        None => {
            let router = registry
                .id(ContentType::Block, "router")
                .ok_or("Missing Blocks.router")?;
            PayloadContent::Block(registry.block_reference(router))
        }
    };
    Ok(PayloadStack::new(item, amount))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::graphics::Color,
        content::{Blocks, Items, Liquids, UnitTypes},
        core::ContentLoader,
        entities::{Unit, UnitWorld},
        game::Rules,
        io::json_reader::parse_document,
        modding::{Mods, block_content, block_content_fields, block_content_init::Family},
        type_::{Item, Liquid, UnitType},
        world::{
            BlockStore, Building,
            blocks::{
                payloads::{Payload, PayloadState, UnitPayload},
                units::{CargoState, UnitState},
            },
            consumers::Consumer,
        },
    };

    fn fixture() -> (World, ContentRegistry) {
        let mut registry = ContentRegistry::new();
        let mut blocks = BlockStore::new();
        for name in ["air", "router", "demo-wall"] {
            let id = registry.register(ContentType::Block, name).unwrap();
            registry.bind_block(blocks.declare(Block::new(id, name), BlockClass::Block));
        }
        let mut world = World::new(blocks, 1, 1);
        let item = registry.register(ContentType::Item, "demo-ore").unwrap();
        world.items.push(Item::new(item, "demo-ore", Color::WHITE));
        let liquid = registry.register(ContentType::Liquid, "water").unwrap();
        world
            .liquids
            .push(Liquid::new(liquid, "water", Color::WHITE));
        for name in ["dagger", "demo-dagger", "mace"] {
            registry.register(ContentType::Unit, name).unwrap();
        }
        registry.set_current_mod(Some("demo".into()));
        (world, registry)
    }

    fn declare(
        world: &mut World,
        registry: &mut ContentRegistry,
        class: BlockClass,
        json: &str,
    ) -> ContentRef {
        let name = format!("demo-{class:?}");
        let id = registry.register(ContentType::Block, &name).unwrap();
        let reference = block_content::install(world, class, id, &name, None).unwrap();
        registry.bind_block(reference.clone());
        let Jval::Object(fields) = parse_document(json).unwrap() else {
            unreachable!()
        };
        let warnings =
            block_content_fields::read_fields(world, &reference, &fields, registry, None).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        block_content::initialize(world, &reference, None, registry, None).unwrap();
        reference
    }

    #[test]
    fn factory_plans_resolve_local_units_and_feed_live_dynamic_consumption() {
        let (mut world, mut registry) = fixture();
        let reference = declare(
            &mut world,
            &mut registry,
            BlockClass::UnitFactory,
            r#"{
            "itemCapacity":99, "payloadSpeed":1.25,
            "plans":[{"unit":"dagger","time":40,"requirements":["ore/7"]}],
            "plans":{"add":[{"unit":"mace","requirements":[{"item":"ore","amount":11}]}]}
        }"#,
        );
        let base = world.resolve_block(&reference);
        assert!(base.logic_configurable && base.accepts_items);
        assert_eq!(base.item_capacity, 22);
        let Some(PayloadState::Units(UnitState::Factory(mut build))) =
            world.payloads.create_payload_state(&reference, 0)
        else {
            panic!()
        };
        let definition = world.payloads.definitions[&reference.object_id()].borrow();
        let PayloadDefinition::Units(UnitDefinition::Factory(factory)) = &*definition else {
            panic!()
        };
        assert_eq!(factory.unit.payload.payload_speed, 1.25);
        assert_eq!((factory.plans[0].unit, factory.plans[0].time), (1, 40.0));
        assert_eq!(factory.capacities, [22]);
        build.current_plan = 1;
        let inputs = factory.consumption_inputs(&build, &Rules::default(), 1);
        assert!(inputs.items.unwrap().ptr_eq(&factory.plans[1].requirements));
        assert!(factory_plan(&parse_document(r#"{"unit":"mace"}"#).unwrap(), &registry).is_err());
    }

    #[test]
    fn assembler_initializes_dynamic_consumers_after_declarations_and_filters_after_block_init() {
        let (mut world, mut registry) = fixture();
        let reference = declare(
            &mut world,
            &mut registry,
            BlockClass::UnitAssembler,
            r#"{
            "areaSize":8, "size":3, "droneType":"dagger", "consumes":{"remove":"all","power":2},
            "plans":[{"unit":"mace","time":70,"itemReq":["ore/12"],"liquidReq":["water/0.2"],
            "requirements":["dagger/3",{"item":"wall","amount":5},"missing/invalid"]}]
        }"#,
        );
        let base = world.resolve_block(&reference);
        assert_eq!(base.clip_size, 168.0);
        assert_eq!(base.liquid_filter, [true]);
        assert_eq!(base.item_capacity, 24);
        assert_eq!(base.consumers.len(), 4);
        assert!(matches!(&*base.consumers[0].borrow(), Consumer::Power(_)));
        assert!(matches!(
            &*base.consumers[1].borrow(),
            Consumer::PayloadDynamic(_)
        ));
        let definition = world.payloads.definitions[&reference.object_id()].borrow();
        let PayloadDefinition::Units(UnitDefinition::Assembler(config)) = &*definition else {
            panic!()
        };
        assert_eq!(config.drone_type, 1);
        let requirements = config.plans[0].requirements.borrow();
        assert_eq!(
            *requirements[0].borrow(),
            PayloadStack::new(PayloadContent::Unit(0), 3)
        );
        assert_eq!(
            *requirements[1].borrow(),
            PayloadStack::new(PayloadContent::Block(world.block_ref(2)), 5)
        );
        assert_eq!(
            *requirements[2].borrow(),
            PayloadStack::default_for(world.block_ref(1))
        );
    }

    #[test]
    fn stock_units_initialize_once_from_the_final_plans_and_consumer_builders() {
        let mut loader = ContentLoader::new();
        let mut world = loader.create_base_content().unwrap().world;
        let mut pending: Vec<_> = world
            .logistics
            .pending_content_initialization
            .iter()
            .filter(|r| Family::of(&world, r).unwrap() == Family::Units)
            .map(|r| r.id())
            .collect();
        pending.sort_unstable();
        assert_eq!(
            pending,
            (Blocks::UNIT_CARGO_LOADER..=Blocks::UNIT_CARGO_UNLOAD_POINT)
                .chain(Blocks::GROUND_FACTORY..=Blocks::UNIT_REPAIR_TOWER)
                .collect::<Vec<_>>()
        );
        for &id in &pending {
            let block = world.block(id);
            assert_eq!(block.build_time, -1.0, "{}", block.name);
            assert!(block.requirements.is_sorted_by_key(|s| s.item));
            assert!(block.consumers.is_empty());
        }
        assert!(
            world
                .block(Blocks::REPAIR_TURRET)
                .consume_builder
                .is_empty()
        );
        assert_eq!(world.block(Blocks::TANK_ASSEMBLER).consume_builder.len(), 2);
        let reference = world.block_ref(Blocks::ADDITIVE_RECONSTRUCTOR);
        world.resolve_block_mut(&reference).subclass = Some("UnitFactory".into());
        for (id, json) in [
            (
                Blocks::ADDITIVE_RECONSTRUCTOR,
                r#"{
                "consumes":{"remove":"all","items":["silicon/15"]},
                "upgrades":[["dagger","mace"]],"constructTime":80
            }"#,
            ),
            (
                Blocks::GROUND_FACTORY,
                r#"{"consumes":{"remove":"itemDynamic"}}"#,
            ),
            (Blocks::REPAIR_TURRET, r#"{"acceptCoolant":false}"#),
            (
                Blocks::TANK_ASSEMBLER,
                r#"{
                "plans":{"add":[{"unit":"mace","liquidReq":["water/0.2"]}]}
            }"#,
            ),
        ] {
            let target = world.block_ref(id);
            let Jval::Object(fields) = parse_document(json).unwrap() else {
                unreachable!()
            };
            let warnings = block_content_fields::read_fields(
                &mut world,
                &target,
                &fields,
                &loader.registry,
                None,
            )
            .unwrap();
            assert!(warnings.is_empty(), "{warnings:?}");
        }
        let mut mods = Mods::new(Default::default(), Default::default());
        let mut weather = crate::entities::WeatherWorld::default();
        let report = mods
            .load_content(&mut world, None, &mut loader.registry, None, &mut weather)
            .unwrap();
        assert!(report.failures.is_empty(), "{report:?}");
        assert!(world.logistics.pending_content_initialization.is_empty());
        for id in pending {
            let block = world.block(id);
            assert!(block.build_time > 0.0, "{}", block.name);
            assert_eq!(block.consumers, block.consume_builder);
        }
        assert!(
            world
                .block(Blocks::UNIT_CARGO_UNLOAD_POINT)
                .logic_configurable
        );
        assert!(!world.block(Blocks::GROUND_FACTORY).accepts_items);
        assert!(world.block(Blocks::AIR_FACTORY).accepts_items);
        let turret = world.block(Blocks::REPAIR_TURRET);
        assert_eq!(turret.consumers.len(), 1);
        assert!(!turret.has_liquids);
        let assembler = world.block(Blocks::TANK_ASSEMBLER);
        assert_eq!(assembler.consumers.len(), 5);
        assert!(assembler.consumes_liquid(Liquids::WATER));
        assert!(assembler.consumes_liquid(Liquids::CYANOGEN));
        let base = world.resolve_block(&reference);
        assert!(!base.logic_configurable);
        assert_eq!(base.item_capacity, 30);
        let definition = world.payloads.definitions[&reference.object_id()].borrow();
        let PayloadDefinition::Units(UnitDefinition::Reconstructor(config)) = &*definition else {
            panic!()
        };
        assert_eq!(config.capacities[Items::SILICON as usize], 30);
        assert_eq!(config.upgrade(UnitTypes::DAGGER), Some(UnitTypes::MACE));
        assert_eq!(config.construct_time, 80.0);
    }

    #[test]
    fn unit_requirements_append_to_original_factories_and_named_reconstructors() {
        let (mut world, mut registry) = fixture();
        let id = registry
            .register(ContentType::Block, "ground-factory")
            .unwrap();
        let mut base = Block::new(id, "ground-factory");
        let factory = UnitFactory::new(&mut base);
        base.remove_consumers(|_| true);
        let original = world.blocks.declare(base, BlockClass::Anonymous("factory"));
        registry.bind_block(original.clone());
        world.payloads.definitions.insert(
            original.object_id(),
            Definition::new(
                original.clone(),
                PayloadDefinition::Units(UnitDefinition::Factory(factory)),
            ),
        );
        block_content::initialize(&mut world, &original, None, &mut registry, None).unwrap();
        let upgrade = declare(&mut world, &mut registry, BlockClass::Reconstructor, "{}");
        let module = declare(
            &mut world,
            &mut registry,
            BlockClass::UnitAssemblerModule,
            r#"{"tier":3,"payloadRotateSpeed":4.5}"#,
        );
        let mut append = |text: &str| {
            read_unit_requirements(&mut world, 2, &parse_document(text).unwrap(), &registry)
        };
        append(r#"{"block":"ground-factory","requirements":["ore/9"]}"#).unwrap();
        append(r#"{"block":"Reconstructor"}"#).unwrap();
        append(r#"{"block":"Reconstructor","previous":"dagger"}"#).unwrap();
        assert!(append(r#"{"block":"UnitAssemblerModule"}"#).is_err());
        assert_eq!(world.resolve_block(&original).item_capacity, 18);
        let definition = world.payloads.definitions[&original.object_id()].borrow();
        let PayloadDefinition::Units(UnitDefinition::Factory(factory)) = &*definition else {
            panic!()
        };
        assert_eq!((factory.plans[0].unit, factory.plans[0].time), (2, 600.0));
        assert!(
            matches!(&*world.payloads.definitions[&upgrade.object_id()].borrow(),
            PayloadDefinition::Units(UnitDefinition::Reconstructor(config)) if config.upgrades == [[1, 2]])
        );
        assert!(
            matches!(&*world.payloads.definitions[&module.object_id()].borrow(),
            PayloadDefinition::Units(UnitDefinition::AssemblerModule(config)) if config.tier == 3 && config.payload.payload_rotate_speed == 4.5)
        );
    }

    #[test]
    fn unit_block_spawn_clears_only_progress_and_the_original_payload() {
        let (mut world, mut registry) = fixture();
        let reference = declare(
            &mut world,
            &mut registry,
            BlockClass::UnitBlock,
            r#"{"regionSuffix":"-dark"}"#,
        );
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            3,
        );
        world.resize(1, 1);
        let mut building = Building::new(world.resolve_block(&reference), 1, (1, 1), 0);
        building.set_id(7);
        let tile = world.tiles.geti_mut(0);
        tile.block = reference.clone();
        tile.build = Some(building.object_ref());
        building.set_tile(tile, world.blocks.resolve(&reference), 0);
        world.buildings.insert(7, building);
        world.payloads.install_new_state(7, &reference, 0);
        let Some(PayloadState::Units(UnitState::Block(build))) = world.payloads.states.get_mut(&7)
        else {
            panic!()
        };
        build.progress = 12.0;
        build.time = 50.0;
        let unit = Unit::new(8, &UnitType::new(0, "dagger"), 1);
        let object_id = unit.object_id;
        build.payload.payload = Some(Payload::Unit(UnitPayload::new(unit)));
        UnitDefinition::unit_block_spawned(&mut world, &mut units, Some(0));
        let PayloadState::Units(UnitState::Block(build)) = &world.payloads.states[&7] else {
            panic!()
        };
        assert_eq!((build.progress, build.time), (0.0, 50.0));
        assert!(build.payload.payload.is_none());
        assert_eq!(units.retired_units[&object_id].id, 8);
    }

    #[test]
    fn cargo_and_repair_blocks_use_their_concrete_owners() {
        let (mut world, mut registry) = fixture();
        let loader = declare(
            &mut world,
            &mut registry,
            BlockClass::UnitCargoLoader,
            r#"{"unitType":"dagger","polySides":8}"#,
        );
        assert!(
            matches!(&*world.cargo.definitions[&loader.object_id()].borrow(),
            CargoDefinition::Loader(config) if config.unit_type == 1 && config.poly_sides == 8)
        );
        let point = declare(
            &mut world,
            &mut registry,
            BlockClass::UnitCargoUnloadPoint,
            r#"{"staleTimeDuration":24}"#,
        );
        assert!(world.resolve_block(&point).logic_configurable);
        assert!(matches!(
            &*world.cargo.create_state(&point).unwrap().borrow(),
            CargoState::UnloadPoint(_)
        ));
        let tower = declare(
            &mut world,
            &mut registry,
            BlockClass::RepairTower,
            r#"{"healAmount":4}"#,
        );
        assert!(
            matches!(&*world.defense.blocks[&tower.object_id()].borrow(),
            DefenseBlock::RepairTower(config) if config.heal_amount == 4.0)
        );
        let turret = declare(
            &mut world,
            &mut registry,
            BlockClass::RepairTurret,
            r#"{
            "acceptCoolant":true,"repairRadius":64,"powerUse":3,"consumes":{"power":10}
        }"#,
        );
        let base = world.resolve_block(&turret);
        assert_eq!(base.clip_size, 152.0);
        assert_eq!(base.optional_consumers.len(), 1);
        assert_eq!(base.consumers.len(), 2);
        let power = base.cons_power.as_ref().unwrap().power();
        assert_eq!(power.usage, 3.0);
        assert!(power.is_conditional());
    }
}
