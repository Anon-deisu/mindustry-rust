// Source: core/src/mindustry/ai/WaveSpawner.java
// Source: core/src/mindustry/game/SpawnGroup.java
// Source: core/src/mindustry/entities/Damage.java

use super::{WaveSpawnHost, WaveSpawner, WorldPathfinder};
use crate::{
    EntityId, TeamId,
    arc::graphics::Color,
    asyncs::PhysicsProcess,
    content::StatusEffects,
    ctype::ContentRef,
    core::{
        World,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    entities::{
        CombatWorld, PlayerWorld, UnitCombatAccess, UnitWorld,
        effect::EffectSystem,
        simulation_timers::SimulationTask,
        unit_creation::UnitCreateContext,
    },
    game::{FogControl, GameState, RulesRef, SpawnGroupRef, event_type::UnitSpawnEvent},
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::{Building, command_building::CommandPositionRef},
};

#[derive(Clone, Debug)]
pub enum WaveSpawnEvent {
    UnitSpawn {
        unit: EntityId,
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
    pub fn execute(self, world: &World, frame: &mut UnitFrameContext<'_, '_>) {
        match self {
            Self::Spawn { x, y } => {
                frame.emit_plain_effect(&world.timers, "spawn", x, y, 0.0, Color::WHITE);
            }
        }
    }
}

impl WaveSpawner {
    /// WaveSpawner.spawnEffect acts on the same original object returned by spawn.
    pub fn prepare_spawn_effect_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        reference: &crate::entities::UnitRef,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let wave_team = frame.state.rules.borrow().wave_team;
        let unmoving = frame.services.registry.status_builtin_reference(StatusEffects::UNMOVING);
        units.apply_status_ref(world, combat, reference, &unmoving, 30.0, wave_team, None, frame)?;
        let invincible = frame.services.registry.status_builtin_reference(StatusEffects::INVINCIBLE);
        units.apply_status_ref(world, combat, reference, &invincible, 60.0, wave_team, None, frame)?;
        Self::unloaded_spawn_event_ref(world, units, combat, reference, frame)
    }

    /// SpawnUnitI's no-effect path shares the original unloaded/event sequence.
    pub fn unloaded_spawn_event_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        reference: &crate::entities::UnitRef,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        units.with_unit_ref_mut_access(world, reference, |unit, world, units| {
            unit.unloaded(units.resolve_unit_type(unit.type_ref()), &mut world.rng);
        });
        frame.fire_event(
            world,
            units,
            combat,
            &mut UnitSpawnEvent::new(reference.clone()),
            None,
            None,
        )
    }

    /// Call arguments are read after synchronous UnitSpawnEvent listeners.
    pub fn send_spawn_effect_ref(
        world: &World,
        units: &UnitWorld,
        reference: &crate::entities::UnitRef,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let unit = units.resolve_ref(world, reference, None);
        let (x, y, rotation, unit_type) = (unit.x, unit.y, unit.rotation, unit.type_ref().clone());
        if frame.services.net.invokes_locally(RpcId::SpawnEffect) {
            Self::emit_spawn_effect(world, frame, x, y, rotation, Some(unit_type.clone()));
        }
        if frame.services.net.transmits(RpcId::SpawnEffect) {
            let packet = RpcPacket::new(RpcId::SpawnEffect, |out| {
                out.write_f32(x)?;
                out.write_f32(y)?;
                out.write_f32(rotation)?;
                out.write_i16(unit_type.id())
            })?;
            frame.services.net.send_rpc(&packet)?;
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
        unit_type: Option<crate::ctype::ContentRef>,
    ) {
        frame.emit_effect_data(
            &world.timers,
            "unitSpawn",
            x,
            y,
            rotation,
            Color::WHITE,
            unit_type.map(|unit_type| std::rc::Rc::new(unit_type) as crate::entities::effect::EffectData),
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
    pub event_owners: crate::core::simulation_events::EventOwners<'a>,
    pub weather: &'a mut crate::entities::WeatherWorld,
    pub combat: &'a mut CombatWorld,
    pub paths: &'a mut WorldPathfinder,
    pub fog: &'a mut FogControl,
    pub players: &'a mut PlayerWorld,
    pub unit_physics: &'a mut PhysicsProcess,
    pub effects: &'a mut EffectSystem,
    pub services: &'a mut RuntimeServices<'services>,
    pub detached_turrets: Vec<crate::core::runtime_context::BorrowedTurretState<'a>>,
}

pub struct UnitWaveSpawnHost<'a, 'services> {
    pub units: &'a mut UnitWorld,
    pub frame: WaveFrame<'a, 'services>,
}

impl<'a, 'services> UnitWaveSpawnHost<'a, 'services> {
    pub fn new(
        units: &'a mut UnitWorld,
        rules: &RulesRef,
        frame: WaveFrame<'a, 'services>,
    ) -> Self {
        units.rules = rules.clone();
        Self {
            units,
            frame,
        }
    }
}

impl WaveSpawnHost for UnitWaveSpawnHost<'_, '_> {
    fn unit_world(&self) -> &UnitWorld {
        self.units
    }
    fn unit_flying(&self, unit_type: &ContentRef) -> bool {
        self.units.resolve_unit_type(unit_type).flying
    }
    fn campaign_enemy_spawn_multiplier(&self, state: &GameState) -> f32 {
        self.frame.services.planets[state.get_planet() as usize]
            .campaign_rules.difficulty.enemy_spawn_multiplier()
    }
    fn boss_status(&self) -> crate::type_::StatusEffectRef {
        self.units.boss_status.clone()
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
        let mut frame = UnitFrameContext {
            event_owners: self.frame.event_owners.reborrow(),
            detached_turrets: self.frame.detached_turrets.clone(),
            weather: self.frame.weather,
            state,
            paths: self.frame.paths,
            fog: self.frame.fog,
            players: self.frame.players,
            unit_physics: self.frame.unit_physics,
            effects: self.frame.effects,
            spawner,
            services: self.frame.services,
        };
        frame.emit_plain_effect(&world.timers, "spawnShockwave", x, y, radius, Color::WHITE);
        self.frame.combat.damage_area_with(
            world,
            &mut UnitCombatAccess::new(self.units),
            Some(team),
            x,
            y,
            radius,
            amount,
            true,
            true,
            true,
            &mut frame,
        )
    }

    fn spawn_wave_unit(
        &mut self,
        world: &mut World,
        state: &mut GameState,
        spawner: &mut WaveSpawner,
        group: &SpawnGroupRef,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        wave: i32,
    ) -> std::io::Result<EntityId> {
        let mut frame = UnitFrameContext {
            event_owners: self.frame.event_owners.reborrow(),
            detached_turrets: self.frame.detached_turrets.clone(),
            weather: self.frame.weather,
            state,
            paths: self.frame.paths,
            fog: self.frame.fog,
            players: self.frame.players,
            unit_physics: self.frame.unit_physics,
            effects: self.frame.effects,
            spawner,
            services: self.frame.services,
        };
        group.create_unit(
            self.units,
            self.frame.combat,
            team,
            x,
            y,
            rotation,
            wave,
            &mut UnitCreateContext {
                world,
                frame: &mut frame,
            },
            &mut |units, combat, reference, context| {
                WaveSpawner::prepare_spawn_effect_ref(context.world, units, combat, reference, context.frame)?;
                context.frame.spawner.events.push(WaveSpawnEvent::UnitSpawn { unit: reference.id() });
                WaveSpawner::send_spawn_effect_ref(context.world, units, reference, context.frame)
            },
        )
    }
}

