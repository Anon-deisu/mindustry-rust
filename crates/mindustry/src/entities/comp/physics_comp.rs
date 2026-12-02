// Source: core/src/mindustry/entities/comp/PhysicsComp.java
use crate::arc::math::{Mathf, Vec2};

#[derive(Clone, Copy, Debug, Default)]
pub struct PhysicsComp {
    pub has_physics_ref: bool,
}
impl PhysicsComp {
    pub fn mass(hit_size: f32) -> f32 {
        hit_size * hit_size * Mathf::PI
    }
    pub fn impulse(velocity: &mut Vec2, hit_size: f32, x: f32, y: f32) {
        let mass = Self::mass(hit_size);
        velocity.x += x / mass;
        velocity.y += y / mass;
    }
    /// Returned displacement is applied through the owning entity's collision-aware move.
    pub fn impulse_net(
        velocity: &mut Vec2,
        hit_size: f32,
        impulse: Vec2,
        remote: bool,
    ) -> Option<Vec2> {
        Self::impulse(velocity, hit_size, impulse.x, impulse.y);
        if remote {
            let mass = Self::mass(hit_size);
            Some(Vec2::new(impulse.x / mass, impulse.y / mass))
        } else {
            None
        }
    }
}
