// Source: core/src/mindustry/entities/abilities/ShieldArcAbility.java
use std::cell::Cell;
use super::{
    AbilityData, AbilityUnit, AbilityWorld, ShieldEffectData, StatusFieldUnit, StatusFieldWorld,
    energy_field_ability::arc,
};
use crate::{
    EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec2},
    },
    entities::UnitRef,
    graphics::{
        draw::{DrawList, RegionSource},
        layer::Layer,
    },
};

#[derive(Clone, Debug)]
pub struct ArcShieldBullet {
    pub id: EntityId,
    pub team: TeamId,
    pub x: f32,
    pub y: f32,
    pub delta_x: f32,
    pub delta_y: f32,
    pub vel_x: f32,
    pub vel_y: f32,
    pub absorbable: bool,
    pub reflectable: bool,
    pub damage: f32,
    pub shield_damage: f32,
    pub lifetime: f32,
}
#[derive(Clone, Debug)]
pub struct ArcShieldUnit {
    pub reference: UnitRef,
    pub team: TeamId,
    pub x: f32,
    pub y: f32,
    pub delta_x: f32,
    pub delta_y: f32,
    pub vel_x: f32,
    pub vel_y: f32,
    pub targetable: bool,
    pub missile: bool,
    pub flying: bool,
    pub health: f32,
}
pub trait ShieldArcWorld: StatusFieldWorld {
    fn arc_bullets(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<ArcShieldBullet>;
    fn arc_enemies(
        &self,
        owner: &Self::Unit,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> Vec<ArcShieldUnit>;
    fn arc_unit(&self, owner: &Self::Unit, target: &UnitRef) -> ArcShieldUnit;
    fn reflect_bullet(
        &mut self,
        owner: &Self::Unit,
        id: EntityId,
        x: f32,
        y: f32,
        vel_x: f32,
        vel_y: f32,
        time: f32,
        building_damage: Option<f32>,
    );
    fn missile_safe_death(
        &mut self,
        owner: &mut Self::Unit,
        target: &UnitRef,
    ) -> std::io::Result<()>;
    /// Unit.move obeys the target's collision component; this is not a raw position write.
    fn push_arc_unit(
        &mut self,
        owner: &mut Self::Unit,
        target: &UnitRef,
        x: f32,
        y: f32,
        stop_velocity: bool,
    ) -> (f32, f32);
    fn arc_unit_damage_multiplier(&self, team: TeamId) -> f32;
    fn arc_team_color(&self, team: TeamId) -> Color;
    fn arc_chance(&mut self, chance: f64) -> bool;
}
#[derive(Clone, Debug)]
pub struct ShieldArcAbility {
    pub base: AbilityData,
    pub radius: f32,
    pub regen: f32,
    pub max: f32,
    pub cooldown: f32,
    pub angle: f32,
    pub angle_offset: f32,
    pub x: f32,
    pub y: f32,
    pub when_shooting: bool,
    pub width: f32,
    pub chance_deflect: f32,
    pub reflect_building_damage: f32,
    pub reflect_vel: f32,
    pub reflect_time: f32,
    pub deflect_sound: String,
    pub break_sound: String,
    pub hit_sound: String,
    pub hit_sound_volume: f32,
    pub missile_unit_multiplier: f32,
    pub draw_arc: bool,
    pub region: Option<String>,
    pub color: Option<Color>,
    pub offset_region: bool,
    pub push_units: bool,
    pub push_diff_layer: bool,
    pub push_effect: String,
    pub width_scale: Cell<f32>,
    pub alpha: Cell<f32>,
}
impl Default for ShieldArcAbility {
    fn default() -> Self {
        Self {
            base: AbilityData::default(),
            radius: 60.0,
            regen: 0.1,
            max: 200.0,
            cooldown: 300.0,
            angle: 80.0,
            angle_offset: 0.0,
            x: 0.0,
            y: 0.0,
            when_shooting: true,
            width: 6.0,
            chance_deflect: -1.0,
            reflect_building_damage: 1.0,
            reflect_vel: 1.0,
            reflect_time: 0.5,
            deflect_sound: "none".into(),
            break_sound: "shieldBreakSmall".into(),
            hit_sound: "shieldHit".into(),
            hit_sound_volume: 0.12,
            missile_unit_multiplier: 2.0,
            draw_arc: true,
            region: None,
            color: None,
            offset_region: false,
            push_units: true,
            push_diff_layer: true,
            push_effect: "circleColorSpark".into(),
            width_scale: Cell::new(0.0),
            alpha: Cell::new(0.0),
        }
    }
}
impl ShieldArcAbility {
    pub fn scaled_max(&self, unit: &impl AbilityUnit, world: &impl AbilityWorld) -> f32 {
        self.max * world.unit_health_multiplier(unit.team())
    }
    pub fn created(&self, unit: &impl AbilityUnit, world: &impl AbilityWorld) {
        self.base.data.set(self.scaled_max(unit, world));
    }
    pub fn shield_fraction(&self, unit: &impl AbilityUnit, world: &impl AbilityWorld) -> f32 {
        self.base.data.get() / self.scaled_max(unit, world)
    }
    fn intersects(
        &self,
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        px: f32,
        py: f32,
        rotation: f32,
    ) -> bool {
        let inner2 = (self.radius - self.width).powi(2);
        let outer2 = (self.radius + self.width).powi(2);
        !(Mathf::dst2(x, y, px, py) < inner2 && Mathf::dst2(px, py, x - dx, y - dy) < inner2)
            && (Mathf::dst2(x + dx, y + dy, px, py) < outer2 || Mathf::dst2(x, y, px, py) < outer2)
            && (Angles::within(
                Angles::angle_between(px, py, x, y),
                rotation + self.angle_offset,
                self.angle / 2.0,
            ) || Angles::within(
                Angles::angle_between(px, py, x + dx, y + dy),
                rotation + self.angle_offset,
                self.angle / 2.0,
            ))
    }
    pub fn update<W: ShieldArcWorld>(
        &self,
        unit: &mut W::Unit,
        world: &mut W,
        delta: f32,
    ) -> std::io::Result<()>
    where
        W::Unit: StatusFieldUnit,
    {
        if self.base.data.get() < self.scaled_max(unit, world) {
            self.base.data.set(self.base.data.get() + (delta * self.regen));
        }
        let active = self.base.data.get() > 0.0 && (unit.is_shooting() || !self.when_shooting);
        self.alpha.set((self.alpha.get() - delta / 10.0).max(0.0));
        if active {
            self.width_scale.set(Mathf::lerp_delta(self.width_scale.get(), 1.0, 0.06, delta));
            let (ux, uy) = unit.position();
            let px = ux + Angles::trnsx_xy(unit.rotation() - 90.0, self.x, self.y);
            let py = uy + Angles::trnsy_xy(unit.rotation() - 90.0, self.x, self.y);
            let reach = self.radius + self.width;
            for bullet in world.arc_bullets(px - reach, py - reach, reach * 2.0, reach * 2.0) {
                if bullet.team != unit.team()
                    && bullet.absorbable
                    && self.base.data.get() > 0.0
                    && self.intersects(
                        bullet.x,
                        bullet.y,
                        bullet.delta_x,
                        bullet.delta_y,
                        px,
                        py,
                        unit.rotation(),
                    )
                {
                    if self.chance_deflect > 0.0
                        && Mathf::len(bullet.vel_x, bullet.vel_y) >= 0.1
                        && bullet.reflectable
                        && world.arc_chance(self.chance_deflect as f64)
                    {
                        let pitch = world.random_range(0.9, 1.1);
                        world.sound(&self.deflect_sound, px, py, pitch, 1.0);
                        let bx = bullet.x - bullet.vel_x;
                        let by = bullet.y - bullet.vel_y;
                        let mut nx = bx - px;
                        let mut ny = by - py;
                        let length = Mathf::len(nx, ny);
                        if length > 0.0001 {
                            nx /= length;
                            ny /= length;
                        }
                        let dot = bullet.vel_x * nx + bullet.vel_y * ny;
                        let rx = bullet.vel_x - 2.0 * dot * nx;
                        let ry = bullet.vel_y - 2.0 * dot * ny;
                        let out_dot = rx * nx + ry * ny;
                        let normal_x = out_dot * nx;
                        let normal_y = out_dot * ny;
                        world.reflect_bullet(
                            unit,
                            bullet.id,
                            bx,
                            by,
                            normal_x + (rx - normal_x) * self.reflect_vel,
                            normal_y + (ry - normal_y) * self.reflect_vel,
                            bullet.lifetime * self.reflect_time,
                            if self.reflect_building_damage > 0.0 {
                                Some(self.reflect_building_damage)
                            } else {
                                None
                            },
                        );
                    } else {
                        world.absorb_bullet(unit, bullet.id)?;
                        world.effect(unit, "absorb", bullet.x, bullet.y, 0.0, None);
                        let pitch = 1.0 + world.random_signed(0.1);
                        world.sound(
                            &self.hit_sound,
                            bullet.x,
                            bullet.y,
                            pitch,
                            self.hit_sound_volume,
                        );
                    }
                    if self.base.data.get() <= bullet.damage {
                        self.base.data.set(self.base.data.get() - (self.cooldown * self.regen));
                        world.colored_effect(
                            unit,
                            "arcShieldBreak",
                            px,
                            py,
                            0.0,
                            self.color.unwrap_or_else(|| world.unit_shield_color(unit)),
                            None,
                            Some(ShieldEffectData::Unit(unit.unit_ref())),
                        );
                        world.sound(&self.break_sound, px, py, 1.0, 1.0);
                    }
                    self.base.data.set(self.base.data.get() - (bullet.shield_damage));
                    self.alpha.set(1.0);
                }
            }
            for target in world.arc_enemies(unit, px - reach, py - reach, reach * 2.0, reach * 2.0)
            {
                let other = world.arc_unit(unit, &target.reference);
                if self.base.data.get() > 0.0
                    && other.targetable
                    && self.intersects(
                        other.x,
                        other.y,
                        other.delta_x,
                        other.delta_y,
                        px,
                        py,
                        unit.rotation(),
                    )
                {
                    if other.missile && self.missile_unit_multiplier >= 0.0 {
                        world.missile_safe_death(unit, &other.reference)?;
                        let other = world.arc_unit(unit, &other.reference);
                        world.effect(unit, "absorb", other.x, other.y, 0.0, None);
                        world.colored_effect(
                            unit,
                            &self.push_effect,
                            other.x,
                            other.y,
                            0.0,
                            world.arc_team_color(unit.team()),
                            None,
                            None,
                        );
                        self.base.data.set(self.base.data.get() - (other.health
                            * self.missile_unit_multiplier
                            * world.arc_unit_damage_multiplier(other.team)));
                        self.alpha.set(1.0);
                    } else if self.push_units
                        && (self.push_diff_layer || unit.is_flying() == other.flying)
                    {
                        let dst = Mathf::dst2(other.x, other.y, px, py).sqrt();
                        let overlap = reach - dst;
                        if overlap > 0.0 {
                            let stop = Angles::angle_dist(
                                Angles::angle_between(other.x, other.y, px, py),
                                Angles::angle(other.vel_x, other.vel_y),
                            ) < 90.0;
                            let mut push = Vec2::new(other.x - px, other.y - py);
                            push.set_length(overlap + 0.01);
                            let (x, y) =
                                world.push_arc_unit(unit, &other.reference, push.x, push.y, stop);
                            if world.chance_delta((0.3 * delta) as f64, delta) {
                                world.colored_effect(
                                    unit,
                                    &self.push_effect,
                                    x,
                                    y,
                                    0.0,
                                    world.arc_team_color(unit.team()),
                                    None,
                                    None,
                                );
                            }
                        }
                    }
                }
            }
        } else {
            self.width_scale.set(Mathf::lerp_delta(self.width_scale.get(), 0.0, 0.11, delta));
        }
        Ok(())
    }
    pub fn draw(
        &self,
        unit: &impl AbilityUnit,
        draw: &mut DrawList,
        animate: bool,
        regions: &impl RegionSource,
        shield_color: Color,
    ) {
        if self.width_scale.get() > 0.001 {
            draw.z = Layer::SHIELDS;
            draw.color = self.color.unwrap_or(shield_color);
            draw.color.lerp(Color::WHITE, Mathf::clamp(self.alpha.get()));
            let (x, y) = unit.position();
            let px = x + Angles::trnsx_xy(unit.rotation() - 90.0, self.x, self.y);
            let py = y + Angles::trnsy_xy(unit.rotation() - 90.0, self.x, self.y);
            if !animate {
                draw.color.a = 0.4;
            }
            if let Some(name) = &self.region {
                let region = regions.region(name);
                let (rx, ry) = if self.offset_region { (px, py) } else { (x, y) };
                draw.scale[1] = self.width_scale.get();
                draw.sprite(
                    name,
                    rx,
                    ry,
                    region.width * region.scale,
                    region.height * region.scale,
                    unit.rotation() - 90.0,
                );
                draw.scale[1] = 1.0;
            }
            if self.draw_arc {
                draw.stroke = self.width * self.width_scale.get();
                arc(
                    draw,
                    px,
                    py,
                    self.radius,
                    self.angle / 360.0,
                    unit.rotation() + self.angle_offset - self.angle / 2.0,
                );
            }
            draw.reset();
        }
    }
}
