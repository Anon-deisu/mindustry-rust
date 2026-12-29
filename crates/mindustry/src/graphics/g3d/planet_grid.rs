// Source: core/src/mindustry/graphics/g3d/PlanetGrid.java
use crate::arc::{math::Vec3, util::floating_decimal::float_to_java_string};
use std::sync::{Arc, Mutex, OnceLock};

const X: f32 = -0.525731112119133606;
const Z: f32 = -0.850650808352039932;
const INITIAL_TILES: [Vec3; 12] = [
    Vec3::new(-X, 0.0, Z),
    Vec3::new(X, 0.0, Z),
    Vec3::new(-X, 0.0, -Z),
    Vec3::new(X, 0.0, -Z),
    Vec3::new(0.0, Z, X),
    Vec3::new(0.0, Z, -X),
    Vec3::new(0.0, -Z, X),
    Vec3::new(0.0, -Z, -X),
    Vec3::new(Z, X, 0.0),
    Vec3::new(-Z, X, 0.0),
    Vec3::new(Z, -X, 0.0),
    Vec3::new(-Z, -X, 0.0),
];
const INITIAL_NEIGHBORS: [[usize; 5]; 12] = [
    [9, 4, 1, 6, 11],
    [4, 8, 10, 6, 0],
    [11, 7, 3, 5, 9],
    [2, 7, 10, 8, 5],
    [9, 5, 8, 1, 0],
    [2, 3, 8, 4, 9],
    [0, 1, 10, 7, 11],
    [11, 6, 10, 3, 2],
    [5, 3, 10, 1, 4],
    [2, 5, 4, 0, 11],
    [3, 7, 6, 1, 8],
    [7, 2, 9, 0, 6],
];

/// Neighbors/corners/edges use arena indices in place of Java object references.
#[derive(Clone, Debug)]
pub struct Ptile {
    pub id: usize,
    pub edge_count: usize,
    pub tiles: Vec<usize>,
    pub corners: Vec<usize>,
    pub edges: Vec<Option<usize>>,
    pub v: Vec3,
}
impl Ptile {
    pub fn new(id: usize, edge_count: usize) -> Self {
        Self {
            id,
            edge_count,
            tiles: vec![usize::MAX; edge_count],
            corners: vec![usize::MAX; edge_count],
            edges: vec![None; edge_count],
            v: Vec3::ZERO,
        }
    }
    pub fn empty() -> Self {
        Self::new(0, 0)
    }
    fn tile_position(&self, tile: usize) -> usize {
        self.tiles.iter().position(|&id| id == tile).unwrap()
    }
    fn corner_position(&self, corner: usize) -> usize {
        self.corners.iter().position(|&id| id == corner).unwrap()
    }
}
impl std::fmt::Display for Ptile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Ptile{{id={} ({},{},{})}}",
            self.id,
            float_to_java_string(self.v.x),
            float_to_java_string(self.v.y),
            float_to_java_string(self.v.z)
        )
    }
}

#[derive(Clone, Debug)]
pub struct Corner {
    pub id: usize,
    pub tiles: [usize; 3],
    pub corners: [usize; 3],
    pub edges: [usize; 3],
    pub v: Vec3,
}
impl Corner {
    fn new(id: usize) -> Self {
        Self {
            id,
            tiles: [usize::MAX; 3],
            corners: [usize::MAX; 3],
            edges: [usize::MAX; 3],
            v: Vec3::ZERO,
        }
    }
    fn corner_position(&self, corner: usize) -> usize {
        self.corners.iter().position(|&id| id == corner).unwrap()
    }
}

