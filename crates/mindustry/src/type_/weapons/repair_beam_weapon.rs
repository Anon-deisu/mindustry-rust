// Source: core/src/mindustry/type/weapons/RepairBeamWeapon.java
use crate::ai::block_indexer::BuildingIndexContext;
// Source: core/src/mindustry/world/blocks/units/RepairTurret.java
use crate::{
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rand, Rect, Vec2},
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, UnitCombatAccess,
        comp::unit_comp::Unit,
        units::weapon_mount::{WeaponMount, WeaponMountRef, WeaponTarget, WeaponTargetRef},
    },
    graphics::{
        Drawf, Layer, Lod, Pal,
        draw::{DrawList, RegionSource, TextureRegion},
    },
    type_::{Weapon, weapon::WeaponBehavior, weapon_ref::{WeaponRef, WeaponColorRef}},
};
use std::io;

#[derive(Clone, Debug)]
pub struct RepairBeamWeapon {
    pub target_buildings: bool,
    pub target_units: bool,
    pub repair_speed: f32,
    pub fraction_repair_speed: f32,
    pub beam_width: f32,
    pub pulse_radius: f32,
    pub pulse_stroke: f32,
    pub width_sin_mag: f32,
    pub width_sin_scl: f32,
    pub recent_damage_multiplier: f32,
    pub laser_color: WeaponColorRef,
    pub laser_top_color: WeaponColorRef,
    pub heal_color: WeaponColorRef,
    pub heal_effect: String,
}
impl Default for RepairBeamWeapon {
    fn default() -> Self {
        Self {
            target_buildings: false,
            target_units: true,
            repair_speed: 0.3,
            fraction_repair_speed: 0.0,
            beam_width: 1.0,
            pulse_radius: 6.0,
            pulse_stroke: 2.0,
            width_sin_mag: 0.0,
            width_sin_scl: 4.0,
            recent_damage_multiplier: 0.1,
            laser_color: Color::rgba8888(0x98ffa9ff).into(),
            laser_top_color: Color::WHITE.into(),
            heal_color: Pal::HEAL.into(),
            heal_effect: "healBlockFull".into(),
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct HealBeamMount {
    pub offset: Vec2,
    pub last_end: Vec2,
    pub strength: f32,
    pub effect_timer: f32,
}

impl RepairBeamWeapon {
    pub fn configure_base(&self, base: &mut Weapon) {
        base.reload = 1.0;
        base.predict_target = false;
        base.auto_target = true;
        base.controllable = false;
        base.rotate = true;
        base.recoil = 0.0;
        base.no_attack = true;
        base.use_attack_range = false;
        base.active_sound = "beamHeal".into();
    }
    pub fn dps(&self) -> f32 {
        0.0
    }
    pub fn repair_stat_per_second(&self) -> i32 {
        (self.repair_speed * 60.0) as i32
    }
    pub fn init(&self, base: &Weapon, combat: &mut CombatWorld) {
        combat.bullet_types[base.bullet as usize].heal_percent = self.fraction_repair_speed;
    }
    pub fn find_target(
        &self,
        unit: &Unit,
        x: f32,
        y: f32,
        range: f32,
        world: &World,
        units: &UnitCombatAccess<'_>,
    ) -> Option<WeaponTarget> {
        if self.target_units {
            let mut closest = None;
            let mut distance = 0.0;
            for reference in units.units_in_rect(
                world,
                Some(unit.team),
                Rect::new(x - range, y - range, range * 2.0, range * 2.0),
                Some(unit),
            ) {
                let target = units.resolve_ref(world, &reference, Some(unit));
                if !Mathf::within(x, y, target.x, target.y, range + target.hit_size / 2.0)
                    || !target.is_valid()
                    || target.reference == unit.reference
                    || !target.health_comp.damaged()
                {
                    continue;
                }
                let cost = Mathf::dst2(x, y, target.x, target.y);
                if closest.is_none() || cost < distance {
                    distance = cost;
                    closest = Some(unit_target(target, world, units, Some(unit)));
                }
            }
            if closest.is_some() {
                return closest;
            }
        }
        if !self.target_buildings {
            return None;
        }
        world
            .block_indexer
            .find_tile(world, &BuildingIndexContext::new(world, units.world).with_detached(&[], &[unit], &[]),
                unit.team, x, y, range, |build| build.damaged(), false, None)
            .map(|id| building_target(&world.buildings[&id], world))
    }
    pub fn resolve_target(
        &self,
        reference: &WeaponTargetRef,
        world: &World,
        units: &UnitCombatAccess<'_>,
        detached: Option<&Unit>,
    ) -> Option<WeaponTarget> {
        match reference {
            WeaponTargetRef::Unit(reference) => {
                Some(unit_target(
                    units.resolve_ref(world, reference, detached), world, units, detached,
                ))
            }
            WeaponTargetRef::Building(reference) => {
                let building = world.resolve_building_ref_with_detached(
                    units,
                    reference,
                    &[],
                    detached.as_slice(),
                    &[],
                );
                Some(building_target(building, world))
            }
            _ => None,
        }
    }
    pub fn check_target(
        &self,
        unit: &Unit,
        target: &WeaponTarget,
        range: f32,
        world: &World,
        units: &UnitCombatAccess<'_>,
    ) -> bool {
        let damaged = match &target.reference {
            WeaponTargetRef::Unit(reference) => units
                .resolve_ref(world, reference, Some(unit))
                .health_comp
                .damaged(),
            WeaponTargetRef::Building(reference) => world
                .resolve_building_ref_with_detached(units, reference, &[], &[unit], &[])
                .damaged(),
            _ => false,
        };
        !(Mathf::within(
            unit.x,
            unit.y,
            target.position.x,
            target.position.y,
            range + unit.hit_size / 2.0,
        ) && target.team == unit.team
            && damaged
            && target.valid)
    }
    fn read_config<R>(base: &WeaponRef, read: impl FnOnce(&Self) -> R) -> R {
        base.read(|base| {
            let WeaponBehavior::RepairBeam(config) = &base.behavior else {
                unreachable!("RepairBeamWeapon method receiver");
            };
            read(config)
        })
    }
    pub fn after_update(
        base: &WeaponRef,
        unit: &mut Unit,
        mount: &WeaponMountRef,
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitCombatAccess<'_>,
        delta: f32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let rotation = unit.rotation - 90.0;
        let wx = unit.x + base.read(|base| Angles::trnsx_xy(rotation, base.x, base.y));
        let wy = unit.y + base.read(|base| Angles::trnsy_xy(rotation, base.x, base.y));
        let mut can_shoot = mount.borrow().shoot;
        if !base.read(|base| base.auto_target) {
            mount.borrow_mut().target = None;
            if can_shoot {
                {
                    let mut mount = mount.borrow_mut();
                    let (aim_x, aim_y) = (mount.aim_x, mount.aim_y);
                    mount.heal.as_mut().unwrap().last_end.set(aim_x, aim_y);
                }
                if !base.read(|base| base.rotate) {
                    let within = {
                        let mount = mount.borrow();
                        Angles::within(
                            Angles::angle_between(wx, wy, mount.aim_x, mount.aim_y),
                            unit.rotation,
                            base.read(|base| base.shoot_cone),
                        )
                    };
                    if !within { can_shoot = false; }
                }
            }
            let range = base.read(|base| base.range(&combat.bullet_types));
            mount.borrow_mut().heal.as_mut().unwrap().last_end
                .sub(Vec2::new(wx, wy))
                .limit(range)
                .add(Vec2::new(wx, wy));
            if Self::read_config(base, |config| config.target_buildings) {
                let endpoint = mount.borrow().heal.as_ref().unwrap().last_end;
                World::raycast(
                    (wx / 8.0 + 0.5).floor() as i32,
                    (wy / 8.0 + 0.5).floor() as i32,
                    (endpoint.x / 8.0 + 0.5).floor() as i32,
                    (endpoint.y / 8.0 + 0.5).floor() as i32,
                    |x, y| {
                        if let Some(build) = world.build(x, y) {
                            if build.team == unit.team && build.damaged() {
                                let mut mount = mount.borrow_mut();
                                mount.target = Some(WeaponTargetRef::Building(build.object_ref()));
                                mount.heal.as_mut().unwrap().last_end.set(x as f32 * 8.0, y as f32 * 8.0);
                                return true;
                            }
                        }
                        false
                    },
                );
            }
        }
        {
            let mut mount = mount.borrow_mut();
            let target = if base.read(|base| base.auto_target) {
                mount.target.is_some()
            } else {
                can_shoot
            };
            let heal = mount.heal.as_mut().unwrap();
            heal.strength = Mathf::lerp_delta(heal.strength, if target { 1.0 } else { 0.0 }, 0.2, delta);
        }
        if can_shoot {
            let target = mount.borrow().target.clone();
            if let Some(WeaponTargetRef::Building(reference)) = target {
                let damaged = world.resolve_building_ref_with_detached(
                    units, &reference, &[], &[unit], &[],
                ).damaged();
                if damaged {
                    let due = {
                        let mut mount = mount.borrow_mut();
                        let heal = mount.heal.as_mut().unwrap();
                        heal.effect_timer += delta;
                        heal.effect_timer >= base.read(|base| base.reload)
                    };
                    if due {
                        let effect = Self::read_config(base, |config| config.heal_effect.clone());
                        let (x, y) = {
                            let build = world.resolve_building_ref_with_detached(
                                units, &reference, &[], &[unit], &[],
                            );
                            (build.x, build.y)
                        };
                        let color = Self::read_config(base, |config| config.heal_color.get());
                        let block = world.resolve_building_ref_with_detached(
                            units, &reference, &[], &[unit], &[],
                        ).block.clone();
                        frame.emit_effect_data(
                            &world.timers,
                            &effect,
                            x,
                            y,
                            0.0,
                            color,
                            Some(std::rc::Rc::new(crate::entities::effect::BlockEffectData { block })),
                            None,
                            None,
                        );
                        mount.borrow_mut().heal.as_mut().unwrap().effect_timer = 0.0;
                    }
                }
            }
        }
        if can_shoot {
            // The previous effect may have changed both target and Weapon fields.
            let target = mount.borrow().target.clone();
            match target {
                Some(WeaponTargetRef::Building(reference)) => {
                    let repair_speed = Self::read_config(base, |config| config.repair_speed);
                    let strength = mount.borrow().heal.as_ref().unwrap().strength;
                    let fraction = Self::read_config(base, |config| config.fraction_repair_speed);
                    let fraction_strength = mount.borrow().heal.as_ref().unwrap().strength;
                    let max_health = world.resolve_building_ref_with_detached(
                        units, &reference, &[], &[unit], &[],
                    ).max_health;
                    let amount = repair_speed * strength * delta
                        + fraction * fraction_strength * delta * max_health / 100.0;
                    let recent = world.resolve_building_ref_with_detached(
                        units, &reference, &[], &[unit], &[],
                    ).was_recently_damaged(world.time);
                    let multiplier = if recent {
                        Self::read_config(base, |config| config.recent_damage_multiplier)
                    } else { 1.0 };
                    crate::world::blocks::defense::block_unit_world::heal_building_ref(
                        world, combat, units, frame, &reference, multiplier * amount,
                        Some(unit), None,
                    )
                }
                Some(WeaponTargetRef::Unit(reference)) => {
                    let repair_speed = Self::read_config(base, |config| config.repair_speed);
                    let strength = mount.borrow().heal.as_ref().unwrap().strength;
                    let fraction = Self::read_config(base, |config| config.fraction_repair_speed);
                    let fraction_strength = mount.borrow().heal.as_ref().unwrap().strength;
                    let target = units.resolve_ref_mut(world, &reference, Some(unit));
                    target.heal(repair_speed * strength * delta
                        + fraction * fraction_strength * delta * target.max_health / 100.0);
                    Ok(())
                }
                _ => Ok(()),
            }
        } else {
            Ok(())
        }
    }
    /// Called after the ordinary weapon sprite/parts draw, exactly as super.draw precedes the beam.
    pub fn draw(
        &self,
        base: &Weapon,
        unit: &Unit,
        mount: &mut WeaponMount,
        def: &crate::type_::UnitType,
        target: Option<HealBeamTarget>,
        time: f32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        lod: &Lod,
    ) {
        if !unit.can_shoot(def) {
            return;
        }
        let heal = mount.heal.as_mut().unwrap();
        let rotation = unit.rotation - 90.0;
        let x = unit.x + Angles::trnsx_xy(rotation, base.x, base.y);
        let y = unit.y + Angles::trnsy_xy(rotation, base.x, base.y);
        let target = if base.controllable { None } else { target };
        let z = draw.z;
        draw_repair_beam(
            x,
            y,
            unit.rotation + mount.rotation,
            base.shoot_y,
            unit.id,
            target,
            heal.strength,
            self.pulse_stroke,
            self.pulse_radius,
            self.beam_width + Mathf::absin(time, self.width_sin_scl, self.width_sin_mag),
            &mut heal.last_end,
            &mut heal.offset,
            self.laser_color.get(),
            self.laser_top_color.get(),
            &regions.region("laser-white"),
            &regions.region("laser-white-end"),
            &regions.region("laser-top"),
            &regions.region("laser-top-end"),
            time,
            draw,
            lod,
        );
        draw.z = z;
    }
}
/// The shared RepairTurret.drawBeam body. Both callers retain their original
/// lastEnd/offset vectors; drawing changes the same vectors used by targeting.
pub fn draw_repair_beam(
    x: f32,
    y: f32,
    rotation: f32,
    length: f32,
    id: crate::EntityId,
    target: Option<HealBeamTarget>,
    strength: f32,
    pulse_stroke: f32,
    pulse_radius: f32,
    beam_width: f32,
    last_end: &mut Vec2,
    offset: &mut Vec2,
    laser_color: Color,
    laser_top_color: Color,
    laser: &TextureRegion,
    laser_end: &TextureRegion,
    laser_top: &TextureRegion,
    laser_top_end: &TextureRegion,
    time: f32,
    draw: &mut DrawList,
    lod: &Lod,
) {
    let mut random = Rand::new(id.wrapping_add(target.map_or(0, |target| target.id)) as i64);
    let origin = Vec2::new(
        x + Angles::trnsx(rotation, length),
        y + Angles::trnsy(rotation, length),
    );
    if let Some(target) = target {
        last_end.set(target.x, target.y).sub(origin);
        let length = last_end.len().max(2.0);
        last_end.set_length(length);
        let angle = random.random(0.0, 360.0) + time / 2.0;
        let phase = random.random(0.0, 200.0);
        let magnitude = random.random(target.hit_size * 0.2, target.hit_size * 0.45);
        offset
            .trns(angle, Mathf::sin_scaled(time + phase, 55.0, magnitude))
            .rotate(target.rotation);
        last_end.add(*offset).add(origin);
    }
    if strength > 0.01 {
        draw.z = Layer::FLYING_UNIT + 1.0;
        let fraction = (time / 85.0 + random.random(0.0, 1.0)) % 1.0;
        draw.color = Color {
            a: 1.0 - fraction * fraction * fraction * fraction * fraction,
            ..laser_color
        };
        let radius = 1.0 + fraction * pulse_radius;
        draw.stroke = strength * pulse_stroke;
        crate::world::draw::line_circle(draw, last_end.x, last_end.y, radius);
        let width = strength * beam_width;
        draw.color = laser_color;
        Drawf::laser_edge(
            draw, laser, laser_end, origin.x, origin.y, last_end.x, last_end.y, width, lod,
        );
        draw.z = Layer::FLYING_UNIT + 1.1;
        draw.color = laser_top_color;
        Drawf::laser_edge(
            draw,
            laser_top,
            laser_top_end,
            origin.x,
            origin.y,
            last_end.x,
            last_end.y,
            width,
            lod,
        );
        draw.color = Color::WHITE;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HealBeamTarget {
    pub id: crate::EntityId,
    pub x: f32,
    pub y: f32,
    pub hit_size: f32,
    pub rotation: f32,
}
fn unit_target(
    unit: &Unit,
    world: &World,
    units: &UnitCombatAccess<'_>,
    detached: Option<&Unit>,
) -> WeaponTarget {
    let valid = if unit.entity_kind == crate::type_::UnitEntityKind::Block {
        let proxy = units
            .block_units
            .values()
            .find(|proxy| proxy.unit.reference == unit.reference)
            .unwrap();
        proxy.tile.as_ref().is_some_and(|reference| {
            let building = world.resolve_building_ref_with_detached(
                units, reference, &[], detached.as_slice(), &[],
            );
            world.building_is_valid(building)
        })
    } else {
        unit.is_valid()
    };
    WeaponTarget {
        reference: WeaponTargetRef::Unit(unit.unit_ref()),
        team: unit.team,
        position: Vec2::new(unit.x, unit.y),
        delta: Vec2::new(unit.delta_x, unit.delta_y),
        hit_size: unit.hit_size,
        priority: 0.0,
        flying: unit.is_flying(),
        under_bullets: false,
        valid,
    }
}
fn building_target(build: &crate::world::Building, world: &World) -> WeaponTarget {
    WeaponTarget {
        reference: WeaponTargetRef::Building(build.object_ref()),
        team: build.team,
        position: Vec2::new(build.x, build.y),
        delta: Vec2::ZERO,
        hit_size: world.resolve_block(&world.resolve_tile(build.tile_ref()).block).size as f32 * 8.0,
        priority: 0.0,
        flying: false,
        under_bullets: world.resolve_block(&build.block).under_bullets,
        valid: world.building_is_valid(build),
    }
}
