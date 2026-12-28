// Source: core/src/mindustry/world/blocks/defense/turrets/TractorBeamTurret.java
use super::{BaseTurret, BaseTurretBuild, turret::TurretEvent};
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rect, Vec2},
    },
    content::StatusEffects,
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, UnitCombatAccess, UnitWorld,
        comp::{health_comp::HealthComp, physics_comp::PhysicsComp},
        unit_ref::UnitRef,
    },
    game::{FogControl, Rules},
    graphics::{
        Drawf, Layer, Lod,
        draw::{DrawList, RegionSource, TextureRegion},
    },
    world::{Building, meta::env},
};
use std::io::{Read, Write};

#[derive(Debug)]
pub struct TractorBeamTurret {
    pub base: BaseTurret,
    pub timer_target: i32,
    pub retarget_time: f32,
    pub shoot_cone: f32,
    pub shoot_length: f32,
    pub laser_width: f32,
    pub force: f32,
    pub scaled_force: f32,
    pub damage: f32,
    pub target_air: bool,
    pub target_ground: bool,
    pub laser_color: Color,
    pub status: ContentId,
    pub status_duration: f32,
    pub status_chance: f32,
    pub shoot_sound: String,
    pub shoot_sound_volume: f32,
}
impl std::ops::Deref for TractorBeamTurret {
    type Target = BaseTurret;
    fn deref(&self) -> &BaseTurret {
        &self.base
    }
}
impl std::ops::DerefMut for TractorBeamTurret {
    fn deref_mut(&mut self) -> &mut BaseTurret {
        &mut self.base
    }
}
impl TractorBeamTurret {
    pub fn visit_block_refs(&self, _visitor: &mut dyn FnMut(&crate::ctype::ContentRef)) {}

    pub fn new(block: &mut crate::world::Block) -> Self {
        let mut base = BaseTurret::new(block);
        let timer_target = block.timers;
        block.timers += 1;
        base.rotate_speed = 10.0;
        base.coolant_multiplier = 1.0;
        block.env_enabled |= env::SPACE;
        Self {
            base,
            timer_target,
            retarget_time: 5.0,
            shoot_cone: 6.0,
            shoot_length: 5.0,
            laser_width: 0.6,
            force: 0.3,
            scaled_force: 0.0,
            damage: 0.0,
            target_air: true,
            target_ground: false,
            laser_color: Color::WHITE,
            status: StatusEffects::NONE,
            status_duration: 300.0,
            status_chance: 1.0,
            shoot_sound: "beamParallax".into(),
            shoot_sound_volume: 0.9,
        }
    }
    pub fn init(
        &mut self,
        block: &mut crate::world::Block,
        initialize_block: impl FnOnce(&mut crate::world::Block),
    ) {
        self.base.init(block);
        initialize_block(block);
        block.clip_size = block
            .clip_size
            .max(block.size as f32 * 8.0 + (self.range + 8.0) * 2.0);
    }
    pub fn base_region(
        &self,
        block: &crate::world::Block,
        regions: &dyn RegionSource,
    ) -> TextureRegion {
        let name = format!("{}-base", block.name);
        if regions.has_region(&name) {
            regions.region(&name)
        } else {
            regions.region(&format!("block-{}", block.size))
        }
    }
    pub fn icons(
        &self,
        block: &crate::world::Block,
        regions: &dyn RegionSource,
    ) -> Vec<TextureRegion> {
        vec![
            self.base_region(block, regions),
            regions.region(&block.name),
        ]
    }
}

