// Source: core/src/mindustry/entities/bullet/FireBulletType.java
use super::{Bullet, BulletType};
use crate::{
    arc::{graphics::Color, math::Rand},
    graphics::{DrawList, Pal},
};

/// Synchronous calls made by FireBulletType.update after its base update.
/// Each random draw and Fire/effect creation completes before the next call.
pub trait FireBulletContext {
    fn fire_chance_delta(&mut self, chance: f32, delta: f32) -> bool;
    fn fire_create(&mut self, x: f32, y: f32) -> std::io::Result<()>;
    fn fire_effect(&mut self, name: &str, x: f32, y: f32, rotation: f32, color: Color);
}

#[derive(Clone, Debug)]
pub struct FireBulletType {
    pub base: BulletType,
    pub color_from: Color,
    pub color_mid: Color,
    pub color_to: Color,
    pub radius: f32,
    pub vel_min: f32,
    pub vel_max: f32,
    pub fire_trail_chance: f32,
    pub trail_effect2: String,
    pub fire_effect_chance: f32,
    pub fire_effect_chance2: f32,
}
impl FireBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(1.0, 1.0, registry)
    }
}
impl FireBulletType {
    pub fn new(speed: f32, damage: f32, registry: &crate::content::ContentRegistry) -> Self {
        let mut base = BulletType::new(speed, damage, registry);
        base.pierce = true;
        base.collides_tiles = false;
        base.collides = false;
        base.drag = 0.03;
        base.hit_effect = "none".into();
        base.despawn_effect = "none".into();
        base.trail_effect = "fireballsmoke".into();
        Self {
            base,
            color_from: Pal::LIGHT_FLAME,
            color_mid: Pal::DARK_FLAME,
            color_to: Color::GRAY,
            radius: 3.0,
            vel_min: 0.6,
            vel_max: 2.6,
            fire_trail_chance: 0.04,
            trail_effect2: "ballfire".into(),
            fire_effect_chance: 0.1,
            fire_effect_chance2: 0.1,
        }
    }
    /// Invoke after the base BulletType.init(bullet) behavior.
    pub fn init_bullet(&self, bullet: &mut Bullet, random: &mut Rand) {
        bullet
            .vel
            .set_length(random.random(self.vel_min, self.vel_max));
    }
    pub fn draw(&self, bullet: &Bullet, draw: &mut DrawList) {
        let fin = bullet.fin();
        draw.color = self.color_from;
        draw.color
            .lerp_colors(&[self.color_from, self.color_mid, self.color_to], fin);
        let radius = self.radius * (1.0 - fin);
        draw.sprite(
            "circle",
            bullet.x,
            bullet.y,
            radius * 2.0,
            radius * 2.0,
            0.0,
        );
        draw.reset();
    }
    /// Invoke after base update, preserving Fire creation before both effects.
    pub fn update_subclass(
        &self,
        bullet: &Bullet,
        delta: f32,
        context: &mut impl FireBulletContext,
    ) -> std::io::Result<()> {
        if context.fire_chance_delta(self.fire_trail_chance, delta) {
            context.fire_create(bullet.x, bullet.y)?;
        }
        if context.fire_chance_delta(self.fire_effect_chance, delta) {
            context.fire_effect(
                &self.base.trail_effect,
                bullet.x,
                bullet.y,
                0.0,
                Color::WHITE,
            );
        }
        if context.fire_chance_delta(self.fire_effect_chance2, delta) {
            context.fire_effect(&self.trail_effect2, bullet.x, bullet.y, 0.0, Color::WHITE);
        }
        Ok(())
    }
}
impl std::ops::Deref for FireBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl std::ops::DerefMut for FireBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
