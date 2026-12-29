// Source: core/src/mindustry/graphics/g3d/MeshBuilder.java
// Source: core/src/mindustry/graphics/g3d/HexMesher.java
// Source: Arc/extensions/g3d/src/arc/math/geom/Icosphere.java
use super::planet_grid::PlanetGrid;
use crate::arc::{graphics::Color, math::Vec3};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshPrimitive {
    Triangles,
    Lines,
    LineLoop,
    LineStrip,
    TriangleStrip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshAttributes {
    Position,
    Color,
    NormalColor,
    NormalColorEmissive,
}

/// Unpacked source attributes. The native provider owns their GPU representation.
#[derive(Clone, Copy, Debug)]
pub struct MeshVertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub color: Color,
    pub emissive: Color,
}
impl MeshVertex {
    pub fn colored(position: Vec3, color: Color) -> Self {
        Self {
            position,
            normal: Vec3::ZERO,
            color,
            emissive: Color::CLEAR,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MeshData {
    pub vertices: Vec<MeshVertex>,
    pub indices: Vec<u16>,
    pub primitive: MeshPrimitive,
    pub attributes: MeshAttributes,
}
impl MeshData {
    pub fn new(primitive: MeshPrimitive) -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            primitive,
            attributes: MeshAttributes::Color,
        }
    }
    pub fn triangle(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Color) {
        self.vertices
            .extend([a, b, c].map(|p| MeshVertex::colored(p, color)));
    }
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Color) {
        self.triangle(a, b, c, color);
        self.triangle(a, c, d, color);
    }
}

pub trait HexMesher {
    fn height(&self, _position: Vec3) -> f32 {
        0.0
    }
    fn color(&self, _position: Vec3) -> Color {
        Color::WHITE
    }
    fn emissive(&self, _position: Vec3) -> Color {
        Color::CLEAR
    }
    fn is_emissive(&self) -> bool {
        false
    }
    fn skip(&self, _position: Vec3) -> bool {
        false
    }
}

/// Immutable generator samples cross the worker boundary, not the canonical
/// campaign state (whose application-owned data includes Rc handles).
pub struct HexSamples {
    pub grid: Arc<PlanetGrid>,
    pub heights: Vec<f32>,
    pub colors: Vec<Option<(Color, Color)>>,
    pub emissive: bool,
}
impl HexSamples {
    pub fn sample(mesher: &impl HexMesher, divisions: usize, radius: f32, intensity: f32) -> Self {
        let grid = PlanetGrid::create(divisions);
        let emissive = mesher.is_emissive();
        let heights = grid
            .corners
            .iter()
            .map(|c| (1.0 + mesher.height(c.v) * intensity) * radius)
            .collect();
        let colors = grid
            .tiles
            .iter()
            .map(|t| {
                (!mesher.skip(t.v)).then(|| {
                    let color = mesher.color(t.v);
                    let light = if emissive {
                        mesher.emissive(t.v)
                    } else {
                        Color::CLEAR
                    };
                    (color, light)
                })
            })
            .collect();
        Self {
            grid,
            heights,
            colors,
            emissive,
        }
    }
    pub fn build(self) -> MeshData {
        let mut mesh = MeshData::new(MeshPrimitive::Triangles);
        let indexed = self.grid.tiles.len() * 6 < 65535;
        mesh.attributes = if self.emissive {
            MeshAttributes::NormalColorEmissive
        } else {
            MeshAttributes::NormalColor
        };
        for tile in &self.grid.tiles {
            let Some((color, emissive)) = self.colors[tile.id] else {
                continue;
            };
            let point = |i: usize| {
                let id = tile.corners[i];
                *self.grid.corners[id].v.cpy().scl(self.heights[id])
            };
            let a = point(0);
            let mut normal = point(2);
            normal.sub(a).crs(*point(4).sub(a)).nor();
            let vertex = |i| MeshVertex {
                position: point(i),
                normal,
                color,
                emissive,
            };
            if indexed {
                let offset = mesh.vertices.len() as u16;
                mesh.vertices.extend((0..tile.corners.len()).map(vertex));
                for i in 1..tile.corners.len() as u16 - 1 {
                    mesh.indices.extend([offset, offset + i, offset + i + 1]);
                }
            } else {
                for i in 1..tile.corners.len() - 1 {
                    mesh.vertices.extend([vertex(0), vertex(i), vertex(i + 1)]);
                }
            }
        }
        mesh
    }
}

