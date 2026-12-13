// Source: core/src/mindustry/world/blocks/payloads/PayloadVoid.java
use super::PayloadBlock;
#[derive(Clone, Debug)]
pub struct PayloadVoid {
    pub payload: PayloadBlock,
    pub incinerate_effect: String,
    pub incinerate_sound: String,
}
impl PayloadVoid {
    pub fn new(mut payload: PayloadBlock) -> Self {
        payload.block.outputs_payload = false;
        payload.block.accepts_payload = true;
        payload.block.update = true;
        payload.block.rotate = false;
        payload.block.size = 3;
        payload.payload_speed = 1.2;
        payload.block.clip_size = 120.0;
        Self {
            payload,
            incinerate_effect: "blastExplosion".into(),
            incinerate_sound: "unitExplode1".into(),
        }
    }
}
