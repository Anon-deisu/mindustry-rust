// Source: core/src/mindustry/entities/bullet/MultiBulletType.java
use super::BulletType;
use crate::{ContentId, entities::BulletSpawn};
use std::io;

#[derive(Clone, Debug)]
pub struct MultiBulletType {
    pub base: BulletType,
    pub bullets: Vec<ContentId>,
    pub repeat: i32,
}

impl MultiBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(Vec::new(), registry)
    }
}

impl MultiBulletType {
    pub fn new(bullets: Vec<ContentId>, registry: &crate::content::ContentRegistry) -> Self {
        Self::with_repeat(1, bullets, registry)
    }
    pub fn with_repeat(repeat: i32, bullets: Vec<ContentId>, registry: &crate::content::ContentRegistry) -> Self {
        Self {
            base: BulletType::with_defaults(registry),
            bullets,
            repeat,
        }
    }

    pub fn estimate_dps(&self, mut estimate: impl FnMut(ContentId) -> f32) -> f32 {
        // The original estimate intentionally does not multiply by repeat.
        self.bullets.iter().map(|&id| estimate(id)).sum()
    }

    pub fn calculate_range(&self, mut calculate: impl FnMut(ContentId) -> f32) -> f32 {
        let mut result: f32 = 0.0;
        for &id in &self.bullets {
            let range = calculate(id);
            result = if result.is_nan() || range.is_nan() {
                f32::NAN
            } else {
                result.max(range)
            };
        }
        result
    }

    /// Dispatch before the base create body: this type allocates no projectile.
    pub fn create<T>(
        &self,
        request: &BulletSpawn,
        mut create: impl FnMut(BulletSpawn) -> io::Result<Option<T>>,
    ) -> io::Result<Option<T>> {
        let mut last = None;
        for _ in 0..self.repeat {
            for &id in &self.bullets {
                let mut child = request.clone();
                child.bullet_type = id;
                child.angle += self.angle_offset;
                last = create(child)?;
            }
        }
        Ok(last)
    }
}

impl std::ops::Deref for MultiBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl std::ops::DerefMut for MultiBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
