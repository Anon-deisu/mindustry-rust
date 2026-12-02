// Source: core/src/mindustry/entities/comp/BuildingComp.java (defense update dispatch)
// Source: core/src/mindustry/world/blocks/defense/MendProjector.java
// Source: core/src/mindustry/world/blocks/defense/OverdriveProjector.java
use super::{
    ForceBuild, ForceProjector, MendBuild, MendProjector, OverdriveBuild, OverdriveProjector,
    ShieldWall, ShieldWallBuild, Wall, WallBuild,
    force_projector::{ForceContext, ShieldBulletSnapshot},
    mend_projector::MendContext,
    overdrive_projector::OverdriveContext,
    turrets::runtime::TurretRuntime,
    wall::{WallBullet, WallContext},
};
use crate::{
    ContentId, EntityId, TeamId,
    arc::{graphics::Color, math::Mathf},
    core::world::World,
    entities::{
        CombatWorld, UnitWorld,
        bullet::{Bullet, BulletType, defense_adapter::WallBulletRef},
        damage,
    },
    game::{FogControl, Rules, Teams},
    graphics::draw::{DrawList, TextureRegion},
    world::{
        Block, Building,
        consumers::{ConsumerContext, ConsumptionState},
    },
};
use std::collections::BTreeMap;
use std::io::{Read, Write};

#[derive(Clone, Debug)]
pub enum DefenseBlock {
    Wall(Wall),
    ShieldWall(ShieldWall),
    Mend(MendProjector),
    Overdrive(OverdriveProjector),
    Force(ForceProjector),
}
impl DefenseBlock {
    pub fn block(&self) -> &Block {
        match self {
            Self::Wall(v) => &v.block,
            Self::ShieldWall(v) => &v.wall.block,
            Self::Mend(v) => &v.block,
            Self::Overdrive(v) => &v.block,
            Self::Force(v) => &v.block,
        }
    }
}

/// Only subclass fields live here; Building remains exclusively in World.buildings.
pub enum DefenseState {
    Wall {
        bits: u8,
        hit: f32,
    },
    ShieldWall {
        bits: u8,
        hit: f32,
        shield: f32,
        radius: f32,
        break_timer: f32,
    },
    Mend {
        heat: f32,
        charge: f32,
        phase_heat: f32,
        smooth_efficiency: f32,
    },
    Overdrive {
        heat: f32,
        charge: f32,
        phase_heat: f32,
        smooth_efficiency: f32,
        use_progress: f32,
    },
    Force {
        broken: bool,
        buildup: f32,
        radscl: f32,
        hit: f32,
        warmup: f32,
        phase_heat: f32,
    },
}

#[derive(Clone, Debug)]
pub enum DefenseEvent {
    Heal {
        building: EntityId,
        color: Color,
    },
    HealWave {
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    },
    Lightning {
        team: TeamId,
        color: Color,
        damage: f32,
        x: f32,
        y: f32,
        rotation: f32,
        length: i32,
    },
    Sound {
        name: String,
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    },
    BuildingBulletDestroyed {
        building: EntityId,
        bullet: EntityId,
    },
    ReactorSmoke {
        x: f32,
        y: f32,
    },
    ShieldBreak {
        x: f32,
        y: f32,
        radius: f32,
        team: TeamId,
        block: ContentId,
    },
    ForceProjectorBreak,
    Absorb {
        x: f32,
        y: f32,
    },
    ForceShrink {
        x: f32,
        y: f32,
        radius: f32,
        team: TeamId,
    },
}

