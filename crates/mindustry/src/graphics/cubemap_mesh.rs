// Source: core/src/mindustry/graphics/CubemapMesh.java
// Source: Arc/arc-core/src/arc/graphics/Cubemap.java
// Source: Arc/arc-core/src/arc/graphics/GLTexture.java
use super::g3d::mesh_builder::{MeshAttributes, MeshData, MeshPrimitive, MeshVertex};
use crate::arc::{graphics::Color, math::Vec3};
use std::{fmt, rc::Rc};

pub const FACES: [&str; 6] = ["right", "left", "top", "bottom", "front", "back"];

/// Texture ownership is shared between a script's Cubemap and the skybox
/// currently using it. Only the desktop provider touches the GL context.
pub trait Cubemap {
    fn size(&self) -> [u32; 2];
    fn bind(&self, unit: Option<u32>);
    fn texture_handle(&self) -> u32;
    fn filter(&self) -> [u32; 2];
    fn set_filter(&self, min: u32, mag: u32);
    fn wrap(&self) -> [u32; 2];
    fn set_wrap(&self, u: u32, v: u32);
    fn dispose(&self);
}

impl fmt::Debug for dyn Cubemap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cubemap")
            .field("size", &self.size())
            .finish()
    }
}

pub struct CubemapMesh {
    pub map: Rc<dyn Cubemap>,
}

impl CubemapMesh {
    pub fn new(map: Rc<dyn Cubemap>) -> Self {
        // Only the constructor requests linear filtering. setCubemap keeps
        // the replacement map's own sampling parameters.
        const LINEAR: u32 = 0x2601;
        map.set_filter(LINEAR, LINEAR);
        Self { map }
    }

    pub fn set_cubemap(&mut self, map: Rc<dyn Cubemap>) {
        self.map = map;
    }

    pub fn mesh() -> MeshData {
        let mut mesh = MeshData::new(MeshPrimitive::Triangles);
        mesh.attributes = MeshAttributes::Position;
        for point in VERTICES.chunks_exact(3) {
            let position = Vec3::new(point[0], point[1], point[2]);
            mesh.vertices
                .push(MeshVertex::colored(position, Color::WHITE));
        }
        mesh
    }

    pub fn dispose(&self) {
        self.map.dispose();
    }
}

pub const VERTICES: [f32; 108] = [
    -1., 1., -1., -1., -1., -1., 1., -1., -1., 1., -1., -1., 1., 1., -1., -1., 1., -1., -1., -1.,
    1., -1., -1., -1., -1., 1., -1., -1., 1., -1., -1., 1., 1., -1., -1., 1., 1., -1., -1., 1.,
    -1., 1., 1., 1., 1., 1., 1., 1., 1., 1., -1., 1., -1., -1., -1., -1., 1., -1., 1., 1., 1., 1.,
    1., 1., 1., 1., 1., -1., 1., -1., -1., 1., -1., 1., -1., 1., 1., -1., 1., 1., 1., 1., 1., 1.,
    -1., 1., 1., -1., 1., -1., -1., -1., -1., -1., -1., 1., 1., -1., -1., 1., -1., -1., -1., -1.,
    1., 1., -1., 1.,
];
