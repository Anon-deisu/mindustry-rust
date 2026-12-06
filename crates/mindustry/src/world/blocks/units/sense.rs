// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
use super::{UnitDefinition, UnitState};
use crate::{
    arc::math::{Mathf, Vec2},
    core::World,
    entities::unit_world::UnitWorld,
    game::GameState,
    logic::{LAccess, LogicObject, senseable::SensedObject},
    type_::PayloadSeq,
    world::{Block, Building, meta::BlockStatus},
};
impl UnitDefinition {
    pub fn sense(
        &self,
        block: &Block,
        state: &UnitState,
        building: &Building,
        game: &GameState,
        access: LAccess,
    ) -> Option<f64> {
        match (self, state, access) {
            (Self::Factory(config), UnitState::Factory(state), LAccess::Progress) => {
                Some(Mathf::clamp(state.fraction(config)) as f64)
            }
            (Self::Reconstructor(config), UnitState::Reconstructor(state), LAccess::Progress) => {
                Some(Mathf::clamp(state.fraction(config)) as f64)
            }
            (Self::Factory(_) | Self::Reconstructor(_), _, LAccess::ItemCapacity) => Some(
                (block.item_capacity as f32 * game.rules.borrow().unit_cost(building.team) + 0.5).floor()
                    as i32 as f64,
            ),
            (Self::Assembler(_), UnitState::Assembler(state), LAccess::Progress) => {
                Some(state.progress as f64)
            }
            _ => None,
        }
    }
    pub fn sense_object(
        &self,
        state: &UnitState,
        building: &Building,
        world: &World,
        units: &UnitWorld,
        game: &GameState,
        access: LAccess,
    ) -> SensedObject {
        let unit = match (self, state, access) {
            (Self::Factory(config), UnitState::Factory(state), LAccess::Config) => {
                state.unit_type(config)
            }
            (Self::Reconstructor(config), UnitState::Reconstructor(state), LAccess::Config) => {
                state.output_unit(config, building.team, world, units, game)
            }
            _ => return SensedObject::NoSensed,
        };
        SensedObject::Object(unit.map(LogicObject::UnitType))
    }
    pub fn status(
        state: &UnitState,
        world: &World,
        building: &Building,
        units: &UnitWorld,
        game: &GameState,
    ) -> BlockStatus {
        if !matches!(state, UnitState::AssemblerModule(_))
            && !(game.tick >= f64::from(game.rules.borrow().unit_activation_delay(building.team)))
        {
            return BlockStatus::InactiveUnitFactory;
        }
        building.status(
            game.tick,
            world.payloads.payload_should_consume(world, building,
                crate::world::blocks::payloads::update::payload_state(world, units, &building.reference, None),
                units, game),
            true,
        )
    }
}
impl UnitState {
    pub fn get_payloads(&self) -> Option<&PayloadSeq> {
        match self {
            Self::Assembler(state) => Some(&state.blocks),
            _ => None,
        }
    }
    pub fn command_position(&self) -> Option<crate::world::command_building::CommandPositionRef> {
        match self {
            Self::Factory(state) => state.command_position.clone(),
            Self::Reconstructor(state) => state.command_position.clone(),
            Self::Assembler(state) => state.command_position.clone(),
            Self::AssemblerModule(_) => None,
        }
    }
}
