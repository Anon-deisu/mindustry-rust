// Source: core/src/mindustry/entities/bullet/PointBulletType.java
use super::{Bullet, BulletTarget, BulletType};
use crate::{
    TeamId,
    arc::math::{
        Mathf,
        geom::{Geometry, Rect},
    },
    core::World,
    entities::damage_laser::LineDamageContext,
};
use std::io;

#[derive(Clone, Copy)]
pub struct PointUnit {
    pub target: BulletTarget,
    pub hitbox: Rect,
    pub hit_size: f32,
    pub dead: bool,
    pub hittable: bool,
    pub check_target: bool,
}

pub trait PointContext: LineDamageContext {
    fn point_units(&self, team: TeamId, rect: Rect, air: bool, ground: bool) -> Vec<PointUnit>;
    fn point_trail_effect(&mut self, name: &str, x: f32, y: f32, rotation: f32);
}

#[derive(Clone, Debug)]
pub struct PointBulletType {
    pub base: BulletType,
    pub trail_spacing: f32,
}

impl PointBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(registry)
    }
}

impl PointBulletType {
    pub fn new(registry: &crate::content::ContentRegistry) -> Self {
        let mut base = BulletType::with_defaults(registry);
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
        for unit in context.point_units(
            bullet.team,
            Rect::new(x - 1.0, y - 1.0, 2.0, 2.0),
            self.collides_air,
            self.collides_ground,
        ) {
            if unit.dead || !unit.check_target || !unit.hittable || !unit.hitbox.contains(x, y) {
                continue;
            }
            let current =
                Mathf::dst(unit.target.position.x, unit.target.position.y, x, y) - unit.hit_size;
            if result.is_none() || current < distance {
                result = Some(unit.target);
                distance = current;
            }
        }
        if let Some(target) = result {
            bullet.collision(&self.base, context, target, x, y)?;
        } else if self.collides_tiles {
            if let Some(building) = context.building_at(World::to_tile(x), World::to_tile(y)) {
                if building.target.team != Some(bullet.team) {
                    context.building_collision(bullet, building.target.id)?;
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
