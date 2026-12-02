// Source: core/src/mindustry/world/blocks/distribution/BufferedItemBridge.java
use super::{
    ItemWorld,
    item_bridge::{ItemBridge, ItemBridgeBuild},
};
use crate::{
    TilePosition,
    core::World,
    world::{Block, item_buffer::ItemBuffer},
};
use std::io::{self, Read, Write};
#[derive(Clone, Debug)]
pub struct BufferedItemBridge {
    pub bridge: ItemBridge,
    pub speed: f32,
    pub buffer_capacity: usize,
    pub displayed_speed: f32,
}
impl Default for BufferedItemBridge {
    fn default() -> Self {
        Self {
            bridge: ItemBridge::default(),
            speed: 40.0,
            buffer_capacity: 50,
            displayed_speed: 11.0,
        }
    }
}
impl BufferedItemBridge {
    pub fn apply(&self, block: &mut Block) {
        self.bridge.apply(block);
        block.timers += 1;
        block.has_power = false;
        block.has_items = true;
        block.can_overdrive = true;
    }
}
#[derive(Clone, Debug)]
pub struct BufferedItemBridgeBuild {
    pub bridge: ItemBridgeBuild,
    pub buffer: ItemBuffer,
}
impl BufferedItemBridgeBuild {
    pub const TIMER_ACCEPT: usize = 1;
    pub fn new(config: &BufferedItemBridge) -> Self {
        Self {
            bridge: ItemBridgeBuild::default(),
            buffer: ItemBuffer::new(config.buffer_capacity),
        }
    }
    pub fn update(
        &mut self,
        config: &BufferedItemBridge,
        world: &mut World,
        position: TilePosition,
        delta: f32,
    ) {
        if let Some(other) = self
            .bridge
            .update_base(&config.bridge, world, position, delta)
        {
            if self.buffer.accepts()
                && world
                    .build_at(position)
                    .unwrap()
                    .items
                    .as_ref()
                    .unwrap()
                    .total()
                    > 0
            {
                let item = world
                    .build_at_mut(position)
                    .unwrap()
                    .items
                    .as_mut()
                    .unwrap()
                    .take()
                    .unwrap();
                self.buffer.accept(item, world.time);
            }
            let scale = world.build_at(position).unwrap().time_scale;
            let item = self.buffer.poll(config.speed / scale, world.time);
            let time = world.time;
            if world
                .build_at_mut(position)
                .unwrap()
                .timer(Self::TIMER_ACCEPT, 4.0 / scale, time)
            {
                if let Some(item) = item {
                    if item != -1 && ItemWorld::accept_item(world, other, position, item) {
                        self.bridge.moved = true;
                        ItemWorld::handle_item(world, other, position, item);
                        self.buffer.remove();
                    }
                }
            }
        } else {
            self.bridge.dump(&config.bridge, world, position);
        }
    }
    pub fn write(&self, out: &mut impl Write) -> io::Result<()> {
        self.bridge.write(out)?;
        self.buffer.write(out)
    }
    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        self.bridge.read(input, revision)?;
        self.buffer.read(input)
    }
}
