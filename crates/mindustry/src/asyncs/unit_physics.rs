// Source: core/src/mindustry/async/PhysicsProcess.java
// Source: core/src/mindustry/core/World.java
// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/comp/EntityComp.java
use super::{PhysicsContext, PhysicsEntitySnapshot, PhysicsProcess};

/// Vars.unitCollisionRadiusScale, shared by physics and its debug overlay.
pub const UNIT_COLLISION_RADIUS_SCALE: f32 = 0.6;
use crate::{
    arc::math::Rect,
    core::World,
    entities::{
        Unit, UnitWorld,
        entity_pool::EntityHandle,
        units::unit_controller::UnitControllerKind,
        unit_ref::{UnitRef, find_in_unit, find_in_unit_mut},
    },
};

/// Borrows the canonical world and entity owner for one synchronous physics phase.
pub struct UnitPhysicsContext<'a> {
    pub units: &'a mut UnitWorld,
    pub world: &'a mut World,
    pub detached: Option<&'a mut Unit>,
    /// Vars.player identity, borrowed only during the synchronous physics phase.
    pub local_player: Option<&'a EntityHandle>,
    pub network_client: bool,
}

impl UnitPhysicsContext<'_> {
    /// Registers untracked units from the original group's retained references.
    /// The real Unit.add path registers physics immediately; this helper does not
    /// replace that lifecycle call or infer identity from a mutable network ID.
    pub fn register_added_units(&mut self, physics: &mut PhysicsProcess) {
        let added: Vec<_> = self
            .units
            .unit_group
            .copy()
            .into_iter()
            .filter(|reference| {
                let unit = self.units.resolve_ref(
                    self.world,
                    reference,
                    self.detached.as_deref(),
                );
                unit.added
                    && !unit.physics.has_physics_ref
                    && self.units.resolve_unit_type(unit.type_ref()).physics
            })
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
        let definition = self.units.resolve_unit_type(unit.type_ref());
        PhysicsEntitySnapshot {
            x: unit.x,
            y: unit.y,
            mass: unit.mass(),
            hit_size: unit.hit_size,
            collision_layer: unit.collision_layer(definition),
            physics: definition.physics,
            has_physics_ref: unit.physics.has_physics_ref,
            is_added: unit.added,
            // EntityComp.isLocal checks the current controller, not the cached
            // flag from UnitWorld.update (which runs after physics.begin).
            is_local: matches!(&unit.controller, UnitControllerKind::Player(player)
                if self.local_player.is_some_and(|local| player.ptr_eq(local))),
        }
    }
    fn set_has_physics_ref(&mut self, reference: &UnitRef, value: bool) {
        self.units
            .resolve_ref_mut(self.world, reference, self.detached.as_deref_mut())
            .physics
            .has_physics_ref = value;
    }
    fn move_entity(&mut self, reference: &UnitRef, x: f32, y: f32) {
        if self
            .detached
            .as_deref()
            .is_some_and(|unit| find_in_unit(unit, reference).is_some())
        {
            let unit = find_in_unit_mut(self.detached.as_deref_mut().unwrap(), reference).unwrap();
            let definition = self.units.resolve_unit_type(unit.type_ref());
            unit.move_by(definition, self.world, x, y);
        } else {
            self.units
                .with_unit_ref_mut_access(self.world, reference, |unit, world, units| {
                    let definition = units.resolve_unit_type(unit.type_ref());
                    unit.move_by(definition, world, x, y);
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
