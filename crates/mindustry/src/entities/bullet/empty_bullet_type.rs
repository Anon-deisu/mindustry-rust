// Source: core/src/mindustry/entities/bullet/EmptyBulletType.java
use super::BulletType;

#[derive(Clone, Debug)]
pub struct EmptyBulletType {
    pub base: BulletType,
}

impl EmptyBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(registry)
    }
}

impl EmptyBulletType {
    pub fn new(registry: &crate::content::ContentRegistry) -> Self {
        let mut base = BulletType::with_defaults(registry);
        base.hittable = false;
        base.collides_ground = false;
        base.collides_air = false;
        base.collides_tiles = false;
        base.speed = 0.0;
        base.keep_velocity = false;
        Self { base }
    }
}

impl std::ops::Deref for EmptyBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl std::ops::DerefMut for EmptyBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
