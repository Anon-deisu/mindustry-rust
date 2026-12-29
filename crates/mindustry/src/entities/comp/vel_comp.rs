// Source: core/src/mindustry/entities/comp/VelComp.java
// Source: core/src/mindustry/entities/comp/ElevationMoveComp.java
// Source: core/src/mindustry/entities/comp/WaterMoveComp.java
use super::unit_comp::Unit;
use crate::{
    arc::math::{Mathf, Vec2},
    core::World,
    entities::entity_collisions::EntityCollisions,
    type_::{UnitEntityKind, UnitType},
};
fn has_solidity(unit: &Unit) -> bool {
    match unit.entity_kind {
        UnitEntityKind::Unit
        | UnitEntityKind::Payload
        | UnitEntityKind::TimedKill
        | UnitEntityKind::BuildingTetherPayload
        | UnitEntityKind::Block
        | UnitEntityKind::TargetDummy
        | UnitEntityKind::Segment => false,
        UnitEntityKind::Mech
        | UnitEntityKind::Tank
        | UnitEntityKind::ElevationMove
        | UnitEntityKind::WaterMove
        | UnitEntityKind::WaterCrawl => !unit.is_flying(),
        UnitEntityKind::Legs | UnitEntityKind::Crawl => true,
    }
}
pub fn solid_for(unit: &Unit, def: &UnitType, world: &World, x: i32, y: i32) -> bool {
    if !has_solidity(unit) {
        return false;
    }
    match unit.entity_kind {
        UnitEntityKind::WaterMove | UnitEntityKind::WaterCrawl => {
            EntityCollisions::water_solid(world, x, y)
        }
        UnitEntityKind::Legs if def.allow_leg_step => EntityCollisions::legs_solid(world, x, y),
        UnitEntityKind::Crawl => EntityCollisions::legs_solid(world, x, y),
        _ => EntityCollisions::solid(world, x, y),
    }
}
impl Unit {
    pub fn can_pass_on(&self, def: &UnitType, world: &World) -> bool {
        self.can_pass(self.tile_x(), self.tile_y(), def, world)
    }

    pub fn vel_add_net(&mut self, velocity: Vec2) {
        self.vel.add(velocity);
        if self.is_remote() {
            self.trns_vec(velocity);
        }
    }
    pub fn move_by(&mut self, def: &UnitType, world: &World, dx: f32, dy: f32) {
        if !has_solidity(self) {
            self.trns(dx, dy);
        } else {
            let mut position = Vec2::new(self.x, self.y);
            world
                .collisions
                .move_with_state(&mut position, self.hit_size, dx, dy, |x, y| {
                    solid_for(self, def, world, x, y)
                });
            self.set_position_vec(position);
        }
    }
    pub fn update_velocity(&mut self, def: &UnitType, world: &World, delta: f32) {
        let (px, py) = (self.x, self.y);
        self.move_by(def, world, self.vel.x * delta, self.vel.y * delta);
        if Mathf::equal(px, self.x) {
            self.vel.x = 0.0;
        }
        if Mathf::equal(py, self.y) {
            self.vel.y = 0.0;
        }
        self.vel.scl(Mathf::max_zero(1.0 - self.drag * delta));
    }
}
