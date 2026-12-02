// Source: core/src/mindustry/entities/bullet/FireBulletType.java
use super::{Bullet, BulletType};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    entities::CombatEvent,
    graphics::{DrawList, Pal},
};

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
impl Default for FireBulletType {
    fn default() -> Self {
        Self::new(1.0, 1.0)
    }
}
impl FireBulletType {
    pub fn new(speed: f32, damage: f32) -> Self {
        let mut base = BulletType::new(speed, damage);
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
    /// Invoke after base update. A true result creates a real Fire on tileOn().
    #[must_use]
    pub fn update_subclass(
        &self,
        bullet: &Bullet,
        delta: f32,
        random: &mut Rand,
        events: &mut Vec<CombatEvent>,
    ) -> bool {
        let create_fire = Mathf::chance_delta(random, self.fire_trail_chance as f64, delta);
        if Mathf::chance_delta(random, self.fire_effect_chance as f64, delta) {
            events.push(CombatEvent::Effect {
                name: self.base.trail_effect.clone(),
                x: bullet.x,
                y: bullet.y,
                rotation: 0.0,
                color: Color::WHITE,
            });
        }
        if Mathf::chance_delta(random, self.fire_effect_chance2 as f64, delta) {
            events.push(CombatEvent::Effect {
                name: self.trail_effect2.clone(),
                x: bullet.x,
                y: bullet.y,
                rotation: 0.0,
                color: Color::WHITE,
            });
        }
        create_fire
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
