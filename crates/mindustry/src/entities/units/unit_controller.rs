// Source: core/src/mindustry/entities/units/UnitController.java
use crate::{
    EntityId, TeamId,
    game::{Rules, Team},
    type_::{ControllerFactory, UnitType},
    world::BuildingRef,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub enum UnitControllerKind {
    /// Generated network constructors leave controller null until afterSync/afterRead.
    Uninitialized,
    #[default]
    Ai,
    Ground,
    Command,
    Player(crate::entities::entity_pool::EntityHandle),
    Logic(Option<BuildingRef>),
    Missile {
        shooter: Option<crate::entities::UnitRef>,
    },
    Factory(ControllerFactory),
}
impl UnitControllerKind {
    pub fn from_factory(factory: ControllerFactory) -> Self {
        match factory {
            ControllerFactory::Ground => Self::Ground,
            ControllerFactory::Command => Self::Command,
            ControllerFactory::Missile => Self::Missile { shooter: None },
            factory => Self::Factory(factory),
        }
    }
    pub fn projectile_shooter(&self, owner: EntityId) -> Option<EntityId> {
        match self {
            Self::Uninitialized => panic!("Uninitialized unit controller used before afterSync"),
            Self::Missile { shooter } => shooter.as_ref().map(crate::entities::UnitRef::id),
            _ => Some(owner),
        }
    }
}

pub fn assign_kind(definition: &UnitType, team: TeamId, rules: &Rules) -> UnitControllerKind {
    UnitControllerKind::from_factory(definition.controller_factory(
        Team::get(team.into()).is_ai(rules, rules.sector.is_some()),
        rules.teams.get(team).rts_ai,
    ))
}

pub trait UnitController {
    fn unit(&self) -> Option<EntityId>;
    fn set_unit(&mut self, unit: EntityId);
    fn hit(&mut self, _bullet: EntityId) {}
    fn is_valid_controller(&self) -> bool {
        true
    }
    fn is_logic_controllable(&self) -> bool {
        false
    }
    fn removed(&mut self, _unit: EntityId) {}
    fn after_read(&mut self, _unit: EntityId) {}
}
