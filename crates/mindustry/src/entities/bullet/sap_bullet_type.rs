// Source: core/src/mindustry/entities/bullet/SapBulletType.java
use super::{Bullet, BulletTarget, BulletType};
use crate::{
    TeamId,
    arc::{
        graphics::Color,
        math::{
            Mathf, Vec2,
            geom::{Geometry, Rect},
        },
    },
    core::World,
    entities::damage_laser::LineDamageContext,
    graphics::{DrawList, Drawf, Lod, Pal, draw::RegionSource},
};
use std::io;

#[derive(Clone, Copy)]
pub struct SapUnit {
    pub target: BulletTarget,
    pub hitbox: Rect,
    pub check_target: bool,
    pub targetable: bool,
}

pub trait SapContext: LineDamageContext {
    fn sap_units(&self, team: TeamId, rect: Rect, air: bool, ground: bool) -> Vec<SapUnit>;
    fn sap_heal_owner(&mut self, bullet: &Bullet, amount: f32) -> io::Result<()>;
    /// Capture the canonical live target reference, or the unhit endpoint.
    fn sap_set_target(&mut self, bullet: &mut Bullet, target: Option<BulletTarget>, endpoint: Vec2);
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
        }
    }

    pub fn calculate_range(&self) -> f32 {
        self.length.max(self.max_range)
    }

    /// `length` is Mathf.random(self.length, self.length + self.length_rand).
    pub fn init_after_base(
        &self,
        bullet: &mut Bullet,
        length: f32,
        context: &mut impl SapContext,
    ) -> io::Result<()> {
        let mut vector = Vec2::ZERO;
        vector.trns(bullet.rotation(), length);
        let endpoint = Vec2::new(bullet.x + vector.x, bullet.y + vector.y);
        let target = self.linecast(bullet, endpoint, context);
        context.sap_set_target(bullet, target.map(|(target, _)| target), endpoint);
        if let Some((target, unit)) = target {
            let result = target.health.unwrap().min(self.damage).max(0.0);
            context.sap_heal_owner(bullet, result * self.sap_strength)?;
            let position = target.position;
            if unit {
                context.unit_collision(target.id, bullet, position.x, position.y)?;
                bullet.collision(&self.base, context, target, position.x, position.y)?;
            } else if context.building_collides(bullet, target.id) {
                context.building_collision(bullet, target.id)?;
                context.hit(bullet, &self.base, position.x, position.y)?;
            }
        }
        Ok(())
    }

    // Source: core/src/mindustry/entities/Damage.java (linecast)
    fn linecast(
        &self,
        bullet: &Bullet,
        endpoint: Vec2,
        context: &impl SapContext,
    ) -> Option<(BulletTarget, bool)> {
        let mut building = None;
        if self.collides_ground {
            World::raycast(
                World::to_tile(bullet.x),
                World::to_tile(bullet.y),
                World::to_tile(endpoint.x),
                World::to_tile(endpoint.y),
                |x, y| {
                    if let Some(other) = context.building_at(x, y) {
                        if other.target.team != Some(bullet.team) {
                            building = Some(other.target);
                            return true;
                        }
                    }
                    false
                },
            );
        }
        let mut rect = Rect::new(
            bullet.x,
            bullet.y,
            endpoint.x - bullet.x,
            endpoint.y - bullet.y,
        );
        rect.normalize().grow(6.0);
        let mut unit: Option<BulletTarget> = None;
        for other in context.sap_units(bullet.team, rect, self.collides_air, self.collides_ground) {
            if unit.is_some_and(|current| {
                Mathf::dst2(
                    bullet.x,
                    bullet.y,
                    other.target.position.x,
                    other.target.position.y,
                ) > Mathf::dst2(bullet.x, bullet.y, current.position.x, current.position.y)
            }) || !other.check_target
                || !other.targetable
            {
                continue;
            }
            let mut hitbox = other.hitbox;
            hitbox.grow(6.0);
            if Geometry::raycast_rect(bullet.x, bullet.y, endpoint.x, endpoint.y, hitbox).is_some()
            {
                unit = Some(other.target);
            }
        }
        match (building, unit) {
            (Some(building), Some(unit)) => {
                if Mathf::dst2(bullet.x, bullet.y, building.position.x, building.position.y)
                    <= Mathf::dst2(bullet.x, bullet.y, unit.position.x, unit.position.y)
                {
                    Some((building, false))
                } else {
                    Some((unit, true))
                }
            }
            (Some(building), None) => Some((building, false)),
            (None, Some(unit)) => Some((unit, true)),
            (None, None) => None,
        }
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
            &regions.region(&self.sprite),
            &regions.region(&format!("{}-end", self.sprite)),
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
