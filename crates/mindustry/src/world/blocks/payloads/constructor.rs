// Source: core/src/mindustry/world/blocks/payloads/Constructor.java
use super::BlockProducer;
use crate::{ContentId, world::Block};
#[derive(Clone, Debug)]
pub struct Constructor {
    pub producer: BlockProducer,
    pub filter: Vec<ContentId>,
    pub min_block_size: i32,
    pub max_block_size: i32,
}
impl Constructor {
    pub fn new(mut producer: BlockProducer) -> Self {
        producer.payload.block.size = 3;
        producer.payload.block.configurable = true;
        producer.payload.block.clear_on_double_tap = true;
        Self {
            producer,
            filter: Vec::new(),
            min_block_size: 1,
            max_block_size: 2,
        }
    }
    pub fn can_produce(
        &self,
        block: &Block,
        visible: bool,
        banned: bool,
        environment_buildable: bool,
    ) -> bool {
        visible
            && block.size >= self.min_block_size
            && block.size <= self.max_block_size
            && block.subclass.as_deref() != Some("CoreBlock")
            && !banned
            && environment_buildable
            && (self.filter.is_empty() || self.filter.contains(&block.id))
    }
}
