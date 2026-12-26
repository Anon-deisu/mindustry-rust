// Source: core/src/mindustry/world/blocks/production/SingleBlockProducer.java
use crate::ctype::ContentRef;
use crate::world::blocks::payloads::BlockProducer;
#[derive(Clone, Debug)]
pub struct SingleBlockProducer {
    pub producer: BlockProducer,
    pub result: ContentRef,
}
impl SingleBlockProducer {
    pub fn new(block: &mut crate::world::Block, router: ContentRef) -> Self {
        Self {
            producer: BlockProducer::new(block),
            result: router,
        }
    }
    pub fn recipe(&self) -> ContentRef {
        self.result.clone()
    }
}
