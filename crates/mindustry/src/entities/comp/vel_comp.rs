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
pub fn solid_for(unit: &Unit, def: &UnitType, world: &World, x: i32, y: i32) -> bool {
    if unit.is_flying() || unit.parent_segment.is_some() {
        return false;
    }
    match unit.entity_kind {
        UnitEntityKind::Unit
        | UnitEntityKind::Payload
        | UnitEntityKind::TimedKill
        | UnitEntityKind::BuildingTetherPayload
        | UnitEntityKind::Block
        | UnitEntityKind::TargetDummy => false,
        UnitEntityKind::WaterMove | UnitEntityKind::WaterCrawl => world
            .tile(x, y)
            .is_none_or(|tile| world.solid(x, y) || !world.floors[&tile.floor].is_liquid),
        UnitEntityKind::Legs | UnitEntityKind::Crawl | UnitEntityKind::Segment
            if def.allow_leg_step =>
        {
            world
                .tile(x, y)
                .is_none_or(|tile| tile.leg_solid(world.block(tile.block), world.block(tile.floor)))
        }
        _ => world.solid(x, y),
    }
}
impl Unit {
    pub fn move_by(&mut self, def: &UnitType, world: &World, dx: f32, dy: f32) {
        let mut position = Vec2::new(self.x, self.y);
        if self.is_flying()
            || self.parent_segment.is_some()
            || matches!(
                self.entity_kind,
                UnitEntityKind::Unit
                    | UnitEntityKind::Payload
                    | UnitEntityKind::TimedKill
                    | UnitEntityKind::BuildingTetherPayload
                    | UnitEntityKind::Block
                    | UnitEntityKind::TargetDummy
            )
        {
            position.x += dx;
            position.y += dy;
        } else {
            EntityCollisions::move_entity(&mut position, self.hit_size, dx, dy, |x, y| {
                solid_for(self, def, world, x, y)
            });
        }
        self.x = position.x;
        self.y = position.y;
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
        self.vel.scl((1.0 - self.drag * delta).max(0.0));
    }
}
