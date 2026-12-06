// Source: core/src/mindustry/entities/bullet/RailBulletType.java
use super::{Bullet, BulletType};
use crate::{
    TeamId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec2},
    },
    entities::damage_laser::{self, LineDamageContext},
};

pub trait RailEffectContext {
    /// A line effect retains its freshly allocated endpoint as Effect data.
    fn rail_effect(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
        endpoint: Option<Vec2>,
    );
}

#[derive(Clone, Debug)]
pub struct RailBulletType {
    pub base: BulletType,
    pub pierce_effect: String,
    pub point_effect: String,
    pub line_effect: String,
    pub end_effect: String,
    pub length: f32,
    pub point_effect_space: f32,
}

impl RailBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(registry)
    }
}

impl RailBulletType {
    pub fn new(registry: &crate::content::ContentRegistry) -> Self {
        let mut base = BulletType::with_defaults(registry);
        base.speed = 0.0;
        base.pierce_building = true;
        base.pierce = true;
        base.reflectable = false;
        base.hit_effect = "none".into();
        base.despawn_effect = "none".into();
        base.collides = false;
        base.keep_velocity = false;
        base.lifetime = 1.0;
        base.delay_frags = true;
        Self {
            base,
            pierce_effect: "hitBulletSmall".into(),
            point_effect: "none".into(),
            line_effect: "none".into(),
            end_effect: "none".into(),
            length: 100.0,
            point_effect_space: 20.0,
        }
    }

    pub fn calculate_range(&self) -> f32 {
        self.length
    }

    pub fn handle_pierce(
        &self,
        bullet: &mut Bullet,
        initial_health: f32,
        x: f32,
        y: f32,
        context: &mut impl RailEffectContext,
    ) {
        let subtract = Mathf::max_zero(initial_health * self.pierce_damage_factor);
        let distance = Mathf::max_zero(Angles::trnsx_xy(
            -bullet.rotation(),
            x - bullet.x,
            y - bullet.y,
        ));
        let x = bullet.x + Angles::trnsx(bullet.rotation(), distance);
        let y = bullet.y + Angles::trnsy(bullet.rotation(), distance);
        if bullet.damage <= 0.0 {
            bullet.fdata = java_min(bullet.fdata, Mathf::dst(bullet.x, bullet.y, x, y));
            return;
        }
        if bullet.damage > 0.0 {
            context.rail_effect(
                &self.pierce_effect,
                x,
                y,
                bullet.rotation(),
                Color::WHITE,
                None,
            );
        }
        bullet.damage -= java_min(bullet.damage, subtract);
        if bullet.damage <= 0.0 {
            bullet.fdata = java_min(bullet.fdata, Mathf::dst(bullet.x, bullet.y, x, y));
        }
    }

    /// The shared BulletType.init(Bullet) body runs before this subclass body.
    pub fn init_after_base(
        &self,
        bullet: &mut Bullet,
        context: &mut (impl LineDamageContext + RailEffectContext),
    ) -> std::io::Result<()> {
        bullet.fdata = self.length;
        damage_laser::collide_line(
            context,
            bullet,
            &self.base,
            bullet.x,
            bullet.y,
            bullet.rotation(),
            self.length,
            false,
            false,
            self.pierce_cap,
        )?;
        let result_length = bullet.fdata;
        let mut direction = Vec2::ZERO;
        direction.trns(bullet.rotation(), 1.0).nor();
        if self.point_effect != "none" {
            let mut distance = 0.0;
            while distance <= result_length {
                context.rail_effect(
                    &self.point_effect,
                    bullet.x + direction.x * distance,
                    bullet.y + direction.y * distance,
                    bullet.rotation(),
                    self.trail_color,
                    None,
                );
                distance += self.point_effect_space;
            }
        }
        let any = !bullet.collided.is_empty();
        if !any && self.end_effect != "none" {
            context.rail_effect(
                &self.end_effect,
                bullet.x + direction.x * result_length,
                bullet.y + direction.y * result_length,
                bullet.rotation(),
                self.hit_color,
                None,
            );
        }
        if self.line_effect != "none" {
            let mut endpoint = Vec2::new(bullet.x, bullet.y);
            endpoint.mul_add(direction, result_length);
            context.rail_effect(
                &self.line_effect,
                bullet.x,
                bullet.y,
                bullet.rotation(),
                self.hit_color,
                Some(endpoint),
            );
        }
        Ok(())
    }

    pub fn test_collision(&self, bullet_team: TeamId, building_team: TeamId) -> bool {
        bullet_team != building_team
    }

    pub fn hit_tile(
        &self,
        bullet: &mut Bullet,
        x: f32,
        y: f32,
        initial_health: f32,
        context: &mut impl RailEffectContext,
    ) {
        self.handle_pierce(bullet, initial_health, x, y, context);
    }
}

// Java Math.min propagates NaN, including infinity * zero in the pierce factor.
fn java_min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else {
        a.min(b)
    }
}

impl std::ops::Deref for RailBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl std::ops::DerefMut for RailBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
