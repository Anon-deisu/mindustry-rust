// Source: core/src/mindustry/world/blocks/units/UnitBlock.java
use crate::{
    ContentId,
    world::{
        blocks::payloads::{PayloadBlock, PayloadBlockState},
        meta::BlockGroup,
    },
};

#[derive(Clone, Debug)]
pub struct UnitBlock {
    pub payload: PayloadBlock,
}
impl UnitBlock {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut payload = PayloadBlock::new(id, name);
        let block = &mut payload.block;
        block.group = BlockGroup::Units;
        block.outputs_payload = true;
        block.rotate = true;
        block.update = true;
        block.solid = true;
        Self { payload }
    }
}

#[derive(Default)]
pub struct UnitBuild {
    pub payload: PayloadBlockState,
    pub progress: f32,
    pub time: f32,
    pub speed_scale: f32,
}
impl UnitBuild {
    pub fn spawned(&mut self) {
        self.progress = 0.0;
        self.payload.payload = None;
    }
}
