// Source: core/src/mindustry/entities/bullet/InterceptorBulletType.java
use super::{BasicBulletType, Bullet, BulletContext};
use crate::{
    arc::math::{Vec2, geom::Rect},
    entities::{entity_collisions::EntityCollisions, entity_pool::EntityHandle},
};
use std::io;

#[derive(Clone, Debug)]
pub struct InterceptorTarget {
    pub identity: EntityHandle,
    pub added: bool,
    pub position: Vec2,
    pub delta: Vec2,
    pub hit_size: f32,
}

pub trait InterceptorContext: BulletContext {
    fn interceptor_target(&self, bullet: &Bullet) -> Option<InterceptorTarget>;
    fn interceptor_clear_target(&mut self, bullet: &mut Bullet);
    fn interceptor_target_damage(&self, target: &EntityHandle) -> f32;
    fn interceptor_damage_target(&mut self, target: &EntityHandle, amount: f32);
    fn interceptor_remove_target(&mut self, target: &EntityHandle) -> io::Result<()>;
}

/// PointDefenseBulletWeapon supplies the captured target bullet as data.
#[derive(Clone, Debug)]
pub struct InterceptorBulletType {
    pub basic: BasicBulletType,
}

impl InterceptorBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(1.0, 1.0, registry)
    }
}

impl InterceptorBulletType {
    pub fn new(speed: f32, damage: f32, registry: &crate::content::ContentRegistry) -> Self {
        Self::with_sprite(speed, damage, "bullet", registry)
    }
    pub fn with_sprite(speed: f32, damage: f32, sprite: impl Into<String>, registry: &crate::content::ContentRegistry) -> Self {
        Self {
            basic: BasicBulletType::with_sprite(speed, damage, sprite, registry),
        }
    }

    pub fn update_after_base(
        &self,
        bullet: &mut Bullet,
        context: &mut impl InterceptorContext,
    ) -> io::Result<()> {
        if let Some(other) = context.interceptor_target(bullet) {
            if other.added {
                // The original passes the current coordinates directly as the
                // rectangles' lower-left corners, not centered previous hitboxes.
                if let Some(point) = EntityCollisions::swept_collision(
                    Rect::new(bullet.x, bullet.y, bullet.hit_size, bullet.hit_size),
                    Vec2::new(bullet.delta_x, bullet.delta_y),
                    Rect::new(
                        other.position.x,
                        other.position.y,
                        other.hit_size,
                        other.hit_size,
                    ),
                    other.delta,
                ) {
                    bullet.x = point.x;
                    bullet.y = point.y;
                    context.hit(bullet, &self.basic.base, point.x, point.y)?;
                    bullet.remove(&self.basic.base, context)?;
                    // Read the same target after hit/remove callbacks, then compare
                    // against definition.damage and subtract runtime bullet.damage.
                    if context.interceptor_target_damage(&other.identity) > self.damage {
                        context.interceptor_damage_target(&other.identity, bullet.damage);
                    } else {
                        context.interceptor_remove_target(&other.identity)?;
                    }
                }
            } else {
                context.interceptor_clear_target(bullet);
            }
        }
        Ok(())
    }
}

impl std::ops::Deref for InterceptorBulletType {
    type Target = BasicBulletType;
    fn deref(&self) -> &Self::Target {
        &self.basic
    }
}
impl std::ops::DerefMut for InterceptorBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.basic
    }
}
