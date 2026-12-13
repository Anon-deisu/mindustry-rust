// Source: core/src/mindustry/world/blocks/distribution/Duct.java
use super::ItemWorld;
use super::ItemWorldView;
use crate::{
    TilePosition,
    graphics::building_cache_layer::BuildingCacheLayer,
    world::{Block, meta::BlockGroup},
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct Duct {
    pub speed: f32,
    pub armored: bool,
    pub bridge_replacement: Option<crate::ctype::ContentRef>,
    pub junction_replacement: Option<crate::ctype::ContentRef>,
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
    pub current: Option<crate::ctype::ContentRef>,
    pub received_direction: i32,
    pub blend_bits: i32,
    pub x_scale: i32,
    pub y_scale: i32,
    pub blending: i32,
    pub next: Option<crate::world::BuildingRef>,
    pub previous: Option<crate::world::BuildingRef>,
    pub capped: bool,
    pub back_capped: bool,
}
impl DuctBuild {
    pub fn visit_resource_refs(&self, visit: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        if let Some(reference) = &self.current { visit(reference); }
    }

    pub const VERSION: u8 = 1;
    pub fn accept_item<K: Copy + Eq>(
        &self,
        config: &Duct,
        world: &impl ItemWorldView<K>,
        position: K,
        source: K,
    ) -> bool {
        let build = world.building(position);
        let from = world.building(source);
        let block = world.block(&from.block);
        let facing = world.facing_direction(source, position);
        self.current.is_none()
            && build.items.as_ref().unwrap().total() == 0
            && if config.armored {
                (block.rotate
                    && world.same_at(position, super::StackConveyor::end_tile(from, block, from.rotation))
                    && block.has_items
                    && block.is_duct)
                    || facing == build.rotation
            } else {
                !(block.rotate && self.next.as_ref().is_some_and(|next| world.building(source).reference == *next))
                    && facing != -1
                    && (facing - build.rotation).abs() != 2
            }
    }
    pub fn handle_item<K: Copy + Eq>(
        &mut self,
        world: &mut impl ItemWorld<K>,
        position: K,
        source: K,
        item: &crate::ctype::ContentRef,
    ) {
        let direction = super::relative_to_edge(world, position, source);
        self.handle_item_from_edge(world.building_mut(position), direction, item);
    }
    pub fn handle_item_building(
        &mut self,
        building: &mut crate::world::Building,
        facing: i32,
        item: &crate::ctype::ContentRef,
    ) {
        self.handle_item_from_edge(building, (facing + 2) % 4, item);
    }
    pub(super) fn handle_item_from_edge(
        &mut self,
        building: &mut crate::world::Building,
        direction: i32,
        item: &crate::ctype::ContentRef,
    ) {
        self.current = Some(item.clone());
        self.progress = -1.0;
        self.received_direction = direction;
        let build = building;
        build.items.as_mut().unwrap().add(item, 1);
        build.no_sleep();
    }
    pub fn handle_stack(
        &mut self,
        world: &mut impl ItemWorld,
        position: TilePosition,
        item: &crate::ctype::ContentRef,
        amount: i32,
    ) {
        world.building_mut(position).handle_stack(item, amount);
        self.current = Some(item.clone());
    }
    pub fn remove_stack(
        &mut self,
        world: &mut impl ItemWorld,
        position: TilePosition,
        item: &crate::ctype::ContentRef,
        amount: i32,
    ) -> i32 {
        self.remove_stack_from_building(world.building_mut(position), item, amount)
    }
    pub fn remove_stack_from_building(
        &mut self,
        building: &mut crate::world::Building,
        item: &crate::ctype::ContentRef,
        amount: i32,
    ) -> i32 {
        let removed = building.remove_stack(item, amount);
        if self.current.as_ref() == Some(item) {
            self.current = None;
        }
        removed
    }
    pub fn apply_proximity(
        &mut self,
        bits: [i32; 5],
        next: Option<crate::world::BuildingRef>,
        previous: Option<crate::world::BuildingRef>,
        front_connected: bool,
        back_connected: bool,
    ) {
        self.blend_bits = bits[0];
        self.x_scale = bits[1];
        self.y_scale = bits[2];
        self.blending = bits[4];
        self.next = next;
        self.previous = previous;
        self.capped = !front_connected;
        self.back_capped = self.blend_bits == 0 && !back_connected;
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
        current: Option<crate::ctype::ContentRef>,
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
