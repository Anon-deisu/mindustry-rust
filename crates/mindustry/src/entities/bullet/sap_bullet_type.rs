// Source: core/src/mindustry/entities/bullet/SapBulletType.java
use super::{Bullet, BulletPositionData, BulletTargetRef, BulletType};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
    },
    entities::damage_laser::{self, LineDamageContext},
    graphics::{DrawList, Drawf, Lod, Pal, draw::RegionSource},
};
use std::io;

pub trait SapContext: LineDamageContext {
    fn sap_heal_owner(&mut self, bullet: &Bullet, amount: f32) -> io::Result<()>;
}

#[derive(Clone, Debug)]
pub struct SapBulletType {
    pub base: BulletType,
    pub length: f32,
    pub length_rand: f32,
    pub sap_strength: f32,
    pub color: Color,
    pub width: f32,
    pub sprite: String,
    pub laser_region: String,
    pub laser_end_region: String,
}

impl Default for SapBulletType {
    fn default() -> Self {
        Self::new()
    }
}

impl SapBulletType {
    pub fn new() -> Self {
        let mut base = BulletType::default();
        base.speed = 0.0;
        base.despawn_effect = "none".into();
        base.pierce = true;
        base.collides = false;
        base.hit_size = 0.0;
        base.hittable = false;
        base.hit_effect = "hitLiquid".into();
        base.status = crate::content::StatusEffects::SAPPED;
        base.light_color = Pal::SAP;
        base.light_opacity = 0.6;
        base.status_duration = 60.0 * 3.0;
        base.impact = true;
        Self {
            base,
            length: 100.0,
            length_rand: 0.0,
            sap_strength: 0.5,
            color: Color::WHITE,
            width: 0.4,
            sprite: "laser".into(),
            laser_region: String::new(),
            laser_end_region: String::new(),
        }
    }

    pub fn load(&mut self) {
        self.laser_region = self.sprite.clone();
        self.laser_end_region = format!("{}-end", self.sprite);
    }

    pub fn calculate_range(&self) -> f32 {
        Mathf::max(self.length, self.max_range)
    }

    /// `length` is Mathf.random(self.length, self.length + self.length_rand).
    pub fn init_after_base(
        &self,
        bullet: &mut Bullet,
        length: f32,
        context: &mut impl SapContext,
    ) -> io::Result<()> {
        let Some(target) = damage_laser::linecast(
            context, bullet, &self.base, bullet.x, bullet.y, bullet.rotation(), length,
        ) else {
            let mut endpoint = Vec2::ZERO;
            endpoint.trns(bullet.rotation(), length);
            endpoint.x += bullet.x;
            endpoint.y += bullet.y;
            bullet.data_position = Some(BulletPositionData::Position(endpoint));
            return Ok(());
        };
        bullet.data_position = Some(BulletPositionData::Target(target.clone()));
        let health = context.resolve_target(&target).health;
        let result = Mathf::max_zero(Mathf::min(health, self.damage));
        context.sap_heal_owner(bullet, result * self.sap_strength)?;
        match &target {
            BulletTargetRef::Unit(reference) => {
                let position = context.resolve_target(&target).position;
                context.unit_collision(reference, bullet, position.x, position.y)?;
                let position = context.resolve_target(&target).position;
                bullet.collision(&self.base, context, reference, position.x, position.y)?;
            }
            BulletTargetRef::Building(reference) => {
                if context.building_collides(bullet, reference) {
                    context.building_collision(bullet, reference)?;
                    let position = context.resolve_target(&target).position;
                    context.hit(bullet, &self.base, position.x, position.y)?;
                }
            }
        }
        Ok(())
    }


    pub fn draw(
        &self,
        bullet: &Bullet,
        draw: &mut DrawList,
        mut endpoint: Vec2,
        regions: &impl RegionSource,
        lod: &Lod,
    ) {
        endpoint.lerp(Vec2::new(bullet.x, bullet.y), bullet.fin());
        let fout = 1.0 - bullet.fin();
        draw.color = self.color;
        Drawf::laser_edge(
            draw,
            &regions.region(&self.laser_region),
            &regions.region(&self.laser_end_region),
            bullet.x,
            bullet.y,
            endpoint.x,
            endpoint.y,
            self.width * fout,
            lod,
        );
        draw.reset();
        Drawf::light_line(
            draw,
            bullet.x,
            bullet.y,
            endpoint.x,
            endpoint.y,
            15.0 * fout,
            self.light_color,
            self.light_opacity,
        );
    }
}

impl std::ops::Deref for SapBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl std::ops::DerefMut for SapBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
