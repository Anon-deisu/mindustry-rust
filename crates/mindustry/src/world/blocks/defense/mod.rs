pub mod auto_door;
pub mod base_shield;
pub mod block_unit_world;
pub mod build_turret;
pub mod build_turret_context;
mod build_turret_runtime;
pub mod door;
pub mod door_context;
pub mod force_projector;
pub mod leaf_context;
pub mod mend_projector;
pub mod overdrive_projector;
pub mod radar;
pub mod regen_projector;
pub mod runtime;
mod runtime_execution;
mod runtime_projectors;
mod runtime_views;
pub mod shield_wall;
pub mod shock_mine;
pub mod shockwave_tower;
pub mod target_dummy;
pub mod thruster;
pub mod turrets;
pub mod wall;

pub use force_projector::{ForceBuild, ForceProjector};
pub use mend_projector::{MendBuild, MendProjector};
pub use overdrive_projector::{OverdriveBuild, OverdriveProjector};
pub use shield_wall::{ShieldWall, ShieldWallBuild};
pub use wall::{Wall, WallBuild};

use std::io::Read;

pub(crate) fn read_f32(read: &mut impl Read) -> std::io::Result<f32> {
    let mut bytes = [0; 4];
    read.read_exact(&mut bytes)?;
    Ok(f32::from_be_bytes(bytes))
}

pub(crate) fn lerp_delta(from: f32, to: f32, rate: f32, delta: f32) -> f32 {
    crate::arc::math::Mathf::lerp_delta(from, to, rate, delta)
}
