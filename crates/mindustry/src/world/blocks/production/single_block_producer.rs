// Source: core/src/mindustry/world/blocks/production/SingleBlockProducer.java
use crate::ContentId;
use crate::world::blocks::payloads::BlockProducer;
#[derive(Clone, Debug)]
pub struct SingleBlockProducer {
    pub producer: BlockProducer,
    pub result: ContentId,
}
impl SingleBlockProducer {
    pub fn new(producer: BlockProducer, router: ContentId) -> Self {
        Self {
            producer,
            result: router,
        }
    }
    pub fn recipe(&self) -> ContentId {
        self.result
    }
}
