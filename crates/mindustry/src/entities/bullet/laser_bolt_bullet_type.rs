// Source: core/src/mindustry/entities/bullet/LaserBoltBulletType.java
use super::{BasicBulletType, Bullet};
use crate::{
    arc::math::Angles,
    graphics::{DrawList, Pal},
};
#[derive(Clone, Debug)]
pub struct LaserBoltBulletType {
    pub basic: BasicBulletType,
    /// These hide, rather than replace, the BasicBulletType sprite dimensions.
    pub width: f32,
    pub height: f32,
}
impl LaserBoltBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(1.0, 1.0, registry)
    }
}
impl LaserBoltBulletType {
    pub fn new(speed: f32, damage: f32, registry: &crate::content::ContentRegistry) -> Self {
        let mut basic = BasicBulletType::new(speed, damage, registry);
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
        region_exists: &impl Fn(&str) -> bool,
    ) {
        self.basic.draw(bullet, draw, region_exists);
        draw.color = self.back_color;
        draw.stroke = self.width;
        self.draw_line(bullet, draw, self.height);
        draw.color = self.front_color;
        self.draw_line(bullet, draw, self.height / 2.0);
        draw.reset();
    }
    fn draw_line(&self, bullet: &Bullet, draw: &mut DrawList, length: f32) {
        let dx = Angles::trnsx(bullet.rotation(), length / 2.0);
        let dy = Angles::trnsy(bullet.rotation(), length / 2.0);
        draw.line(
            [bullet.x - dx, bullet.y - dy],
            [bullet.x + dx, bullet.y + dy],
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
