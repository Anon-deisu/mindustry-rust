// Source: core/src/mindustry/entities/bullet/InterceptorBulletType.java
use super::{BasicBulletType, Bullet, BulletContext, BulletData};
use crate::{
    arc::math::{Vec2, geom::Rect},
    entities::{entity_collisions::EntityCollisions, entity_pool::EntityHandle},
};
use std::io;

pub trait InterceptorContext: BulletContext {
    fn interceptor_target(&mut self, target: &EntityHandle) -> &mut Bullet;
    fn interceptor_remove_target(&mut self, target: &EntityHandle) -> io::Result<()>;
}

/// PointDefenseBulletWeapon supplies the captured target bullet as data.
#[derive(Clone, Debug)]
pub struct InterceptorBulletType {
    pub basic: BasicBulletType,
}

impl Default for InterceptorBulletType {
    fn default() -> Self {
        Self::new(1.0, 1.0)
    }
}

impl InterceptorBulletType {
    pub fn new(speed: f32, damage: f32) -> Self {
        Self::with_sprite(speed, damage, "bullet")
    }
    pub fn with_sprite(speed: f32, damage: f32, sprite: impl Into<String>) -> Self {
        Self {
            basic: BasicBulletType::with_sprite(speed, damage, sprite),
        }
    }

    pub fn update_after_base(
        &self,
        bullet: &mut Bullet,
        context: &mut impl InterceptorContext,
    ) -> io::Result<()> {
        let Some(BulletData::Bullet(target)) = &bullet.data else {
            return Ok(());
        };
        // A retained mount target can be the allocation reused for this shot.
        let same = target.ptr_eq(&bullet.identity);
        let other: &Bullet = if same {
            bullet
        } else {
            context.interceptor_target(target)
        };
        if !other.added {
            bullet.data = None;
            return Ok(());
        }
        // The original passes the current coordinates directly as the
        // rectangles' lower-left corners, not centered previous hitboxes.
        if let Some(point) = EntityCollisions::swept_collision(
            Rect::new(bullet.x, bullet.y, bullet.hit_size, bullet.hit_size),
            Vec2::new(bullet.delta_x, bullet.delta_y),
            Rect::new(other.x, other.y, other.hit_size, other.hit_size),
            Vec2::new(other.delta_x, other.delta_y),
        ) {
            let target = target.clone();
            bullet.x = point.x;
            bullet.y = point.y;
            context.hit(bullet, &self.basic.base, point.x, point.y)?;
            bullet.remove(&self.basic.base, context)?;
            // Read the same target after hit/remove callbacks, then compare
            // against definition.damage and subtract runtime bullet.damage.
            let damage = bullet.damage;
            let other = if same {
                bullet
            } else {
                context.interceptor_target(&target)
            };
            if other.damage > self.damage {
                other.damage -= damage;
            } else if other.added {
                context.interceptor_remove_target(&target)?;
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
