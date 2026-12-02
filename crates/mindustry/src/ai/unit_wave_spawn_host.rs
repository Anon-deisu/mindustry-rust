// Source: core/src/mindustry/ai/WaveSpawner.java
// Source: core/src/mindustry/game/SpawnGroup.java
// Source: core/src/mindustry/entities/Damage.java

use super::WaveSpawnHost;
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::math::{Mathf, Vec2},
    content::StatusEffects,
    core::World,
    entities::{
        UnitWorld,
        damage::{self, ExplosionBuilding, TileDamageWorld},
        simulation_timers::SimulationTask,
    },
    game::{GameState, Rules, SpawnGroup},
    world::Building,
};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub enum WaveSpawnEvent {
    Shockwave {
        x: f32,
        y: f32,
        radius: f32,
    },
    UnitSpawn {
        unit: EntityId,
    },
    SpawnEffect {
        x: f32,
        y: f32,
        rotation: f32,
        unit_type: ContentId,
    },
    Spawn {
        x: f32,
        y: f32,
    },
    ExclusionDeath {
        unit: EntityId,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum WaveVisualTask {
    Spawn { x: f32, y: f32 },
}

impl WaveVisualTask {
    pub fn execute(self, events: &mut Vec<WaveSpawnEvent>) {
        match self {
            Self::Spawn { x, y } => events.push(WaveSpawnEvent::Spawn { x, y }),
        }
    }
}

/// The wave-spawn runtime uses the same UnitWorld as combat and simulation.
pub struct UnitWaveSpawnHost<'a> {
    pub units: &'a mut UnitWorld,
    pub rules: Rules,
    pub campaign_multiplier: Option<f32>,
    pub core_commands: BTreeMap<TilePosition, Vec2>,
    pub events: &'a mut Vec<WaveSpawnEvent>,
}

impl<'a> UnitWaveSpawnHost<'a> {
    pub fn new(
        units: &'a mut UnitWorld,
        rules: &Rules,
        campaign_multiplier: Option<f32>,
        core_commands: BTreeMap<TilePosition, Vec2>,
        events: &'a mut Vec<WaveSpawnEvent>,
    ) -> Self {
        units.rules = rules.clone();
        Self {
            units,
            rules: rules.clone(),
            campaign_multiplier,
            core_commands,
            events,
        }
    }
}

impl WaveSpawnHost for UnitWaveSpawnHost<'_> {
    fn unit_flying(&self, unit_type: ContentId) -> bool {
        self.units.unit_types[&unit_type].flying
    }
    fn campaign_enemy_spawn_multiplier(&self, _state: &GameState) -> f32 {
        self.campaign_multiplier
            .expect("Campaign waves use the current planet difficulty")
    }
    fn boss_status(&self) -> ContentId {
        StatusEffects::BOSS
    }
    fn core_command_position(&self, core: &Building) -> Option<Vec2> {
        self.core_commands.get(&core.tile).copied()
    }

    fn shockwave(
        &mut self,
        world: &mut World,
        team: TeamId,
        x: f32,
        y: f32,
        radius: f32,
        amount: f32,
    ) {
        self.events.push(WaveSpawnEvent::Shockwave { x, y, radius });
        let targets: Vec<_> = self
            .units
            .units
            .values()
            .filter_map(|unit| {
                let definition = &self.units.unit_types[&unit.type_id];
                let distance2 = Mathf::dst2(unit.x, unit.y, x, y);
                if unit.team == team
                    || !unit.check_target(true, true)
                    || !definition.hittable(unit.has_payload())
                    || !(distance2 < radius * radius)
                {
                    return None;
                }
                Some((unit.id, unit.x, unit.y, unit.mass(), unit.is_player()))
            })
            .collect();
        for (id, ux, uy, mass, player) in targets {
            let mut vector = Vec2::new(ux - x, uy - y);
            let distance = vector.len();
            // Unit::damage already applies health/shield changes and queues
            // ShieldBreak/Killed events; Damage.damage does not inspect its result.
            let _ = self.units.damage_unit(
                id,
                damage::calculate_damage(distance, radius, amount),
                &self.rules,
            );
            let length = (if radius > 0.0 {
                1.0 - distance / radius
            } else {
                1.0
            }) * 2.0
                / mass;
            vector.set_length(length);
            self.units
                .units
                .get_mut(&id)
                .expect("Damaged units remain registered until entity update")
                .vel
                .add(vector);
            if amount >= 9_999_999.0 && player {
                self.events
                    .push(WaveSpawnEvent::ExclusionDeath { unit: id });
            }
        }
        damage::complete_damage(
            &mut WaveBuildingDamage(world),
            Some(team),
            x,
            y,
            radius,
            amount,
        );
    }

    fn spawn_wave_unit(
        &mut self,
        world: &mut World,
        group: &SpawnGroup,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        wave: i32,
    ) -> EntityId {
        let wave_team = self.rules.wave_team;
        let events = &mut *self.events;
        let timers = world.timers.clone();
        group.create_unit(
            self.units,
            team,
            x,
            y,
            rotation,
            wave,
            wave_team,
            &mut world.rng,
            |units, id, random| {
                units.apply_status(id, StatusEffects::UNMOVING, 30.0, wave_team, random);
                units.apply_status(id, StatusEffects::INVINCIBLE, 60.0, wave_team, random);
                units.unloaded(id, random);
                events.push(WaveSpawnEvent::UnitSpawn { unit: id });
                let unit = &units.units[&id];
                events.push(WaveSpawnEvent::SpawnEffect {
                    x: unit.x,
                    y: unit.y,
                    rotation: unit.rotation,
                    unit_type: unit.type_id,
                });
                timers.run(
                    30.0,
                    SimulationTask::WaveVisual(WaveVisualTask::Spawn {
                        x: unit.x,
                        y: unit.y,
                    }),
                );
            },
        )
    }
}

struct WaveBuildingDamage<'a>(&'a mut World);
impl TileDamageWorld for WaveBuildingDamage<'_> {
    fn width(&self) -> i32 {
        self.0.width()
    }
    fn height(&self) -> i32 {
        self.0.height()
    }
    fn building_at(&self, x: i32, y: i32) -> Option<ExplosionBuilding> {
        let building = self.0.build(x, y)?;
        Some(ExplosionBuilding {
            id: building.id,
            team: building.team,
            size: self.0.block(building.block).size,
            health: building.health,
        })
    }
    fn damage_building(
        &mut self,
        id: EntityId,
        _source: Option<EntityId>,
        _team: Option<TeamId>,
        amount: f32,
    ) {
        self.0.damage_building(id, amount);
    }
}
