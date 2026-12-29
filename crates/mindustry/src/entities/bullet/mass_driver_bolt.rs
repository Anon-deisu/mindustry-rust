// Source: core/src/mindustry/entities/bullet/MassDriverBolt.java
use super::{BasicBulletType, Bullet, BulletContext, BulletData};
use crate::{
    ContentId,
    arc::math::{Angles, Mathf, Vec2},
    entities::dynamic_explosion::{self, DynamicExplosionContext},
    type_::Item,
    world::blocks::distribution::mass_driver::{DriverBuildingRef, DriverBulletData},
};
use std::io;

#[derive(Clone, Copy, Debug)]
pub struct MassDriverEndpoint {
    pub position: Vec2,
    pub dead: bool,
}

pub trait MassDriverContext: BulletContext + DynamicExplosionContext {
    fn mass_driver_building(&self, reference: &DriverBuildingRef) -> MassDriverEndpoint;
    fn mass_driver_receive(&mut self, data: &mut DriverBulletData, position: [f32; 2]);
    fn mass_driver_drop_item(&mut self, x: f32, y: f32, rotation: f32, item: ContentId);
    fn mass_driver_random_int(&mut self, maximum: i32) -> i32;
    fn mass_driver_random_range(&mut self, range: f32) -> f32;
    fn mass_driver_item(&self, item: ContentId) -> &Item;
    fn mass_driver_damage_explosions(&self) -> bool;
}

#[derive(Clone, Debug)]
pub struct MassDriverBolt {
    pub basic: BasicBulletType,
}

impl Default for MassDriverBolt {
    fn default() -> Self {
        Self::new()
    }
}

impl MassDriverBolt {
    pub fn new() -> Self {
        let mut basic = BasicBulletType::new(1.0, 75.0);
        basic.collides_tiles = false;
        basic.lifetime = 1.0;
        basic.width = 11.0;
        basic.height = 13.0;
        basic.shrink_y = 0.0;
        basic.sprite = "shell".into();
        basic.despawn_effect = "smeltsmoke".into();
        basic.hit_effect = "hitBulletBig".into();
        Self { basic }
    }

    pub fn update_after_base(
        &self,
        bullet: &mut Bullet,
        context: &mut impl MassDriverContext,
    ) -> io::Result<()> {
        let Some(BulletData::Driver(data)) = &bullet.data else {
            // MassDriverBolt.java explicitly hits every update with invalid data.
            return context.hit(bullet, &self.basic.base, bullet.x, bullet.y);
        };
        let (from, to) = {
            let cargo = data.borrow();
            let to = context.mass_driver_building(&cargo.to);
            if to.dead {
                return Ok(());
            }
            (context.mass_driver_building(&cargo.from), to)
        };
        let hit_distance = 7.0;
        let base_distance = Mathf::dst(
            from.position.x,
            from.position.y,
            to.position.x,
            to.position.y,
        );
        let distance_from = Mathf::dst(bullet.x, bullet.y, from.position.x, from.position.y);
        let distance_to = Mathf::dst(bullet.x, bullet.y, to.position.x, to.position.y);
        let mut intersect = false;
        if distance_from > base_distance {
            let angle_to = Mathf::angle(to.position.x - bullet.x, to.position.y - bullet.y);
            let base_angle = Mathf::angle(
                from.position.x - to.position.x,
                from.position.y - to.position.y,
            );
            if Angles::near(angle_to, base_angle, 2.0) {
                intersect = true;
                bullet.x = to.position.x + Angles::trnsx(base_angle, hit_distance);
                bullet.y = to.position.y + Angles::trnsy(base_angle, hit_distance);
            }
        }
        if (distance_from + distance_to - base_distance).abs() < 4.0 && distance_to <= hit_distance
        {
            intersect = true;
        }
        if intersect {
            context.mass_driver_receive(&mut data.borrow_mut(), [bullet.x, bullet.y]);
            // The despawn hook reads the same manifest after the receiver has
            // taken its share, including when MultiBulletType shared the data.
            bullet.remove(&self.basic.base, context)?;
        }
        Ok(())
    }

    pub fn despawned_after_base(&self, bullet: &Bullet, context: &mut impl MassDriverContext) {
        if let Some(BulletData::Driver(data)) = &bullet.data {
            for (id, &amount) in data.borrow().items.iter().enumerate() {
                let dropped = context.mass_driver_random_int(amount);
                if dropped > 0 {
                    let angle = bullet.rotation() + context.mass_driver_random_range(100.0);
                    context.mass_driver_drop_item(bullet.x, bullet.y, angle, id as ContentId);
                }
            }
        }
    }

    pub fn hit_after_base(
        &self,
        bullet: &mut Bullet,
        context: &mut impl MassDriverContext,
    ) -> io::Result<()> {
        context.despawned(bullet, &self.basic.base)?;
        if let Some(BulletData::Driver(data)) = &bullet.data {
            let mut explosiveness = 0.0;
            let mut flammability = 0.0;
            let mut power = 0.0;
            for (id, &amount) in data.borrow().items.iter().enumerate() {
                let item = context.mass_driver_item(id as ContentId);
                explosiveness += item.explosiveness * amount as f32;
                flammability += item.flammability * amount as f32;
                power += item.charge * Mathf::pow(amount as f32, 1.1) * 25.0;
            }
            let damage = context.mass_driver_damage_explosions();
            dynamic_explosion::dynamic_explosion(
                context,
                bullet.x,
                bullet.y,
                flammability / 10.0,
                explosiveness / 10.0,
                power,
                1.0,
                damage,
                true,
                None,
                "dynamicExplosion",
                3.0,
            );
        }
        Ok(())
    }
}

impl std::ops::Deref for MassDriverBolt {
    type Target = BasicBulletType;
    fn deref(&self) -> &Self::Target {
        &self.basic
    }
}
impl std::ops::DerefMut for MassDriverBolt {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.basic
    }
}
