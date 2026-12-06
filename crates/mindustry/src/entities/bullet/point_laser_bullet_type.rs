// Source: core/src/mindustry/entities/bullet/PointLaserBulletType.java
use super::{Bullet, BulletType};
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Mathf, geom::Rect},
    },
    core::World,
    entities::damage_laser::LineDamageContext,
    graphics::{DrawList, Drawf, Lod, Trail, draw::RegionSource},
};
use std::io;

pub trait PointLaserContext: LineDamageContext {
    fn point_laser_building_at(&self, x: i32, y: i32) -> Option<crate::world::BuildingRef>;
    fn point_laser_units(&self, team: crate::TeamId, rect: Rect) -> Vec<crate::entities::UnitRef>;
    fn point_laser_unit_collides(&self, unit: &crate::entities::UnitRef, air: bool, ground: bool) -> bool;
    fn point_laser_unit_collision(
        &mut self,
        unit: &crate::entities::UnitRef,
        bullet: &mut Bullet,
        x: f32,
        y: f32,
    ) -> io::Result<()>;
    fn point_laser_chance_delta(&mut self, chance: f32, delta: f32) -> bool;
    fn point_laser_random_range(&mut self, range: f32) -> f32;
    fn point_laser_effect(&mut self, name: &str, x: f32, y: f32, rotation: f32, color: Color);
    fn point_laser_spawn(
        &mut self,
        bullet: &Bullet,
        bullet_type: ContentId,
        x: f32,
        y: f32,
        angle: f32,
    ) -> io::Result<()>;
    fn point_laser_shake(&mut self, x: f32, y: f32, shake: f32);
}

#[derive(Clone, Debug)]
pub struct PointLaserBulletType {
    pub base: BulletType,
    pub sprite: String,
    pub color: Color,
    pub beam_effect: String,
    pub beam_effect_interval: f32,
    pub beam_effect_size: f32,
    pub osc_scl: f32,
    pub osc_mag: f32,
    pub damage_interval: f32,
    pub shake: f32,
}

impl PointLaserBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(registry)
    }
}

impl PointLaserBulletType {
    pub fn new(registry: &crate::content::ContentRegistry) -> Self {
        let mut base = BulletType::with_defaults(registry);
        base.remove_after_pierce = false;
        base.speed = 0.0;
        base.despawn_effect = "none".into();
        base.lifetime = 20.0;
        base.impact = true;
        base.keep_velocity = false;
        base.collides = false;
        base.pierce = true;
        base.hittable = false;
        base.absorbable = false;
        base.optimal_life_fract = 0.5;
        base.shoot_effect = "none".into();
        base.smoke_effect = "none".into();
        base.draw_size = 1000.0;
        Self {
            base,
            sprite: "point-laser".into(),
            color: Color::WHITE,
            beam_effect: "colorTrail".into(),
            beam_effect_interval: 3.0,
            beam_effect_size: 3.5,
            osc_scl: 2.0,
            osc_mag: 0.3,
            damage_interval: 5.0,
            shake: 0.0,
        }
    }

    pub fn continuous_damage(&self) -> f32 {
        self.damage / self.damage_interval * 60.0
    }
    pub fn estimate_dps(&self) -> f32 {
        self.damage * 100.0 / self.damage_interval * 3.0
    }

    pub fn draw(
        &self,
        bullet: &Bullet,
        draw: &mut DrawList,
        time: f32,
        regions: &impl RegionSource,
        lod: &Lod,
    ) {
        self.base.draw_trail(bullet, draw);
        draw.color = self.color;
        Drawf::laser_edge(
            draw,
            &regions.region(&self.sprite),
            &regions.region(&format!("{}-end", self.sprite)),
            bullet.x,
            bullet.y,
            bullet.aim_x,
            bullet.aim_y,
            fslope(bullet) * (1.0 - self.osc_mag + Mathf::absin(time, self.osc_scl, self.osc_mag)),
            lod,
        );
        draw.reset();
    }

    /// Replaces BulletType.update; no homing/weaving or muzzle-position trail.
    pub fn update(
        &self,
        bullet: &mut Bullet,
        context: &mut impl PointLaserContext,
        time: f32,
        delta: f32,
        headless: bool,
    ) -> io::Result<()> {
        self.update_trail(bullet, time, delta, headless);
        self.update_trail_effects(bullet, context, time, delta);
        self.update_bullet_interval(bullet, context, time)?;
        if timer(bullet, 0, self.damage_interval, time) {
            self.collide_point(bullet, context)?;
        }
        if timer(bullet, 1, self.beam_effect_interval, time) {
            context.point_laser_effect(
                &self.beam_effect,
                bullet.aim_x,
                bullet.aim_y,
                self.beam_effect_size * fslope(bullet),
                self.hit_color,
            );
        }
        if self.shake > 0.0 {
            context.point_laser_shake(bullet.x, bullet.y, self.shake);
        }
        Ok(())
    }

