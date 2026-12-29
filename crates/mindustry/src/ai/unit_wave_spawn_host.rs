// Source: core/src/mindustry/ai/WaveSpawner.java
// Source: core/src/mindustry/game/SpawnGroup.java
// Source: core/src/mindustry/entities/Damage.java

use super::{WaveSpawnHost, WaveSpawner, WorldPathfinder};
use crate::{
    ContentId, EntityId, TeamId,
    arc::graphics::Color,
    asyncs::PhysicsProcess,
    content::StatusEffects,
    core::{
        World,
        logic::{LogicEvent, ScriptFrame},
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    entities::{
        CombatWorld, PlayerWorld, UnitCombatAccess, UnitRef, UnitWorld,
        effect::EffectSystem,
        simulation_timers::SimulationTask,
        unit_creation::UnitCreateContext,
    },
    game::{FogControl, GameState, Rules, SpawnGroup, event_type::UnitSpawnEvent},
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::{Building, command_building::CommandPositionRef},
};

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
    /// Both wave groups and SpawnUnitI with effects use this callback.
    pub fn spawn_effect(
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        scripts: &mut ScriptFrame<'_>,
        reference: &UnitRef,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> std::io::Result<()> {
        units.apply_status_ref(
            context.world,
            combat,
            context.frame,
            reference,
            StatusEffects::UNMOVING,
            30.0,
            None,
        )?;
        units.apply_status_ref(
            context.world,
            combat,
            context.frame,
            reference,
            StatusEffects::INVINCIBLE,
            60.0,
            None,
        )?;
        Self::fire_unit_spawn(units, combat, scripts, reference, context)?;
        Self::call_spawn_effect(units, reference, context)
    }

    pub(crate) fn fire_unit_spawn(
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        scripts: &mut ScriptFrame<'_>,
        reference: &UnitRef,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> std::io::Result<()> {
        {
            let definition =
                units.unit_type_ref(units.resolve_ref(context.world, reference, None).type_id);
            units.with_unit_ref_mut(context.world, reference, |unit, world| {
                unit.unloaded(&definition, &mut world.rng);
            });
        }
        let mut event = UnitSpawnEvent {
            unit: reference.clone(),
        };
        context
            .frame
            .fire_event(context.world, units, &mut event, None, None)?;
        scripts.fire(
            context.world,
            units,
            combat,
            context.frame,
            LogicEvent::UnitSpawn { unit: reference.clone() },
        )
    }

    /// Call.spawnEffect reads the unit after UnitSpawnEvent listeners run.
    fn call_spawn_effect(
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
    pub scripts: ScriptFrame<'a>,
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
        group: &SpawnGroup,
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
            &mut |units, combat, unit, context| {
                WaveSpawner::spawn_effect(units, combat, &mut self.frame.scripts, unit, context)
            },
        )
    }
}
