// Source: core/src/mindustry/world/blocks/distribution/DuctJunction.java
use super::ItemWorld;
use super::ItemWorldView;
use crate::world::ItemContext;
use crate::{
    ContentId, TilePosition,
    arc::graphics::Color,
    world::{Block, meta::BlockGroup},
};
use std::io::{self, Read, Write};
#[derive(Clone, Debug)]
pub struct DuctJunction {
    pub speed: f32,
    pub transparent_color: Color,
}
impl Default for DuctJunction {
    fn default() -> Self {
        Self {
            speed: 5.0,
            transparent_color: Color::new(0.4, 0.4, 0.4, 0.1),
        }
    }
}
impl DuctJunction {
    pub fn apply(&self, block: &mut Block) {
        block.update = true;
        block.solid = false;
        block.under_bullets = true;
        block.group = BlockGroup::Transportation;
        block.unloadable = false;
        block.floating = true;
        block.no_update_disabled = true;
        block.has_items = true;
        block.priority = -1.0;
        block.env_enabled = 7;
    }
    pub fn init(&self, block: &mut Block) {
        block.item_capacity = 4;
    }
}
#[derive(Clone, Debug, Default)]
pub struct DuctJunctionBuild {
    pub item_data: [Option<crate::ctype::ContentRef>; 4],
    pub times: [f32; 4],
}
impl DuctJunctionBuild {
    /// Java object-array references include slots beyond the active sequence length.
    pub fn visit_resource_refs(&self, visit: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        for reference in self.item_data.iter().flatten() { visit(reference); }
    }

    pub fn update(
        &mut self,
        config: &DuctJunction,
        world: &mut impl ItemWorld,
        position: TilePosition,
        delta: f32,
        item_context: ItemContext<'_>,
    ) {
        let increment = world.building(position).edelta(delta) / config.speed * 2.0;
        for direction in 0..4 {
            if let Some(item) = self.item_data[direction].clone() {
                let item = &item;
                self.times[direction] += increment;
                if self.times[direction] >= 1.0 - 1.0 / config.speed {
                    if let Some(next) = world.nearby(position, direction as i32) {
                        if world.building(next).team == world.building(position).team
                            && world.accept_item(next, position, item, item_context)
                        {
                            world.handle_item(next, position, item, item_context);
                            self.item_data[direction] = None;
                            world
                                .building_mut(position)
                                .items
                                .as_mut()
                                .unwrap()
                                .remove(item, 1);
                            self.times[direction] %= 1.0 - 1.0 / config.speed;
                        }
                    }
                }
            } else {
                self.times[direction] = 0.0;
            }
        }
    }
    pub fn handle_item<K: Copy + Eq>(
        &mut self,
        world: &mut impl ItemWorld<K>,
        position: K,
        source: K,
        item: &crate::ctype::ContentRef,
    ) {
        let relative = world.relative_direction(source, position);
        self.handle_item_building(world.building_mut(position), relative, item);
    }
    pub fn handle_item_building(
        &mut self,
        building: &mut crate::world::Building,
        relative: i32,
        item: &crate::ctype::ContentRef,
    ) {
        if relative == -1 {
            return;
        }
        self.item_data[relative as usize] = Some(item.clone());
        self.times[relative as usize] = -1.0;
        building.items.as_mut().unwrap().add(item, 1);
    }
    pub fn accept_item<K: Copy + Eq>(
        &self,
        world: &impl ItemWorldView<K>,
        position: K,
        source: K,
    ) -> bool {
        let relative = world.relative_direction(source, position);
        if relative == -1 || self.item_data[relative as usize].is_some() {
            return false;
        }
        world
            .nearby(position, relative)
            .is_some_and(|next| world.building(next).team == world.building(position).team)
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
        mut amount: i32,
    ) -> i32 {
        let mut removed = 0;
        for slot in &mut self.item_data {
            if amount <= 0 {
                break;
            }
            if slot.as_ref() == Some(item) {
                amount -= 1;
                removed += 1;
                *slot = None;
                building.items.as_mut().unwrap().remove(item, 1);
            }
        }
        removed
    }
    pub fn item_offset(&self, config: &DuctJunction, direction: usize, tile_size: f32) -> [f32; 2] {
        let progress =
            (((self.times[direction] + 1.0) / (2.0 - 1.0 / config.speed)).clamp(0.0, 1.0) - 0.5)
                * 2.0;
        let [x, y] = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]][direction];
        [
            x * tile_size / 2.0 * progress,
            y * tile_size / 2.0 * progress,
        ]
    }
    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        for i in 0..4 {
            output.write_all(&self.times[i].to_be_bytes())?;
            output.write_all(&self.item_data[i].as_ref().map_or(-1, crate::ctype::ContentRef::id).to_be_bytes())?;
        }
        Ok(())
    }
    pub fn read(&mut self, input: &mut impl Read, map_item: &mut dyn FnMut(ContentId) -> Option<crate::ctype::ContentRef>) -> io::Result<()> {
        for i in 0..4 {
            let mut time = [0; 4];
            input.read_exact(&mut time)?;
            self.times[i] = f32::from_be_bytes(time);
            let mut item = [0; 2];
            input.read_exact(&mut item)?;
            let item = i16::from_be_bytes(item);
            self.item_data[i] = if item == -1 { None } else { map_item(item) };
        }
        Ok(())
    }
}
