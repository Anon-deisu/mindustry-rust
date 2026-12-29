// Source: core/src/mindustry/entities/bullet/PointBulletType.java
use super::{Bullet, BulletType};
use crate::{
    arc::math::{
        Mathf,
        geom::{Geometry, Rect},
    },
    core::World,
    entities::damage_laser::LineDamageContext,
};
use std::io;

pub trait PointContext: LineDamageContext {
    fn point_trail_effect(&mut self, name: &str, x: f32, y: f32, rotation: f32);
}

#[derive(Clone, Debug)]
pub struct PointBulletType {
    pub base: BulletType,
    pub trail_spacing: f32,
}

impl Default for PointBulletType {
    fn default() -> Self {
        Self::new()
    }
}

impl PointBulletType {
    pub fn new() -> Self {
        let mut base = BulletType::default();
        base.scale_life = true;
        base.lifetime = 100.0;
        base.collides = false;
        base.reflectable = false;
        base.keep_velocity = false;
        Self {
            base,
            trail_spacing: 10.0,
        }
    }

    pub fn init_after_base(
        &self,
        bullet: &mut Bullet,
        context: &mut impl PointContext,
    ) -> io::Result<()> {
        let x = bullet.x + bullet.lifetime * bullet.vel.x;
        let y = bullet.y + bullet.lifetime * bullet.vel.y;
        let rotation = bullet.rotation();
        Geometry::iterate_line(0.0, bullet.x, bullet.y, x, y, self.trail_spacing, |x, y| {
            context.point_trail_effect(&self.trail_effect, x, y, rotation)
        });
        bullet.time = bullet.lifetime;
        bullet.x = x;
        bullet.y = y;
        let mut result = None;
        let mut distance = 0.0;
        for reference in context.query_units(bullet.team, Rect::new(x - 1.0, y - 1.0, 2.0, 2.0)) {
            let (unit, unit_type) = context.query_unit(&reference);
            if unit.dead
                || !unit.check_target(self.collides_air, self.collides_ground)
                || !unit.hittable(unit_type)
                || !unit.hitbox.hitbox(unit.x, unit.y).contains(x, y)
            {
                continue;
            }
            let current = Mathf::dst(unit.x, unit.y, x, y) - unit.hit_size;
            if result.is_none() || current < distance {
                result = Some(reference);
                distance = current;
            }
        }
        if let Some(target) = result {
            bullet.collision(&self.base, context, &target, x, y)?;
        } else if self.collides_tiles {
            if let Some(building) = context.building_at(World::to_tile(x), World::to_tile(y)) {
                if building.target.team != bullet.team {
                    context.building_collision(bullet, &building.reference)?;
                    context.hit(bullet, &self.base, x, y)?;
                    bullet.hit = true;
                }
            }
        }
        bullet.remove(&self.base, context)?;
        bullet.vel.set_zero();
        Ok(())
    }
}

impl std::ops::Deref for PointBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl std::ops::DerefMut for PointBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
