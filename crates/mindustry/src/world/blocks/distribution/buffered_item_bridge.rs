// Source: core/src/mindustry/world/blocks/distribution/BufferedItemBridge.java
use super::item_bridge::{ItemBridge, ItemBridgeBuild};
use crate::world::{Block, item_buffer::ItemBuffer};
use std::io::{self, Read, Write};
#[derive(Clone, Debug)]
pub struct BufferedItemBridge {
    pub bridge: ItemBridge,
    pub timer_accept: i32,
    pub speed: f32,
    pub buffer_capacity: usize,
    pub displayed_speed: f32,
}
impl Default for BufferedItemBridge {
    fn default() -> Self {
        Self {
            bridge: ItemBridge::default(),
            timer_accept: 2,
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
    pub fn new(config: &BufferedItemBridge) -> Self {
        Self {
            bridge: ItemBridgeBuild::default(),
            buffer: ItemBuffer::new(config.buffer_capacity),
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
