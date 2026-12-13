// Source: core/src/mindustry/entities/bullet/LaserBulletType.java
use super::{Bullet, BulletType};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
    },
    graphics::{DrawList, Drawf, Pal},
};
#[derive(Clone, Debug)]
pub struct LaserBulletType {
    pub base: BulletType,
    pub colors: Vec<Color>,
    pub laser_effect: String,
    pub length: f32,
    pub width: f32,
    pub length_falloff: f32,
    pub side_length: f32,
    pub side_width: f32,
    pub side_angle: f32,
    pub lightning_spacing: f32,
    pub lightning_delay: f32,
    pub lightning_angle_rand: f32,
    pub large_hit: bool,
}
impl LaserBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(1.0, registry)
    }
}
impl LaserBulletType {
    pub fn new(damage: f32, registry: &crate::content::ContentRegistry) -> Self {
        let mut base = BulletType::new(0.0, damage, registry);
        base.hit_effect = "hitLaserBlast".into();
        base.hit_color = Color::WHITE;
        base.despawn_effect = "none".into();
        base.shoot_effect = "hitLancer".into();
        base.smoke_effect = "none".into();
        base.hit_size = 4.0;
        base.lifetime = 16.0;
        base.impact = true;
        base.keep_velocity = false;
        base.collides = false;
        base.pierce = true;
        base.hittable = false;
        base.absorbable = false;
        base.remove_after_pierce = false;
        base.delay_frags = true;
        Self {
            base,
            colors: vec![
                Color {
                    a: Pal::LANCER_LASER.a * 0.4,
                    ..Pal::LANCER_LASER
                },
                Pal::LANCER_LASER,
                Color::WHITE,
            ],
            laser_effect: "lancerLaserShootSmoke".into(),
            length: 160.0,
            width: 15.0,
            length_falloff: 0.5,
            side_length: 29.0,
            side_width: 0.7,
            side_angle: 90.0,
            lightning_spacing: -1.0,
            lightning_delay: 0.1,
            lightning_angle_rand: 0.0,
            large_hit: false,
        }
    }
    pub fn initialize(&mut self) {
        self.base.draw_size = self.base.draw_size.max(self.length * 2.0);
        self.base.range = self.length.max(self.base.max_range);
    }
    pub fn draw(&self, bullet: &Bullet, draw: &mut DrawList) {
        let length = bullet.fdata * Mathf::curve(bullet.fin(), 0.0, 0.2);
        let fout = 1.0 - bullet.fin();
        let mut width = self.width;
        let mut compound = 1.0;
        let mut endpoint = Vec2::ZERO;
        endpoint.trns(bullet.rotation(), length);
        draw.line(
            [bullet.x, bullet.y],
            [bullet.x + endpoint.x, bullet.y + endpoint.y],
        );
        for &color in &self.colors {
            draw.color = color;
            width *= self.length_falloff;
            draw.stroke = width * fout;
            draw.line(
                [bullet.x, bullet.y],
                [bullet.x + endpoint.x, bullet.y + endpoint.y],
            );
            Drawf::tri(
                draw,
                bullet.x + endpoint.x,
                bullet.y + endpoint.y,
                draw.stroke,
                width * 2.0 + self.width / 2.0,
                bullet.rotation(),
            );
            draw.sprite(
                "circle",
                bullet.x,
                bullet.y,
                width * fout * 2.0,
                width * fout * 2.0,
                0.0,
            );
            for sign in [-1.0, 1.0] {
                Drawf::tri(
                    draw,
                    bullet.x,
                    bullet.y,
                    self.side_width * fout * width,
                    self.side_length * compound,
                    bullet.rotation() + self.side_angle * sign,
                );
            }
            compound *= self.length_falloff;
        }
        draw.reset();
        endpoint.trns(bullet.rotation(), length * 1.1);
        Drawf::light_line(
            draw,
            bullet.x,
            bullet.y,
            bullet.x + endpoint.x,
            bullet.y + endpoint.y,
            self.width * 1.4 * fout,
            self.colors[0],
            0.6,
        );
    }
}
impl std::ops::Deref for LaserBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl std::ops::DerefMut for LaserBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
