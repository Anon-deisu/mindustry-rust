// Source: core/src/mindustry/mod/ContentParser.java (Block parser / resolve)
pub(crate) use crate::world::BlockClass;
use crate::{ContentId, core::World, ctype::ContentRef};

pub(crate) fn resolve_class(
    type_name: Option<&str>,
    allow_patching: bool,
    warnings: &mut Vec<String>,
) -> Result<BlockClass, String> {
    let name = type_name.unwrap_or("Block");
    if name.is_empty() && allow_patching {
        return Ok(BlockClass::Block);
    }
    // These classes are absent from the pinned ClassMap. ContentParser can
    // resolve their raw Java names only when class resolution is permitted.
    if allow_patching {
        let legacy = match name {
            "mindustry.world.blocks.legacy.LegacyBlock" => Some(BlockClass::LegacyBlock),
            "mindustry.world.blocks.legacy.LegacyMechPad" => Some(BlockClass::LegacyMechPad),
            "mindustry.world.blocks.legacy.LegacyUnitFactory" => Some(BlockClass::LegacyUnitFactory),
            "mindustry.world.blocks.legacy.LegacyCommandCenter" => Some(BlockClass::LegacyCommandCenter),
            _ => None,
        };
        if let Some(class) = legacy {
            return Ok(class);
        }
    }
    let mut chars = name.chars();
    let mapped = match chars.next() {
        Some(first) if first.is_lowercase() => {
            first.to_uppercase().collect::<String>() + chars.as_str()
        }
        _ => name.to_owned(),
    };
    let class = super::block_class_map::CLASSES
        .iter()
        .find(|(simple, qualified)| *simple == mapped || (allow_patching && *qualified == name));
    let simple = match class {
        Some((simple, _)) => *simple,
        None if allow_patching => {
            warnings.push(format!(
                "No type '{name}' found, defaulting to type 'Block'"
            ));
            return Ok(BlockClass::Block);
        }
        None => return Err(format!("Type not found: {name}")),
    };
    match simple {
        "Block" => Ok(BlockClass::Block),
        "AirBlock" => Ok(BlockClass::AirBlock),
        "EmptyFloor" => Ok(BlockClass::EmptyFloor),
        "Cliff" => Ok(BlockClass::Cliff),
        "SpawnBlock" => Ok(BlockClass::SpawnBlock),
        "RemoveOre" => Ok(BlockClass::RemoveOre),
        "RemoveWall" => Ok(BlockClass::RemoveWall),
        "Floor" => Ok(BlockClass::Floor),
        "ShallowLiquid" => Ok(BlockClass::ShallowLiquid),
        "SteamVent" => Ok(BlockClass::SteamVent),
        "TiledFloor" => Ok(BlockClass::TiledFloor),
        "OverlayFloor" => Ok(BlockClass::OverlayFloor),
        "CharacterOverlay" => Ok(BlockClass::CharacterOverlay),
        "RuneOverlay" => Ok(BlockClass::RuneOverlay),
        "OreBlock" => Ok(BlockClass::OreBlock),
        "Prop" => Ok(BlockClass::Prop),
        "SeaBush" => Ok(BlockClass::SeaBush),
        "Seaweed" => Ok(BlockClass::Seaweed),
        "WobbleProp" => Ok(BlockClass::WobbleProp),
        "StaticProp" => Ok(BlockClass::StaticProp),
        "StaticWall" => Ok(BlockClass::StaticWall),
        "ColoredFloor" => Ok(BlockClass::ColoredFloor),
        "ColoredWall" => Ok(BlockClass::ColoredWall),
        "TiledWall" => Ok(BlockClass::TiledWall),
        "TreeBlock" => Ok(BlockClass::TreeBlock),
        "StaticTree" => Ok(BlockClass::StaticTree),
        "TallBlock" => Ok(BlockClass::TallBlock),
        "Wall" => Ok(BlockClass::Wall),
        "ShieldWall" => Ok(BlockClass::ShieldWall),
        "Thruster" => Ok(BlockClass::Thruster),
        "GenericCrafter" => Ok(BlockClass::GenericCrafter),
        "AttributeCrafter" => Ok(BlockClass::AttributeCrafter),
        "HeatCrafter" => Ok(BlockClass::HeatCrafter),
        "HeatProducer" => Ok(BlockClass::HeatProducer),
        "HeatConductor" => Ok(BlockClass::HeatConductor),
        "Separator" => Ok(BlockClass::Separator),
        "WallCrafter" => Ok(BlockClass::WallCrafter),
        "Door" => Ok(BlockClass::Door),
        "AutoDoor" => Ok(BlockClass::AutoDoor),
        "MendProjector" => Ok(BlockClass::MendProjector),
        "RegenProjector" => Ok(BlockClass::RegenProjector),
        "OverdriveProjector" => Ok(BlockClass::OverdriveProjector),
        "Radar" => Ok(BlockClass::Radar),
        "ForceProjector" => Ok(BlockClass::ForceProjector),
        "BaseShield" => Ok(BlockClass::BaseShield),
        "RepairTower" => Ok(BlockClass::RepairTower),
        "RepairTurret" => Ok(BlockClass::RepairTurret),
        "TargetDummy" => Ok(BlockClass::TargetDummy),
        "ShockwaveTower" => Ok(BlockClass::ShockwaveTower),
        "ShockMine" => Ok(BlockClass::ShockMine),
        "UnitBlock" => Ok(BlockClass::UnitBlock),
        "BuildTurret" => Ok(BlockClass::BuildTurret),
        "ItemTurret" => Ok(BlockClass::ItemTurret),
        "PowerTurret" => Ok(BlockClass::PowerTurret),
        "LiquidTurret" => Ok(BlockClass::LiquidTurret),
        "ContinuousTurret" => Ok(BlockClass::ContinuousTurret),
        "ContinuousLiquidTurret" => Ok(BlockClass::ContinuousLiquidTurret),
        "LaserTurret" => Ok(BlockClass::LaserTurret),
        "PayloadAmmoTurret" => Ok(BlockClass::PayloadAmmoTurret),
        "PointDefenseTurret" => Ok(BlockClass::PointDefenseTurret),
        "TractorBeamTurret" => Ok(BlockClass::TractorBeamTurret),
        "UnitFactory" => Ok(BlockClass::UnitFactory),
        "Reconstructor" => Ok(BlockClass::Reconstructor),
        "StorageBlock" => Ok(BlockClass::StorageBlock),
        "CoreBlock" => Ok(BlockClass::CoreBlock),
        "Unloader" => Ok(BlockClass::Unloader),
        "DirectionalUnloader" => Ok(BlockClass::DirectionalUnloader),
        "LogicBlock" => Ok(BlockClass::LogicBlock),
        "MemoryBlock" => Ok(BlockClass::MemoryBlock),
        "SwitchBlock" => Ok(BlockClass::SwitchBlock),
        "MessageBlock" => Ok(BlockClass::MessageBlock),
        "LogicDisplay" => Ok(BlockClass::LogicDisplay),
        "CanvasBlock" => Ok(BlockClass::CanvasBlock),
        "TileableLogicDisplay" => Ok(BlockClass::TileableLogicDisplay),
        "Drill" => Ok(BlockClass::Drill),
        "BurstDrill" => Ok(BlockClass::BurstDrill),
        "BeamDrill" => Ok(BlockClass::BeamDrill),
        "Router" => Ok(BlockClass::Router),
        "Junction" => Ok(BlockClass::Junction),
        "Duct" => Ok(BlockClass::Duct),
        "DuctRouter" => Ok(BlockClass::DuctRouter),
        "DuctJunction" => Ok(BlockClass::DuctJunction),
        "OverflowDuct" => Ok(BlockClass::OverflowDuct),
        "Sorter" => Ok(BlockClass::Sorter),
        "OverflowGate" => Ok(BlockClass::OverflowGate),
        "StackConveyor" => Ok(BlockClass::StackConveyor),
        "StackRouter" => Ok(BlockClass::StackRouter),
        "Conveyor" => Ok(BlockClass::Conveyor),
        "ArmoredConveyor" => Ok(BlockClass::ArmoredConveyor),
        "Pump" => Ok(BlockClass::Pump),
        "SolidPump" => Ok(BlockClass::SolidPump),
        "Fracker" => Ok(BlockClass::Fracker),
        "LiquidBlock" => Ok(BlockClass::LiquidBlock),
        "Conduit" => Ok(BlockClass::Conduit),
        "ArmoredConduit" => Ok(BlockClass::ArmoredConduit),
        "LiquidRouter" => Ok(BlockClass::LiquidRouter),
        "Incinerator" => Ok(BlockClass::Incinerator),
        "ItemIncinerator" => Ok(BlockClass::ItemIncinerator),
        "PayloadBlock" => Ok(BlockClass::PayloadBlock),
        "Constructor" => Ok(BlockClass::Constructor),
        "SingleBlockProducer" => Ok(BlockClass::SingleBlockProducer),
        "BlockProducer" => Err("Cannot instantiate abstract class BlockProducer".into()),
        "PayloadConveyor" => Ok(BlockClass::PayloadConveyor),
        "PayloadRouter" => Ok(BlockClass::PayloadRouter),
        "PayloadMassDriver" => Ok(BlockClass::PayloadMassDriver),
        "PayloadLoader" => Ok(BlockClass::PayloadLoader),
        "PayloadUnloader" => Ok(BlockClass::PayloadUnloader),
        "PayloadDeconstructor" => Ok(BlockClass::PayloadDeconstructor),
        "PayloadSource" => Ok(BlockClass::PayloadSource),
        "PayloadVoid" => Ok(BlockClass::PayloadVoid),
        "UnitAssembler" => Ok(BlockClass::UnitAssembler),
        "UnitAssemblerModule" => Ok(BlockClass::UnitAssemblerModule),
        "UnitCargoLoader" => Ok(BlockClass::UnitCargoLoader),
        "UnitCargoUnloadPoint" => Ok(BlockClass::UnitCargoUnloadPoint),
        "ItemSource" => Ok(BlockClass::ItemSource),
        "LiquidSource" => Ok(BlockClass::LiquidSource),
        "ItemVoid" => Ok(BlockClass::ItemVoid),
        "LiquidVoid" => Ok(BlockClass::LiquidVoid),
        "MassDriver" if allow_patching => Ok(BlockClass::MassDriver),
        "ItemBridge" => Ok(BlockClass::ItemBridge),
        "BufferedItemBridge" => Ok(BlockClass::BufferedItemBridge),
        "LiquidBridge" => Ok(BlockClass::LiquidBridge),
        "DuctBridge" => Ok(BlockClass::DuctBridge),
        "DirectionLiquidBridge" => Ok(BlockClass::DirectionLiquidBridge),
        "DirectionBridge" => Ok(BlockClass::DirectionBridge),
        "LiquidJunction" => Ok(BlockClass::LiquidJunction),
        "PowerSource" => Ok(BlockClass::PowerSource),
        "PowerVoid" => Ok(BlockClass::PowerVoid),
        "PowerDistributor" => Ok(BlockClass::PowerDistributor),
        "BeamNode" => Ok(BlockClass::BeamNode),
        "PowerDiode" => Ok(BlockClass::PowerDiode),
        "LightBlock" => Ok(BlockClass::LightBlock),
        "PowerNode" => Ok(BlockClass::PowerNode),
        "Battery" => Ok(BlockClass::Battery),
        "PowerBlock" => Ok(BlockClass::PowerBlock),
        "PowerGenerator" => Ok(BlockClass::PowerGenerator),
        "SolarGenerator" => Ok(BlockClass::SolarGenerator),
        "ThermalGenerator" => Ok(BlockClass::ThermalGenerator),
        "ConsumeGenerator" => Ok(BlockClass::ConsumeGenerator),
        "VariableReactor" => Ok(BlockClass::VariableReactor),
        "ImpactReactor" => Ok(BlockClass::ImpactReactor),
        "NuclearReactor" => Ok(BlockClass::NuclearReactor),
        "LongPowerNode" => Ok(BlockClass::LongPowerNode),
        "HeaterGenerator" => Ok(BlockClass::HeaterGenerator),
        "LaunchPad" => Ok(BlockClass::LaunchPad),
        "LandingPad" => Ok(BlockClass::LandingPad),
        "Accelerator" => Ok(BlockClass::Accelerator),
        _ => Err(format!(
            "Concrete class '{simple}' has no native Block content constructor"
        )),
    }
}

