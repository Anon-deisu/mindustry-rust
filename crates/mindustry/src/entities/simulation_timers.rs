// Source: Arc/arc-core/src/arc/util/Time.java
// Source: core/src/mindustry/core/Logic.java
//! Typed closures scheduled on the one simulation-wide Arc Time.run queue.
use super::entity_pool::EntityHandle;
use crate::{ContentId, TeamId};

#[derive(Clone)]
pub enum SimulationTask {
    Post(super::application_tasks::ApplicationTask),
    ControlLanding(crate::core::control_landing::LandingTask),
    CoreLanding(crate::world::blocks::storage::core_lifecycle::CoreLandingTask),
    Effect(super::effect::EffectSpawn),
    EffectSound(super::effect::EffectSoundSpawn),
    ShockwaveDust(super::effect::shockwave_dust::ShockwaveDustTask),
    PowerGeneratorIgnition(
        crate::world::blocks::power::generator_explosion::PowerGeneratorIgnition,
    ),
    MassDriverRelease(crate::world::blocks::distribution::mass_driver::DriverRelease),
    CoreCapture(crate::world::blocks::storage::core_lifecycle::CoreCaptureTask),
    AcceleratorCharge(crate::world::blocks::campaign::accelerator::AcceleratorCharge),
    AcceleratorDust(crate::world::blocks::campaign::accelerator::AcceleratorDust),
    UnitSpirit(crate::input::remote_control::UnitSpiritTask),
    Combat(CombatTask),
    Wave(crate::ai::WaveTask),
    WaveVisual(crate::ai::WaveVisualTask),
    PathfinderExpire(crate::ai::control_pathfinder::PathfinderExpire),
    WaveMusic(crate::audio::sound_control::WaveMusicTask),
    Weapon(crate::type_::weapon::WeaponShotTask),
    Turret(crate::world::blocks::defense::turrets::runtime::TurretShotTask),
    Mining(super::comp::miner_comp::MiningTask),
    BuildingSplash(crate::world::blocks::defense::block_unit_world::BuildingSplashTask),
    TeamCleanup(crate::game::team_cleanup::TeamCleanupTask),
}
#[derive(Clone)]
pub enum CombatTask {
    Suppression(
        super::damage_suppression::SuppressionTask<
            crate::world::BuildingRef,
            super::damage_suppression::SuppressionSource,
        >,
    ),
    Explosion(super::dynamic_explosion::ExplosionTask),
    Flak {
        bullet: EntityHandle,
    },
    TileExplosion {
        team: Option<TeamId>,
        source: Option<EntityHandle>,
        x: i32,
        y: i32,
        radius: f32,
        damage: f32,
    },
    LaserLightning {
        bullet: EntityHandle,
        bullet_type: ContentId,
        x: f32,
        y: f32,
        rotation: f32,
    },
    Fragments {
        bullet: EntityHandle,
        bullet_type: ContentId,
        x: f32,
        y: f32,
    },
}