#[derive(Default)]
pub struct DefenseRuntime {
    pub blocks: BTreeMap<ContentId, DefenseBlock>,
    pub states: BTreeMap<EntityId, DefenseState>,
    pub events: Vec<DefenseEvent>,
    pub turrets: TurretRuntime,
}
pub struct DefensePayloadState {
    pub defense: Option<DefenseState>,
    pub turret: Option<super::turrets::TurretBuild>,
    pub point: Option<super::turrets::PointDefenseBuild>,
}
impl DefensePayloadState {
    pub fn payload_accept_item(&self, world: &World, building: &Building, item: ContentId) -> bool {
        match world.defense.turrets.blocks.get(&building.block) {
            Some(super::turrets::TurretDefinition::Item(config)) => {
                config.accept_item(self.turret.as_ref().unwrap(), item)
            }
            Some(super::turrets::TurretDefinition::Liquid(_)) => false,
            _ => building.accept_item(world.block(building.block), item),
        }
    }
    pub fn payload_handle_item(
        &mut self,
        world: &mut World,
        building: &mut Building,
        item: ContentId,
    ) {
        if let Some(super::turrets::TurretDefinition::Item(config)) =
            world.defense.turrets.blocks.get(&building.block)
        {
            let state = self.turret.as_mut().unwrap();
            config.handle_item(state, item, world.items[item as usize].name == "pyratite");
            world.defense.turrets.events.append(&mut state.events);
        } else {
            building.handle_item(item);
        }
    }
    pub fn payload_accept_liquid(
        &self,
        world: &World,
        building: &Building,
        liquid: ContentId,
    ) -> bool {
        match world.defense.turrets.blocks.get(&building.block) {
            Some(super::turrets::TurretDefinition::Liquid(config)) => {
                config.accept_liquid(building, liquid)
            }
            _ => building.accept_liquid(world.block(building.block), liquid),
        }
    }
    pub fn payload_handle_liquid(
        &mut self,
        building: &mut Building,
        liquid: ContentId,
        amount: f32,
    ) {
        building.handle_liquid(liquid, amount);
    }
    pub fn should_consume(&self, world: &World, building: &Building) -> bool {
        if let Some(turret) = &self.turret {
            return turret.should_consume(&world.defense.turrets.blocks[&building.block]);
        }
        if let Some(point) = &self.point {
            return point.should_consume(building);
        }
        building.enabled
    }
}
impl DefenseRuntime {
    /// Executes subclass field initializers for a newly constructed, unplaced payload building.
    pub fn create_payload_state(
        &self,
        block: ContentId,
        random: &mut crate::arc::math::Rand,
    ) -> Option<DefensePayloadState> {
        if let Some(config) = self.blocks.get(&block) {
            return Some(DefensePayloadState {
                defense: Some(new_defense_state(config, random)),
                turret: None,
                point: None,
            });
        }
        if self.turrets.blocks.contains_key(&block) {
            let mut turret = super::turrets::TurretBuild::default();
            turret.block = block;
            return Some(DefensePayloadState {
                defense: None,
                turret: Some(turret),
                point: None,
            });
        }
        if self.turrets.point_blocks.contains_key(&block) {
            let mut point = super::turrets::PointDefenseBuild::default();
            point.block = block;
            return Some(DefensePayloadState {
                defense: None,
                turret: None,
                point: Some(point),
            });
        }
        None
    }
    pub fn state_revision(&self, block: ContentId) -> Option<i8> {
        self.turrets
            .version(block)
            .or_else(|| self.blocks.contains_key(&block).then_some(0))
    }
    pub fn write_payload_state<W: Write>(
        &self,
        block: ContentId,
        state: &DefensePayloadState,
        output: &mut W,
    ) -> std::io::Result<bool> {
        if let Some(point) = &state.point {
            point.write_state(output)?;
            return Ok(true);
        }
        if let Some(turret) = &state.turret {
            if let super::turrets::TurretDefinition::Item(config) = &self.turrets.blocks[&block] {
                config.write_state(turret, output)?;
            } else {
                turret.write_base(output)?;
            }
            return Ok(true);
        }
        if let Some(defense) = &state.defense {
            write_defense_fields(defense, output)?;
            return Ok(true);
        }
        Ok(false)
    }
    pub fn read_payload_state<R: Read>(
        &self,
        block: ContentId,
        input: &mut R,
        revision: i8,
        random: &mut crate::arc::math::Rand,
        item_map: impl FnMut(ContentId) -> Option<ContentId>,
    ) -> std::io::Result<Option<DefensePayloadState>> {
        let mut state = DefensePayloadState {
            defense: None,
            turret: None,
            point: None,
        };
        if self.turrets.point_blocks.contains_key(&block) {
            let mut point = super::turrets::PointDefenseBuild::default();
            point.block = block;
            point.read_state(input)?;
            state.point = Some(point);
        } else if let Some(config) = self.turrets.blocks.get(&block) {
            let mut turret = super::turrets::TurretBuild::default();
            turret.block = block;
            if let super::turrets::TurretDefinition::Item(config) = config {
                config.read_state_mapped(&mut turret, input, revision, item_map)?;
            } else {
                turret.read_base(input, revision)?;
            }
            state.turret = Some(turret);
        } else if let Some(config) = self.blocks.get(&block) {
            state.defense = Some(read_defense_fields(config, input, random)?);
        } else {
            return Ok(None);
        }
        Ok(Some(state))
    }
    pub fn sense(&self, building: &Building, access: crate::logic::LAccess) -> Option<f64> {
        use crate::logic::LAccess;
        if let Some(config) = self.turrets.point_blocks.get(&building.block) {
            if access == LAccess::Range {
                return Some((config.range / 8.0) as f64);
            }
        }
        let config = self.blocks.get(&building.block)?;
        match (config, self.states.get(&building.id), access) {
            (
                DefenseBlock::Mend(config),
                Some(DefenseState::Mend { charge, .. }),
                LAccess::Progress,
            ) => Some((charge / config.reload).clamp(0.0, 1.0) as f64),
            (DefenseBlock::Mend(config), _, LAccess::Range) => Some((config.range / 8.0) as f64),
            (DefenseBlock::Overdrive(config), _, LAccess::Range) => {
                Some((config.range / 8.0) as f64)
            }
            (DefenseBlock::Force(_), Some(DefenseState::Force { buildup, .. }), LAccess::Heat) => {
                Some(*buildup as f64)
            }
            (
                DefenseBlock::Force(config),
                Some(DefenseState::Force {
                    broken,
                    buildup,
                    phase_heat,
                    ..
                }),
                LAccess::Shield,
            ) => Some(if *broken {
                0.0
            } else {
                (config.shield_health + config.phase_shield_boost * phase_heat - buildup).max(0.0)
                    as f64
            }),
            (
                DefenseBlock::Force(config),
                Some(DefenseState::Force {
                    phase_heat, radscl, ..
                }),
                LAccess::Range,
            ) => Some(
                ((config.radius + phase_heat * config.phase_radius_boost) * radscl / 8.0) as f64,
            ),
            _ => None,
        }
    }
    pub fn set_prop(
        &mut self,
        building: &Building,
        access: crate::logic::LAccess,
        value: f64,
    ) -> bool {
        if access != crate::logic::LAccess::Shield {
            return false;
        }
        if let (
            Some(DefenseBlock::Force(config)),
            Some(DefenseState::Force {
                buildup,
                phase_heat,
                ..
            }),
        ) = (
            self.blocks.get(&building.block),
            self.states.get_mut(&building.id),
        ) {
            *buildup = (config.shield_health + config.phase_shield_boost * *phase_heat
                - value as f32)
                .max(0.0);
            true
        } else {
            false
        }
    }
    pub fn refresh_block_base(&mut self, id: ContentId, block: &Block) {
        if let Some(definition) = self.blocks.get_mut(&id) {
            match definition {
                DefenseBlock::Wall(value) => value.block = block.clone(),
                DefenseBlock::ShieldWall(value) => value.wall.block = block.clone(),
                DefenseBlock::Mend(value) => value.block = block.clone(),
                DefenseBlock::Overdrive(value) => value.block = block.clone(),
                DefenseBlock::Force(value) => value.block = block.clone(),
            }
        }
        if let Some(definition) = self.turrets.blocks.get_mut(&id) {
            definition.block = block.clone();
        }
        if let Some(definition) = self.turrets.point_blocks.get_mut(&id) {
            definition.block = block.clone();
        }
    }
    pub fn take_payload_state(&mut self, id: EntityId) -> DefensePayloadState {
        let mut defense = self.states.remove(&id);
        match defense.as_mut() {
            Some(DefenseState::ShieldWall { radius, .. }) => *radius = 0.0,
            Some(DefenseState::Force { radscl, warmup, .. }) => {
                *radscl = 0.0;
                *warmup = 0.0;
            }
            _ => {}
        }
        DefensePayloadState {
            defense,
            turret: self.turrets.states.remove(&id),
            point: self.turrets.point_states.remove(&id),
        }
    }
    pub fn restore_payload_state(&mut self, id: EntityId, state: DefensePayloadState) {
        if let Some(defense) = state.defense {
            self.states.insert(id, defense);
        }
        if let Some(turret) = state.turret {
            self.turrets.states.insert(id, turret);
        }
        if let Some(point) = state.point {
            self.turrets.point_states.insert(id, point);
        }
    }
    pub fn append_stats(
        &self,
        stats: &mut crate::world::meta::Stats,
        block: ContentId,
        _bullets: &[crate::entities::bullet::BulletDefinition],
    ) -> bool {
        use crate::world::meta::{Stat, StatUnit, StatValue};
        let wall_stats = |stats: &mut crate::world::meta::Stats, wall: &Wall| {
            if wall.chance_deflect > 0.0 {
                stats.add_value(Stat::BASE_DEFLECT_CHANCE, wall.chance_deflect);
            }
            if wall.lightning_chance > 0.0 {
                stats.add_number(
                    Stat::LIGHTNING_CHANCE,
                    wall.lightning_chance * 100.0,
                    StatUnit::PERCENT,
                );
                stats.add_value(Stat::LIGHTNING_DAMAGE, wall.lightning_damage);
            }
        };
        if let Some(config) = self.blocks.get(&block) {
            match config {
                DefenseBlock::Wall(wall) => wall_stats(stats, wall),
                DefenseBlock::ShieldWall(wall) => {
                    wall_stats(stats, &wall.wall);
                    stats.add_value(Stat::SHIELD_HEALTH, wall.shield_health);
                }
                DefenseBlock::Mend(mend) => {
                    stats.time_period = mend.use_time;
                    stats.add_number(
                        Stat::REPAIR_TIME,
                        mend.repair_time_seconds() as f32,
                        StatUnit::SECONDS,
                    );
                    stats.add_number(Stat::RANGE, mend.range / 8.0, StatUnit::BLOCKS);
                }
                DefenseBlock::Overdrive(overdrive) => {
                    stats.time_period = overdrive.use_time;
                    stats.add(
                        Stat::SPEED_INCREASE,
                        StatValue::Text(format!(
                            "+{}%",
                            (overdrive.speed_boost * 100.0 - 100.0) as i32
                        )),
                    );
                    stats.add_number(Stat::RANGE, overdrive.range / 8.0, StatUnit::BLOCKS);
                    stats.add_number(
                        Stat::PRODUCTION_TIME,
                        overdrive.use_time / 60.0,
                        StatUnit::SECONDS,
                    );
                }
                DefenseBlock::Force(force) => {
                    if force.item_consumer.is_some() {
                        stats.time_period = force.phase_use_time;
                    }
                    stats.add_value(Stat::SHIELD_HEALTH, force.shield_health);
                    stats.add_number(Stat::RANGE, force.radius / 8.0, StatUnit::BLOCKS);
                    stats.add_number(
                        Stat::REGENERATION_RATE,
                        force.cooldown_normal * 60.0,
                        StatUnit::PER_SECOND,
                    );
                    stats.add_number(
                        Stat::COOLDOWN_TIME,
                        (force.shield_health / force.cooldown_broken_base / 60.0) as i32 as f32,
                        StatUnit::SECONDS,
                    );
                }
            }
            return true;
        }
        if let Some(config) = self.turrets.point_blocks.get(&block) {
            stats.add_number(Stat::SHOOT_RANGE, config.range / 8.0, StatUnit::BLOCKS);
            if config.activation_time > 0.0 {
                stats.add_number(
                    Stat::ACTIVATION_TIME,
                    config.activation_time / 60.0,
                    StatUnit::SECONDS,
                );
            }
            stats.add_number(Stat::RELOAD, 60.0 / config.reload, StatUnit::PER_SECOND);
            stats.add_value(Stat::DAMAGE, config.bullet_damage);
            return true;
        }
        let Some(config) = self.turrets.blocks.get(&block) else {
            return false;
        };
        stats.add_number(Stat::SHOOT_RANGE, config.range / 8.0, StatUnit::BLOCKS);
        if config.activation_time > 0.0 {
            stats.add_number(
                Stat::ACTIVATION_TIME,
                config.activation_time / 60.0,
                StatUnit::SECONDS,
            );
        }
        stats.add_number(
            Stat::INACCURACY,
            config.inaccuracy as i32 as f32,
            StatUnit::DEGREES,
        );
        stats.add_number(
            Stat::RELOAD,
            60.0 / (config.reload
                + if config.reload_while_charging {
                    0.0
                } else {
                    config.shoot.base().first_shot_delay
                })
                * config.shoot.base().shots as f32,
            StatUnit::PER_SECOND,
        );
        stats.add_bool(Stat::TARGETS_AIR, config.target_air);
        stats.add_bool(Stat::TARGETS_GROUND, config.target_ground);
        if config.ammo_per_shot != 1 {
            stats.add_number(
                Stat::AMMO_USE,
                config.ammo_per_shot as f32,
                StatUnit::PER_SHOT,
            );
        }
        if config.heat_requirement > 0.0 {
            stats.add_number(Stat::INPUT, config.heat_requirement, StatUnit::HEAT_UNITS);
            if config.max_heat_efficiency > 0.0 {
                stats.add_number(
                    Stat::MAX_EFFICIENCY,
                    (config.max_heat_efficiency * 100.0) as i32 as f32,
                    StatUnit::PERCENT,
                );
            }
        }
        if matches!(config, super::turrets::TurretDefinition::Item(_)) {
            stats.remove(&Stat::ITEM_CAPACITY);
            stats.add_number(
                Stat::AMMO_CAPACITY,
                (config.max_ammo / config.ammo_per_shot.max(1)) as f32,
                StatUnit::SHOTS,
            );
        }
        true
    }
    pub fn register(&mut self, block: DefenseBlock) {
        self.blocks.insert(block.block().id, block);
    }
    pub fn handles(&self, block: ContentId) -> bool {
        self.blocks.contains_key(&block) || self.turrets.handles(block)
    }
    pub fn begin_update(world: &mut World) {
        world
            .defense
            .turrets
            .point_states
            .retain(|id, _| world.buildings.contains_key(id));
        world
            .defense
            .states
            .retain(|id, _| world.buildings.contains_key(id));
        world
            .defense
            .turrets
            .states
            .retain(|id, _| world.buildings.contains_key(id));
    }
    pub fn update_one(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        rules: &Rules,
        teams: &mut Teams,
        fog: &FogControl,
        campaign: bool,
        id: EntityId,
        delta: f32,
    ) {
        if world.buildings[&id].sleeping {
            return;
        }
        if world.defense.turrets.handles(world.buildings[&id].block) {
            TurretRuntime::update_one_world(
                world, combat, units, rules, teams, fog, campaign, id, delta,
            );
        } else {
            Self::update_defense_one(world, combat, units, rules, id, delta);
        }
    }
    pub fn created(&mut self, building: &Building) {
        self.turrets.created(building);
    }
    pub fn accept_item(&self, building: &Building, item: ContentId) -> Option<bool> {
        self.turrets.accept_item(building, item)
    }
    pub fn handle_item(&mut self, building: &Building, item: ContentId, pyratite: bool) -> bool {
        self.turrets.handle_item(building, item, pyratite)
    }
    pub fn accept_stack(&self, building: &Building, item: ContentId, amount: i32) -> Option<i32> {
        self.turrets.accept_stack(building, item, amount)
    }
    pub fn accept_liquid(&self, building: &Building, liquid: ContentId) -> Option<bool> {
        self.turrets.accept_liquid(building, liquid)
    }
    /// ExplosionShield dispatch used by crashing units and dynamic explosion waves.
    pub fn absorb_explosion_candidates(
        world: &mut World,
        candidates: &[EntityId],
        x: f32,
        y: f32,
        damage: f32,
    ) -> bool {
        for id in candidates {
            let building = &world.buildings[id];
            let Some(DefenseBlock::Force(config)) = world.defense.blocks.get(&building.block)
            else {
                continue;
            };
            let DefenseState::Force {
                broken,
                buildup,
                radscl,
                hit,
                phase_heat,
                ..
            } = world.defense.states.get_mut(id).unwrap()
            else {
                unreachable!()
            };
            let radius = (config.radius + *phase_heat * config.phase_radius_boost) * *radscl;
            if !*broken
                && crate::arc::math::geom::Intersector::is_in_regular_polygon(
                    config.sides,
                    building.x,
                    building.y,
                    radius,
                    config.shield_rotation,
                    x,
                    y,
                )
            {
                world.defense.events.push(DefenseEvent::Absorb { x, y });
                *hit = 1.0;
                *buildup += damage * config.crash_damage_multiplier;
                return true;
            }
        }
        false
    }
    /// Legacy caller retained until UnitWorld receives the canonical Teams.present index.
    pub fn absorb_explosion(
        &mut self,
        world: &World,
        ignore_team: TeamId,
        x: f32,
        y: f32,
        damage: f32,
    ) -> bool {
        for (&id, state) in &mut self.states {
            let DefenseState::Force {
                broken,
                buildup,
                radscl,
                hit,
                phase_heat,
                ..
            } = state
            else {
                continue;
            };
            let building = &world.buildings[&id];
            if building.team == ignore_team || *broken {
                continue;
            }
            let DefenseBlock::Force(config) = &self.blocks[&building.block] else {
                unreachable!()
            };
            let radius = (config.radius + *phase_heat * config.phase_radius_boost) * *radscl;
            if crate::arc::math::geom::Intersector::is_in_regular_polygon(
                config.sides,
                building.x,
                building.y,
                radius,
                config.shield_rotation,
                x,
                y,
            ) {
                self.events.push(DefenseEvent::Absorb { x, y });
                *hit = 1.0;
                *buildup += damage * config.crash_damage_multiplier;
                return true;
            }
        }
        false
    }
    pub fn remove(&mut self, id: EntityId) {
        self.states.remove(&id);
        self.turrets.remove(id);
    }
    pub fn wall_region(&self, world: &World, building: &Building) -> Option<String> {
        let config = match self.blocks.get(&building.block)? {
            DefenseBlock::Wall(config) => config,
            DefenseBlock::ShieldWall(config) => &config.wall,
            _ => return None,
        };
        if !config.autotile {
            return None;
        }
        let bits = neighbor_bits(world, building, config.block.size)
            .into_iter()
            .enumerate()
            .fold(0, |mask, (i, same)| mask | ((same as usize) << i));
        Some(format!(
            "{}-{}",
            config.block.name,
            super::super::tile_bitmask::VALUES[bits]
        ))
    }
    /// ShieldWall's damage override also applies to splash damage and other non-bullet sources.
    pub fn filter_damage(&mut self, building: &Building, damage: f32) -> f32 {
        let Some(DefenseBlock::ShieldWall(config)) = self.blocks.get(&building.block) else {
            return damage;
        };
        let state = self
            .states
            .entry(building.id)
            .or_insert(DefenseState::ShieldWall {
                bits: 0,
                hit: 0.0,
                shield: config.shield_health,
                radius: 0.0,
                break_timer: 0.0,
            });
        let DefenseState::ShieldWall {
            hit,
            shield,
            break_timer,
            ..
        } = state
        else {
            unreachable!()
        };
        let taken = if *break_timer > 0.0 || building.potential_efficiency <= 0.0 {
            0.0
        } else {
            (*shield).min(damage)
        };
        *shield -= taken;
        if taken > 0.0 {
            *hit = 1.0;
        }
        if *shield <= 0.00001 && taken > 0.0 {
            *break_timer = config.break_cooldown;
        }
        (damage - taken).max(0.0)
    }
    pub fn on_removed(&mut self, building: &Building) {
        if let (
            Some(DefenseBlock::Force(config)),
            Some(DefenseState::Force {
                broken: false,
                radscl,
                phase_heat,
                ..
            }),
        ) = (
            self.blocks.get(&building.block),
            self.states.get(&building.id),
        ) {
            let radius = (config.radius + phase_heat * config.phase_radius_boost) * radscl;
            if radius > 1.0 {
                self.events.push(DefenseEvent::ForceShrink {
                    x: building.x,
                    y: building.y,
                    radius,
                    team: building.team,
                });
            }
        }
        self.remove(building.id);
    }
    pub fn read_state<R: Read>(
        &mut self,
        id: EntityId,
        block: ContentId,
        input: &mut R,
        revision: i8,
        random: &mut crate::arc::math::Rand,
    ) -> std::io::Result<bool> {
        self.read_state_mapped(id, block, input, revision, random, Some)
    }
    pub fn read_state_mapped<R: Read>(
        &mut self,
        id: EntityId,
        block: ContentId,
        input: &mut R,
        revision: i8,
        random: &mut crate::arc::math::Rand,
        item_map: impl FnMut(ContentId) -> Option<ContentId>,
    ) -> std::io::Result<bool> {
        if self.turrets.handles(block) {
            return self
                .turrets
                .read_state_mapped(id, block, input, revision, item_map);
        }
        let Some(config) = self.blocks.get(&block) else {
            return Ok(false);
        };
        let state = read_defense_fields(config, input, random)?;
        self.states.insert(id, state);
        Ok(true)
    }
    pub fn write_state<W: Write>(&self, id: EntityId, output: &mut W) -> std::io::Result<bool> {
        if let Some(state) = self.turrets.point_states.get(&id) {
            return self.turrets.write_state(id, state.block, output);
        }
        if let Some(state) = self.turrets.states.get(&id) {
            return self.turrets.write_state(id, state.block, output);
        }
        let Some(state) = self.states.get(&id) else {
            return Ok(false);
        };
        write_defense_fields(state, output)?;
        Ok(true)
    }
    /// Draws subclass overlays using the same canonical Building moved out only for this call.
    pub fn draw(
        &mut self,
        world: &mut World,
        delta: f32,
        paused: bool,
        animate_shields: bool,
        mut region: impl FnMut(&str) -> TextureRegion,
        mut team_color: impl FnMut(TeamId) -> Color,
        draw: &mut DrawList,
    ) {
        for (&id, state) in &mut self.states {
            let Some(base) = world.buildings.remove(&id) else {
                continue;
            };
            let config = &self.blocks[&base.block];
            let base = match (config, state) {
                (DefenseBlock::Wall(config), DefenseState::Wall { bits, hit }) => {
                    let mut build = WallBuild {
                        base,
                        autotile_bits: *bits,
                        hit: *hit,
                    };
                    build.draw(config, delta, paused, draw);
                    *hit = build.hit;
                    build.base
                }
                (
                    DefenseBlock::ShieldWall(config),
                    DefenseState::ShieldWall {
                        bits,
                        hit,
                        shield,
                        radius,
                        break_timer,
                    },
                ) => {
                    let color = team_color(base.team);
                    let build = ShieldWallBuild {
                        wall: WallBuild {
                            base,
                            autotile_bits: *bits,
                            hit: *hit,
                        },
                        shield: *shield,
                        shield_radius: *radius,
                        break_timer: *break_timer,
                    };
                    build.draw(
                        config,
                        &region(&format!("{}-glow", config.wall.block.name)),
                        color,
                        world.time,
                        animate_shields,
                        draw,
                    );
                    build.wall.base
                }
                (
                    DefenseBlock::Mend(config),
                    DefenseState::Mend {
                        heat,
                        charge,
                        phase_heat,
                        smooth_efficiency,
                    },
                ) => {
                    let build = MendBuild {
                        base,
                        heat: *heat,
                        charge: *charge,
                        phase_heat: *phase_heat,
                        smooth_efficiency: *smooth_efficiency,
                    };
                    build.draw(
                        config,
                        &region(&format!("{}-top", config.block.name)),
                        world.time,
                        1.0,
                        true,
                        draw,
                    );
                    build.base
                }
                (
                    DefenseBlock::Overdrive(config),
                    DefenseState::Overdrive {
                        heat,
                        charge,
                        phase_heat,
                        smooth_efficiency,
                        use_progress,
                    },
                ) => {
                    let build = OverdriveBuild {
                        base,
                        heat: *heat,
                        charge: *charge,
                        phase_heat: *phase_heat,
                        smooth_efficiency: *smooth_efficiency,
                        use_progress: *use_progress,
                    };
                    build.draw(
                        config,
                        &region(&format!("{}-top", config.block.name)),
                        world.time,
                        1.0,
                        true,
                        draw,
                    );
                    build.base
                }
                (
                    DefenseBlock::Force(config),
                    DefenseState::Force {
                        broken,
                        buildup,
                        radscl,
                        hit,
                        warmup,
                        phase_heat,
                    },
                ) => {
                    let color = team_color(base.team);
                    let build = ForceBuild {
                        base,
                        broken: *broken,
                        buildup: *buildup,
                        radscl: *radscl,
                        hit: *hit,
                        warmup: *warmup,
                        phase_heat: *phase_heat,
                    };
                    build.draw_overlay(
                        config,
                        &region(&format!("{}-top", config.block.name)),
                        color,
                        animate_shields,
                        draw,
                    );
                    build.base
                }
                _ => unreachable!("defense configuration and state must match"),
            };
            world.buildings.insert(id, base);
        }
    }
    pub fn collide_wall(
        world: &mut World,
        bullet: &mut Bullet,
        definition: &BulletType,
        id: EntityId,
        mut lightning: impl FnMut(&mut World, TeamId, Color, f32, f32, f32, f32, i32),
    ) -> Option<bool> {
        let config = world
            .defense
            .blocks
            .get(&world.buildings[&id].block)?
            .clone();
        if !matches!(&config, DefenseBlock::Wall(_) | DefenseBlock::ShieldWall(_)) {
            return None;
        }
        let base = world.buildings.remove(&id).unwrap();
        let mut damage = definition.building_damage(bullet);
        if !definition.pierce_armor {
            damage = damage::apply_armor(
                damage,
                world.block(base.block).armor
                    * definition.armor_multiplier
                    * definition.block_armor_multiplier,
            );
        }
        let bullet_id = bullet.id;
        let mut state = world
            .defense
            .states
            .remove(&id)
            .unwrap_or_else(|| match &config {
                DefenseBlock::Wall(_) => DefenseState::Wall { bits: 0, hit: 0.0 },
                DefenseBlock::ShieldWall(config) => DefenseState::ShieldWall {
                    bits: 0,
                    hit: 0.0,
                    shield: config.shield_health,
                    radius: 0.0,
                    break_timer: 0.0,
                },
                _ => unreachable!(),
            });
        let mut events = Vec::new();
        let (base, remove) = match (&config, &mut state) {
            (DefenseBlock::Wall(config), DefenseState::Wall { bits, hit }) => {
                let mut build = WallBuild {
                    base,
                    autotile_bits: *bits,
                    hit: *hit,
                };
                let mut context = WallCollisionContext {
                    world,
                    events: &mut events,
                    lightning: &mut lightning,
                    config,
                    damage,
                    shield: None,
                };
                let remove = build.collision(
                    config,
                    &mut WallBulletRef { bullet, definition },
                    &mut context,
                );
                *bits = build.autotile_bits;
                *hit = build.hit;
                (build.base, remove)
            }
            (
                DefenseBlock::ShieldWall(config),
                DefenseState::ShieldWall {
                    bits,
                    hit,
                    shield,
                    radius: _,
                    break_timer,
                },
            ) => {
                let mut build = WallBuild {
                    base,
                    autotile_bits: *bits,
                    hit: *hit,
                };
                let mut context = WallCollisionContext {
                    world,
                    events: &mut events,
                    lightning: &mut lightning,
                    config: &config.wall,
                    damage,
                    shield: Some(ShieldDamage {
                        shield,
                        break_timer,
                        cooldown: config.break_cooldown,
                    }),
                };
                let remove = build.collision(
                    &config.wall,
                    &mut WallBulletRef { bullet, definition },
                    &mut context,
                );
                *bits = build.autotile_bits;
                *hit = build.hit;
                (build.base, remove)
            }
            _ => unreachable!("wall state must match its registered type"),
        };
        let dead = base.dead;
        world.buildings.insert(id, base);
        if dead {
            world.remove_building(id);
            world.defense.states.remove(&id);
            events.push(DefenseEvent::BuildingBulletDestroyed {
                building: id,
                bullet: bullet_id,
            });
        } else {
            world.defense.states.insert(id, state);
        }
        world.defense.events.append(&mut events);
        Some(remove)
    }
    fn update_defense_one(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        rules: &Rules,
        id: EntityId,
        delta: f32,
    ) {
        let mut building = world.buildings.remove(&id).unwrap();
        let config = world.defense.blocks[&building.block].clone();
        let block = &world.blocks[building.block as usize];
        building.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(&building);
        consumption.cheating = world.logistics.cheating_teams.contains(&building.team);
        building.update_consumption(
            block,
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
        if !building.enabled && block.no_update_disabled {
            world.buildings.insert(id, building);
            return;
        }
        let mut state = world
            .defense
            .states
            .remove(&id)
            .unwrap_or_else(|| match &config {
                DefenseBlock::Wall(_) => DefenseState::Wall { bits: 0, hit: 0.0 },
                DefenseBlock::ShieldWall(config) => DefenseState::ShieldWall {
                    bits: 0,
                    hit: 0.0,
                    shield: config.shield_health,
                    radius: 0.0,
                    break_timer: 0.0,
                },
                DefenseBlock::Mend(config) => DefenseState::Mend {
                    heat: 0.0,
                    charge: world.rng.random_max(config.reload),
                    phase_heat: 0.0,
                    smooth_efficiency: 0.0,
                },
                DefenseBlock::Overdrive(config) => DefenseState::Overdrive {
                    heat: 0.0,
                    charge: world.rng.random_max(config.reload),
                    phase_heat: 0.0,
                    smooth_efficiency: 0.0,
                    use_progress: 0.0,
                },
                DefenseBlock::Force(_) => DefenseState::Force {
                    broken: true,
                    buildup: 0.0,
                    radscl: 0.0,
                    hit: 0.0,
                    warmup: 0.0,
                    phase_heat: 0.0,
                },
            });
        let mut events = Vec::new();
        let mut context = RuntimeContext {
            world,
            events: &mut events,
        };
        let building = match (&config, &mut state) {
            (DefenseBlock::Wall(config), DefenseState::Wall { bits, hit }) => {
                let mut build = WallBuild {
                    base: building,
                    autotile_bits: *bits,
                    hit: *hit,
                };
                if config.autotile {
                    build.update_autotile_bits(neighbor_bits(
                        context.world,
                        &build.base,
                        config.block.size,
                    ));
                }
                *bits = build.autotile_bits;
                *hit = build.hit;
                build.base
            }
            (
                DefenseBlock::ShieldWall(config),
                DefenseState::ShieldWall {
                    bits,
                    hit,
                    shield,
                    radius,
                    break_timer,
                },
            ) => {
                let mut build = ShieldWallBuild {
                    wall: WallBuild {
                        base: building,
                        autotile_bits: *bits,
                        hit: *hit,
                    },
                    shield: *shield,
                    shield_radius: *radius,
                    break_timer: *break_timer,
                };
                let can_consume = build.wall.base.potential_efficiency > 0.0;
                build.update_tile(config, delta, can_consume);
                if config.wall.autotile {
                    build.wall.update_autotile_bits(neighbor_bits(
                        context.world,
                        &build.wall.base,
                        config.wall.block.size,
                    ));
                }
                *bits = build.wall.autotile_bits;
                *hit = build.wall.hit;
                *shield = build.shield;
                *radius = build.shield_radius;
                *break_timer = build.break_timer;
                build.wall.base
            }
            (
                DefenseBlock::Mend(config),
                DefenseState::Mend {
                    heat,
                    charge,
                    phase_heat,
                    smooth_efficiency,
                },
            ) => {
                let mut build = MendBuild {
                    base: building,
                    heat: *heat,
                    charge: *charge,
                    phase_heat: *phase_heat,
                    smooth_efficiency: *smooth_efficiency,
                };
                build.update_tile(config, delta, &mut context);
                context
                    .world
                    .block_indexer
                    .notify_health_changed(&build.base);
                *heat = build.heat;
                *charge = build.charge;
                *phase_heat = build.phase_heat;
                *smooth_efficiency = build.smooth_efficiency;
                build.base
            }
            (
                DefenseBlock::Overdrive(config),
                DefenseState::Overdrive {
                    heat,
                    charge,
                    phase_heat,
                    smooth_efficiency,
                    use_progress,
                },
            ) => {
                let mut build = OverdriveBuild {
                    base: building,
                    heat: *heat,
                    charge: *charge,
                    phase_heat: *phase_heat,
                    smooth_efficiency: *smooth_efficiency,
                    use_progress: *use_progress,
                };
                build.update_tile(config, delta, &mut context);
                *heat = build.heat;
                *charge = build.charge;
                *phase_heat = build.phase_heat;
                *smooth_efficiency = build.smooth_efficiency;
                *use_progress = build.use_progress;
                build.base
            }
            (
                DefenseBlock::Force(config),
                DefenseState::Force {
                    broken,
                    buildup,
                    radscl,
                    hit,
                    warmup,
                    phase_heat,
                },
            ) => {
                let mut build = ForceBuild {
                    base: building,
                    broken: *broken,
                    buildup: *buildup,
                    radscl: *radscl,
                    hit: *hit,
                    warmup: *warmup,
                    phase_heat: *phase_heat,
                };
                let mut force_context = ForceRuntimeContext {
                    common: &mut context,
                    combat,
                    units,
                    rules,
                    config,
                    delta,
                };
                build.update_tile(config, delta, &mut force_context);
                *broken = build.broken;
                *buildup = build.buildup;
                *radscl = build.radscl;
                *hit = build.hit;
                *warmup = build.warmup;
                *phase_heat = build.phase_heat;
                build.base
            }
            _ => unreachable!("defense configuration changed without replacing its building"),
        };
        context.world.buildings.insert(id, building);
        context.world.defense.states.insert(id, state);
        context.world.defense.events.append(context.events);
    }
}

struct ForceRuntimeContext<'a, 'b> {
    common: &'a mut RuntimeContext<'b>,
    combat: &'a mut CombatWorld,
    units: &'a mut UnitWorld,
    rules: &'a Rules,
    config: &'a ForceProjector,
    delta: f32,
}
impl ForceContext for ForceRuntimeContext<'_, '_> {
    fn phase_valid(&self, building: &Building) -> bool {
        self.config.item_consumer.as_ref().is_some_and(|consumer| {
            consumer.efficiency(
                building,
                self.delta,
                ConsumptionState::base(building),
                ConsumerContext {
                    items: &self.common.world.items,
                    liquids: &self.common.world.liquids,
                },
            ) > 0.0
        })
    }
    fn timer(&mut self, building: &mut Building, timer: i32, interval: f32) -> bool {
        building.timer(timer as usize, interval, self.common.world.time)
    }
    fn consume(&mut self, building: &mut Building) {
        building.consume(
            self.common.world.block(building.block),
            ConsumerContext {
                items: &self.common.world.items,
                liquids: &self.common.world.liquids,
            },
        );
    }
    fn chance_delta(&mut self, chance: f64, delta: f32) -> bool {
        Mathf::chance_delta(&mut self.common.world.rng, chance, delta)
    }
    fn reactor_smoke(&mut self, building: &Building) {
        let x = building.x + self.common.world.rng.range(4.0);
        let y = building.y + self.common.world.rng.range(4.0);
        self.common.events.push(DefenseEvent::ReactorSmoke { x, y });
    }
    fn update_coolant(&mut self, building: &mut Building) -> Option<f32> {
        let coolant = self.config.coolant_consumer.as_ref()?;
        if coolant.efficiency(building, self.delta, &self.common.world.liquids) <= 0.0 {
            return None;
        }
        coolant.update(building, self.delta, &self.common.world.liquids);
        let liquid = building.liquids.as_ref().unwrap().current();
        Some(self.common.world.liquids[liquid as usize].heat_capacity)
    }
    fn shield_break(&mut self, building: &Building, radius: f32) {
        self.common.events.push(DefenseEvent::ShieldBreak {
            x: building.x,
            y: building.y,
            radius,
            team: building.team,
            block: building.block,
        });
        self.common.events.push(DefenseEvent::Sound {
            name: "shieldBreak".into(),
            x: building.x,
            y: building.y,
            pitch: 1.0,
            volume: 1.0,
        });
    }
    fn force_projector_break_trigger(&mut self) {
        self.common.events.push(DefenseEvent::ForceProjectorBreak);
    }
    fn default_team(&self) -> TeamId {
        self.common.world.default_team
    }
    fn bullets_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<EntityId> {
        self.combat
            .intersect_bullets(crate::arc::math::Rect::new(x, y, width, height))
    }
    fn bullet(&self, id: EntityId) -> ShieldBulletSnapshot {
        let bullet = self.combat.bullet_ref(id);
        let definition = &self.combat.bullet_types[bullet.type_id as usize];
        ShieldBulletSnapshot {
            x: bullet.x,
            y: bullet.y,
            team: bullet.team,
            absorbable: definition.absorbable,
            absorbed: bullet.absorbed,
            shield_damage: definition.shield_damage(bullet),
        }
    }
    fn absorb_bullet(&mut self, id: EntityId) -> ShieldBulletSnapshot {
        let snapshot = self.bullet(id);
        self.combat.absorb_with_units(
            id,
            self.common.world,
            &mut crate::entities::UnitCombatAccess::new(self.units, self.rules),
        );
        snapshot
    }
    fn absorbed_bullet(&mut self, bullet: ShieldBulletSnapshot, hit_sound_volume: f32) {
        self.common.events.push(DefenseEvent::Sound {
            name: "shieldHit".into(),
            x: bullet.x,
            y: bullet.y,
            pitch: 1.0 + self.common.world.rng.range(0.1),
            volume: hit_sound_volume,
        });
        self.common.events.push(DefenseEvent::Absorb {
            x: bullet.x,
            y: bullet.y,
        });
    }
    fn absorb_explosion_effect(&mut self, x: f32, y: f32) {
        self.common.events.push(DefenseEvent::Absorb { x, y });
    }
    fn force_shrink(&mut self, building: &Building, radius: f32) {
        self.common.events.push(DefenseEvent::ForceShrink {
            x: building.x,
            y: building.y,
            radius,
            team: building.team,
        });
    }
}

struct ShieldDamage<'a> {
    shield: &'a mut f32,
    break_timer: &'a mut f32,
    cooldown: f32,
}
struct WallCollisionContext<'a> {
    world: &'a mut World,
    events: &'a mut Vec<DefenseEvent>,
    lightning: &'a mut dyn FnMut(&mut World, TeamId, Color, f32, f32, f32, f32, i32),
    config: &'a Wall,
    damage: f32,
    shield: Option<ShieldDamage<'a>>,
}
impl WallContext for WallCollisionContext<'_> {
    fn building_collision(&mut self, building: &mut Building, _bullet: &mut dyn WallBullet) {
        let mut damage = self.damage;
        if let Some(shield) = &mut self.shield {
            let taken = if *shield.break_timer > 0.0 || building.potential_efficiency <= 0.0 {
                0.0
            } else {
                (*shield.shield).min(damage)
            };
            *shield.shield -= taken;
            if *shield.shield <= 0.00001 && taken > 0.0 {
                *shield.break_timer = shield.cooldown;
            }
            damage -= taken;
        }
        if damage > 0.0 {
            self.world.damage_detached_building(building, damage);
        }
    }
    fn chance(&mut self, probability: f64) -> bool {
        self.world.rng.chance(probability)
    }
    fn lightning(
        &mut self,
        team: TeamId,
        color: Color,
        damage: f32,
        x: f32,
        y: f32,
        rotation: f32,
        length: i32,
    ) {
        (self.lightning)(self.world, team, color, damage, x, y, rotation, length);
    }
    fn lightning_sound(&mut self, building: &Building) {
        self.events.push(DefenseEvent::Sound {
            name: self.config.lightning_sound.clone(),
            x: building.x,
            y: building.y,
            pitch: self.world.rng.random(0.9, 1.1),
            volume: 1.0,
        });
    }
    fn deflect_sound(&mut self, building: &Building) {
        self.events.push(DefenseEvent::Sound {
            name: self.config.deflect_sound.clone(),
            x: building.x,
            y: building.y,
            pitch: self.world.rng.random(0.9, 1.1),
            volume: 1.0,
        });
    }
}

