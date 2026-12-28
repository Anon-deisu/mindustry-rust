// Source: core/src/mindustry/ai/WaveSpawner.java
// Source: core/src/mindustry/game/SpawnGroup.java
// Source: core/src/mindustry/entities/Damage.java

use super::{WaveSpawnHost, WaveSpawner, WorldPathfinder};
use crate::{
    ContentId, EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
    },
    asyncs::PhysicsProcess,
    content::StatusEffects,
    core::{
        World,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    entities::{
        CombatWorld, PlayerWorld, UnitCombatAccess, UnitWorld,
        damage::{self, ExplosionBuilding, TileDamageWorld},
        effect::EffectSystem,
        entity_pool::EntityHandle,
        simulation_timers::SimulationTask,
        unit_creation::UnitCreateContext,
    },
    game::{FogControl, GameState, Rules, SpawnGroup, event_type::UnitSpawnEvent},
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::{Building, command_building::CommandPositionRef},
};

#[derive(Clone, Debug)]
pub enum WaveSpawnEvent {
    UnitSpawn { unit: EntityId },
    ExclusionDeath { unit: EntityId },
}

#[derive(Clone, Copy, Debug)]
pub enum WaveVisualTask {
    Spawn { x: f32, y: f32 },
}

impl WaveVisualTask {
    pub fn execute(self, world: &World, frame: &mut UnitFrameContext<'_, '_>) {
        match self {
            Self::Spawn { x, y } => {
                frame.emit_plain_effect(&world.timers, "spawn", x, y, 0.0, Color::WHITE);
            }
        }
    }
}

impl WaveSpawner {
    /// Call.spawnEffect reads the unit after UnitSpawnEvent listeners run.
    pub(crate) fn call_spawn_effect(
        units: &UnitWorld,
        reference: &crate::entities::UnitRef,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> std::io::Result<()> {
        let unit = units.resolve_ref(context.world, reference, None);
        let (x, y, rotation, unit_type) = (unit.x, unit.y, unit.rotation, unit.type_id);
        if context
            .frame
            .services
            .net
            .invokes_locally(RpcId::SpawnEffect)
        {
            Self::emit_spawn_effect(
                context.world,
                context.frame,
                x,
                y,
                rotation,
                Some(units.unit_type_ref(unit_type)),
            );
        }
        if context.frame.services.net.transmits(RpcId::SpawnEffect) {
            let packet = RpcPacket::new(RpcId::SpawnEffect, |out| {
                out.write_f32(x)?;
                out.write_f32(y)?;
                out.write_f32(rotation)?;
                out.write_i16(unit_type)
            })?;
            context.frame.services.net.send_rpc(&packet)?;
        }
        Ok(())
    }

    /// Original local body of Call.spawnEffect. Only Effect.create applies the
    /// headless/visibility gates; scheduling Fx.spawn remains unconditional.
    pub fn emit_spawn_effect(
        world: &World,
        frame: &mut UnitFrameContext<'_, '_>,
        x: f32,
        y: f32,
        rotation: f32,
        unit_type: Option<std::sync::Arc<crate::type_::UnitType>>,
    ) {
        frame.emit_effect_data(
            &world.timers,
            "unitSpawn",
            x,
            y,
            rotation,
            Color::WHITE,
            unit_type.map(|unit_type| {
                std::rc::Rc::new(unit_type) as crate::entities::effect::EffectData
            }),
            None,
            None,
        );
        world.timers.run(
            30.0,
            SimulationTask::WaveVisual(WaveVisualTask::Spawn { x, y }),
        );
    }
}

/// The wave-spawn runtime uses the same UnitWorld as combat and simulation.
pub struct WaveFrame<'a, 'services> {
    pub combat: &'a mut CombatWorld,
    pub paths: &'a mut WorldPathfinder,
    pub fog: &'a mut FogControl,
    pub players: &'a mut PlayerWorld,
    pub unit_physics: &'a mut PhysicsProcess,
    pub effects: &'a mut EffectSystem,
    pub services: &'a mut RuntimeServices<'services>,
}

pub struct UnitWaveSpawnHost<'a, 'services> {
    pub units: &'a mut UnitWorld,
    pub frame: WaveFrame<'a, 'services>,
}

impl<'a, 'services> UnitWaveSpawnHost<'a, 'services> {
    pub fn new(units: &'a mut UnitWorld, rules: &Rules, frame: WaveFrame<'a, 'services>) -> Self {
        units.rules = rules.clone();
        Self { units, frame }
    }
}

impl WaveSpawnHost for UnitWaveSpawnHost<'_, '_> {
    fn unit_world(&self) -> &UnitWorld {
        self.units
    }
    fn unit_flying(&self, unit_type: ContentId) -> bool {
        self.units.unit_types[&unit_type].flying
    }
    fn campaign_enemy_spawn_multiplier(&self, state: &GameState) -> f32 {
        self.frame.services.planets[state.get_planet() as usize]
            .campaign_rules
            .difficulty
            .enemy_spawn_multiplier()
    }
    fn boss_status(&self) -> ContentId {
        StatusEffects::BOSS
    }
    fn core_command_position(&self, world: &World, core: &Building) -> Option<CommandPositionRef> {
        super::wave_spawner::core_command_position(world, self.units, core)
    }

