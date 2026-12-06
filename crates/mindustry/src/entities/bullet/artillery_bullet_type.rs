// Source: core/src/mindustry/entities/bullet/ArtilleryBulletType.java
use super::{BasicBulletType, Bullet};
use crate::arc::{graphics::Color, math::Mathf};
#[derive(Clone, Debug)]
pub struct ArtilleryBulletType {
    pub basic: BasicBulletType,
    pub trail_mult: f32,
    pub trail_size: f32,
}
impl ArtilleryBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(1.0, 1.0, registry)
    }
}
impl ArtilleryBulletType {
    pub fn new(speed: f32, damage: f32, registry: &crate::content::ContentRegistry) -> Self {
        Self::with_sprite(speed, damage, "shell", registry)
    }
    pub fn with_sprite(speed: f32, damage: f32, sprite: impl Into<String>, registry: &crate::content::ContentRegistry) -> Self {
        let mut basic = BasicBulletType::with_sprite(speed, damage, sprite, registry);
        basic.collides_tiles = false;
        basic.collides = false;
        basic.collides_air = false;
        basic.scale_life = true;
        basic.hit_shake = 1.0;
        basic.hit_sound = "explosionArtillery".into();
        basic.hit_effect = "flakExplosion".into();
        basic.shoot_effect = "shootBig".into();
        basic.trail_effect = "artilleryTrail".into();
        basic.shrink_x = 0.15;
        basic.shrink_y = 0.5;
        basic.shrink_interp = Mathf::slope;
        Self {
            basic,
            trail_mult: 1.0,
            trail_size: 4.0,
        }
    }
    pub fn update_subclass(
        &self,
        bullet: &mut Bullet,
        time: f32,
        mut effect: impl FnMut(&str, f32, f32, f32, Color),
    ) {
        let slope = Mathf::slope(bullet.fin());
        let interval = (3.0 + slope * 2.0) * self.trail_mult;
        if bullet.timer(0, interval, time) {
            effect(
                &self.trail_effect,
                bullet.x,
                bullet.y,
                if self.trail_rotation {
                    bullet.rotation()
                } else {
                    slope * self.trail_size
                },
                self.back_color,
            );
        }
    }
}
impl std::ops::Deref for ArtilleryBulletType {
    type Target = BasicBulletType;
    fn deref(&self) -> &Self::Target {
        &self.basic
    }
}
impl std::ops::DerefMut for ArtilleryBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.basic
    }
}
