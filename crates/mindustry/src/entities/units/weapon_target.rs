// Source: core/src/mindustry/entities/Units.java; entities/units/AIController.java.
//! Ephemeral target views read one original entity through its retained handle.
use super::weapon_mount::{WeaponTarget, WeaponTargetRef};
use crate::{
    arc::math::Vec2,
    core::World,
    entities::{CombatWorld, Unit, UnitWorld},
    type_::UnitEntityKind,
    world::Building,
};

impl WeaponTargetRef {
    pub fn view(
        &self,
        world: &World,
        units: &UnitWorld,
        combat: &CombatWorld,
        detached: Option<&Unit>,
    ) -> WeaponTarget {
        self.view_with_building(world, units, combat, detached, None)
    }

    pub fn view_with_building(
        &self,
        world: &World,
        units: &UnitWorld,
        combat: &CombatWorld,
        detached: Option<&Unit>,
        detached_building: Option<&Building>,
    ) -> WeaponTarget {
        match self {
            Self::Unit(reference) => {
                let unit = units.resolve_ref(world, reference, detached);
                WeaponTarget {
                    reference: self.clone(),
                    team: unit.team,
                    position: Vec2::new(unit.x, unit.y),
                    delta: Vec2::new(unit.delta_x, unit.delta_y),
                    hit_size: unit.hit_size,
                    priority: units.unit_type(unit.type_id).target_priority,
                    flying: unit.is_flying(),
                    under_bullets: false,
                    valid: unit_is_valid(unit, world, units, detached, detached_building),
                }
            }
            Self::Building(reference) => {
                let building = world.resolve_building_ref_with_detached(
                    units,
                    reference,
                    detached_building.as_slice(),
                    detached.as_slice(),
                    &[],
                );
                let block = world.resolve_block(&building.block);
                WeaponTarget {
                    reference: self.clone(),
                    team: building.team,
                    position: Vec2::new(building.x, building.y),
                    delta: Vec2::ZERO,
                    hit_size: world
                        .resolve_block(&world.resolve_tile(building.tile_ref()).block)
                        .size as f32
                        * 8.0,
                    priority: block.priority,
                    flying: false,
                    under_bullets: block.under_bullets,
                    valid: world.building_is_valid(building),
                }
            }
            Self::Bullet(reference) => {
                let bullet = combat.captured_bullet_ref(reference);
                WeaponTarget {
                    reference: self.clone(),
                    team: bullet.team,
                    position: Vec2::new(bullet.x, bullet.y),
                    delta: Vec2::new(bullet.delta_x, bullet.delta_y),
                    hit_size: bullet.hit_size,
                    priority: 0.0,
                    flying: false,
                    under_bullets: false,
                    valid: bullet.added,
                }
            }
            Self::Position {
                team,
                x_bits,
                y_bits,
            } => WeaponTarget {
                reference: self.clone(),
                team: *team,
                position: Vec2::new(f32::from_bits(*x_bits), f32::from_bits(*y_bits)),
                delta: Vec2::ZERO,
                hit_size: 0.0,
                priority: 0.0,
                flying: false,
                under_bullets: false,
                valid: true,
            },
        }
    }

    /// Ordinary EntityComp added state is distinct from Healthc validity;
    /// BlockUnit overrides isAdded with its linked Building's validity.
    pub fn is_added(
        &self,
        world: &World,
        units: &UnitWorld,
        combat: &CombatWorld,
        detached: Option<&Unit>,
    ) -> bool {
        match self {
            Self::Unit(reference) => {
                let unit = units.resolve_ref(world, reference, detached);
                if unit.entity_kind == UnitEntityKind::Block {
                    unit_is_valid(unit, world, units, detached, None)
                } else {
                    unit.added
                }
            }
            Self::Building(reference) => {
                world
                    .resolve_building_ref_with_detached(
                        units,
                        reference,
                        &[],
                        detached.as_slice(),
                        &[],
                    )
                    .added
            }
            Self::Bullet(reference) => combat.captured_bullet_ref(reference).added,
            Self::Position { .. } => false,
        }
    }
}

fn unit_is_valid(
    unit: &Unit,
    world: &World,
    units: &UnitWorld,
    detached: Option<&Unit>,
    detached_building: Option<&Building>,
) -> bool {
    if unit.entity_kind == UnitEntityKind::Block {
        let Some(proxy) = units
            .block_units
            .values()
            .find(|proxy| proxy.unit.reference == unit.reference)
        else {
            return false;
        };
        proxy.tile.as_ref().is_some_and(|reference| {
            let building = world.resolve_building_ref_with_detached(
                units,
                reference,
                detached_building.as_slice(),
                detached.as_slice(),
                &[],
            );
            world.building_is_valid(building)
        })
    } else {
        unit.is_valid()
    }
}