    pub fn update_trail(&self, bullet: &mut Bullet, time: f32, delta: f32, headless: bool) {
        if !headless && self.trail_length > 0 {
            let width = fslope(bullet)
                * (1.0
                    - if self.trail_sin_mag > 0.0 {
                        Mathf::absin(time, self.trail_sin_scl, self.trail_sin_mag)
                    } else {
                        0.0
                    });
            let trail = bullet
                .trail
                .get_or_insert_with(|| Trail::new(self.trail_length));
            trail.length = self.trail_length;
            trail.update_width(bullet.aim_x, bullet.aim_y, width, delta);
        }
    }

    pub fn update_trail_effects(
        &self,
        bullet: &mut Bullet,
        context: &mut impl PointLaserContext,
        time: f32,
        delta: f32,
    ) {
        if self.trail_chance > 0.0 && context.point_laser_chance_delta(self.trail_chance, delta) {
            self.trail_effect(bullet, context);
        }
        // Deliberately shares timer 0 with the damage interval, as upstream does.
        if self.trail_interval > 0.0 && bullet.timer(0, self.trail_interval, time) {
            self.trail_effect(bullet, context);
        }
    }

    fn trail_effect(&self, bullet: &Bullet, context: &mut impl PointLaserContext) {
        let rotation = if self.trail_rotation {
            Mathf::angle(bullet.aim_x - bullet.x, bullet.aim_y - bullet.y)
        } else {
            self.trail_param * fslope(bullet)
        };
        context.point_laser_effect(
            &self.base.trail_effect,
            bullet.aim_x,
            bullet.aim_y,
            rotation,
            self.trail_color,
        );
    }

    pub fn update_bullet_interval(
        &self,
        bullet: &mut Bullet,
        context: &mut impl PointLaserContext,
        time: f32,
    ) -> io::Result<()> {
        if let Some(id) = self.interval_bullet {
            if bullet.time >= self.interval_delay && timer(bullet, 2, self.bullet_interval, time) {
                let rotation = bullet.rotation();
                for i in 0..self.interval_bullets {
                    let angle = rotation
                        + context.point_laser_random_range(self.interval_random_spread)
                        + self.interval_angle
                        + (i as f32 - (self.interval_bullets as f32 - 1.0) / 2.0)
                            * self.interval_spread;
                    context.point_laser_spawn(bullet, id, bullet.aim_x, bullet.aim_y, angle)?;
                }
            }
        }
        Ok(())
    }

    // Source: core/src/mindustry/entities/Damage.java (collidePoint)
    pub fn collide_point(
        &self,
        bullet: &mut Bullet,
        context: &mut impl PointLaserContext,
    ) -> io::Result<()> {
        let (x, y) = (bullet.aim_x, bullet.aim_y);
        let team = bullet.team;
        if self.collides_ground {
            if let Some(building) = context.point_laser_building_at(World::to_tile(x), World::to_tile(y)) {
                if bullet.damage > 0.0 {
                    let reference = crate::entities::comp::bullet_comp::BulletPositionData::Building(building.clone());
                    let target = context.resolve_target(&reference);
                    let health = target.health.unwrap();
                    if target.team != Some(team)
                        && context.building_collides_ref(bullet, &building)
                    {
                        context.building_collision_ref(bullet, &building)?;
                        context.hit(bullet, &self.base, x, y)?;
                    }
                    if context.type_test_collision_ref(bullet, &building) {
                        context.hit_tile_ref(
                            bullet,
                            &self.base,
                            &building,
                            x,
                            y,
                            health,
                            false,
                        )?;
                    }
                }
            }
        }
        for unit in context.point_laser_units(team, Rect::new(x - 0.5, y - 0.5, 1.0, 1.0)) {
            if context.point_laser_unit_collides(&unit, self.collides_air, self.collides_ground) {
                context.point_laser_unit_collision(&unit, bullet, x, y)?;
                bullet.collision_ref(&self.base, context, &unit, x, y)?;
            }
        }
        Ok(())
    }
}

fn fslope(bullet: &Bullet) -> f32 {
    (0.5 - (bullet.fin() - 0.5).abs()) * 2.0
}

fn timer(bullet: &mut Bullet, index: usize, interval: f32, time: f32) -> bool {
    let due = time - bullet.timers[index] >= interval || time < bullet.timers[index];
    if due {
        bullet.timers[index] = time;
    }
    due
}

impl std::ops::Deref for PointLaserBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl std::ops::DerefMut for PointLaserBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