pub fn build_hex(
    mesher: &impl HexMesher,
    divisions: usize,
    radius: f32,
    intensity: f32,
) -> MeshData {
    HexSamples::sample(mesher, divisions, radius, intensity).build()
}

pub fn build_solid_hex(color: Color, divisions: usize, radius: f32) -> MeshData {
    struct Solid(Color);
    impl HexMesher for Solid {
        fn color(&self, _: Vec3) -> Color {
            self.0
        }
    }
    build_hex(&Solid(color), divisions, radius, 0.0)
}

pub fn build_planet_grid(grid: &PlanetGrid, color: Color, scale: f32) -> MeshData {
    let mut mesh = MeshData::new(MeshPrimitive::Lines);
    for tile in &grid.tiles {
        for i in 0..tile.corners.len() {
            for id in [tile.corners[i], tile.corners[(i + 1) % tile.corners.len()]] {
                mesh.vertices.push(MeshVertex::colored(
                    *grid.corners[id].v.cpy().scl(scale),
                    color,
                ));
            }
        }
    }
    mesh
}

pub fn build_icosphere(divisions: usize, radius: f32) -> MeshData {
    // Icosphere creates three new vertices for every subdivided face, even
    // when the neighboring face shares an edge.
    fn subdivide(mesh: &mut MeshData, a: u16, b: u16, c: u16, level: usize) {
        if level == 0 {
            mesh.indices.extend([a, b, c]);
            return;
        }
        let mut midpoint = |i: u16, j: u16| {
            let mut p = mesh.vertices[i as usize].position;
            p.add(mesh.vertices[j as usize].position);
            let len = p.len();
            let index = mesh.vertices.len() as u16;
            mesh.vertices.push(MeshVertex::colored(
                Vec3::new(p.x / len, p.y / len, p.z / len),
                Color::WHITE,
            ));
            index
        };
        let ab = midpoint(a, b);
        let bc = midpoint(c, b);
        let ac = midpoint(a, c);
        subdivide(mesh, a, ab, ac, level - 1);
        subdivide(mesh, ab, b, bc, level - 1);
        subdivide(mesh, ac, bc, c, level - 1);
        subdivide(mesh, ab, bc, ac, level - 1);
    }

    // MeshBuilder checks the float count (three entries per vertex).
    // 12 + 20 * (4^level - 1) vertices first exceeds this limit at level 6.
    assert!(
        divisions < 6,
        "Due to index size limits, only meshes with a maximum of 65535 vertices are supported. If you want more than that, make your own non-indexed mesh builder."
    );
    let t = (5.0f32.sqrt() - 1.0) / 2.0;
    let mut mesh = MeshData::new(MeshPrimitive::Triangles);
    mesh.attributes = MeshAttributes::Position;
    for (x, y, z) in [
        (-1., -t, 0.),
        (0., 1., t),
        (0., 1., -t),
        (1., t, 0.),
        (1., -t, 0.),
        (0., -1., -t),
        (0., -1., t),
        (t, 0., 1.),
        (-t, 0., 1.),
        (t, 0., -1.),
        (-t, 0., -1.),
        (-1., t, 0.),
    ] {
        mesh.vertices
            .push(MeshVertex::colored(*Vec3::new(x, y, z).nor(), Color::WHITE));
    }
    for [a, b, c] in [
        [3, 7, 1],
        [4, 7, 3],
        [6, 7, 4],
        [8, 7, 6],
        [7, 8, 1],
        [9, 4, 3],
        [2, 9, 3],
        [2, 3, 1],
        [11, 2, 1],
        [10, 2, 11],
        [10, 9, 2],
        [9, 5, 4],
        [6, 4, 5],
        [0, 6, 5],
        [0, 11, 8],
        [11, 1, 8],
        [10, 0, 5],
        [10, 5, 9],
        [0, 8, 6],
        [0, 10, 11],
    ] {
        subdivide(&mut mesh, a, b, c, divisions);
    }
    for vertex in &mut mesh.vertices {
        vertex.position.scl(radius);
    }
    mesh
}
