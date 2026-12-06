// Source: core/src/mindustry/entities/bullet/BombBulletType.java
use super::BasicBulletType;
#[derive(Clone, Debug)]
pub struct BombBulletType {
    pub basic: BasicBulletType,
}
impl BombBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(1.0, 1.0, registry)
    }
}
impl BombBulletType {
    pub fn new(damage: f32, radius: f32, registry: &crate::content::ContentRegistry) -> Self {
        Self::with_sprite(damage, radius, "shell", registry)
    }
    pub fn with_sprite(damage: f32, radius: f32, sprite: impl Into<String>, registry: &crate::content::ContentRegistry) -> Self {
        let mut basic = BasicBulletType::with_sprite(0.7, 0.0, sprite, registry);
        basic.splash_damage_radius = radius;
        basic.splash_damage = damage;
        basic.collides_tiles = false;
        basic.collides = false;
        basic.shrink_y = 0.7;
        basic.lifetime = 30.0;
        basic.drag = 0.05;
        basic.keep_velocity = false;
        basic.collides_air = false;
        basic.hit_sound = "explosion".into();
        Self { basic }
    }
}
impl std::ops::Deref for BombBulletType {
    type Target = BasicBulletType;
    fn deref(&self) -> &Self::Target {
        &self.basic
    }
}
impl std::ops::DerefMut for BombBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.basic
    }
}
