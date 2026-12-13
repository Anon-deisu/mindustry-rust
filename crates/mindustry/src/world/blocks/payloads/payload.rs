// Source: core/src/mindustry/world/blocks/payloads/Payload.java
use super::{BuildPayload, UnitPayload};
/// The original array is retained; payload requirements do not copy stack bodies.
pub type PayloadRequirements = crate::type_::ItemStackArrayRef;

/// Mutable data in one PayloadRef wrapper. Entity bodies have canonical owners.
pub enum Payload {
    Unit(UnitPayload),
    Build(BuildPayload),
}
impl Payload {
    pub const PAYLOAD_UNIT: u8 = 0;
    pub const PAYLOAD_BLOCK: u8 = 1;
}
