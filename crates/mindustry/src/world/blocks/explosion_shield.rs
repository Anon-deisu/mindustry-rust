// Source: core/src/mindustry/world/blocks/ExplosionShield.java
use super::defense::runtime::DefenseBlock;
use crate::world::Definition;

/// A shield that can absorb an explosion at a world position.
///
/// ForceProjector's implementation needs the owning definition for radius and
/// damage multiplier, and a context for the absorb effect.  Keeping those
/// arguments on the interface preserves the source call semantics without
/// introducing a second shield state object.
pub trait ExplosionShield {
    fn absorb_explosion(
        &mut self,
        definition: &Definition<DefenseBlock>,
        center_x: f32,
        center_y: f32,
        x: f32,
        y: f32,
        damage: f32,
        effect: &mut dyn FnMut(f32, f32),
    ) -> bool;
}
