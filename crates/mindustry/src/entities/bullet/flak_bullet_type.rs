// Source: core/src/mindustry/entities/bullet/FlakBulletType.java
use super::BasicBulletType;
#[derive(Clone, Debug)]
pub struct FlakBulletType {
    pub basic: BasicBulletType,
    pub explode_range: f32,
    pub explode_delay: f32,
    pub flak_delay: f32,
    pub flak_interval: f32,
}
impl FlakBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(1.0, 1.0, registry)
    }
}
impl FlakBulletType {
    pub fn new(speed: f32, damage: f32, registry: &crate::content::ContentRegistry) -> Self {
        let mut basic = BasicBulletType::with_sprite(speed, damage, "shell", registry);
        basic.splash_damage = 15.0;
        basic.splash_damage_radius = 34.0;
        basic.hit_effect = "flakExplosionBig".into();
        basic.width = 8.0;
        basic.height = 10.0;
        basic.collides_ground = false;
        Self {
            basic,
            explode_range: 30.0,
            explode_delay: 5.0,
            flak_delay: 0.0,
            flak_interval: 6.0,
        }
    }
}
impl std::ops::Deref for FlakBulletType {
    type Target = BasicBulletType;
    fn deref(&self) -> &Self::Target {
        &self.basic
    }
}
impl std::ops::DerefMut for FlakBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.basic
    }
}
