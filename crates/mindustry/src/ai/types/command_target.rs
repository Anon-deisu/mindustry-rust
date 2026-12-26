// Source: core/src/mindustry/ai/types/CommandAI.java
// Source: core/src/mindustry/entities/Units.java
use super::AiContext;
use crate::{
    arc::math::Vec2,
    core::World,
    entities::{
        Unit, UnitRef, UnitWorld,
        units::weapon_mount::{WeaponTarget, WeaponTargetRef},
    },
    type_::UnitEntityKind,
    world::BuildingRef,
};

/// CommandAI's Teamc reference retains the original allocation across removal,
/// payload transfer and subsequent reuse of its network ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandTarget {
    Unit(UnitRef),
    Building(BuildingRef),
}

impl CommandTarget {
    /// Teamc conversion retains the selected allocation; no entity-ID lookup.
    pub fn from_target(reference: &WeaponTargetRef) -> Self {
        match reference {
            WeaponTargetRef::Unit(reference) => Self::Unit(reference.clone()),
            WeaponTargetRef::Building(reference) => Self::Building(reference.clone()),
            WeaponTargetRef::Bullet(_) | WeaponTargetRef::Position { .. } => {
                unreachable!("CommandAI auto targets are Unit or Building")
            }
        }
    }

    pub fn target_ref(&self) -> WeaponTargetRef {
        match self {
            Self::Unit(reference) => WeaponTargetRef::Unit(reference.clone()),
            Self::Building(reference) => WeaponTargetRef::Building(reference.clone()),
        }
    }

    pub fn view(&self, context: &AiContext<'_>, detached: Option<&Unit>) -> WeaponTarget {
        self.target_ref()
            .view(context.world, context.units, context.combat, detached)
    }

    pub fn position(&self, context: &AiContext<'_>, detached: Option<&Unit>) -> Vec2 {
        match self {
            Self::Unit(reference) => {
                let unit = context
                    .units
                    .resolve_ref(context.world, reference, detached);
                Vec2::new(unit.x, unit.y)
            }
            Self::Building(reference) => {
                let building = context.world.resolve_building_ref_with_detached(
                    context.units,
                    reference,
                    &[],
                    detached.as_slice(),
                    &[],
                );
                Vec2::new(building.x, building.y)
            }
        }
    }

    /// TargetDummy movement follows its building; range checks still use the
    /// referenced dummy unit's own coordinates through position/view.
    pub fn movement_position(&self, context: &AiContext<'_>, detached: Option<&Unit>) -> Vec2 {
        if let Self::Unit(reference) = self {
            let unit = context
                .units
                .resolve_ref(context.world, reference, detached);
            if unit.entity_kind == UnitEntityKind::TargetDummy {
                if let Some(building) = &unit.target_dummy_building {
                    let building = context.world.resolve_building_ref_with_detached(
                        context.units,
                        building,
                        &[],
                        detached.as_slice(),
                        &[],
                    );
                    return Vec2::new(building.x, building.y);
                }
            }
            return Vec2::new(unit.x, unit.y);
        }
        self.position(context, detached)
    }

    pub fn is_valid(&self, context: &AiContext<'_>, detached: Option<&Unit>) -> bool {
        match self {
            Self::Unit(reference) => {
                let unit = context
                    .units
                    .resolve_ref(context.world, reference, detached);
                self.view(context, detached).valid
            }
            Self::Building(reference) => {
                let building = context.world.resolve_building_ref_with_detached(
                    context.units,
                    reference,
                    &[],
                    detached.as_slice(),
                    &[],
                );
                context.world.building_is_valid(building)
            }
        }
    }

    /// Units.invalidateTarget with the source's unlimited range overload.
    pub fn invalid_for(&self, unit: &Unit, context: &AiContext<'_>) -> bool {
        match self {
            Self::Unit(reference) => {
                let target = context
                    .units
                    .resolve_ref(context.world, reference, Some(unit));
                target.team == unit.team
                    || !self.view(context, Some(unit)).valid
                    || !target.targetable(context.units.unit_type(target.type_id), unit.team)
            }
            Self::Building(reference) => {
                let building = context.world.resolve_building_ref_with_detached(
                    context.units,
                    reference,
                    &[],
                    &[unit],
                    &[],
                );
                building.team == unit.team || !context.world.building_is_valid(building)
            }
        }
    }

    /// Units.isHittable does not add validity or targetable checks here.
    pub fn check_target(
        &self,
        air: bool,
        ground: bool,
        context: &AiContext<'_>,
        detached: Option<&Unit>,
    ) -> bool {
        match self {
            Self::Unit(reference) => context
                .units
                .resolve_ref(context.world, reference, detached)
                .check_target(air, ground),
            Self::Building(_) => ground,
        }
    }
}
