// Source: core/src/mindustry/entities/bullet/SpaceLiquidBulletType.java
use super::{Bullet, BulletType};
use crate::{graphics::DrawList, type_::Liquid};

#[derive(Clone, Debug)]
pub struct SpaceLiquidBulletType {
    pub base: BulletType,
    pub orb_size: f32,
}

impl SpaceLiquidBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        let mut base = BulletType::new(3.5, 0.0, registry);
        base.collides = false;
        base.lifetime = 90.0;
        base.despawn_effect = "none".into();
        base.hit_effect = "none".into();
        base.smoke_effect = "none".into();
        base.shoot_effect = "none".into();
        base.drag = 0.002;
        base.hittable = false;
        Self {
            base,
            orb_size: 5.5,
        }
    }
}

impl SpaceLiquidBulletType {
    /// The optional liquid is the canonical registry lookup of Bullet.data.
    pub fn draw(&self, bullet: &Bullet, draw: &mut DrawList, liquid: Option<&Liquid>) {
        self.base.draw_trail(bullet, draw);
        let Some(liquid) = liquid else {
            return;
        };
        draw.color = liquid.color;
        let slope = 1.0 - (bullet.fin() - 0.5).abs() * 2.0;
        let inverse = slope - 1.0;
        let radius = (inverse * inverse * inverse + 1.0) * self.orb_size;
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
}

impl std::ops::Deref for SpaceLiquidBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl std::ops::DerefMut for SpaceLiquidBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
