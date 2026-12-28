// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/defense/BuildTurret.java
use crate::{
    content::ContentRegistry,
    core::World,
    ctype::{ContentRef, ContentType},
    entities::UnitWorld,
    world::{
        BlockClass,
        blocks::{
            defense::runtime::DefenseBlock, distribution::runtime::LogisticsBlock,
            logic::runtime::LogicDefinition, payloads::PayloadDefinition,
        },
    },
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Family {
    Base,
    Campaign,
    Defense,
    Environment,
    Logic,
    Logistics,
    Payloads,
    Power,
    Production,
    Storage,
    Turrets,
    Units,
}

impl Family {
    /// The same constructor, field and virtual-init dispatch for each named
    /// class. A new BlockClass must choose its actual implementation here.
    pub(super) fn named(class: BlockClass) -> Self {
        use BlockClass::*;
        match class {
            Accelerator | LandingPad | LaunchPad => Self::Campaign,
            AirBlock | CharacterOverlay | Cliff | ColoredFloor | ColoredWall | EmptyFloor
            | Floor | OreBlock | OverlayFloor | Prop | RemoveOre | RemoveWall | RuneOverlay
            | SeaBush | Seaweed | ShallowLiquid | SpawnBlock | StaticProp | StaticTree
            | StaticWall | SteamVent | TallBlock | TiledFloor | TiledWall | TreeBlock
            | WobbleProp => Self::Environment,
            ArmoredConduit
            | ArmoredConveyor
            | BufferedItemBridge
            | Conduit
            | Conveyor
            | DirectionalUnloader
            | DirectionBridge
            | DirectionLiquidBridge
            | Duct
            | DuctBridge
            | DuctJunction
            | DuctRouter
            | ItemBridge
            | ItemSource
            | ItemVoid
            | Junction
            | LiquidBlock
            | LiquidBridge
            | LiquidJunction
            | LiquidRouter
            | LiquidSource
            | LiquidVoid
            | MassDriver
            | OverflowDuct
            | OverflowGate
            | Router
            | Sorter
            | StackConveyor
            | StackRouter => Self::Logistics,
            AttributeCrafter | BeamDrill | BurstDrill | Drill | Fracker | GenericCrafter
            | HeatConductor | HeatCrafter | HeatProducer | Incinerator | ItemIncinerator | Pump
            | Separator | SingleBlockProducer | SolidPump | WallCrafter => Self::Production,
            AutoDoor | BaseShield | BuildTurret | Door | ForceProjector | MendProjector
            | OverdriveProjector | Radar | RegenProjector | ShieldWall | ShockMine
            | ShockwaveTower | TargetDummy | Thruster | Wall => Self::Defense,
            BaseTurret
            | ContinuousLiquidTurret
            | ContinuousTurret
            | ItemTurret
            | LaserTurret
            | LiquidTurret
            | PayloadAmmoTurret
            | PointDefenseTurret
            | PowerTurret
            | ReloadTurret
            | TractorBeamTurret
            | Turret => Self::Turrets,
            Battery | BeamNode | ConsumeGenerator | HeaterGenerator | ImpactReactor
            | LightBlock | LongPowerNode | NuclearReactor | PowerBlock | PowerDiode
            | PowerDistributor | PowerGenerator | PowerNode | PowerSource | PowerVoid
            | SolarGenerator | ThermalGenerator | VariableReactor => Self::Power,
            Block | ConstructBlock | LegacyBlock | LegacyCommandCenter | LegacyMechPad
            | LegacyUnitFactory => Self::Base,
            BlockProducer | Constructor | PayloadBlock | PayloadConveyor | PayloadDeconstructor
            | PayloadLoader | PayloadMassDriver | PayloadRouter | PayloadSource
            | PayloadUnloader | PayloadVoid => Self::Payloads,
            CanvasBlock | LogicBlock | LogicDisplay | MemoryBlock | MessageBlock | SwitchBlock
            | TileableLogicDisplay => Self::Logic,
            CoreBlock | StorageBlock | Unloader => Self::Storage,
            Reconstructor | RepairTower | RepairTurret | UnitAssembler | UnitAssemblerModule
            | UnitBlock | UnitCargoLoader | UnitCargoUnloadPoint | UnitFactory => Self::Units,
            Anonymous(_) => unreachable!("anonymous classes have no name"),
        }
    }

    /// Anonymous Java subclasses have an independent class identity, but
    /// inherit the initializer and fields from their actual definition. Never
    /// dispatch on Block.subclass, which is writable through content patches.
    pub(super) fn of(world: &World, reference: &ContentRef) -> Result<Self, String> {
        let class = world.blocks.class(reference);
        if !matches!(class, BlockClass::Anonymous(_)) {
            return Ok(Self::named(class));
        }
        let id = reference.object_id();
        if let Some(definition) = world.logistics.definitions.get(&id) {
            use LogisticsBlock::*;
            return Ok(match &*definition.borrow() {
                LaunchPad(_) | LandingPad(_) | Accelerator(_) => Self::Campaign,
                Storage(_) | Core(_) | Unloader(_) => Self::Storage,
                PowerGenerator(_) | BeamNode(_) | PowerNode(_) | LongPowerNode(_)
                | PowerSource(_) | PowerVoid(_) | PowerDiode(_) | Battery(_)
                | SolarGenerator(_) | ThermalGenerator(_) | ConsumeGenerator(_)
                | HeaterGenerator(_) | NuclearReactor(_) | ImpactReactor(_)
                | VariableReactor(_) => Self::Power,
                _ => Self::Logistics,
            });
        }
        if world.environment.definitions.contains_key(&id) {
            return Ok(Self::Environment);
        }
        if world.production.blocks.contains_key(&id) {
            return Ok(Self::Production);
        }
        if world.defense.turrets.handles(reference) {
            return Ok(Self::Turrets);
        }
        if let Some(definition) = world.defense.blocks.get(&id) {
            return Ok(match &*definition.borrow() {
                DefenseBlock::RepairTower(_) | DefenseBlock::RepairTurret(_) => Self::Units,
                _ => Self::Defense,
            });
        }
        if let Some(definition) = world.payloads.definitions.get(&id) {
            return Ok(match &*definition.borrow() {
                PayloadDefinition::Units(_) => Self::Units,
                PayloadDefinition::SingleBlockProducer(_) => Self::Production,
                _ => Self::Payloads,
            });
        }
        if let Some(definition) = world.processors.definitions.get(&id) {
            return Ok(match &*definition.borrow() {
                LogicDefinition::Light(_) => Self::Power,
                _ => Self::Logic,
            });
        }
        if world.cargo.definitions.contains_key(&id) {
            return Ok(Self::Units);
        }
        let block = world.blocks.resolve(reference);
        if block.legacy.is_some() {
            return Ok(Self::Base);
        }
        if block.switch.is_some() {
            return Ok(Self::Logic);
        }
        Err(format!(
            "Missing definition for anonymous block '{}'",
            block.name
        ))
    }
}

pub(super) fn init_build_turret(
    world: &mut World,
    reference: &ContentRef,
    units: Option<&mut UnitWorld>,
    registry: &mut ContentRegistry,
) -> Result<bool, String> {
    let mut definition = world.defense.blocks[&reference.object_id()].borrow_mut();
    let DefenseBlock::BuildTurret(config) = &mut *definition else {
        return Ok(false);
    };
    let units = units.ok_or("BuildTurret.init requires the canonical UnitWorld")?;
    let block = world.blocks.resolve_mut(reference);
    config.base.init(block);
    block.initialize_content(&world.items, &world.liquids, false);

    // Vanilla definitions may already own their proxy. A declaration's
    // editable unitType field must never redirect writes to another UnitType.
    let name = format!("turret-unit-{}", block.name);
    if let Some(id) = registry.id(ContentType::Unit, &name) {
        let unit = units.canonical_unit_type_mut(id)?;
        if !unit.internal {
            return Err(format!("Duplicate BuildTurret unit '{name}'"));
        }
        if config.elevation < 0.0 {
            config.elevation = block.size as f32 / 2.0;
        }
        config.unit_type = Some(id);
        config.after_patch(unit);
    } else {
        let id = registry
            .register(ContentType::Unit, &name)
            .map_err(|e| e.to_string())?;
        let unit = config.init_after_block(block, id);
        units.unit_types.insert(id, std::sync::Arc::new(unit));
    }
    Ok(true)
}