    fn shockwave(
        &mut self,
        world: &mut World,
        state: &mut GameState,
        spawner: &mut WaveSpawner,
        team: TeamId,
        x: f32,
        y: f32,
        radius: f32,
        amount: f32,
    ) -> std::io::Result<()> {
        {
            let mut frame = UnitFrameContext {
                state: &mut *state,
                paths: &mut *self.frame.paths,
                fog: &mut *self.frame.fog,
                players: &mut *self.frame.players,
                unit_physics: &mut *self.frame.unit_physics,
                effects: &mut *self.frame.effects,
                spawner: &mut *spawner,
                services: &mut *self.frame.services,
            };
            frame.emit_plain_effect(&world.timers, "spawnShockwave", x, y, radius, Color::WHITE);
        }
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
                &state.rules,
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
                // Damage.damage(..., complete = true) fires the exclusion
                // trigger while iterating player hits. Keep that timing here;
                // delaying it until the wave loop has finished changes game
                // over listeners and anything they mutate before the next
                // spawn group runs.
                let mut trigger_frame = UnitFrameContext {
                    state: &mut *state,
                    paths: &mut *self.frame.paths,
                    fog: &mut *self.frame.fog,
                    players: &mut *self.frame.players,
                    unit_physics: &mut *self.frame.unit_physics,
                    effects: &mut *self.frame.effects,
                    spawner: &mut *spawner,
                    services: &mut *self.frame.services,
                };
                trigger_frame.fire_trigger(
                    world,
                    self.units,
                    crate::game::event_type::Trigger::ExclusionDeath,
                )?;
            }
        }
        let mut frame = UnitFrameContext {
            state,
            paths: self.frame.paths,
            fog: self.frame.fog,
            players: self.frame.players,
            unit_physics: self.frame.unit_physics,
            effects: self.frame.effects,
            spawner,
            services: self.frame.services,
        };
        damage::complete_damage(
            &mut WaveBuildingDamage {
                world,
                combat: self.frame.combat,
                units: self.units,
                frame: &mut frame,
            },
            Some(team),
            x,
            y,
            radius,
            amount,
        )
    }

    fn spawn_wave_unit(
        &mut self,
        world: &mut World,
        state: &mut GameState,
        spawner: &mut WaveSpawner,
        group: usize,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        wave: i32,
    ) -> std::io::Result<EntityId> {
        let mut frame = UnitFrameContext {
            state,
            paths: self.frame.paths,
            fog: self.frame.fog,
            players: self.frame.players,
            unit_physics: self.frame.unit_physics,
            effects: self.frame.effects,
            spawner,
            services: self.frame.services,
        };
        SpawnGroup::create_registered_unit(
            group,
            self.units,
            team,
            x,
            y,
            rotation,
            wave,
            &mut UnitCreateContext {
                world,
                frame: &mut frame,
            },
            &mut |units, reference, context| {
                let wave_team = context.frame.state.rules.wave_team;
                units.apply_status_ref(
                    context.world,
                    reference,
                    StatusEffects::UNMOVING,
                    30.0,
                    wave_team,
                    None,
                    context.frame,
                );
                units.apply_status_ref(
                    context.world,
                    reference,
                    StatusEffects::INVINCIBLE,
                    60.0,
                    wave_team,
                    None,
                    context.frame,
                );
                let definition =
                    units.unit_type_ref(units.resolve_ref(context.world, reference, None).type_id);
                units.with_unit_ref_mut(context.world, reference, |unit, world| {
                    unit.unloaded(&definition, &mut world.rng);
                });
                let mut event = UnitSpawnEvent {
                    unit: reference.clone(),
                };
                context
                    .frame
                    .fire_event(context.world, units, &mut event, None, None)?;
                context
                    .frame
                    .spawner
                    .events
                    .push(WaveSpawnEvent::UnitSpawn {
                        unit: reference.id(),
                    });
                WaveSpawner::call_spawn_effect(units, reference, context)
            },
        )
    }
}

struct WaveBuildingDamage<'a, 'frame, 'services> {
    world: &'a mut World,
    combat: &'a mut CombatWorld,
    units: &'a mut UnitWorld,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
}
impl TileDamageWorld for WaveBuildingDamage<'_, '_, '_> {
    fn width(&self) -> i32 {
        self.world.width()
    }
    fn height(&self) -> i32 {
        self.world.height()
    }
    fn building_at(&self, x: i32, y: i32) -> Option<ExplosionBuilding> {
        let building = self.world.build(x, y)?;
        Some(ExplosionBuilding {
            id: building.id,
            team: building.team,
            size: self.world.resolve_block(&building.block).size,
            health: building.health,
        })
    }
    fn damage_building(
        &mut self,
        id: EntityId,
        source: Option<EntityHandle>,
        team: Option<TeamId>,
        amount: f32,
    ) -> std::io::Result<()> {
        let reference = self.world.buildings[&id].object_ref();
        crate::world::blocks::defense::block_unit_world::damage_building_ref(
            self.world,
            self.combat,
            &mut UnitCombatAccess::new(self.units),
            self.frame,
            &reference,
            team,
            source,
            amount,
            None,
            None,
            None,
        )
    }
}