fn neighbor_bits(world: &World, building: &Building, size: i32) -> [bool; 8] {
    let directions = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    std::array::from_fn(|i| {
        let (dx, dy) = directions[i];
        world
            .build(building.tile_x() + dx * size, building.tile_y() + dy * size)
            .is_some_and(|other| other.block == building.block && other.team == building.team)
    })
}
fn in_range(world: &World, source: &Building, other: &Building, range: f32) -> bool {
    let block = world.block(other.block);
    let radius = range + block.size as f32 * 4.0;
    other.team == source.team
        && !block.privileged
        && (other.x - source.x).powi(2) + (other.y - source.y).powi(2) <= radius * radius
}

struct RuntimeContext<'a> {
    world: &'a mut World,
    events: &'a mut Vec<DefenseEvent>,
}
impl MendContext for RuntimeContext<'_> {
    fn time(&self) -> f32 {
        self.world.time
    }
    fn check_suppression(&mut self, building: &Building) -> bool {
        building.is_heal_suppressed(
            self.world.block(building.block).suppressable,
            self.world.time,
        )
    }
    fn timer(&mut self, building: &mut Building, timer: i32, interval: f32) -> bool {
        building.timer(timer as usize, interval, self.world.time)
    }
    fn consume(&mut self, building: &mut Building) {
        building.consume(
            self.world.block(building.block),
            ConsumerContext {
                items: &self.world.items,
                liquids: &self.world.liquids,
            },
        );
    }
    fn nearby_buildings(&mut self, building: &Building, range: f32) -> Vec<EntityId> {
        let mut ids = self
            .world
            .buildings
            .values()
            .filter(|other| in_range(self.world, building, other, range))
            .map(|other| other.id)
            .collect::<Vec<_>>();
        if !self.world.block(building.block).privileged {
            ids.push(building.id);
        }
        ids
    }
    fn building(&self, id: EntityId) -> &Building {
        &self.world.buildings[&id]
    }
    fn is_heal_suppressed(&self, id: EntityId) -> bool {
        let building = &self.world.buildings[&id];
        building.is_heal_suppressed(
            self.world.block(building.block).suppressable,
            self.world.time,
        )
    }
    fn heal(&mut self, id: EntityId, amount: f32) {
        let building = self.world.buildings.get_mut(&id).unwrap();
        building.heal(amount);
        self.world.block_indexer.notify_health_changed(building);
    }
    fn recently_healed(&mut self, id: EntityId) {
        self.world.buildings.get_mut(&id).unwrap().last_heal_time = self.world.time;
    }
    fn heal_effect(&mut self, id: EntityId, color: Color) {
        self.events.push(DefenseEvent::Heal {
            building: id,
            color,
        });
    }
    fn mend_sound(&mut self, building: &Building, volume: f32) {
        self.events.push(DefenseEvent::HealWave {
            x: building.x,
            y: building.y,
            pitch: 1.0 + self.world.rng.range(0.1),
            volume,
        });
    }
}
impl OverdriveContext for RuntimeContext<'_> {
    fn nearby_overdrivable_buildings(&mut self, building: &Building, range: f32) -> Vec<EntityId> {
        self.world
            .buildings
            .values()
            .filter(|other| {
                in_range(self.world, building, other, range)
                    && self.world.block(other.block).can_overdrive
            })
            .map(|other| other.id)
            .collect()
    }
    fn apply_boost(&mut self, id: EntityId, intensity: f32, duration: f32) {
        self.world
            .buildings
            .get_mut(&id)
            .unwrap()
            .apply_boost(intensity, duration, true);
    }
    fn consume(&mut self, building: &mut Building) {
        building.consume(
            self.world.block(building.block),
            ConsumerContext {
                items: &self.world.items,
                liquids: &self.world.liquids,
            },
        );
    }
}

