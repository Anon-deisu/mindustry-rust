// Source: core/src/mindustry/graphics/g3d/PlanetRenderer.java
// Source: Arc/arc-core/src/arc/Events.java
//! Borrowed native rendering capabilities at the actual universe trigger slot.
use std::io;
use super::{Camera3D, PlanetParams, camera::Matrix4, mesh_builder::MeshData, planet_renderer::PlanetProjection};
use crate::graphics::{DrawList, draw::TextureRegion};

#[derive(Clone, Copy, Debug)]
pub enum UniverseDrawPhase { Begin, Draw, End }
impl UniverseDrawPhase {
    pub fn trigger(self) -> crate::game::event_type::Trigger {
        use crate::game::event_type::Trigger;
        match self {
            Self::Begin => Trigger::UniverseDrawBegin,
            Self::Draw => Trigger::UniverseDraw,
            Self::End => Trigger::UniverseDrawEnd,
        }
    }
}

pub trait UniverseDrawHost {
    fn camera(&self) -> &Camera3D;
    fn camera_mut(&mut self) -> &mut Camera3D;
    fn params(&self) -> &PlanetParams;
    fn params_mut(&mut self) -> &mut PlanetParams;
    fn region(&self, name: &str) -> TextureRegion;
    fn draw_mesh(&mut self, mesh: &MeshData, transform: &Matrix4, cull: bool);
    fn draw_commands(&mut self, commands: &mut DrawList) -> io::Result<()>;
    fn draw_projection(&mut self, projection: &PlanetProjection) -> io::Result<()>;
}
