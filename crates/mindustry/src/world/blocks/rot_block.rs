// Source: core/src/mindustry/world/blocks/RotBlock.java
/// Any block that has 360-degree rotation.
///
/// `PayloadDriverStateData` obtains its rotation from the owning Building, so
/// the receiver is supplied explicitly.  Other implementations ignore it and
/// return their retained continuous rotation field.
pub trait RotBlock {
    fn build_rotation(&self, building: &crate::world::Building) -> f32;
}
