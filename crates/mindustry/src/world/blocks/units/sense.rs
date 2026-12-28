// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
use super::{UnitDefinition, UnitState};
use crate::{
    arc::math::Mathf,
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
                Mathf::round(block.item_capacity as f32 * game.rules.unit_cost(building.team)) as f64,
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
        units: &UnitWorld,
        game: &GameState,
        access: LAccess,
    ) -> SensedObject {
        let unit = match (self, state, access) {
            (Self::Factory(config), UnitState::Factory(state), LAccess::Config) => {
                state.unit_type(config)
            }
            (Self::Reconstructor(config), UnitState::Reconstructor(state), LAccess::Config) => {
                state.output_unit(config, building.team, units, game)
            }
            (Self::Assembler(config), UnitState::Assembler(state), LAccess::Config) => {
                Some(state.plan(config).unit)
            }
            _ => return SensedObject::NoSensed,
        };
        SensedObject::Object(unit.map(|id| LogicObject::Content {
            kind: crate::ctype::ContentType::Unit as u8,
            id,
        }))
    }
    pub fn status(
        &self,
        state: &UnitState,
        world: &World,
        building: &Building,
        units: &UnitWorld,
        game: &GameState,
    ) -> BlockStatus {
        if !matches!(self, Self::Block(_) | Self::AssemblerModule(_))
            && !(game.tick >= f64::from(game.rules.unit_activation_delay(building.team)))
        {
            return BlockStatus::InactiveUnitFactory;
        }
        building.status(
            game.tick,
            self.should_consume(state, world, building, units, game),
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
            Self::Block(_) | Self::AssemblerModule(_) => None,
        }
    }
}
