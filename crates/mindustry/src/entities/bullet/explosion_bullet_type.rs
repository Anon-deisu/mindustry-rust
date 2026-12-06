// Source: core/src/mindustry/entities/bullet/ExplosionBulletType.java
use super::BulletType;

/// A non-drawing projectile that makes an explosion and disappears instantly.
#[derive(Clone, Debug)]
pub struct ExplosionBulletType {
    pub base: BulletType,
}

impl ExplosionBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        let mut base = BulletType::with_defaults(registry);
        base.hittable = false;
        base.lifetime = 1.0;
        base.speed = 0.0;
        base.range_override = 20.0;
        base.shoot_effect = "massiveExplosion".into();
        base.instant_disappear = true;
        base.scaled_splash_damage = true;
        base.kill_shooter = true;
        base.collides = false;
        base.keep_velocity = false;
        Self { base }
    }
}

impl ExplosionBulletType {
    pub fn new(splash_damage: f32, splash_damage_radius: f32, registry: &crate::content::ContentRegistry) -> Self {
        let mut result = Self::with_defaults(registry);
        result.splash_damage = splash_damage;
        result.splash_damage_radius = splash_damage_radius;
        result.range_override = result.range_override.max(splash_damage_radius * 2.0 / 3.0);
        result
    }
}

impl std::ops::Deref for ExplosionBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl std::ops::DerefMut for ExplosionBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
