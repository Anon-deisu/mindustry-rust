// Source: core/src/mindustry/entities/comp/PosComp.java
// Source: core/src/mindustry/entities/comp/{WaterMoveComp,WaterCrawlComp}.java
use super::unit_comp::Unit;
use crate::{
    arc::math::Vec2,
    content::Blocks,
    core::World,
    ctype::ContentRef,
    entities::entity_collisions::EntityCollisions,
    type_::{UnitEntityKind, UnitType},
    world::{Building, Tile},
};

impl Unit {
    pub fn set_position(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
    }

    pub fn set_position_vec(&mut self, position: Vec2) {
        self.set_position(position.x, position.y);
    }

    pub fn trns(&mut self, dx: f32, dy: f32) {
        self.set_position(self.x + dx, self.y + dy);
    }

    pub fn trns_vec(&mut self, vector: Vec2) {
        self.trns(vector.x, vector.y);
    }

    pub fn tile_x(&self) -> i32 {
        World::to_tile(self.x)
    }

    pub fn tile_y(&self) -> i32 {
        World::to_tile(self.y)
    }

    pub fn tile_on<'a>(&self, world: &'a World) -> Option<&'a Tile> {
        world.tile_world(self.x, self.y)
    }

    /// PosComp.floorOn differs from World.floorWorld on a non-air top block.
    pub fn floor_on(&self, world: &World) -> ContentRef {
        let air = world.block_ref(Blocks::AIR);
        match self.tile_on(world) {
            Some(tile) if tile.block == air => tile.floor.clone(),
            _ => air,
        }
    }

    pub fn block_on(&self, world: &World) -> ContentRef {
        self.tile_on(world)
            .map_or_else(|| world.block_ref(Blocks::AIR), |tile| tile.block.clone())
    }

    pub fn build_on<'a>(&self, world: &'a World) -> Option<&'a Building> {
        world.build_world(self.x, self.y)
    }

    pub fn on_solid(&self, _def: &UnitType, world: &World) -> bool {
        if matches!(self.entity_kind, UnitEntityKind::WaterMove | UnitEntityKind::WaterCrawl) {
            EntityCollisions::water_solid(world, self.tile_x(), self.tile_y())
        } else {
            world.solid(self.tile_x(), self.tile_y())
        }
    }
}
