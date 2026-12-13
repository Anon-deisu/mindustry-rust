// Source: core/src/mindustry/entities/bullet/BasicBulletType.java
use super::{Bullet, BulletType};
use crate::arc::{graphics::Color, math::Mathf};
use crate::graphics::{DrawList, Pal};

#[derive(Clone, Debug)]
pub struct BasicBulletType {
    pub base: BulletType,
    pub back_color: Color,
    pub front_color: Color,
    pub mix_color_from: Color,
    pub mix_color_to: Color,
    pub width: f32,
    pub height: f32,
    pub shrink_x: f32,
    pub shrink_y: f32,
    pub shrink_interp: fn(f32) -> f32,
    pub spin: f32,
    pub rotation_offset: f32,
    pub sprite: String,
    pub back_sprite: Option<String>,
    pub back_region: String,
    pub front_region: String,
}
impl BasicBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(1.0, 1.0, registry)
    }
}
impl BasicBulletType {
    pub fn new(speed: f32, damage: f32, registry: &crate::content::ContentRegistry) -> Self {
        Self::with_sprite(speed, damage, "bullet", registry)
    }
    pub fn with_sprite(speed: f32, damage: f32, sprite: impl Into<String>, registry: &crate::content::ContentRegistry) -> Self {
        Self {
            base: BulletType::new(speed, damage, registry),
            back_color: Pal::BULLET_YELLOW_BACK,
            front_color: Pal::BULLET_YELLOW,
            mix_color_from: Color::new(1.0, 1.0, 1.0, 0.0),
            mix_color_to: Color::new(1.0, 1.0, 1.0, 0.0),
            width: 5.0,
            height: 7.0,
            shrink_x: 0.0,
            shrink_y: 0.5,
            shrink_interp: |value| value,
            spin: 0.0,
            rotation_offset: 0.0,
            sprite: sprite.into(),
            back_sprite: None,
            back_region: String::new(),
            front_region: String::new(),
        }
    }
    pub fn load(&mut self) {
        self.back_region = self
            .back_sprite
            .clone()
            .unwrap_or_else(|| format!("{}-back", self.sprite));
        self.front_region = self.sprite.clone();
    }
    pub fn draw(
        &self,
        bullet: &Bullet,
        draw: &mut DrawList,
        region_exists: &impl Fn(&str) -> bool,
    ) {
        self.base.draw_trail(bullet, draw);
        let shrink = (self.shrink_interp)(1.0 - bullet.fin());
        let height = self.height * ((1.0 - self.shrink_y) + self.shrink_y * shrink);
        let width = self.width * ((1.0 - self.shrink_x) + self.shrink_x * shrink);
        let offset = -90.0
            + if self.spin != 0.0 {
                Mathf::random_seed_max(bullet.id as i64, 360.0) + bullet.time * self.spin
            } else {
                0.0
            }
            + self.rotation_offset;
        let mut mix = self.mix_color_from;
        mix.lerp(self.mix_color_to, bullet.fin());
        draw.mix = mix;
        if region_exists(&self.back_region) {
            draw.color = self.back_color;
            draw.sprite(
                &self.back_region,
                bullet.x,
                bullet.y,
                width,
                height,
                bullet.rotation() + offset,
            );
        }
        draw.color = self.front_color;
        draw.sprite(
            &self.front_region,
            bullet.x,
            bullet.y,
            width,
            height,
            bullet.rotation() + offset,
        );
        draw.reset();
    }
}
impl std::ops::Deref for BasicBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl std::ops::DerefMut for BasicBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
