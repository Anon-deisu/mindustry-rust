// Source: core/src/mindustry/world/blocks/distribution/Junction.java
use super::ItemWorldView;
use crate::world::ItemContext;

use super::ItemWorld;
use crate::world::directional_item_buffer::DirectionalItemBuffer;
use crate::{ContentId, TilePosition};
use std::io::{self, Read, Write};

#[derive(Clone, Copy, Debug)]
pub struct Junction {
    pub speed: f32,
    pub capacity: usize,
    pub displayed_speed: f32,
}
impl Default for Junction {
    fn default() -> Self {
        Self {
            speed: 26.0,
            capacity: 6,
            displayed_speed: 13.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct JunctionBuild {
    pub buffer: DirectionalItemBuffer,
}

impl JunctionBuild {
    pub const VERSION: u8 = 1;
    pub fn new(block: &Junction) -> Self {
        Self {
            buffer: DirectionalItemBuffer::new(block.capacity),
        }
    }
    pub fn accept_stack(&self) -> i32 {
        0
    }

    pub fn accept_item<K: Copy + Eq>(
        &self,
        world: &impl ItemWorldView<K>,
        position: K,
        source: K,
    ) -> bool {
        let relative = world.relative_direction(source, position);
        if relative == -1 || !self.buffer.accepts(relative as usize) {
            return false;
        }
        world
            .nearby(position, relative)
            .is_some_and(|next| world.building(next).team == world.building(position).team)
    }

    pub fn handle_item<K: Copy + Eq>(
        &mut self,
        world: &impl ItemWorldView<K>,
        position: K,
        source: K,
        item: ContentId,
        time: f32,
    ) {
        let relative = world.relative_direction(source, position);
        self.handle_item_direction(relative, item, time);
    }

    pub fn handle_item_direction(&mut self, relative: i32, item: ContentId, time: f32) {
        self.buffer.accept(relative as usize, item, time);
    }

    pub fn update(
        &mut self,
        block: &Junction,
        world: &mut impl ItemWorld,
        position: TilePosition,
        time: f32,
        item_context: ItemContext<'_>,
    ) {
        let time_scale = world.building(position).time_scale;
        for direction in 0..4 {
            if self.buffer.indexes[direction] > 0 {
                if self.buffer.indexes[direction] > block.capacity as i32 {
                    self.buffer.indexes[direction] = block.capacity as i32;
                }
                if let Some(item) = self.buffer.poll(
                    direction,
                    block.speed / time_scale,
                    time,
                    world.item_count(),
                ) {
                    if let Some(destination) = world.nearby(position, direction as i32) {
                        if world.accept_item(destination, position, item, item_context)
                            && world.building(destination).team == world.building(position).team
                        {
                            world.handle_item(destination, position, item, item_context);
                            self.buffer.remove(direction);
                        }
                    }
                }
            }
        }
    }

    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        self.buffer.write(output)
    }
    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        self.buffer.read(input, revision == 0)
    }
}
