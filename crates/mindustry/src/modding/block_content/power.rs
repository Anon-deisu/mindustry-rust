// Source: core/src/mindustry/world/blocks/power/*.java
// Source: core/src/mindustry/world/blocks/sandbox/PowerSource.java
// Source: core/src/mindustry/world/blocks/sandbox/PowerVoid.java
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    modding::{block_content_fields::assign_declared, patch_fields::Field},
    world::{
        Block, BlockClass,
        blocks::{
            distribution::runtime::LogisticsBlock,
            logic::runtime::LogicDefinition,
            power::{LightBlock, PowerDiode, power_block, power_distributor},
            sandbox::PowerVoid,
        },
        consumers::ConsumerRef,
    },
};

pub(super) fn install(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
) -> Result<ContentRef, String> {
    let mut definition = match class {
        // Neither class declares fields or a Building subclass of its own.
        BlockClass::PowerBlock | BlockClass::PowerDistributor => {
            let mut base = super::base(class, id, name);
            if class == BlockClass::PowerBlock {
                power_block::apply(&mut base);
            } else {
                power_distributor::apply(&mut base);
            }
            return Ok(world.blocks.declare(base, class));
        }
        BlockClass::LightBlock => {
            let mut base = super::base(class, id, name);
            let light = LightBlock::default();
            light.apply(&mut base);
            let reference = world.blocks.declare(base, class);
            world
                .processors
                .register(&reference, LogicDefinition::Light(light));
            return Ok(reference);
        }
        BlockClass::PowerNode => LogisticsBlock::PowerNode(Default::default()),
        BlockClass::LongPowerNode => LogisticsBlock::LongPowerNode(Default::default()),
        BlockClass::PowerSource => LogisticsBlock::PowerSource(Default::default()),
        BlockClass::PowerVoid => LogisticsBlock::PowerVoid(PowerVoid),
        BlockClass::BeamNode => LogisticsBlock::BeamNode(Default::default()),
        BlockClass::PowerDiode => LogisticsBlock::PowerDiode(PowerDiode),
        BlockClass::Battery => LogisticsBlock::Battery(Default::default()),
        BlockClass::PowerGenerator => LogisticsBlock::PowerGenerator(Default::default()),
        BlockClass::SolarGenerator => LogisticsBlock::SolarGenerator(Default::default()),
        BlockClass::ThermalGenerator => LogisticsBlock::ThermalGenerator(Default::default()),
        BlockClass::ConsumeGenerator => LogisticsBlock::ConsumeGenerator(Default::default()),
        BlockClass::HeaterGenerator => LogisticsBlock::HeaterGenerator(Default::default()),
        BlockClass::NuclearReactor => LogisticsBlock::NuclearReactor(Default::default()),
        BlockClass::ImpactReactor => LogisticsBlock::ImpactReactor(Default::default()),
        BlockClass::VariableReactor => LogisticsBlock::VariableReactor(Default::default()),
        _ => return Err(format!("Not a power block class: {class:?}")),
    };
    let mut base = super::base(class, id, name);
    definition.apply(&mut base);
    // Java allocates timerFuel / timerUse with timers++ in field initializers,
    // before JSON assignment, never when reinitializing a built-in override.
    match &mut definition {
        LogisticsBlock::NuclearReactor(config) => config.init(&mut base),
        LogisticsBlock::ImpactReactor(config) => config.init(&mut base),
        _ => {}
    }
    Ok(super::install_logistics(world, class, base, definition))
}

