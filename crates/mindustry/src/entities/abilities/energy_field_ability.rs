// Source: core/src/mindustry/entities/abilities/EnergyFieldAbility.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Fill.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java
use std::cell::Cell;
use super::{AbilityData, AbilityUnit, AbilityWorld, ShieldEffectData, StatusFieldWorld};
use crate::{
    TeamId, type_::StatusEffectRef,
    arc::{
        graphics::Color,
        math::{Angles, Mathf},
    },
    content::StatusEffects,
    entities::UnitRef,
    graphics::{
        draw::{DrawList, Primitive},
        drawf::Drawf,
        layer::Layer,
        pal::Pal,
    },
    world::BuildingRef,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AbilityHealthRef {
    Unit(UnitRef),
    Building(BuildingRef),
}

#[derive(Clone, Debug)]
pub struct EnergyTarget {
    pub reference: AbilityHealthRef,
    pub team: TeamId,
    pub x: f32,
    pub y: f32,
    pub health: f32,
    pub max_health: f32,
    pub unit_type: Option<crate::ctype::ContentRef>,
    pub block: Option<crate::ctype::ContentRef>,
}
pub trait EnergyFieldUnit: AbilityUnit {
    fn damage_multiplier(&self) -> f32;
}
pub trait EnergyFieldWorld: StatusFieldWorld {
    /// Units.nearby(null) first, then Units.nearbyBuildings, with the source
    /// predicates and canonical spatial-tree traversal order preserved.
    fn energy_targets(
        &self,
        owner: &Self::Unit,
        x: f32,
        y: f32,
        range: f32,
        hit_units: bool,
        hit_buildings: bool,
        target_air: bool,
        target_ground: bool,
    ) -> Vec<EnergyTarget>;
    fn energy_target(&self, owner: &Self::Unit, target: &AbilityHealthRef) -> EnergyTarget;
    fn energy_absorber(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        target_x: f32,
        target_y: f32,
    ) -> Option<AbilityHealthRef>;
    fn energy_heal(
        &mut self,
        owner: &mut Self::Unit,
        target: &AbilityHealthRef,
        amount: f32,
    ) -> std::io::Result<()>;
    fn energy_damage(
        &mut self,
        owner: &mut Self::Unit,
        target: &AbilityHealthRef,
        amount: f32,
    ) -> std::io::Result<()>;
    fn unit_damage_multiplier(&self, team: TeamId) -> f32;
}

#[derive(Clone, Debug)]
pub struct EnergyFieldAbility {
    pub base: AbilityData,
    pub damage: f32,
    pub reload: f32,
    pub range: f32,
    pub heal_effect: String,
    pub hit_effect: String,
    pub damage_effect: String,
    pub status: Option<StatusEffectRef>,
    pub shoot_sound: String,
    pub status_duration: f32,
    pub x: f32,
    pub y: f32,
    pub target_ground: bool,
    pub target_air: bool,
    pub hit_buildings: bool,
    pub hit_units: bool,
    pub max_targets: i32,
    pub heal_percent: f32,
    pub same_type_heal_mult: f32,
    pub display_heal: bool,
    pub layer: f32,
    pub blink_scl: f32,
    pub blink_size: f32,
    pub effect_radius: f32,
    pub sector_rad: f32,
    pub rotate_speed: f32,
    pub sectors: i32,
    pub color: Color,
    pub use_ammo: bool,
    pub timer: Cell<f32>,
    pub cur_stroke: Cell<f32>,
    pub any_nearby: Cell<bool>,
}
impl EnergyFieldAbility {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self {
            base: AbilityData::default(),
            damage: 1.0,
            reload: 100.0,
            range: 60.0,
            heal_effect: "heal".into(),
            hit_effect: "hitLaserBlast".into(),
            damage_effect: "chainLightning".into(),
            status: Some(registry.status_builtin_reference(StatusEffects::ELECTRIFIED)),
            shoot_sound: "shootEnergyField".into(),
            status_duration: 360.0,
            x: 0.0,
            y: 0.0,
            target_ground: true,
            target_air: true,
            hit_buildings: true,
            hit_units: true,
            max_targets: 25,
            heal_percent: 3.0,
            same_type_heal_mult: 1.0,
            display_heal: true,
            layer: Layer::BULLET - 0.001,
            blink_scl: 20.0,
            blink_size: 0.1,
            effect_radius: 5.0,
            sector_rad: 0.14,
            rotate_speed: 0.5,
            sectors: 5,
            color: Pal::HEAL,
            use_ammo: true,
            timer: Cell::new(0.0),
            cur_stroke: Cell::new(0.0),
            any_nearby: Cell::new(false),
        }
    }
}
impl EnergyFieldAbility {
    pub fn new(damage: f32, reload: f32, range: f32, registry: &crate::content::ContentRegistry) -> Self {
        Self {
            damage,
            reload,
            range,
            ..Self::with_defaults(registry)
        }
    }
    pub fn update<W: EnergyFieldWorld>(
        &self,
        unit: &mut W::Unit,
        world: &mut W,
        delta: f32,
    ) -> std::io::Result<()>
    where
        W::Unit: EnergyFieldUnit,
    {
        self.cur_stroke.set(Mathf::lerp_delta(
            self.cur_stroke.get(),
            if self.any_nearby.get() { 1.0 } else { 0.0 },
            0.09,
            delta,
        ));
        self.timer.set(self.timer.get() + (delta));
        if self.timer.get() >= self.reload {
            let (ux, uy) = unit.position();
            let rx = ux + Angles::trnsx_xy(unit.rotation() - 90.0, self.x, self.y);
            let ry = uy + Angles::trnsy_xy(unit.rotation() - 90.0, self.x, self.y);
            self.any_nearby.set(false);
            let mut targets = world.energy_targets(
                unit,
                rx,
                ry,
                self.range,
                self.hit_units,
                self.hit_buildings,
                self.target_air,
                self.target_ground,
            );
            targets.sort_by(|a, b| {
                Mathf::dst2(a.x, a.y, rx, ry).total_cmp(&Mathf::dst2(b.x, b.y, rx, ry))
            });
            let damage =
                self.damage * world.unit_damage_multiplier(unit.team()) * unit.damage_multiplier();
            for target in targets.into_iter().take(self.max_targets.max(0) as usize) {
                let current = world.energy_target(unit, &target.reference);
                let reference =
                    match world.energy_absorber(unit.team(), rx, ry, current.x, current.y) {
                        Some(absorber) => absorber,
                        None => target.reference,
                    };
                let other = world.energy_target(unit, &reference);
                if other.team == unit.team() {
                    if other.health < other.max_health - 0.001 {
                        self.any_nearby.set(true);
                        let mult = if other.unit_type == Some(unit.unit_type()) {
                            self.same_type_heal_mult
                        } else {
                            1.0
                        };
                        world.energy_heal(
                            unit,
                            &reference,
                            self.heal_percent / 100.0 * other.max_health * mult,
                        )?;
                        let healed = world.energy_target(unit, &reference);
                        world.effect(unit, &self.heal_effect, healed.x, healed.y, 0.0, None);
                        let (owner_x, owner_y) = unit.position();
                        let angle = Angles::angle_between(owner_x, owner_y, healed.x, healed.y);
                        world.colored_effect(
                            unit,
                            &self.damage_effect,
                            rx,
                            ry,
                            0.0,
                            self.color,
                            None,
                            Some(ShieldEffectData::Target(reference.clone())),
                        );
                        world.colored_effect(
                            unit,
                            &self.hit_effect,
                            rx,
                            ry,
                            angle,
                            self.color,
                            None,
                            None,
                        );
                        if let Some(block) = healed.block {
                            world.colored_effect(
                                unit,
                                "healBlockFull",
                                healed.x,
                                healed.y,
                                0.0,
                                self.color,
                                None,
                                Some(ShieldEffectData::Block(block)),
                            );
                        }
                    }
                } else {
                    self.any_nearby.set(true);
                    world.energy_damage(unit, &reference, damage)?;
                    if let AbilityHealthRef::Unit(ref target) = reference {
                        if let Some(status) = self.status.as_ref() {
                            world.apply_status(unit, target, status, self.status_duration)?;
                        }
                    }
                    let hit = world.energy_target(unit, &reference);
                    let (owner_x, owner_y) = unit.position();
                    let angle = Angles::angle_between(owner_x, owner_y, hit.x, hit.y);
                    world.colored_effect(
                        unit,
                        &self.hit_effect,
                        hit.x,
                        hit.y,
                        angle,
                        self.color,
                        None,
                        None,
                    );
                    world.colored_effect(
                        unit,
                        &self.damage_effect,
                        rx,
                        ry,
                        0.0,
                        self.color,
                        None,
                        Some(ShieldEffectData::Target(reference)),
                    );
                    world.colored_effect(unit, &self.hit_effect, rx, ry, angle, self.color, None, None);
                }
            }
            if self.any_nearby.get() {
                let pitch = 1.0 + world.random_signed(0.1);
                let (x, y) = unit.position();
                world.sound(&self.shoot_sound, x, y, pitch, 1.0);
            }
            self.timer.set(0.0);
        }
        Ok(())
    }
    pub fn draw(&self, unit: &impl AbilityUnit, draw: &mut DrawList, time: f32) {
        let (x, y) = unit.position();
        let rx = x + Angles::trnsx_xy(unit.rotation() - 90.0, self.x, self.y);
        let ry = y + Angles::trnsy_xy(unit.rotation() - 90.0, self.x, self.y);
        let radius =
            self.effect_radius * (1.0 + Mathf::absin(time, self.blink_scl, self.blink_size));
        draw.z = self.layer;
        draw.color = self.color;
        circle(draw, rx, ry, radius);
        draw.color = Color::WHITE;
        circle(draw, rx, ry, radius / 2.0);
        draw.color = self.color;
        draw.stroke = 0.7 + Mathf::absin(time, self.blink_scl, 0.7);
        for i in 0..self.sectors {
            arc(
                draw,
                rx,
                ry,
                radius + 3.0,
                self.sector_rad,
                unit.rotation() + i as f32 * 360.0 / self.sectors as f32 - time * self.rotate_speed,
            );
        }
        draw.stroke *= self.cur_stroke.get();
        if self.cur_stroke.get() > 0.0 {
            for i in 0..self.sectors {
                arc(
                    draw,
                    rx,
                    ry,
                    self.range,
                    self.sector_rad,
                    unit.rotation()
                        + i as f32 * 360.0 / self.sectors as f32
                        + time * self.rotate_speed,
                );
            }
        }
        Drawf::light_circle(
            draw,
            rx,
            ry,
            self.range * 1.5,
            self.color,
            self.cur_stroke.get() * 0.8,
        );
        draw.reset();
    }
}

