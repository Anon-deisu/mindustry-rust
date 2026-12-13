// Source: core/src/mindustry/entities/comp/VelComp.java
// Source: core/src/mindustry/entities/comp/ElevationMoveComp.java
// Source: core/src/mindustry/entities/comp/WaterMoveComp.java
use super::unit_comp::Unit;
use crate::{
    arc::math::{Mathf, Vec2},
    core::World,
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
pub(super) fn water_solid(world: &World, x: i32, y: i32) -> bool {
    world
        .tile(x, y)
        .is_none_or(|tile| world.solid(x, y) || !world.floor(&tile.floor).unwrap().is_liquid)
}

pub fn solid_for(unit: &Unit, def: &UnitType, world: &World, x: i32, y: i32) -> bool {
    if !has_solidity(unit) {
        return false;
    }
    match unit.entity_kind {
        UnitEntityKind::WaterMove | UnitEntityKind::WaterCrawl => water_solid(world, x, y),
        UnitEntityKind::Legs if def.allow_leg_step => world
            .tile(x, y)
            .is_none_or(|tile| {
                tile.leg_solid(world.resolve_block(&tile.block), world.resolve_block(&tile.floor))
            }),
        UnitEntityKind::Crawl => world
            .tile(x, y)
            .is_none_or(|tile| {
                tile.leg_solid(world.resolve_block(&tile.block), world.resolve_block(&tile.floor))
            }),
        _ => world.solid(x, y),
    }
}
impl Unit {
    pub fn move_by(&mut self, def: &UnitType, world: &World, dx: f32, dy: f32) {
        let mut position = Vec2::new(self.x, self.y);
        if !has_solidity(self) {
            position.x += dx;
            position.y += dy;
        } else {
            world
                .collisions
                .move_with_state(&mut position, self.hit_size, dx, dy, |x, y| {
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
