// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/world/blocks/distribution/Router.java
// Source: core/src/mindustry/world/blocks/distribution/Junction.java
// Source: core/src/mindustry/world/blocks/distribution/Sorter.java
// Source: core/src/mindustry/world/blocks/distribution/OverflowGate.java
// Source: core/src/mindustry/world/blocks/distribution/MassDriver.java
use crate::{
    ContentId,
    core::World,
    ctype::ContentRef,
    world::{
        Block, BlockClass,
        blocks::distribution::{DirectionBridge, Junction, MassDriver, OverflowGate, Router, Sorter, runtime::LogisticsBlock},
    },
};

pub(crate) fn construct(
    class: BlockClass,
    id: ContentId,
    name: &str,
    world: &World,
    registry: &crate::content::ContentRegistry,
) -> (Block, Option<LogisticsBlock>) {
    let liquid_class = match class {
        BlockClass::LiquidBlock => Some("LiquidBlock"),
        BlockClass::Conduit => Some("Conduit"),
        BlockClass::ArmoredConduit => Some("ArmoredConduit"),
        BlockClass::LiquidRouter => Some("LiquidRouter"),
        BlockClass::LiquidJunction => Some("LiquidJunction"),
        _ => None,
    };
    if let Some(class) = liquid_class {
        let (base, definition) = super::liquid_content::construct(class, id, name);
        return (base, Some(definition));
    }
    if matches!(class, BlockClass::Conveyor | BlockClass::ArmoredConveyor) {
        let (base, definition) = super::conveyor_content::construct(id, name, matches!(class, BlockClass::ArmoredConveyor));
        return (base, Some(definition));
    }
    let mut base = Block::new(id, name);
    let (class_name, logistics) = match class {
        BlockClass::Block => ("Block", None),
        BlockClass::LegacyBlock => {
            crate::world::blocks::legacy::LegacyDefinition::Block.apply(&mut base);
            return (base, None);
        }
        BlockClass::LegacyMechPad => {
            crate::world::blocks::legacy::LegacyDefinition::MechPad.apply(&mut base);
            return (base, None);
        }
        BlockClass::LegacyUnitFactory => {
            crate::world::blocks::legacy::LegacyDefinition::UnitFactory {
                replacement: Some(world.block_ref(crate::content::blocks::Blocks::AIR)),
            }.apply(&mut base);
            return (base, None);
        }
        BlockClass::LegacyCommandCenter => {
            crate::world::blocks::legacy::LegacyDefinition::CommandCenter.apply(&mut base);
            return (base, None);
        }
        BlockClass::StorageBlock => ("StorageBlock", Some(LogisticsBlock::Storage(Default::default()))),
        BlockClass::CoreBlock => (
            "CoreBlock",
            Some(LogisticsBlock::Core(crate::world::blocks::storage::CoreBlock::new(
                registry.unit_builtin_reference(crate::content::UnitTypes::ALPHA),
            ))),
        ),
        BlockClass::Unloader => ("Unloader", Some(LogisticsBlock::Unloader(Default::default()))),
        BlockClass::DirectionalUnloader => (
            "DirectionalUnloader",
            Some(LogisticsBlock::DirectionalUnloader(Default::default())),
        ),
        BlockClass::Router => ("Router", Some(LogisticsBlock::Router(Router::default()))),
        BlockClass::Junction => (
            "Junction",
            Some(LogisticsBlock::Junction(Junction::default())),
        ),
        BlockClass::StackConveyor | BlockClass::StackRouter => {
            let (name, definition) = super::stack_content::construct(class);
            (name, Some(definition))
        }
        BlockClass::Duct => ("Duct", Some(LogisticsBlock::Duct(Default::default()))),
        BlockClass::DuctRouter => ("DuctRouter", Some(LogisticsBlock::DuctRouter(Default::default()))),
        BlockClass::DuctJunction => ("DuctJunction", Some(LogisticsBlock::DuctJunction(Default::default()))),
        BlockClass::OverflowDuct => ("OverflowDuct", Some(LogisticsBlock::OverflowDuct(Default::default()))),
        BlockClass::Sorter => ("Sorter", Some(LogisticsBlock::Sorter(Sorter::default()))),
        BlockClass::OverflowGate => (
            "OverflowGate",
            Some(LogisticsBlock::OverflowGate(OverflowGate::default())),
        ),
        BlockClass::ItemSource | BlockClass::LiquidSource | BlockClass::ItemVoid | BlockClass::LiquidVoid => {
            let (name, definition) = super::sandbox_content::construct(class);
            (name, Some(definition))
        }
        BlockClass::MassDriver => (
            "MassDriver",
            Some(LogisticsBlock::MassDriver(MassDriver::with_defaults(registry))),
        ),
        BlockClass::ItemBridge => (
            "ItemBridge",
            Some(LogisticsBlock::ItemBridge(Default::default())),
        ),
        BlockClass::BufferedItemBridge => (
            "BufferedItemBridge",
            Some(LogisticsBlock::BufferedItemBridge(Default::default())),
        ),
        BlockClass::LiquidBridge => (
            "LiquidBridge",
            Some(LogisticsBlock::LiquidBridge(Default::default())),
        ),
        BlockClass::DuctBridge => (
            "DuctBridge",
            Some(LogisticsBlock::DuctBridge(Default::default())),
        ),
        BlockClass::DirectionBridge => (
            "DirectionBridge",
            Some(LogisticsBlock::DirectionBridge(DirectionBridge::default())),
        ),
        BlockClass::DirectionLiquidBridge => (
            "DirectionLiquidBridge",
            Some(LogisticsBlock::DirectionLiquidBridge(Default::default())),
        ),
        BlockClass::PowerSource | BlockClass::PowerVoid | BlockClass::PowerDistributor => {
            super::power_sandbox_content::construct(class, &mut base)
        }
        BlockClass::BeamNode | BlockClass::PowerDiode => {
            let (name, definition) = super::beam_power_content::construct(class);
            (name, Some(definition))
        }
        BlockClass::PowerNode => ("PowerNode", Some(LogisticsBlock::PowerNode(Default::default()))),
        BlockClass::Battery => ("Battery", Some(LogisticsBlock::Battery(Default::default()))),
        BlockClass::PowerBlock | BlockClass::PowerGenerator => {
            super::power_base_content::construct(class, &mut base)
        }
        BlockClass::SolarGenerator => (
            "SolarGenerator", Some(LogisticsBlock::SolarGenerator(Default::default())),
        ),
        BlockClass::ThermalGenerator | BlockClass::ConsumeGenerator => {
            let (name, definition) = super::energy_content::construct(class);
            (name, Some(definition))
        }
        BlockClass::VariableReactor | BlockClass::ImpactReactor | BlockClass::NuclearReactor => {
            let (name, definition) = super::reactor_content::construct(class, &mut base, registry);
            (name, Some(definition))
        }
        BlockClass::LongPowerNode => (
            "LongPowerNode",
            Some(LogisticsBlock::LongPowerNode(
                crate::world::blocks::power::long_power_node::LongPowerNode::default(),
            )),
        ),
        BlockClass::HeaterGenerator => (
            "HeaterGenerator",
            Some(LogisticsBlock::HeaterGenerator(
                crate::world::blocks::power::HeaterGenerator::default(),
            )),
        ),
        BlockClass::LaunchPad => (
            "LaunchPad",
            Some(LogisticsBlock::LaunchPad(
                crate::world::blocks::campaign::LaunchPad::default(),
            )),
        ),
        BlockClass::LandingPad => (
            "LandingPad",
            Some(LogisticsBlock::LandingPad(
                crate::world::blocks::campaign::LandingPad::new(world.processors.registry.liquid_builtin_reference(crate::content::Liquids::WATER)),
            )),
        ),
        BlockClass::Accelerator => (
            "Accelerator",
            Some(LogisticsBlock::Accelerator(
                crate::world::blocks::campaign::Accelerator::new(
                    world.block_ref(crate::content::Blocks::CORE_NUCLEUS),
                ),
            )),
        ),
        BlockClass::Conveyor | BlockClass::ArmoredConveyor => unreachable!("handled above"),
        BlockClass::LiquidBlock | BlockClass::Conduit | BlockClass::ArmoredConduit
        | BlockClass::LiquidRouter | BlockClass::LiquidJunction => unreachable!("handled above"),
        _ => unreachable!("resolve_class only accepts concrete classes with a constructor"),
    };
    base.subclass = Some(class_name.into());
    if let Some(definition) = &logistics {
        definition.apply(&mut base);
    }
    (base, logistics)
}

