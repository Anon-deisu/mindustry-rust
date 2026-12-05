// Source: core/src/mindustry/async/PhysicsProcess.java
// Source: core/src/mindustry/core/World.java
// Source: core/src/mindustry/entities/comp/UnitComp.java
use super::{PhysicsContext, PhysicsEntitySnapshot, PhysicsProcess};

/// Vars.unitCollisionRadiusScale, shared by physics and its debug overlay.
pub const UNIT_COLLISION_RADIUS_SCALE: f32 = 0.6;
use crate::{
    arc::math::Rect,
    core::World,
    entities::{
        Unit, UnitWorld,
        unit_ref::{UnitRef, find_in_unit, find_in_unit_mut},
    },
};

/// Borrows the canonical world and entity owner for one synchronous physics phase.
pub struct UnitPhysicsContext<'a> {
    pub units: &'a mut UnitWorld,
    pub world: &'a mut World,
    pub detached: Option<&'a mut Unit>,
    pub network_client: bool,
}

impl UnitPhysicsContext<'_> {
    /// Registers untracked live units in the real group's order at frame begin.
    /// The immediate Unit.add hook remains to be wired through the unit lifecycle.
    pub fn register_added_units(&mut self, physics: &mut PhysicsProcess) {
        let added: Vec<_> = self
            .units
            .unit_group
            .copy()
            .into_iter()
            .map(|id| {
                self.detached
                    .as_deref()
                    .filter(|unit| unit.id == id)
                    .or_else(|| self.units.unit(id))
                    .unwrap()
            })
            .filter(|unit| {
                unit.added
                    && !unit.physics.has_physics_ref
                    && self.units.unit_type(unit.type_id).physics
            })
            .map(Unit::unit_ref)
            .collect();
        for reference in added {
            physics.add(reference, self);
        }
    }
}

impl PhysicsContext for UnitPhysicsContext<'_> {
    fn entity(&self, reference: &UnitRef) -> PhysicsEntitySnapshot {
        let unit = self
            .units
            .resolve_ref(self.world, reference, self.detached.as_deref());
        let definition = self.units.unit_type(unit.type_id);
        PhysicsEntitySnapshot {
            x: unit.x,
            y: unit.y,
            mass: unit.mass(),
            hit_size: unit.hit_size,
            collision_layer: unit.collision_layer(definition),
            physics: definition.physics,
            has_physics_ref: unit.physics.has_physics_ref,
            is_added: unit.added,
            is_local: unit.local,
        }
    }
    fn set_has_physics_ref(&mut self, reference: &UnitRef, value: bool) {
        self.units
            .resolve_ref_mut(self.world, reference, self.detached.as_deref_mut())
            .physics
            .has_physics_ref = value;
    }
    fn move_entity(&mut self, reference: &UnitRef, x: f32, y: f32) {
        let definition = self.units.unit_type_ref(
            self.units
                .resolve_ref(self.world, reference, self.detached.as_deref())
                .type_id,
        );
        if self
            .detached
            .as_deref()
            .is_some_and(|unit| find_in_unit(unit, reference).is_some())
        {
            find_in_unit_mut(self.detached.as_deref_mut().unwrap(), reference)
                .unwrap()
                .move_by(&definition, self.world, x, y);
        } else {
            self.units
                .with_unit_ref_mut(self.world, reference, |unit, world| {
                    unit.move_by(&definition, world, x, y);
                });
        }
    }
    fn is_client(&self) -> bool {
        self.network_client
    }
    fn collision_radius_scale(&self) -> f32 {
        UNIT_COLLISION_RADIUS_SCALE
    }
    fn quad_bounds(&self) -> Rect {
        const FINAL_WORLD_BOUNDS: f32 = 250.0;
        Rect::new(
            -FINAL_WORLD_BOUNDS,
            -FINAL_WORLD_BOUNDS,
            self.world.unit_width() + FINAL_WORLD_BOUNDS * 2.0,
            self.world.unit_height() + FINAL_WORLD_BOUNDS * 2.0,
        )
    }
}
