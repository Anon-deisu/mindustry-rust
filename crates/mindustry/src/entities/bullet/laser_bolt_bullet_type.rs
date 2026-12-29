// Source: core/src/mindustry/entities/bullet/LaserBoltBulletType.java
use super::{BasicBulletType, Bullet};
use crate::{
    arc::math::Vec2,
    entities::effect::lines,
    graphics::{DrawList, Pal},
};
#[derive(Clone, Debug)]
pub struct LaserBoltBulletType {
    pub basic: BasicBulletType,
    /// These hide, rather than replace, the BasicBulletType sprite dimensions.
    pub width: f32,
    pub height: f32,
}
impl Default for LaserBoltBulletType {
    fn default() -> Self {
        Self::new(1.0, 1.0)
    }
}
impl LaserBoltBulletType {
    pub fn new(speed: f32, damage: f32) -> Self {
        let mut basic = BasicBulletType::new(speed, damage);
        basic.smoke_effect = "hitLaser".into();
        basic.hit_effect = "hitLaser".into();
        basic.despawn_effect = "hitLaser".into();
        basic.hittable = false;
        basic.reflectable = false;
        basic.laser_bullet = true;
        basic.light_color = Pal::HEAL;
        basic.light_opacity = 0.6;
        Self {
            basic,
            width: 2.0,
            height: 7.0,
        }
    }
    pub fn draw(
        &self,
        bullet: &Bullet,
        draw: &mut DrawList,
        regions: &dyn crate::graphics::draw::RegionSource,
        time: f32,
    ) {
        self.basic.draw(bullet, draw, regions, time);
        draw.color = self.back_color;
        draw.stroke = self.width;
        self.draw_line(bullet, draw, self.height);
        draw.color = self.front_color;
        self.draw_line(bullet, draw, self.height / 2.0);
        draw.reset();
    }
    fn draw_line(&self, bullet: &Bullet, draw: &mut DrawList, length: f32) {
        let mut offset = Vec2::ZERO;
        offset.trns(bullet.rotation(), length).scl(0.5);
        lines::line(
            draw,
            bullet.x - offset.x,
            bullet.y - offset.y,
            bullet.x + offset.x,
            bullet.y + offset.y,
            true,
        );
    }
}
impl std::ops::Deref for LaserBoltBulletType {
    type Target = BasicBulletType;
    fn deref(&self) -> &Self::Target {
        &self.basic
    }
}
impl std::ops::DerefMut for LaserBoltBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.basic
    }
}