pub(crate) fn initialize(
    world: &mut World,
    reference: &ContentRef,
    bullets: Option<&[crate::entities::bullet::BulletDefinition]>,
) -> Result<(), String> {
    if super::ground_content::initialize(world, reference) {
        return Ok(());
    }
    if super::floor_content::is_floor_definition(world, reference) {
        return super::floor_content::initialize(world, reference);
    }
    if super::environment_content::initialize_wall(world, reference) {
        return Ok(());
    }
    if super::tree_content::initialize(world, reference) {
        return Ok(());
    }
    if super::prop_content::is_prop(world, reference) {
        // Prop, StaticProp and StaticWall all inherit Block.init unchanged.
        world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, false);
        return Ok(());
    }
    if world.blocks.resolve(reference).legacy.is_some() {
        // All four original Legacy classes inherit Block.init unchanged.
        world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, false);
        return Ok(());
    }
    if world.production.blocks.get(&reference.object_id()).is_some_and(|definition| {
        super::pump_content::is_pump(&definition.borrow())
    }) {
        // Pump, SolidPump and Fracker inherit Block.init unchanged.
        world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, false);
        return Ok(());
    }
    if super::separator_content::initialize(world, reference) {
        return Ok(());
    }
    if super::heat_content::is_conductor(world, reference) {
        // HeatConductor inherits Block.init. HeatProducer uses the crafter path below.
        world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, false);
        return Ok(());
    }
    if let Some(definition) = world.production.blocks.get(&reference.object_id()) {
        if let Some(crafter) = super::crafter_content::base_mut(&mut definition.borrow_mut()) {
            let base = world.blocks.resolve_mut(reference);
            crafter.init(base, None, None);
            base.initialize_content(&world.items, &world.liquids, false);
            return Ok(());
        }
    }
    if super::door_content::initialize(world, reference) {
        return Ok(());
    }
    if super::wall_content::initialize(world, reference) {
        return Ok(());
    }
    if super::mend_content::is_projector(world, reference) {
        // Both projectors inherit Block.init without a configuration handler.
        world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, false);
        return Ok(());
    }
    if super::repair_content::initialize(world, reference) {
        return Ok(());
    }
    if super::special_turret_content::initialize(world, reference) {
        return Ok(());
    }
    if super::special_turret_content::initialize_standard(world, reference, bullets) {
        return Ok(());
    }
    if super::barrier_content::initialize(world, reference) {
        return Ok(());
    }
    if let Some(definition) = world.defense.blocks.get(&reference.object_id()) {
        use crate::world::blocks::defense::runtime::DefenseBlock;
        if matches!(&*definition.borrow(),
            DefenseBlock::TargetDummy(_) | DefenseBlock::Shockwave(_) | DefenseBlock::ShockMine(_))
        {
            // All inherit Block.init. Only TargetDummy registers a configuration (int[]).
            world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, false);
            return Ok(());
        }
        if matches!(&*definition.borrow(), DefenseBlock::Overdrive(_) | DefenseBlock::Radar(_)) {
            // Both inherit Block.init and register no configuration handlers.
            world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, false);
            return Ok(());
        }
        if let crate::world::blocks::defense::runtime::DefenseBlock::RepairTower(tower) =
            &mut *definition.borrow_mut()
        {
            let block = world.blocks.resolve_mut(reference);
            block.initialize_content(&world.items, &world.liquids, false);
            // ContentRegions binds @Load("@-glow") after declared fields.
            tower.glow = format!("{}-glow", block.name);
            return Ok(());
        }
    }
    if super::incinerator_content::is_incinerator(world, reference) {
        // Both classes inherit Block.init and use the declared consumers.
        world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, false);
        return Ok(());
    }
    if super::unit_factory_content::initialize(world, reference) {
        return Ok(());
    }
    if super::reconstructor_content::initialize(world, reference) {
        return Ok(());
    }
    if super::payload_content::initialize(world, reference) {
        return Ok(());
    }
    if super::assembler_content::initialize(world, reference) {
        return Ok(());
    }
    if let Some(definition) = world.cargo.definitions.get(&reference.object_id()) {
        // Only UnitCargoUnloadPoint registers the Item.class configuration.
        let item_config = matches!(
            &*definition.borrow(),
            crate::world::blocks::units::CargoDefinition::UnloadPoint(_)
        );
        world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, item_config);
        return Ok(());
    }
    if super::logic_content::initialize(world, reference) {
        return Ok(());
    }
    if super::drill_content::initialize(world, reference) {
        return Ok(());
    }
    // A built-in anonymous subclass still runs its concrete parent's virtual
    // initializer. Read the actual subtype owner, not the mutable subclass name
    // or an equality test against its distinct anonymous class identity.
    let class = if let Some(definition) = world.logistics.definitions.get(&reference.object_id()) {
        if matches!(&*definition.borrow(), LogisticsBlock::ThermalGenerator(_)
            | LogisticsBlock::ConsumeGenerator(_) | LogisticsBlock::HeaterGenerator(_)) {
            super::energy_content::initialize(
                world.blocks.resolve_mut(reference), &mut definition.borrow_mut(), &world.items, &world.liquids,
            );
            return Ok(());
        }
        if definition.borrow().kind().is_bridge() {
            // DirectionBridge expands clipSize before Block.init derives lightClipSize.
            // ItemBridge and its subclasses expand it after super.init().
            let mut bridge = definition.borrow_mut();
            let base = world.blocks.resolve_mut(reference);
            if matches!(
                &*bridge,
                LogisticsBlock::DirectionBridge(_)
                    | LogisticsBlock::DuctBridge(_)
                    | LogisticsBlock::DirectionLiquidBridge(_)
            ) {
                bridge.init(base);
                base.initialize_content(&world.items, &world.liquids, false);
            } else {
                base.initialize_content(&world.items, &world.liquids, false);
                bridge.init(base);
            }
            return Ok(());
        }
        match &*definition.borrow() {
            LogisticsBlock::LaunchPad(_) => BlockClass::LaunchPad,
            LogisticsBlock::LandingPad(_) => BlockClass::LandingPad,
            LogisticsBlock::Accelerator(_) => BlockClass::Accelerator,
            LogisticsBlock::PowerSource(_) => BlockClass::PowerSource,
            LogisticsBlock::PowerVoid(_) => BlockClass::PowerVoid,
            power @ (LogisticsBlock::BeamNode(_) | LogisticsBlock::PowerDiode(_)) => {
                super::beam_power_content::initialize(
                    world.blocks.resolve_mut(reference), power, &world.items, &world.liquids,
                );
                return Ok(());
            }
            LogisticsBlock::PowerNode(_) => BlockClass::PowerNode,
            LogisticsBlock::Battery(_) => BlockClass::Battery,
            LogisticsBlock::PowerGenerator(_) => BlockClass::PowerGenerator,
            LogisticsBlock::SolarGenerator(_) => BlockClass::SolarGenerator,
            LogisticsBlock::VariableReactor(_) | LogisticsBlock::ImpactReactor(_) | LogisticsBlock::NuclearReactor(_) => {
                // Reactors inherit Block.init, including no-type overrides of built-in blocks.
                world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, false);
                return Ok(());
            }
            LogisticsBlock::Storage(_) => BlockClass::StorageBlock,
            LogisticsBlock::Core(core) => {
                core.init(world.blocks.resolve_mut(reference), &world.items, &world.liquids);
                return Ok(());
            }
            LogisticsBlock::Unloader(_) => BlockClass::Unloader,
            LogisticsBlock::DirectionalUnloader(_) => BlockClass::DirectionalUnloader,
            LogisticsBlock::LongPowerNode(_) => BlockClass::LongPowerNode,
            sandbox @ (LogisticsBlock::ItemSource(_) | LogisticsBlock::LiquidSource(_)
                | LogisticsBlock::ItemVoid(_) | LogisticsBlock::LiquidVoid(_)) => {
                super::sandbox_content::initialize(
                    world.blocks.resolve_mut(reference), sandbox, &world.items, &world.liquids,
                );
                return Ok(());
            }
            LogisticsBlock::LiquidBlock => BlockClass::LiquidBlock,
            LogisticsBlock::Conduit(_) => BlockClass::Conduit,
            LogisticsBlock::ArmoredConduit(_) => BlockClass::ArmoredConduit,
            LogisticsBlock::LiquidRouter(_) => BlockClass::LiquidRouter,
            LogisticsBlock::LiquidJunction => BlockClass::LiquidJunction,
            stack @ (LogisticsBlock::StackConveyor(_) | LogisticsBlock::StackRouter(_)) => {
                super::stack_content::initialize(
                    world.blocks.resolve_mut(reference), stack, &world.items, &world.liquids,
                );
                return Ok(());
            }
            LogisticsBlock::Conveyor(_) => BlockClass::Conveyor,
            LogisticsBlock::ArmoredConveyor(_) => BlockClass::ArmoredConveyor,
            LogisticsBlock::Duct(_) => BlockClass::Duct,
            LogisticsBlock::DuctRouter(_) => BlockClass::DuctRouter,
            LogisticsBlock::DuctJunction(_) => BlockClass::DuctJunction,
            LogisticsBlock::OverflowDuct(_) => BlockClass::OverflowDuct,
            LogisticsBlock::MassDriver(_) => BlockClass::MassDriver,
            LogisticsBlock::Router(_) => BlockClass::Router,
            LogisticsBlock::Junction(_) => BlockClass::Junction,
            LogisticsBlock::Sorter(_) => BlockClass::Sorter,
            LogisticsBlock::OverflowGate(_) => BlockClass::OverflowGate,
            _ => return Err(format!(
                "Block class '{:?}' does not yet have a declaration init adapter",
                world.blocks.class(reference)
            )),
        }
    } else {
        world.blocks.class(reference)
    };
    if matches!(class, BlockClass::LaunchPad | BlockClass::LandingPad | BlockClass::Accelerator) {
        crate::world::blocks::campaign::content_init::initialize(world, reference);
        return Ok(());
    }
    if matches!(class, BlockClass::PowerBlock | BlockClass::PowerGenerator) {
        // Both inherit Block.init and have no UnlockableContent configuration.
        world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, false);
        return Ok(());
    }
    if matches!(class, BlockClass::PowerSource | BlockClass::PowerVoid | BlockClass::PowerDistributor) {
        super::power_sandbox_content::initialize(world, reference, class);
        return Ok(());
    }
    if matches!(class, BlockClass::PowerNode | BlockClass::Battery | BlockClass::SolarGenerator) {
        let base = world.blocks.resolve_mut(reference);
        // PowerNode and Battery run super.init() before their own clip/drawer setup.
        // SolarGenerator inherits Block.init. Neither node configuration is unlockable.
        base.initialize_content(&world.items, &world.liquids, false);
        world.logistics.definitions[&reference.object_id()].borrow_mut().init(base);
        return Ok(());
    }
    if matches!(class, BlockClass::StorageBlock | BlockClass::Unloader | BlockClass::DirectionalUnloader) {
        // Both unloaders register Item configuration. Unloader's item scan
        // already reads the final content list from the world at update time.
        let item_config = matches!(class, BlockClass::Unloader | BlockClass::DirectionalUnloader);
        world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, item_config);
        return Ok(());
    }
    if class == BlockClass::LongPowerNode {
        let definition = world.logistics.definitions[&reference.object_id()].clone();
        let definition = definition.borrow();
        let LogisticsBlock::LongPowerNode(config) = &*definition else { unreachable!() };
        let base = world.blocks.resolve_mut(reference);
        base.initialize_content(&world.items, &world.liquids, false);
        config.node.init(base);
        return Ok(());
    }
    if matches!(class, BlockClass::LiquidBlock | BlockClass::Conduit | BlockClass::ArmoredConduit
        | BlockClass::LiquidRouter | BlockClass::LiquidJunction) {
        super::liquid_content::initialize(world, reference);
        return Ok(());
    }
    if matches!(class, BlockClass::Conveyor | BlockClass::ArmoredConveyor) {
        super::conveyor_content::initialize(world, reference);
        return Ok(());
    }
    if class == BlockClass::Duct {
        crate::world::blocks::distribution::transport_init::initialize(world, reference);
        return Ok(());
    }
    if matches!(class, BlockClass::DuctJunction | BlockClass::DuctRouter | BlockClass::OverflowDuct) {
        let base = world.blocks.resolve_mut(reference);
        if class == BlockClass::DuctJunction {
            // DuctJunction.init sets itemCapacity after readFields, before super.init().
            world.logistics.definitions[&reference.object_id()].borrow_mut().init(base);
        }
        // DuctRouter registers config(Item.class) and configClear in its constructor.
        base.initialize_content(&world.items, &world.liquids, class == BlockClass::DuctRouter);
        return Ok(());
    }
    let configuration = class == BlockClass::Sorter;
    // First-family subclasses have no extra init override. Other existing
    // concrete subclasses need their own original virtual init path.
    if !matches!(
        class,
        BlockClass::Block | BlockClass::Router | BlockClass::Junction | BlockClass::Sorter
        | BlockClass::OverflowGate | BlockClass::MassDriver
    ) {
        return Err(format!(
            "Block class '{class:?}' does not yet have a declaration init adapter"
        ));
    }
    world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, configuration);
    Ok(())
}

pub(crate) fn finalize_turrets(
    world: &mut World,
    bullets: &[crate::entities::bullet::BulletDefinition],
) {
    super::special_turret_content::finalize_standard(world, bullets);
}
