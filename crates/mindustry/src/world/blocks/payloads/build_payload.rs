// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
use crate::world::BuildingRef;

/// A Java BuildPayload owns this reference, independently of the body owner.
pub struct BuildPayload {
    pub build: BuildingRef,
}
impl BuildPayload {
    pub fn new(build: BuildingRef) -> Self { Self { build } }
}
