// Source: core/src/mindustry/async/PhysicsProcess.java
// Source: core/src/mindustry/core/World.java
// Source: core/src/mindustry/entities/comp/UnitComp.java
use super::{PhysicsContext, PhysicsEntitySnapshot, PhysicsProcess};
use crate::{EntityId, arc::math::Rect, core::World, entities::UnitWorld};

/// Borrows the canonical world and entity owner for one synchronous physics phase.
pub struct UnitPhysicsContext<'a> {
    pub units: &'a mut UnitWorld,
    pub world: &'a World,
    pub network_client: bool,
}

impl UnitPhysicsContext<'_> {
    /// Replaces generated Unit.add hooks without creating a second unit collection.
    pub fn register_added_units(&mut self, physics: &mut PhysicsProcess) {
        let added: Vec<_> = self
            .units
            .units
            .values()
            .filter(|unit| {
                unit.added
                    && !unit.physics.has_physics_ref
                    && self.units.unit_type(unit.type_id).physics
            })
            .map(|unit| unit.id)
            .collect();
        for id in added {
            physics.add(id, self);
        }
    }
}

impl PhysicsContext for UnitPhysicsContext<'_> {
    fn entity(&self, id: EntityId) -> Option<PhysicsEntitySnapshot> {
        let unit = self.units.units.get(&id)?;
        let definition = self.units.unit_type(unit.type_id);
        Some(PhysicsEntitySnapshot {
            x: unit.x,
            y: unit.y,
            mass: unit.mass(),
            hit_size: unit.hit_size,
            collision_layer: unit.collision_layer(definition),
            physics: definition.physics,
            has_physics_ref: unit.physics.has_physics_ref,
            is_added: unit.added,
            is_local: unit.local,
        })
    }
    fn set_has_physics_ref(&mut self, id: EntityId, value: bool) {
        self.units
            .units
            .get_mut(&id)
            .unwrap()
            .physics
            .has_physics_ref = value;
    }
    fn move_entity(&mut self, id: EntityId, x: f32, y: f32) {
        // Removed Rust entities no longer have a heap object retained by PhysicRef.
        // Their body is removed in the same begin phase, without touching live units.
        if let Some(unit) = self.units.units.get_mut(&id) {
            let definition = &self.units.unit_types[&unit.type_id];
            unit.move_by(definition, self.world, x, y);
        }
    }
    fn is_client(&self) -> bool {
        self.network_client
    }
    fn collision_radius_scale(&self) -> f32 {
        0.6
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