/// Move constructor output into the one canonical base/subclass owner pair.
pub(crate) fn install(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
    registry: &crate::content::ContentRegistry,
) -> ContentRef {
    if matches!(class, BlockClass::AirBlock | BlockClass::EmptyFloor | BlockClass::Cliff
        | BlockClass::SpawnBlock | BlockClass::RemoveOre | BlockClass::RemoveWall)
    {
        return super::ground_content::construct(world, class, id, name, registry);
    }
    if matches!(class, BlockClass::ColoredFloor | BlockClass::ColoredWall | BlockClass::TiledWall) {
        return super::environment_content::construct(world, class, id, name, registry);
    }
    if matches!(class, BlockClass::TreeBlock | BlockClass::StaticTree | BlockClass::TallBlock) {
        return super::tree_content::construct(world, class, id, name);
    }
    if matches!(class, BlockClass::Prop | BlockClass::StaticProp | BlockClass::StaticWall
        | BlockClass::SeaBush | BlockClass::Seaweed | BlockClass::WobbleProp)
    {
        return super::prop_content::construct(world, class, id, name);
    }
    if matches!(class, BlockClass::Floor | BlockClass::OverlayFloor | BlockClass::OreBlock
        | BlockClass::ShallowLiquid | BlockClass::SteamVent | BlockClass::TiledFloor)
    {
        return super::floor_content::construct(world, class, id, name, registry);
    }
    if matches!(class, BlockClass::CharacterOverlay | BlockClass::RuneOverlay) {
        return super::overlay_content::construct(world, class, id, name, registry);
    }
    if matches!(class, BlockClass::Drill | BlockClass::BurstDrill | BlockClass::BeamDrill) {
        return super::drill_content::construct(world, class, id, name);
    }
    if matches!(class, BlockClass::Door | BlockClass::AutoDoor) {
        return super::door_content::construct(world, class, id, name);
    }
    if matches!(class, BlockClass::Wall | BlockClass::ShieldWall | BlockClass::Thruster) {
        return super::wall_content::construct(world, class, id, name);
    }
    if matches!(class, BlockClass::MendProjector | BlockClass::RegenProjector) {
        return super::mend_content::construct(world, class, id, name);
    }
    if matches!(class, BlockClass::OverdriveProjector | BlockClass::Radar) {
        use crate::world::blocks::defense::{OverdriveProjector, radar::Radar, runtime::DefenseBlock};
        let mut block = crate::world::Block::new(id, name);
        let (subclass, definition) = if class == BlockClass::OverdriveProjector {
            ("OverdriveProjector", DefenseBlock::Overdrive(OverdriveProjector::new(&mut block)))
        } else {
            ("Radar", DefenseBlock::Radar(Radar::new(&mut block)))
        };
        block.subclass = Some(subclass.into());
        let reference = world.blocks.declare(block, class);
        world.defense.register(&reference, definition);
        return reference;
    }
    if matches!(class, BlockClass::ForceProjector | BlockClass::BaseShield) {
        return super::barrier_content::construct(world, class, id, name);
    }
    if class == BlockClass::RepairTurret {
        return super::repair_content::construct(world, id, name);
    }
    if class == BlockClass::TargetDummy {
        return super::dummy_content::construct(world, id, name, registry);
    }
    if matches!(class, BlockClass::ShockwaveTower | BlockClass::ShockMine) {
        use crate::world::blocks::defense::{
            runtime::DefenseBlock, shock_mine::ShockMine, shockwave_tower::ShockwaveTower,
        };
        let mut block = crate::world::Block::new(id, name);
        let (subclass, definition) = if class == BlockClass::ShockwaveTower {
            ("ShockwaveTower", DefenseBlock::Shockwave(ShockwaveTower::new(&mut block)))
        } else {
            ("ShockMine", DefenseBlock::ShockMine(ShockMine::new(&mut block)))
        };
        block.subclass = Some(subclass.into());
        let reference = world.blocks.declare(block, class);
        world.defense.register(&reference, definition);
        return reference;
    }
    if class == BlockClass::RepairTower {
        use crate::world::blocks::{defense::runtime::DefenseBlock, units::repair_tower::RepairTower};
        let mut block = crate::world::Block::new(id, name);
        let tower = RepairTower::new(&mut block);
        block.subclass = Some("RepairTower".into());
        let reference = world.blocks.declare(block, class);
        world.defense.register(&reference, DefenseBlock::RepairTower(tower));
        return reference;
    }
    if matches!(class, BlockClass::UnitCargoLoader | BlockClass::UnitCargoUnloadPoint) {
        return super::unit_cargo_content::construct(world, class, id, name, registry);
    }
    if matches!(class, BlockClass::UnitAssembler | BlockClass::UnitAssemblerModule) {
        return super::assembler_content::construct(world, class, id, name, registry);
    }
    if matches!(class, BlockClass::Incinerator | BlockClass::ItemIncinerator) {
        return super::incinerator_content::construct(world, class, id, name);
    }
    if matches!(class, BlockClass::LogicBlock | BlockClass::MemoryBlock | BlockClass::SwitchBlock
        | BlockClass::MessageBlock | BlockClass::LogicDisplay | BlockClass::LightBlock
        | BlockClass::CanvasBlock | BlockClass::TileableLogicDisplay)
    {
        return super::logic_content::construct(world, class, id, name);
    }
    if matches!(class, BlockClass::GenericCrafter | BlockClass::AttributeCrafter | BlockClass::HeatCrafter) {
        return super::crafter_content::construct(world, class, id, name);
    }
    if class == BlockClass::BuildTurret {
        use crate::world::blocks::defense::{build_turret::BuildTurret, runtime::DefenseBlock};
        let mut block = crate::world::Block::new(id, name);
        let turret = BuildTurret::new(&mut block);
        block.subclass = Some("BuildTurret".into());
        let reference = world.blocks.declare(block, class);
        world.defense.register(&reference, DefenseBlock::BuildTurret(turret));
        return reference;
    }
    if let Some(reference) = super::special_turret_content::construct_standard(world, class, id, name) {
        return reference;
    }
    if class == BlockClass::PointDefenseTurret {
        return super::special_turret_content::construct_point(world, id, name);
    }
    if class == BlockClass::TractorBeamTurret {
        return super::special_turret_content::construct_tractor(world, id, name, registry);
    }
    if class == BlockClass::UnitFactory {
        return super::unit_factory_content::construct(world, id, name);
    }
    if class == BlockClass::Reconstructor {
        return super::reconstructor_content::construct(world, id, name);
    }
    if matches!(class, BlockClass::HeatProducer | BlockClass::HeatConductor) {
        return super::heat_content::construct(world, class, id, name);
    }
    if matches!(class, BlockClass::Separator | BlockClass::WallCrafter) {
        return super::separator_content::construct(world, class, id, name);
    }
    if matches!(class, BlockClass::PayloadBlock | BlockClass::Constructor | BlockClass::SingleBlockProducer
        | BlockClass::UnitBlock
        | BlockClass::PayloadConveyor | BlockClass::PayloadRouter | BlockClass::PayloadMassDriver
        | BlockClass::PayloadLoader | BlockClass::PayloadUnloader | BlockClass::PayloadDeconstructor
        | BlockClass::PayloadSource | BlockClass::PayloadVoid)
    {
        return super::payload_content::construct(world, class, id, name, registry);
    }
    if matches!(class, BlockClass::Pump | BlockClass::SolidPump | BlockClass::Fracker) {
        return super::pump_content::construct(world, class, id, name);
    }
    let (base, logistics) = super::block_content_init::construct(class, id, name, world, registry);
    let reference = world.blocks.declare(base, class);
    if let Some(definition) = logistics {
        world.logistics.definitions.insert(
            reference.object_id(),
            crate::world::Definition::new(reference.clone(), definition),
        );
    }
    reference
}
