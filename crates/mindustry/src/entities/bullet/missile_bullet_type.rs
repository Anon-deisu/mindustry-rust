// Source: core/src/mindustry/entities/bullet/MissileBulletType.java
use super::BasicBulletType;
use crate::graphics::Pal;
#[derive(Clone, Debug)]
pub struct MissileBulletType {
    pub basic: BasicBulletType,
}
impl Default for MissileBulletType {
    fn default() -> Self {
        Self::new(1.0, 1.0)
    }
}
impl MissileBulletType {
    pub fn new(speed: f32, damage: f32) -> Self {
        Self::with_sprite(speed, damage, "missile")
    }
    pub fn with_sprite(speed: f32, damage: f32, sprite: impl Into<String>) -> Self {
        let mut basic = BasicBulletType::with_sprite(speed, damage, sprite);
        basic.back_color = Pal::MISSILE_YELLOW_BACK;
        basic.front_color = Pal::MISSILE_YELLOW;
        basic.homing_power = 0.08;
        basic.shrink_y = 0.0;
        basic.width = 8.0;
        basic.height = 8.0;
        basic.hit_sound = "explosion".into();
        basic.trail_chance = 0.2;
        basic.lifetime = 52.0;
        Self { basic }
    }
}
impl std::ops::Deref for MissileBulletType {
    type Target = BasicBulletType;
    fn deref(&self) -> &Self::Target {
        &self.basic
    }
}
impl std::ops::DerefMut for MissileBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.basic
    }
}
