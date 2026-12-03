// Source: core/src/mindustry/graphics/g3d/MeshBuilder.java
use super::planet_grid::PlanetGrid;
use crate::arc::{graphics::Color, math::Vec3};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshPrimitive {
    Triangles,
    Lines,
    LineStrip,
    TriangleStrip,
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
    pub indices: Vec<u32>,
    pub primitive: MeshPrimitive,
}
impl MeshData {
    pub fn new(primitive: MeshPrimitive) -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            primitive,
        }
    }
    pub fn triangle(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Color) {
        self.vertices
            .extend([a, b, c].map(|p| MeshVertex::colored(p, color)));
    }
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Color) {
        self.triangle(a, b, c, color);
        self.triangle(c, d, a, color);
    }
}

pub trait HexMesher {
    fn height(&self, position: Vec3) -> f32;
    fn color(&self, position: Vec3) -> Color;
    fn emissive(&self, _position: Vec3) -> Color {
        Color::CLEAR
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
}
impl HexSamples {
    pub fn sample(mesher: &impl HexMesher, divisions: usize, radius: f32, intensity: f32) -> Self {
        let grid = PlanetGrid::create(divisions);
        let heights = grid
            .corners
            .iter()
            .map(|c| (1.0 + mesher.height(c.v) * intensity) * radius)
            .collect();
        let colors = grid
            .tiles
            .iter()
            .map(|t| (!mesher.skip(t.v)).then(|| (mesher.color(t.v), mesher.emissive(t.v))))
            .collect();
        Self {
            grid,
            heights,
            colors,
        }
    }
    pub fn build(self) -> MeshData {
        let mut mesh = MeshData::new(MeshPrimitive::Triangles);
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
            let offset = mesh.vertices.len() as u32;
            for i in 0..tile.corners.len() {
                mesh.vertices.push(MeshVertex {
                    position: point(i),
                    normal,
                    color,
                    emissive,
                });
            }
            for i in 1..tile.corners.len() - 1 {
                mesh.indices
                    .extend([offset, offset + i as u32, offset + i as u32 + 1]);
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
        fn height(&self, _: Vec3) -> f32 {
            0.0
        }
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
    let t = (1.0 + 5.0f32.sqrt()) / 2.0;
    let mut points = [
        (-1., t, 0.),
        (1., t, 0.),
        (-1., -t, 0.),
        (1., -t, 0.),
        (0., -1., t),
        (0., 1., t),
        (0., -1., -t),
        (0., 1., -t),
        (t, 0., -1.),
        (t, 0., 1.),
        (-t, 0., -1.),
        (-t, 0., 1.),
    ]
    .into_iter()
    .map(|(x, y, z)| *Vec3::new(x, y, z).nor())
    .collect::<Vec<_>>();
    let mut faces = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..divisions {
        let mut edges = std::collections::HashMap::new();
        let mut midpoint = |a: usize, b: usize| {
            *edges.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let p = *points[a].cpy().add(points[b]).nor();
                points.push(p);
                points.len() - 1
            })
        };
        faces = faces
            .into_iter()
            .flat_map(|[a, b, c]| {
                let ab = midpoint(a, b);
                let bc = midpoint(b, c);
                let ca = midpoint(c, a);
                [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]
            })
            .collect();
    }
    MeshData {
        vertices: points
            .into_iter()
            .map(|p| MeshVertex::colored(*p.cpy().scl(radius), Color::WHITE))
            .collect(),
        indices: faces.into_iter().flatten().map(|i| i as u32).collect(),
        primitive: MeshPrimitive::Triangles,
    }
}
