// Source: core/src/mindustry/world/blocks/payloads/PayloadVoid.java
use super::PayloadBlock;
#[derive(Clone, Debug)]
pub struct PayloadVoid {
    pub payload: PayloadBlock,
    pub incinerate_effect: String,
    pub incinerate_sound: String,
}
impl PayloadVoid {
    pub fn new(block: &mut crate::world::Block) -> Self {
        let mut payload = PayloadBlock::new(block);
        block.outputs_payload = false;
        block.accepts_payload = true;
        block.update = true;
        block.rotate = false;
        block.size = 3;
        payload.payload_speed = 1.2;
        block.clip_size = 120.0;
        Self {
            payload,
            incinerate_effect: "blastExplosion".into(),
            incinerate_sound: "unitExplode1".into(),
        }
    }
}