#[derive(Clone, Debug)]
pub struct Edge {
    pub id: usize,
    pub tiles: [usize; 2],
    pub corners: [usize; 2],
}
impl Edge {
    fn new(id: usize) -> Self {
        Self {
            id,
            tiles: [usize::MAX; 2],
            corners: [usize::MAX; 2],
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlanetGrid {
    pub size: usize,
    pub tiles: Vec<Ptile>,
    pub corners: Vec<Corner>,
    pub edges: Vec<Edge>,
}
impl PlanetGrid {
    fn new(size: usize) -> Self {
        Self {
            size,
            tiles: (0..Self::tile_count(size))
                .map(|i| Ptile::new(i, if i < 12 { 5 } else { 6 }))
                .collect(),
            corners: (0..Self::corner_count(size)).map(Corner::new).collect(),
            edges: (0..Self::edge_count(size)).map(Edge::new).collect(),
        }
    }
    pub fn create(size: usize) -> Arc<Self> {
        static CACHE: OnceLock<Mutex<[Option<Arc<PlanetGrid>>; 10]>> = OnceLock::new();
        let cache = CACHE.get_or_init(|| Mutex::new(std::array::from_fn(|_| None)));
        Self::create_cached(size, &mut cache.lock().unwrap())
    }
    fn create_cached(size: usize, cache: &mut [Option<Arc<PlanetGrid>>; 10]) -> Arc<Self> {
        if size < 10 {
            if let Some(grid) = &cache[size] {
                return Arc::clone(grid);
            }
        }
        let grid = Arc::new(if size == 0 {
            Self::initial_grid()
        } else {
            Self::subdivided_grid(&Self::create_cached(size - 1, cache))
        });
        if size < 10 {
            cache[size] = Some(Arc::clone(&grid));
        }
        grid
    }
    pub fn initial_grid() -> Self {
        let mut grid = Self::new(0);
        for tile in &mut grid.tiles {
            tile.v = INITIAL_TILES[tile.id];
            tile.tiles.copy_from_slice(&INITIAL_NEIGHBORS[tile.id]);
        }
        for i in 0..5 {
            grid.add_corner(
                i,
                0,
                INITIAL_NEIGHBORS[0][(i + 4) % 5],
                INITIAL_NEIGHBORS[0][i],
            );
        }
        for i in 0..5 {
            grid.add_corner(
                i + 5,
                3,
                INITIAL_NEIGHBORS[3][(i + 4) % 5],
                INITIAL_NEIGHBORS[3][i],
            );
        }
        for (id, [a, b, c]) in [
            [10, 1, 8],
            [1, 10, 6],
            [6, 10, 7],
            [6, 7, 11],
            [11, 7, 2],
            [11, 2, 9],
            [9, 2, 5],
            [9, 5, 4],
            [4, 5, 8],
            [4, 8, 1],
        ]
        .into_iter()
        .enumerate()
        {
            grid.add_corner(id + 10, a, b, c);
        }
        grid.connect_corners();
        grid.connect_edges();
        grid
    }
    pub fn subdivided_grid(previous: &Self) -> Self {
        let mut grid = Self::new(previous.size + 1);
        let previous_tiles = previous.tiles.len();
        for (i, tile) in previous.tiles.iter().enumerate() {
            grid.tiles[i].v = tile.v;
            for k in 0..grid.tiles[i].edge_count {
                grid.tiles[i].tiles[k] = tile.corners[k] + previous_tiles;
            }
        }
        for (i, corner) in previous.corners.iter().enumerate() {
            let tile = &mut grid.tiles[i + previous_tiles];
            tile.v = corner.v;
            for k in 0..3 {
                tile.tiles[2 * k] = corner.corners[k] + previous_tiles;
                tile.tiles[2 * k + 1] = corner.tiles[k];
            }
        }
        let mut next_corner = 0;
        for previous_tile in &previous.tiles {
            let id = previous_tile.id;
            let edge_count = grid.tiles[id].edge_count;
            for k in 0..edge_count {
                grid.add_corner(
                    next_corner,
                    id,
                    grid.tiles[id].tiles[(k + edge_count - 1) % edge_count],
                    grid.tiles[id].tiles[k],
                );
                next_corner += 1;
            }
        }
        grid.connect_corners();
        grid.connect_edges();
        grid
    }
    fn connect_corners(&mut self) {
        for id in 0..self.corners.len() {
            for k in 0..3 {
                let tile = &self.tiles[self.corners[id].tiles[k]];
                self.corners[id].corners[k] =
                    tile.corners[(tile.corner_position(id) + 1) % tile.edge_count];
            }
        }
    }
    fn connect_edges(&mut self) {
        let mut next_edge = 0;
        for id in 0..self.tiles.len() {
            for k in 0..self.tiles[id].edge_count {
                if self.tiles[id].edges[k].is_none() {
                    self.add_edge(next_edge, id, self.tiles[id].tiles[k]);
                    next_edge += 1;
                }
            }
        }
    }
    fn add_corner(&mut self, id: usize, first: usize, second: usize, third: usize) {
        let tiles = [first, second, third];
        let mut center = self.tiles[first].v;
        center
            .add(self.tiles[second].v)
            .add(self.tiles[third].v)
            .nor();
        self.corners[id].v = center;
        for i in 0..3 {
            let tile = &mut self.tiles[tiles[i]];
            let position = tile.tile_position(tiles[(i + 2) % 3]);
            tile.corners[position] = id;
            self.corners[id].tiles[i] = tiles[i];
        }
    }
    fn add_edge(&mut self, id: usize, first: usize, second: usize) {
        let tiles = [first, second];
        let tile = &self.tiles[first];
        let position = tile.tile_position(second);
        let corners = [
            tile.corners[position],
            tile.corners[(position + 1) % tile.edge_count],
        ];
        for i in 0..2 {
            let tile = &mut self.tiles[tiles[i]];
            let position = tile.tile_position(tiles[(i + 1) % 2]);
            tile.edges[position] = Some(id);
            self.edges[id].tiles[i] = tiles[i];
            let corner = &mut self.corners[corners[i]];
            let position = corner.corner_position(corners[(i + 1) % 2]);
            corner.edges[position] = id;
            self.edges[id].corners[i] = corners[i];
        }
    }
    pub fn tile_count(size: usize) -> usize {
        10 * 3usize.pow(size as u32) + 2
    }
    pub fn corner_count(size: usize) -> usize {
        20 * 3usize.pow(size as u32)
    }
    pub fn edge_count(size: usize) -> usize {
        30 * 3usize.pow(size as u32)
    }
}