pub(super) fn circle(draw: &mut DrawList, x: f32, y: f32, radius: f32) {
    draw.sprite("circle", x, y, radius * 2.0, radius * 2.0, 0.0);
}
pub(super) fn circle_outline(draw: &mut DrawList, x: f32, y: f32, radius: f32) {
    let sides = 11 + (radius * 0.4) as i32;
    draw.push(Primitive::Polyline {
        points: (0..sides)
            .map(|i| {
                let angle = 360.0 / sides as f32 * i as f32;
                [
                    x + Angles::trnsx(angle, radius),
                    y + Angles::trnsy(angle, radius),
                ]
            })
            .collect(),
        stroke: draw.stroke,
        closed: true,
    });
}
pub(super) fn arc(draw: &mut DrawList, x: f32, y: f32, radius: f32, fraction: f32, rotation: f32) {
    let sides = 50;
    let points = (sides as f32 * fraction).ceil() as i32;
    draw.push(Primitive::Polyline {
        points: (0..=points)
            .map(|i| {
                let angle = rotation + (i as f32 / points as f32) * fraction * 360.0;
                [
                    x + Angles::trnsx(angle, radius),
                    y + Angles::trnsy(angle, radius),
                ]
            })
            .collect(),
        stroke: draw.stroke,
        closed: false,
    });
}
