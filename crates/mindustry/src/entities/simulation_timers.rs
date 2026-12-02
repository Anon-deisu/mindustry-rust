// Source: Arc/arc-core/src/arc/util/Time.java
//! Typed closures scheduled on the one simulation-wide Arc Time.run queue.
use super::entity_pool::EntityHandle;
use crate::{ContentId, TeamId};

#[derive(Clone)]
pub enum SimulationTask {
    Effect(super::effect::EffectSpawn),
    Combat(CombatTask),
    Wave(crate::ai::WaveTask),
    WaveVisual(crate::ai::WaveVisualTask),
    Weapon(crate::type_::weapon::WeaponShotTask),
    Turret(crate::world::blocks::defense::turrets::runtime::TurretShotTask),
    Mining(super::comp::miner_comp::MiningTask),
}
#[derive(Clone)]
pub enum CombatTask {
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
        angle_random: f32,
    },
    Fragments {
        bullet: EntityHandle,
        bullet_type: ContentId,
        x: f32,
        y: f32,
    },
}