fn new_defense_state(config: &DefenseBlock, random: &mut crate::arc::math::Rand) -> DefenseState {
    match config {
        DefenseBlock::Wall(_) => DefenseState::Wall { bits: 0, hit: 0.0 },
        DefenseBlock::ShieldWall(config) => DefenseState::ShieldWall {
            bits: 0,
            hit: 0.0,
            shield: config.shield_health,
            radius: 0.0,
            break_timer: 0.0,
        },
        DefenseBlock::Mend(config) => DefenseState::Mend {
            heat: 0.0,
            charge: random.random_max(config.reload),
            phase_heat: 0.0,
            smooth_efficiency: 0.0,
        },
        DefenseBlock::Overdrive(config) => DefenseState::Overdrive {
            heat: 0.0,
            charge: random.random_max(config.reload),
            phase_heat: 0.0,
            smooth_efficiency: 0.0,
            use_progress: 0.0,
        },
        DefenseBlock::Force(_) => DefenseState::Force {
            broken: true,
            buildup: 0.0,
            radscl: 0.0,
            hit: 0.0,
            warmup: 0.0,
            phase_heat: 0.0,
        },
    }
}
fn read_defense_fields<R: Read>(
    config: &DefenseBlock,
    input: &mut R,
    random: &mut crate::arc::math::Rand,
) -> std::io::Result<DefenseState> {
    let state = match config {
        DefenseBlock::Wall(_) => DefenseState::Wall { bits: 0, hit: 0.0 },
        DefenseBlock::ShieldWall(_) => {
            let shield = super::read_f32(input)?;
            DefenseState::ShieldWall {
                bits: 0,
                hit: 0.0,
                shield,
                radius: if shield > 0.0 { 1.0 } else { 0.0 },
                break_timer: 0.0,
            }
        }
        DefenseBlock::Mend(config) => DefenseState::Mend {
            heat: super::read_f32(input)?,
            phase_heat: super::read_f32(input)?,
            charge: random.random_max(config.reload),
            smooth_efficiency: 0.0,
        },
        DefenseBlock::Overdrive(config) => DefenseState::Overdrive {
            heat: super::read_f32(input)?,
            phase_heat: super::read_f32(input)?,
            charge: random.random_max(config.reload),
            smooth_efficiency: 0.0,
            use_progress: 0.0,
        },
        DefenseBlock::Force(_) => {
            let mut broken = [0];
            input.read_exact(&mut broken)?;
            DefenseState::Force {
                broken: broken[0] != 0,
                buildup: super::read_f32(input)?,
                radscl: super::read_f32(input)?,
                warmup: super::read_f32(input)?,
                phase_heat: super::read_f32(input)?,
                hit: 0.0,
            }
        }
    };
    Ok(state)
}

fn write_defense_fields<W: Write>(state: &DefenseState, output: &mut W) -> std::io::Result<()> {
    match state {
        DefenseState::Wall { .. } => {}
        DefenseState::ShieldWall { shield, .. } => output.write_all(&shield.to_be_bytes())?,
        DefenseState::Mend {
            heat, phase_heat, ..
        }
        | DefenseState::Overdrive {
            heat, phase_heat, ..
        } => {
            output.write_all(&heat.to_be_bytes())?;
            output.write_all(&phase_heat.to_be_bytes())?;
        }
        DefenseState::Force {
            broken,
            buildup,
            radscl,
            warmup,
            phase_heat,
            ..
        } => {
            output.write_all(&[*broken as u8])?;
            for value in [buildup, radscl, warmup, phase_heat] {
                output.write_all(&value.to_be_bytes())?;
            }
        }
    }
    Ok(())
}
