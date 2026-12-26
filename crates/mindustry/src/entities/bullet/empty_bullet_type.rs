// Source: core/src/mindustry/entities/bullet/EmptyBulletType.java
use super::BulletType;

#[derive(Clone, Debug)]
pub struct EmptyBulletType {
    pub base: BulletType,
}

impl Default for EmptyBulletType {
    fn default() -> Self {
        Self::new()
    }
}

impl EmptyBulletType {
    pub fn new() -> Self {
        let mut base = BulletType::default();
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
