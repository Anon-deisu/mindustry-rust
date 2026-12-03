// Source: core/src/mindustry/world/blocks/distribution/Duct.java
use super::ItemWorld;
use super::ItemWorldView;
use crate::world::ItemContext;
use crate::{
    ContentId, TilePosition,
    graphics::building_cache_layer::BuildingCacheLayer,
    world::{Block, meta::BlockGroup},
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct Duct {
    pub speed: f32,
    pub armored: bool,
    pub bridge_replacement: Option<ContentId>,
    pub junction_replacement: Option<ContentId>,
}
impl Default for Duct {
    fn default() -> Self {
        Self {
            speed: 5.0,
            armored: false,
            bridge_replacement: None,
            junction_replacement: None,
        }
    }
}
impl Duct {
    pub fn apply(&self, block: &mut Block) {
        block.group = BlockGroup::Transportation;
        block.update = true;
        block.solid = false;
        block.has_items = true;
        block.conveyor_placement = true;
        block.unloadable = false;
        block.item_capacity = 1;
        block.no_update_disabled = true;
        block.under_bullets = true;
        block.rotate = true;
        block.no_side_blend = true;
        block.is_duct = true;
        block.priority = -1.0;
        block.env_enabled = 7;
        block.draw_cached = true;
        block.building_cache_layer = BuildingCacheLayer::Under;
    }
}
#[derive(Clone, Debug, Default)]
pub struct DuctBuild {
    pub progress: f32,
    pub current: Option<ContentId>,
    pub received_direction: i32,
    pub blend_bits: i32,
    pub x_scale: i32,
    pub y_scale: i32,
    pub blending: i32,
    pub next: Option<TilePosition>,
    pub previous: Option<TilePosition>,
    pub capped: bool,
    pub back_capped: bool,
}
impl DuctBuild {
    pub const VERSION: u8 = 1;
    pub fn update(
        &mut self,
        config: &Duct,
        world: &mut impl ItemWorld,
        position: TilePosition,
        delta: f32,
        item_context: ItemContext<'_>,
    ) {
        self.progress += world.building(position).edelta(delta) / config.speed * 2.0;
        if let (Some(item), Some(next)) = (self.current, self.next) {
            if self.progress >= 1.0 - 1.0 / config.speed
                && world.building(next).team == world.building(position).team
                && world.accept_item(next, position, item, item_context)
            {
                world.handle_item(next, position, item, item_context);
                world
                    .building_mut(position)
                    .items
                    .as_mut()
                    .unwrap()
                    .remove(item, 1);
                self.current = None;
                self.progress %= 1.0 - 1.0 / config.speed;
            }
        } else {
            self.progress = 0.0;
        }
        if self.current.is_none() && world.building(position).items.as_ref().unwrap().total() > 0 {
            self.current = world.building(position).items.as_ref().unwrap().first();
        }
    }
    pub fn accept_item<K: Copy + Eq>(
        &self,
        config: &Duct,
        world: &impl ItemWorldView<K>,
        position: K,
        source: K,
    ) -> bool {
        let build = world.building(position);
        let from = world.building(source);
        let block = world.block(from.block);
        let facing = world.facing_direction(source, position);
        self.current.is_none()
            && build.items.as_ref().unwrap().total() == 0
            && if config.armored {
                (block.rotate
                    && world.nearby(source, from.rotation) == Some(position)
                    && block.has_items
                    && block.is_duct)
                    || facing == build.rotation
            } else {
                !(block.rotate && self.next.is_some_and(|tile| world.same_at(source, tile)))
                    && facing != -1
                    && (facing - build.rotation).abs() != 2
            }
    }
    pub fn handle_item<K: Copy + Eq>(
        &mut self,
        world: &mut impl ItemWorld<K>,
        position: K,
        source: K,
        item: ContentId,
    ) {
        let facing = world.facing_direction(source, position);
        self.handle_item_building(world.building_mut(position), facing, item);
    }
    pub fn handle_item_building(
        &mut self,
        building: &mut crate::world::Building,
        facing: i32,
        item: ContentId,
    ) {
        self.current = Some(item);
        self.progress = -1.0;
        self.received_direction = (facing + 2) % 4;
        let build = building;
        build.items.as_mut().unwrap().add(item, 1);
        build.no_sleep();
    }
    pub fn handle_stack(
        &mut self,
        world: &mut impl ItemWorld,
        position: TilePosition,
        item: ContentId,
        amount: i32,
    ) {
        world.building_mut(position).handle_stack(item, amount);
        self.current = Some(item);
    }
    pub fn remove_stack(
        &mut self,
        world: &mut impl ItemWorld,
        position: TilePosition,
        item: ContentId,
        amount: i32,
    ) -> i32 {
        self.remove_stack_from_building(world.building_mut(position), item, amount)
    }
    pub fn remove_stack_from_building(
        &mut self,
        building: &mut crate::world::Building,
        item: ContentId,
        amount: i32,
    ) -> i32 {
        let removed = building.remove_stack(item, amount);
        if self.current == Some(item) {
            self.current = None;
        }
        removed
    }
    pub fn on_proximity_update(
        &mut self,
        world: &impl super::TransportWorldView,
        position: TilePosition,
        bits: [i32; 5],
    ) {
        self.blend_bits = bits[0];
        self.x_scale = bits[1];
        self.y_scale = bits[2];
        self.blending = bits[4];
        let b = world.building(position);
        self.next = world.nearby(position, b.rotation);
        self.previous = world.nearby(position, (b.rotation + 2) % 4);
        let connected = |id| {
            world.building(id).team == b.team && world.block(world.building(id).block).has_items
        };
        self.capped = !self.next.is_some_and(connected);
        self.back_capped = self.blend_bits == 0 && !self.previous.is_some_and(connected);
    }
    pub fn item_offset(&self, config: &Duct, rotation: i32, tile_size: f32) -> [f32; 2] {
        let direction = |r: i32| match r.rem_euclid(4) {
            0 => [1.0, 0.0],
            1 => [0.0, 1.0],
            2 => [-1.0, 0.0],
            _ => [0.0, -1.0],
        };
        let from = direction(self.received_direction);
        let to = direction(rotation);
        let fraction = ((self.progress + 1.0) / (2.0 - 1.0 / config.speed)).clamp(0.0, 1.0);
        [
            (from[0] + (to[0] - from[0]) * fraction) * tile_size / 2.0,
            (from[1] + (to[1] - from[1]) * fraction) * tile_size / 2.0,
        ]
    }
    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(&[self.received_direction as u8])
    }
    pub fn read(
        &mut self,
        input: &mut impl Read,
        revision: u8,
        current: Option<ContentId>,
    ) -> io::Result<()> {
        if revision >= 1 {
            let mut b = [0];
            input.read_exact(&mut b)?;
            self.received_direction = b[0] as i8 as i32;
        }
        self.current = current;
        Ok(())
    }
}
