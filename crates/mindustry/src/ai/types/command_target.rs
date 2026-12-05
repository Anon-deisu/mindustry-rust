// Source: core/src/mindustry/ai/types/CommandAI.java
// Source: core/src/mindustry/entities/Units.java
use super::AiContext;
use crate::{
    arc::math::Vec2,
    core::World,
    entities::{
        Unit, UnitRef, UnitWorld,
        units::weapon_mount::{WeaponTarget, WeaponTargetId},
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
    /// Resolve an ID at a live selection/decoding boundary, not after removal.
    pub fn from_live_id(id: WeaponTargetId, world: &World, units: &UnitWorld) -> Option<Self> {
        match id {
            WeaponTargetId::Unit(id) => units.unit_ref(id).map(Self::Unit),
            WeaponTargetId::Building(id) => world
                .buildings
                .get(&id)
                .map(|building| Self::Building(building.object_ref())),
            WeaponTargetId::Bullet(_) | WeaponTargetId::Position { .. } => None,
        }
    }

    pub fn id(&self) -> WeaponTargetId {
        match self {
            Self::Unit(reference) => WeaponTargetId::Unit(reference.id()),
            Self::Building(reference) => WeaponTargetId::Building(reference.id()),
        }
    }

    pub fn view(&self, context: &AiContext<'_>, detached: Option<&Unit>) -> WeaponTarget {
        match self {
            Self::Unit(reference) => {
                let unit = context.units.resolve_ref(context.world, reference, detached);
                WeaponTarget {
                    id: WeaponTargetId::Unit(unit.id),
                    team: unit.team,
                    position: Vec2::new(unit.x, unit.y),
                    delta: Vec2::new(unit.delta_x, unit.delta_y),
                    hit_size: unit.hit_size,
                    priority: context.units.unit_type(unit.type_id).target_priority,
                    flying: unit.is_flying(),
                    under_bullets: false,
                    valid: unit_is_valid(unit, context, detached),
                }
            }
            Self::Building(reference) => {
                let building = context.world.resolve_building_ref_with_detached(
                    context.units,
                    reference,
                    &[],
                    detached.as_slice(),
                    &[],
                );
                let block = context.world.resolve_block(&building.block);
                WeaponTarget {
                    id: WeaponTargetId::Building(building.id),
                    team: building.team,
                    position: Vec2::new(building.x, building.y),
                    delta: Vec2::ZERO,
                    hit_size: context
                        .world
                        .resolve_block(&context.world.resolve_tile(building.tile_ref()).block)
                        .size as f32
                        * 8.0,
                    priority: block.priority,
                    flying: false,
                    under_bullets: block.under_bullets,
                    valid: context.world.building_is_valid(building),
                }
            }
        }
    }

    pub fn position(&self, context: &AiContext<'_>, detached: Option<&Unit>) -> Vec2 {
        match self {
            Self::Unit(reference) => {
                let unit = context.units.resolve_ref(context.world, reference, detached);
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
            let unit = context.units.resolve_ref(context.world, reference, detached);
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
                let unit = context.units.resolve_ref(context.world, reference, detached);
                unit_is_valid(unit, context, detached)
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
                let target = context.units.resolve_ref(context.world, reference, Some(unit));
                target.team == unit.team
                    || !unit_is_valid(target, context, Some(unit))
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

fn unit_is_valid(unit: &Unit, context: &AiContext<'_>, detached: Option<&Unit>) -> bool {
    if unit.entity_kind == UnitEntityKind::Block {
        let proxy = context
            .units
            .block_units
            .values()
            .find(|proxy| proxy.unit.reference == unit.reference)
            .unwrap();
        proxy.tile.as_ref().is_some_and(|reference| {
            let building = context.world.resolve_building_ref_with_detached(
                context.units,
                reference,
                &[],
                detached.as_slice(),
                &[],
            );
            context.world.building_is_valid(building)
        })
    } else {
        unit.is_valid()
    }
}