pub(super) fn read_field(
    world: &mut World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let id = reference.object_id();
    if let Some(definition) = world.processors.definitions.get(&id) {
        let mut definition = definition.borrow_mut();
        let LogicDefinition::Light(light) = &mut *definition else {
            return Ok(false);
        };
        let field = match name {
            "brightness" => Field::F32(&mut light.brightness),
            "radius" => Field::F32(&mut light.radius),
            "topRegion" => return Err("LightBlock.topRegion is assigned by Block.load".into()),
            _ => return Ok(false),
        };
        assign_declared(field, value, registry, warnings)?;
        return Ok(true);
    }
    let Some(definition) = world.logistics.definitions.get(&id) else {
        return Ok(false);
    };
    let mut definition = definition.borrow_mut();
    let field = match (&mut *definition, name) {
        (LogisticsBlock::NuclearReactor(config), "timerFuel") => {
            Field::Usize(&mut config.timer_fuel)
        }
        (LogisticsBlock::ImpactReactor(config), "timerUse") => Field::Usize(&mut config.timer_use),
        (LogisticsBlock::Battery(config), "drawer") => {
            config.drawer = match value {
                Jval::Null => None,
                _ => Some(super::production::read_drawer(value, registry, warnings)?),
            };
            return Ok(true);
        }
        (block, "drawer" | "generationType") => {
            let Some(generator) = block.power_generator_mut() else {
                return Ok(false);
            };
            // Stat has neither a no-argument constructor nor a ContentParser reader.
            if name == "generationType" {
                return Err("PowerGenerator.generationType cannot construct Stat from JSON".into());
            }
            generator.drawer = super::production::read_drawer(value, registry, warnings)?;
            return Ok(true);
        }
        (block, "filterItem" | "filterLiquid") => {
            let config = match block {
                LogisticsBlock::ConsumeGenerator(config) => config,
                LogisticsBlock::HeaterGenerator(config) => &mut config.consumer,
                _ => return Ok(false),
            };
            let (target, class) = if name == "filterItem" {
                (&mut config.filter_item, "ConsumeItemFilter")
            } else {
                (&mut config.filter_liquid, "ConsumeLiquidFilter")
            };
            *target = match value {
                Jval::Null => None,
                _ => Some(ConsumerRef::new(super::consumers::read_concrete(
                    class, value, registry,
                )?)),
            };
            return Ok(true);
        }
        (LogisticsBlock::BeamNode(config), "laser") => Field::Text(&mut config.laser),
        (LogisticsBlock::BeamNode(config), "laserEnd") => Field::Text(&mut config.laser_end),
        (LogisticsBlock::VariableReactor(config), "lightsRegion") => {
            Field::Text(&mut config.lights_region)
        }
        // These @Load regions have no independent slot on the native block.
        (
            LogisticsBlock::PowerNode(_)
            | LogisticsBlock::LongPowerNode(_)
            | LogisticsBlock::PowerSource(_),
            "laser" | "laserEnd",
        )
        | (LogisticsBlock::LongPowerNode(_), "glow")
        | (LogisticsBlock::PowerDiode(_), "arrow")
        | (LogisticsBlock::NuclearReactor(_), "topRegion" | "lightsRegion") => {
            return Err(format!("Texture region '{name}' is assigned by Block.load"));
        }
        // Remaining declared fields use the live BlockPatch inheritance chain.
        _ => return Ok(false),
    };
    assign_declared(field, value, registry, warnings)?;
    Ok(true)
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> Result<(), String> {
    let id = reference.object_id();
    let class = world.blocks.class(reference);
    let base = world.blocks.resolve_mut(reference);
    // Integer and Point2[] configurations are not UnlockableContent.
    let init_block =
        |block: &mut Block| block.initialize_content(&world.items, &world.liquids, false);
    if let Some(definition) = world.processors.definitions.get(&id) {
        let definition = definition.borrow();
        let LogicDefinition::Light(light) = &*definition else {
            return Err(format!("Expected a light definition for {class:?}"));
        };
        light.init(base);
        init_block(base);
        return Ok(());
    }
    if matches!(class, BlockClass::PowerBlock | BlockClass::PowerDistributor) {
        init_block(base);
        return Ok(());
    }
    let mut definition = world.logistics.definitions[&id].borrow_mut();
    match &mut *definition {
        LogisticsBlock::ConsumeGenerator(config) => {
            config.init(base);
            init_block(base);
        }
        LogisticsBlock::HeaterGenerator(config) => {
            // HeaterGenerator.init already prepares its composite drawer.
            config.init(base);
            init_block(base);
            return Ok(());
        }
        LogisticsBlock::ThermalGenerator(config) => {
            config.init_before_block(base);
            init_block(base);
            config.init_after_block(base);
        }
        LogisticsBlock::PowerNode(_)
        | LogisticsBlock::LongPowerNode(_)
        | LogisticsBlock::PowerSource(_)
        | LogisticsBlock::BeamNode(_)
        | LogisticsBlock::VariableReactor(_) => {
            init_block(base);
            definition.init(base);
        }
        LogisticsBlock::Battery(config) => {
            init_block(base);
            config.init();
            config.drawer.as_mut().unwrap().prepare();
        }
        LogisticsBlock::PowerDiode(_)
        | LogisticsBlock::PowerVoid(_)
        | LogisticsBlock::PowerGenerator(_)
        | LogisticsBlock::SolarGenerator(_)
        | LogisticsBlock::NuclearReactor(_)
        | LogisticsBlock::ImpactReactor(_) => init_block(base),
        _ => return Err(format!("Expected a power definition for {class:?}")),
    }
    if let Some(generator) = definition.power_generator_mut() {
        generator.drawer.prepare();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::graphics::Color,
        ctype::ContentType,
        modding::{
            content_parser::{self, ContentParser},
            data::ContentAsset,
        },
        type_::{Item, Liquid},
        world::{
            BlockStore, Building, blocks::distribution::runtime::LogisticsState,
            consumers::Consumer, draw::DrawerKind,
        },
    };

    fn declare(json: &str) -> (World, ContentRef) {
        let mut blocks = BlockStore::new();
        let mut registry = ContentRegistry::new();
        let air = registry.register(ContentType::Block, "air").unwrap();
        registry.bind_block(blocks.declare(Block::new(air, "air"), BlockClass::AirBlock));
        let mut world = World::new(blocks, 1, 1);
        let mut asset = ContentAsset::new("power.json", ContentType::Block, json.into());
        let pending =
            ContentParser::declare(&mut asset, 0, &mut world, None, &mut registry, None).unwrap();
        let reference = registry.block_reference(pending.key.id);

        // Forward references become available between declaration and field reads.
        let fuel = registry.register(ContentType::Item, "dp-fuel").unwrap();
        let mut item = Item::new(fuel, "dp-fuel", Color::WHITE);
        item.flammability = 1.0;
        world.items.push(item);
        let steam = registry.register(ContentType::Liquid, "dp-steam").unwrap();
        world
            .liquids
            .push(Liquid::new(steam, "dp-steam", Color::WHITE));
        registry.set_data_patch_namespace(true, world.processors.globals.vars.keys());
        let warnings = ContentParser::read_definition_fields(
            &mut world,
            None,
            &pending.target,
            &pending.fields,
            &registry,
            None,
            None,
        )
        .unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        registry.set_current_mod(None);
        content_parser::initialize(&mut world, None, &pending.target, &mut registry, None).unwrap();
        (world, reference)
    }

    #[test]
    fn plain_generator_drives_its_own_build_and_drawer() {
        let (mut world, reference) = declare(
            r#"{
            "type":"PowerGenerator","powerProduction":32,"hasLiquids":true,
            "drawer":{"type":"DrawLiquidTile","drawLiquid":"steam","padding":2.5}
        }"#,
        );
        let base = world.blocks.resolve(&reference);
        assert!(base.outputs_power && !base.consumes_power && base.sync);
        let mut building = Building::new(base, 1, (1, 1), 0);
        let definition = world.logistics.definition(&reference).unwrap();
        let mut state = definition.state(1, &mut world.rng);
        let LogisticsState::PowerGenerator(generator) = &mut state else {
            unreachable!()
        };
        generator.production_efficiency = 0.25;
        assert_eq!(state.generated_power(&definition, &building), Some(8.0));
        building.enabled = false;
        assert_eq!(state.generated_power(&definition, &building), Some(0.0));
        assert!(matches!(&definition.power_generator().unwrap().drawer.kind,
            DrawerKind::LiquidTile(tile) if tile.draw_liquid == Some(0) && tile.pad_left == 2.5));
    }

    #[test]
    fn heater_init_links_the_actual_consumer_and_uses_deferred_output() {
        let (world, reference) = declare(
            r#"{
            "type":"HeaterGenerator","size":3,"baseLightRadius":41,"heatOutput":12,
            "outputLiquid":"steam/0.25","explodeOnFull":true,"filterItem":{},
            "itemDurationMultipliers":{"fuel":2},"consumes":{"itemFlammable":{}}
        }"#,
        );
        let base = world.blocks.resolve(&reference);
        assert!(base.has_liquids && base.outputs_liquid && base.item_filter[0]);
        assert_eq!((base.light_radius, base.light_clip_size), (123.0, 246.0));
        let definition = world.logistics.definition(&reference).unwrap();
        let LogisticsBlock::HeaterGenerator(heater) = &*definition else {
            unreachable!()
        };
        assert_eq!(heater.heat_output, 12.0);
        assert_eq!(heater.consumer.generator.explosion_puddle_liquid, Some(0));
        let filter = heater.consumer.filter_item.as_ref().unwrap();
        assert!(filter.ptr_eq(&base.consumers[0]));
        assert!(matches!(&*filter.borrow(), Consumer::ItemFlammable(config)
            if config.item_duration_multipliers.as_ref().unwrap()[&0] == 2.0));
    }

    #[test]
    fn reactor_light_shadows_block_color_and_timers_are_constructor_fields() {
        let (world, reference) = declare(
            r#"{
            "type":"NuclearReactor","lightColor":"cc4411ff","fuelItem":"fuel","timers":7
        }"#,
        );
        let base = world.blocks.resolve(&reference);
        assert_eq!((base.light_color, base.timers), (Color::WHITE, 7));
        let definition = world.logistics.definition(&reference).unwrap();
        let LogisticsBlock::NuclearReactor(reactor) = &*definition else {
            unreachable!()
        };
        assert_eq!(reactor.light_color, Color::rgba8888(0xcc4411ff));
        assert_eq!((reactor.timer_fuel, reactor.fuel_item), (1, 0));
    }

    #[test]
    fn thermal_output_and_battery_drawer_use_the_final_fields() {
        let (world, reference) = declare(
            r#"{
            "type":"ThermalGenerator","size":2,"outputLiquid":"steam/0.5","lightRadius":55
        }"#,
        );
        let base = world.blocks.resolve(&reference);
        assert!(base.emit_light && base.has_liquids && base.outputs_liquid);
        assert_eq!(base.light_clip_size, 360.0);

        let (world, reference) = declare(
            r#"{
            "type":"Battery","emptyLightColor":"12488aff","consumes":{"powerBuffered":800}
        }"#,
        );
        let base = world.blocks.resolve(&reference);
        let power = base.cons_power.as_ref().unwrap().power();
        assert!(power.buffered && power.capacity == 800.0);
        let definition = world.logistics.definition(&reference).unwrap();
        let LogisticsBlock::Battery(battery) = &*definition else {
            unreachable!()
        };
        let DrawerKind::Multi(draw) = &battery.drawer.as_ref().unwrap().kind else {
            unreachable!()
        };
        assert!(matches!(&draw.drawers[1].kind, DrawerKind::Power(config)
            if config.empty_light_color == Color::rgba8888(0x12488aff)));
    }

    #[test]
    fn node_clipping_follows_block_init_but_light_clipping_precedes_it() {
        let (world, reference) =
            declare(r#"{"type":"PowerSource","size":2,"laserRange":13,"update":true}"#);
        let base = world.blocks.resolve(&reference);
        assert_eq!((base.clip_size, base.light_clip_size), (104.0, 16.0));
        assert!(base.update && base.outputs_power && !base.logic_configurable);
        let (world, reference) = declare(r#"{"type":"LightBlock","radius":80,"brightness":0.5}"#);
        let base = world.blocks.resolve(&reference);
        assert_eq!((base.light_radius, base.light_clip_size), (200.0, 600.0));
        assert!(
            matches!(&*world.processors.definitions[&reference.object_id()].borrow(),
            LogicDefinition::Light(light) if light.brightness == 0.5)
        );
    }

    #[test]
    fn power_void_does_not_reinstall_a_removed_constructor_consumer() {
        let (world, reference) = declare(r#"{"type":"PowerVoid","consumes":{"remove":"power"}}"#);
        let base = world.blocks.resolve(&reference);
        assert!(base.has_power && !base.enable_draw_status);
        assert!(base.cons_power.is_none() && base.consumers.is_empty());
    }

    #[test]
    fn anonymous_reactor_override_keeps_its_timer_and_original_definition() {
        let mut loader = crate::core::ContentLoader::new();
        let mut world = loader.create_base_content().unwrap().world;
        let reference = world.block_ref(crate::content::Blocks::IMPACT_REACTOR);
        let handle = world.logistics.definition_handle(&reference).unwrap();
        let base = world.blocks.resolve_mut(&reference);
        let timers = base.timers;
        base.subclass = None;
        let target = crate::modding::data_patcher::PatchTarget::Block(reference.clone());
        let fields = [("powerProduction".into(), Jval::Number(37.into()))];
        let warnings = ContentParser::read_definition_fields(
            &mut world,
            None,
            &target,
            &fields,
            &loader.registry,
            None,
            None,
        )
        .unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        content_parser::initialize_init(&mut world, None, &target, &mut loader.registry, None)
            .unwrap();
        assert_eq!(world.blocks.resolve(&reference).timers, timers);
        assert!(
            matches!(&*handle.borrow(), LogisticsBlock::ImpactReactor(config)
            if config.generator.power_production == 37.0)
        );
    }
}