#[derive(Clone, Debug)]
pub struct TractorBeamBuild {
    pub base: BaseTurretBuild,
    pub target: Option<UnitRef>,
    pub last_x: f32,
    pub last_y: f32,
    pub strength: f32,
    pub any: bool,
    pub coolant_multiplier: f32,
}
impl Default for TractorBeamBuild {
    fn default() -> Self {
        Self {
            base: BaseTurretBuild::default(),
            target: None,
            last_x: 0.0,
            last_y: 0.0,
            strength: 0.0,
            any: false,
            coolant_multiplier: 1.0,
        }
    }
}
impl std::ops::Deref for TractorBeamBuild {
    type Target = BaseTurretBuild;
    fn deref(&self) -> &BaseTurretBuild {
        &self.base
    }
}
impl std::ops::DerefMut for TractorBeamBuild {
    fn deref_mut(&mut self) -> &mut BaseTurretBuild {
        &mut self.base
    }
}
impl TractorBeamBuild {
    pub fn should_consume(&self, building: &Building) -> bool {
        building.enabled && self.target.is_some()
    }
    pub fn estimate_dps(&self, config: &TractorBeamTurret, building: &Building) -> f32 {
        if !self.any || config.damage <= 0.0 {
            0.0
        } else {
            config.damage * 60.0 * building.efficiency * self.coolant_multiplier
        }
    }
    fn find_target(
        &self,
        config: &TractorBeamTurret,
        building: &Building,
        world: &World,
        units: &UnitWorld,
        rules: &Rules,
        fog: &FogControl,
        campaign: bool,
        detached_unit: Option<&crate::entities::Unit>,
    ) -> Option<UnitRef> {
        if building.team == 0 {
            return None;
        }
        let mut result = None;
        let (mut distance, mut priority) = (0.0, -99999.0);
        for reference in units.enemy_units_in_rect(
            world,
            building.team,
            Rect::new(
                building.x - config.range,
                building.y - config.range,
                config.range * 2.0,
                config.range * 2.0,
            ),
            detached_unit,
        ) {
            let unit = units.resolve_ref(world, &reference, detached_unit);
            let definition = units.unit_type(unit.type_id);
            if unit.dead
                || !unit.check_target(config.target_air, config.target_ground)
                || unit.team == 0
                || !unit.targetable(definition, building.team)
                || super::runtime::unit_in_fog(unit, building.team, fog, rules, campaign)
            {
                continue;
            }
            let cost =
                Mathf::dst2(unit.x, unit.y, building.x, building.y) - unit.hit_size * unit.hit_size;
            if cost < config.range * config.range
                && (result.is_none() || cost < distance || definition.target_priority > priority)
                && definition.target_priority >= priority
            {
                result = Some(reference);
                distance = cost;
                priority = definition.target_priority;
            }
        }
        result
    }
    pub fn update_tile(
        &mut self,
        definition: &crate::world::Definition<TractorBeamTurret>,
        building: &mut Building,
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
        events: &mut Vec<TurretEvent>,
        mut detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        if self.activation_timer > 0.0 {
            self.activation_timer -= delta;
            return Ok(());
        }
        let mut config = definition.borrow();
        // Source computes eff before refreshing the coolant multiplier for the next update.
        let eff = building.efficiency * self.coolant_multiplier;
        let edelta = eff * building.delta(delta);
        if building.timer(
            config.timer_target as usize,
            config.retarget_time,
            world.time,
        ) {
            self.target = self.find_target(
                &config,
                building,
                world,
                units,
                &frame.state.rules,
                frame.fog,
                frame.state.is_campaign(),
                detached_unit.as_deref(),
            );
        }
        if self.target.is_some() {
            if let Some(coolant) = &config.coolant {
                let liquid = building.liquids.as_ref().unwrap().current();
                let heat_capacity = world.liquids[liquid as usize].heat_capacity;
                let used = building
                    .liquids
                    .as_ref()
                    .unwrap()
                    .get(liquid)
                    .min(coolant.amount() * delta)
                    .min(((1.0 / self.coolant_multiplier) / heat_capacity).max(0.0));
                building.liquids.as_mut().unwrap().remove(liquid, used);
                if Mathf::chance(&mut world.rng, 0.06 * used as f64) {
                    let size = world.resolve_block(&building.block).size;
                    let name = config.cool_effect.clone();
                    let x = building.x + world.rng.range(size as f32 * 4.0);
                    let y = building.y + world.rng.range(size as f32 * 4.0);
                    drop(config);
                    frame.emit_plain_effect(&world.timers, &name, x, y, 0.0, Color::WHITE);
                    config = definition.borrow();
                }
                self.coolant_multiplier = 1.0
                    + used * world.liquids[liquid as usize].heat_capacity * self.coolant_multiplier;
            }
        }
        self.any = false;
        let valid = self.target.as_ref().is_some_and(|reference| {
            let unit = units.resolve_ref(world, reference, detached_unit.as_deref());
            unit.within(building.x, building.y, config.range + unit.hit_size / 2.0)
                && unit.team != building.team
                && unit.check_target(config.target_air, config.target_ground)
                && building.efficiency > 0.02
        });
        if valid {
            let reference = self.target.as_ref().unwrap().clone();
            let target = units.resolve_ref(world, &reference, detached_unit.as_deref());
            let (x, y) = (target.x, target.y);
            let destination = Angles::angle_between(building.x, building.y, x, y);
            self.rotation =
                Angles::move_toward(self.rotation, destination, config.rotate_speed * edelta);
            self.last_x = x;
            self.last_y = y;
            self.strength = Mathf::lerp_delta(self.strength, 1.0, 0.1, delta);
            if !units.headless {
                events.push(TurretEvent::Loop {
                    building: building.id,
                    name: config.shoot_sound.clone(),
                    x: building.x,
                    y: building.y,
                    playing: true,
                    volume: config.shoot_sound_volume,
                });
            }
            if Angles::within(self.rotation, destination, config.shoot_cone) {
                if config.damage > 0.0 {
                    let with_effect = target.hit_time <= -20.0 + HealthComp::HIT_DURATION;
                    let damage = config.damage
                        * eff
                        * building.time_scale
                        * frame.state.rules.block_damage(building.team)
                        * delta;
                    drop(config);
                    UnitCombatAccess::new(units).damage_ref_frame(
                        world,
                        combat,
                        frame,
                        &reference,
                        damage,
                        None,
                        with_effect,
                        detached_unit.as_deref_mut(),
                    )?;
                    config = definition.borrow();
                }
                if config.status != StatusEffects::NONE
                    && Mathf::chance(&mut world.rng, config.status_chance as f64)
                {
                    let status = config.status;
                    let duration = config.status_duration;
                    drop(config);
                    units.apply_status_ref(
                        world,
                        &reference,
                        status,
                        duration,
                        frame.state.rules.wave_team,
                        detached_unit.as_deref_mut(),
                        frame,
                    );
                    config = definition.borrow();
                }
                self.any = true;
                let target = units.resolve_ref(world, &reference, detached_unit.as_deref());
                let mut impulse = Vec2::new(building.x - target.x, building.y - target.y);
                impulse.limit(
                    (config.force
                        + (1.0
                            - Mathf::dst(target.x, target.y, building.x, building.y)
                                / config.range)
                            * config.scaled_force)
                        * edelta,
                );
                let definition = units.unit_type_ref(target.type_id);
                drop(config);
                let apply = |target: &mut crate::entities::Unit, world: &mut World| {
                    let remote = target.is_remote();
                    if let Some(movement) =
                        PhysicsComp::impulse_net(&mut target.vel, target.hit_size, impulse, remote)
                    {
                        target.move_by(&definition, world, movement.x, movement.y);
                    }
                };
                if let Some(holder) = detached_unit.filter(|unit| unit.reference == reference) {
                    apply(holder, world);
                } else {
                    units.with_unit_ref_mut(world, &reference, apply);
                }
            }
        } else {
            self.strength = Mathf::lerp_delta(self.strength, 0.0, 0.1, delta);
        }
        Ok(())
    }
    pub fn draw(
        &self,
        block: &crate::world::Block,
        config: &TractorBeamTurret,
        building: &Building,
        regions: &dyn RegionSource,
        draw: &mut DrawList,
        lod: &Lod,
        time: f32,
        is_payload: bool,
    ) {
        let base = config.base_region(block, regions);
        draw.sprite(
            &base.name,
            building.x,
            building.y,
            base.width * base.scale,
            base.height * base.scale,
            0.0,
        );
        let region = regions.region(&block.name);
        Drawf::shadow_region(
            draw,
            &region,
            building.x - block.size as f32 / 2.0,
            building.y - block.size as f32 / 2.0,
            self.rotation - 90.0,
        );
        draw.sprite(
            &region.name,
            building.x,
            building.y,
            region.width * region.scale,
            region.height * region.scale,
            self.rotation - 90.0,
        );
        if self.any && !is_payload {
            draw.z = Layer::BULLET;
            let angle = Angles::angle_between(building.x, building.y, self.last_x, self.last_y);
            draw.mix = Color {
                a: Mathf::absin(time, 4.0, 0.6),
                ..config.laser_color
            };
            let laser = regions.region(&format!("{}-laser", block.name));
            let end = regions.region(&format!("{}-laser-end", block.name));
            let start_name = format!("{}-laser-start", block.name);
            let start = if regions.has_region(&start_name) {
                regions.region(&start_name)
            } else {
                end.clone()
            };
            Drawf::laser(
                draw,
                &laser,
                &start,
                &end,
                building.x + Angles::trnsx(angle, config.shoot_length),
                building.y + Angles::trnsy(angle, config.shoot_length),
                self.last_x,
                self.last_y,
                self.strength * building.efficiency * config.laser_width,
                lod,
            );
            draw.mix = Color::CLEAR;
        }
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        write.write_all(&self.rotation.to_be_bytes())
    }
    pub fn read_state(&mut self, read: &mut impl Read) -> std::io::Result<()> {
        self.rotation = super::super::read_f32(read)?;
        Ok(())
    }
}

impl crate::world::blocks::rot_block::RotBlock for TractorBeamBuild {
    fn build_rotation(&self, _building: &Building) -> f32 {
        self.base.build_rotation()
    }
}
