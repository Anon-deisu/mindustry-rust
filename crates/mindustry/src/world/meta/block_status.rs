// Source: core/src/mindustry/world/meta/BlockStatus.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java (status)
use crate::{
    arc::graphics::Color,
    core::World,
    entities::{CombatWorld, UnitWorld},
    game::GameState,
    world::{
        Building,
        blocks::{
            defense::runtime::{DefenseBlock, DefenseRuntime, DefenseState},
            distribution::runtime::{LogisticsBlock, LogisticsRuntime},
            payloads::{PayloadDefinition, PayloadState},
            power::Battery,
            production::runtime::ProductionRuntime,
        },
    },
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockStatus {
    Active,
    NoOutput,
    NoInput,
    LogicDisable,
    InactiveUnitFactory,
    Inactive,
}
impl BlockStatus {
    pub fn color(self) -> Color {
        let (r, g, b) = match self {
            Self::Active => (0x5c, 0xe6, 0x77),
            Self::NoOutput => (0xff, 0xa5, 0x00),
            Self::NoInput => (0xe5, 0x54, 0x54),
            Self::LogicDisable => (0x8a, 0x73, 0xc6),
            Self::InactiveUnitFactory | Self::Inactive => (0xbf, 0xbf, 0xbf),
        };
        Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
    }
}

/// Dispatch the same virtual Building.status for AI target selection and the
/// renderer. In particular, querying a turret may promote a usable ammo entry.
pub(crate) fn building_status(
    world: &World,
    units: &UnitWorld,
    combat: &CombatWorld,
    building: &Building,
    game: &GameState,
) -> BlockStatus {
    let tick = game.tick;
    if matches!(
        world.logistics.definition(&building.block).as_deref(),
        Some(LogisticsBlock::Battery(_))
    ) {
        return Battery::status(building);
    }
    if let Some(status) = LogisticsRuntime::beam_node_status(world, building) {
        return status;
    }
    if let Some(status) =
        DefenseRuntime::build_turret_status(world, units, combat, &game.rules, building, tick)
    {
        return status;
    }
    if let Some(status) = world.defense.repair_turret_status(building, tick) {
        return status;
    }
    if let Some(status) = ProductionRuntime::building_status(world, building, tick, &game.env_attrs)
    {
        return status;
    }
    let should_consume = if let Some(state) = world.payloads.states.get(&building.id) {
        if let PayloadState::Units(state) = state {
            let config = world.payloads.definitions[&building.block.object_id()].borrow();
            let PayloadDefinition::Units(config) = &*config else {
                unreachable!()
            };
            return config.status(state, world, building, units, game);
        }
        world
            .payloads
            .payload_should_consume(world, building, state, units, game)
    } else if let Some(state) = world.cargo.states.get(&building.id) {
        state.borrow().should_consume(building)
    } else if let Some(state) = world.defense.states.get(&building.id) {
        match state {
            DefenseState::RepairTower(state) => state.should_consume(),
            DefenseState::Regen(state) => state.should_consume(),
            DefenseState::Shockwave(state) => {
                let config = world.defense.blocks[&building.block.object_id()].borrow();
                let DefenseBlock::Shockwave(config) = &*config else {
                    unreachable!()
                };
                state.should_consume(config)
            }
            _ => building.should_consume(),
        }
    } else {
        world.logistics.should_consume(building)
    };
    building.status(tick, should_consume, true)
}
