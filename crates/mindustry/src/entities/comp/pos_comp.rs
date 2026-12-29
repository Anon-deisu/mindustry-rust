// Source: core/src/mindustry/entities/comp/PosComp.java
// Source: core/src/mindustry/entities/comp/{WaterMoveComp,WaterCrawlComp}.java
use super::{
    Bullet, Decal, Fire, Player, Puddle, WeatherState, WorldLabel,
    launch_core_comp::LaunchCoreComp, unit_comp::Unit,
};
use crate::{
    arc::math::Vec2,
    content::Blocks,
    core::World,
    ctype::ContentRef,
    entities::{effect::EffectState, entity_collisions::EntityCollisions},
    type_::{UnitEntityKind, UnitType},
    world::{Building, Tile, blocks::campaign::LaunchPayload},
};

/// Generated PosComp methods operate directly on each entity body's fields.
/// Buildings supply their own tile coordinates; effects keep x/y in a Vec2.
pub trait PosComp {
    fn position(&self) -> Vec2;
    fn set_position(&mut self, x: f32, y: f32);

    fn set_position_vec(&mut self, pos: Vec2) {
        self.set_position(pos.x, pos.y);
    }
    fn trns(&mut self, dx: f32, dy: f32) {
        let pos = self.position();
        self.set_position(pos.x + dx, pos.y + dy);
    }
    fn trns_vec(&mut self, vector: Vec2) {
        self.trns(vector.x, vector.y);
    }
    fn tile_x(&self) -> i32 {
        World::to_tile(self.position().x)
    }
    fn tile_y(&self) -> i32 {
        World::to_tile(self.position().y)
    }
    fn tile_on<'a>(&self, world: &'a World) -> Option<&'a Tile> {
        let pos = self.position();
        world.tile_world(pos.x, pos.y)
    }
    /// PosComp.floorOn differs from World.floorWorld on a non-air top block.
    fn floor_on(&self, world: &World) -> ContentRef {
        let air = world.block_ref(Blocks::AIR);
        match self.tile_on(world) {
            Some(tile) if tile.block == air => tile.floor.clone(),
            _ => air,
        }
    }
    fn block_on(&self, world: &World) -> ContentRef {
        self.tile_on(world)
            .map_or_else(|| world.block_ref(Blocks::AIR), |tile| tile.block.clone())
    }
    fn build_on<'a>(&self, world: &'a World) -> Option<&'a Building> {
        let pos = self.position();
        world.build_world(pos.x, pos.y)
    }
    fn on_solid(&self, world: &World) -> bool {
        let pos = self.position();
        world.solid(World::to_tile(pos.x), World::to_tile(pos.y))
    }
}

macro_rules! impl_pos {
    ($body:ty $(, $overrides:item)*) => {
        impl PosComp for $body {
            fn position(&self) -> Vec2 {
                Vec2::new(self.x, self.y)
            }
            fn set_position(&mut self, x: f32, y: f32) {
                self.x = x;
                self.y = y;
            }
            $($overrides)*
        }
    }
}

impl_pos!(Player);
impl_pos!(Bullet);
impl_pos!(Fire);
impl_pos!(Puddle);
impl_pos!(WeatherState);
impl_pos!(WorldLabel);
impl_pos!(Decal);
impl_pos!(LaunchCoreComp);
impl_pos!(LaunchPayload);
impl_pos!(Building,
    fn tile_x(&self) -> i32 { Building::tile_x(self) },
    fn tile_y(&self) -> i32 { Building::tile_y(self) }
);
impl PosComp for EffectState {
    fn position(&self) -> Vec2 {
        self.position
    }
    fn set_position(&mut self, x: f32, y: f32) {
        self.position.set(x, y);
    }
}

impl_pos!(Unit,
    fn on_solid(&self, world: &World) -> bool {
        if matches!(self.entity_kind, UnitEntityKind::WaterMove | UnitEntityKind::WaterCrawl) {
            EntityCollisions::water_solid(world, self.tile_x(), self.tile_y())
        } else {
            world.solid(self.tile_x(), self.tile_y())
        }
    }
);

impl Unit {
    pub fn set_position(&mut self, x: f32, y: f32) {
        PosComp::set_position(self, x, y);
    }
    pub fn set_position_vec(&mut self, position: Vec2) {
        PosComp::set_position_vec(self, position);
    }
    pub fn trns(&mut self, dx: f32, dy: f32) {
        PosComp::trns(self, dx, dy);
    }
    pub fn trns_vec(&mut self, vector: Vec2) {
        PosComp::trns_vec(self, vector);
    }
    pub fn tile_x(&self) -> i32 {
        PosComp::tile_x(self)
    }
    pub fn tile_y(&self) -> i32 {
        PosComp::tile_y(self)
    }
    pub fn tile_on<'a>(&self, world: &'a World) -> Option<&'a Tile> {
        PosComp::tile_on(self, world)
    }
    pub fn floor_on(&self, world: &World) -> ContentRef {
        PosComp::floor_on(self, world)
    }
    pub fn block_on(&self, world: &World) -> ContentRef {
        PosComp::block_on(self, world)
    }
    pub fn build_on<'a>(&self, world: &'a World) -> Option<&'a Building> {
        PosComp::build_on(self, world)
    }
    pub fn on_solid(&self, _def: &UnitType, world: &World) -> bool {
        PosComp::on_solid(self, world)
    }
}
