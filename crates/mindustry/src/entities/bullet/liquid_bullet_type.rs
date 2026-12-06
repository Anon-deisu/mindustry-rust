// Source: core/src/mindustry/entities/bullet/LiquidBulletType.java
use super::{Bullet, BulletType};
use crate::{
    ctype::ContentRef,
    arc::{graphics::Color, math::Mathf},
    graphics::DrawList,
    type_::Liquid,
};
#[derive(Clone, Debug)]
pub struct LiquidBulletType {
    pub base: BulletType,
    pub liquid: Option<ContentRef>,
    pub puddle_size: f32,
    pub orb_size: f32,
    pub boil_time: f32,
}
impl LiquidBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(None, registry)
    }
}
impl LiquidBulletType {
    pub fn new(liquid: Option<&Liquid>, registry: &crate::content::ContentRegistry) -> Self {
        let mut base = BulletType::new(3.5, 0.0, registry);
        if let Some(liquid) = liquid {
            base.status = Some(liquid.effect.clone());
            base.hit_color = liquid.color;
            base.light_color = liquid.light_color;
            base.light_opacity = liquid.light_color.a;
        }
        base.ammo_multiplier = 1.0;
        base.lifetime = 34.0;
        base.status_duration = 120.0;
        base.despawn_effect = "none".into();
        base.hit_effect = "hitLiquid".into();
        base.smoke_effect = "none".into();
        base.shoot_effect = "none".into();
        base.drag = 0.001;
        base.knockback = 0.55;
        base.display_ammo_multiplier = false;
        Self {
            base,
            liquid: liquid.map(|value| value.reference()),
            puddle_size: 6.0,
            orb_size: 3.0,
            boil_time: 5.0,
        }
    }
    pub fn draw(
        &self,
        bullet: &Bullet,
        draw: &mut DrawList,
        liquid: &Liquid,
        environment_heat: f32,
    ) {
        self.base.draw_trail(bullet, draw);
        draw.color = liquid.color;
        let radius = if liquid.will_boil(environment_heat) {
            let mut gas = liquid.gas_color;
            gas.a = 0.4;
            draw.color.lerp(
                gas,
                bullet.time / Mathf::random_seed_max(bullet.id as i64, self.boil_time),
            );
            self.orb_size * (bullet.fin() * 1.1 + 1.0)
        } else {
            draw.color.lerp(Color::WHITE, (1.0 - bullet.fin()) / 100.0);
            self.orb_size
        };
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
impl std::ops::Deref for LiquidBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl std::ops::DerefMut for LiquidBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
