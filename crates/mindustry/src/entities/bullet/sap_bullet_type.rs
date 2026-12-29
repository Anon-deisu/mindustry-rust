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
    entities::{
        UnitRef, comp::bullet_comp::BulletPositionData, damage_laser::LineDamageContext,
    },
    graphics::{DrawList, Drawf, Lod, Pal, draw::RegionSource},
};
use std::io;

#[derive(Clone)]
pub struct SapUnit {
    pub reference: UnitRef,
    pub target: BulletTarget,
    pub hitbox: Rect,
    pub check_target: bool,
    pub targetable: bool,
}

pub trait SapContext: LineDamageContext {
    fn sap_units(&self, team: TeamId, rect: Rect, air: bool, ground: bool) -> Vec<SapUnit>;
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
        let target = self.linecast(bullet, vector, endpoint, context);
        bullet.data_position = Some(target.clone());
        if !matches!(target, BulletPositionData::Position(_)) {
            let health = context.resolve_target(&target).health.unwrap();
            let result = health.min(self.damage).max(0.0);
            context.sap_heal_owner(bullet, result * self.sap_strength)?;
        }
        match &target {
            BulletPositionData::Unit(reference) => {
                let position = context.resolve_target(&target).position;
                context.unit_collision(reference, bullet, position.x, position.y)?;
                let position = context.resolve_target(&target).position;
                bullet.collision(&self.base, context, reference, position.x, position.y)?;
            }
            BulletPositionData::Building(reference) => {
                if context.building_collides(bullet, reference) {
                    context.building_collision(bullet, reference)?;
                    let position = context.resolve_target(&target).position;
                    context.hit(bullet, &self.base, position.x, position.y)?;
                }
            }
            BulletPositionData::Position(_) => {}
        }
        Ok(())
    }

    // Source: core/src/mindustry/entities/Damage.java (linecast)
    fn linecast(
        &self,
        bullet: &Bullet,
        vector: Vec2,
        endpoint: Vec2,
        context: &impl SapContext,
    ) -> BulletPositionData {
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
                            building = Some(other);
                            return true;
                        }
                    }
                    false
                },
            );
        }
        let mut rect = Rect::new(bullet.x, bullet.y, vector.x, vector.y);
        rect.normalize().grow(6.0);
        let mut unit: Option<SapUnit> = None;
        for other in context.sap_units(bullet.team, rect, self.collides_air, self.collides_ground) {
            if unit.as_ref().is_some_and(|current| {
                Mathf::dst2(
                    bullet.x,
                    bullet.y,
                    other.target.position.x,
                    other.target.position.y,
                ) > Mathf::dst2(
                    bullet.x,
                    bullet.y,
                    current.target.position.x,
                    current.target.position.y,
                )
            }) || !other.check_target
                || !other.targetable
            {
                continue;
            }
            let mut hitbox = other.hitbox;
            hitbox.grow(6.0);
            if Geometry::raycast_rect(bullet.x, bullet.y, endpoint.x, endpoint.y, hitbox).is_some()
            {
                unit = Some(other);
            }
        }
        match (building, unit) {
            (Some(building), Some(unit)) => {
                let b = building.target.position;
                let u = unit.target.position;
                if Mathf::dst2(bullet.x, bullet.y, b.x, b.y)
                    <= Mathf::dst2(bullet.x, bullet.y, u.x, u.y) {
                    BulletPositionData::Building(building.reference)
                } else {
                    BulletPositionData::Unit(unit.reference)
                }
            }
            (Some(building), None) => BulletPositionData::Building(building.reference),
            (None, Some(unit)) => BulletPositionData::Unit(unit.reference),
            (None, None) => BulletPositionData::Position(endpoint),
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
