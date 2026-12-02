// Source: Arc/arc-core/src/arc/util/Time.java
//! Typed closures scheduled on the one simulation-wide Arc Time.run queue.
use crate::{ContentId, EntityId, TeamId};

#[derive(Clone)]
pub enum SimulationTask {
    Combat(CombatTask),
    Wave(crate::ai::WaveTask),
    WaveVisual(crate::ai::WaveVisualTask),
    Weapon(crate::type_::weapon::WeaponShotTask),
    Turret(crate::world::blocks::defense::turrets::runtime::TurretShotTask),
    Mining(super::comp::miner_comp::MiningTask),
}
#[derive(Clone)]
pub enum CombatTask {
    Flak {
        bullet: EntityId,
    },
    TileExplosion {
        team: TeamId,
        source: EntityId,
        x: i32,
        y: i32,
        radius: f32,
        damage: f32,
    },
    LaserLightning {
        bullet: EntityId,
        bullet_type: ContentId,
        x: f32,
        y: f32,
        rotation: f32,
        angle_random: f32,
    },
    Fragments {
        bullet: EntityId,
        bullet_type: ContentId,
        x: f32,
        y: f32,
    },
}
