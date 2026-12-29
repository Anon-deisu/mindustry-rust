// Source: core/src/mindustry/world/Edges.java
use super::Tiles;
use crate::arc::math::{Mathf, Vec2, geom::{Geometry, Point2}};
use std::sync::LazyLock;

const MAX_RADIUS: usize = 12;
static POLYGONS: LazyLock<[Vec<Vec2>; MAX_RADIUS * 2]> =
    LazyLock::new(|| std::array::from_fn(|i| Geometry::pixel_circle((i + 1) as f32 / 2.0)));

pub fn get_pixel_polygon(radius: f32) -> &'static [Vec2] {
    assert!((1.0..=MAX_RADIUS as f32).contains(&radius));
    &POLYGONS[(radius * 2.0) as usize - 1]
}

/// Edge order is counter-clockwise by Arc Mathf.angle, starting at +X.
pub fn get_edges(size: i32) -> Vec<Point2> {
    assert!((1..=16).contains(&size));
    let i = size - 1;
    let bot = -(i / 2) - 1;
    let top = (i as f32 / 2.0 + 0.5) as i32 + 1;
    let mut edges = Vec::with_capacity((size * 4) as usize);
    for j in 0..size {
        edges.push(Point2::new(bot + 1 + j, bot));
        edges.push(Point2::new(bot + 1 + j, top));
        edges.push(Point2::new(bot, bot + j + 1));
        edges.push(Point2::new(top, bot + j + 1));
    }
    edges.sort_by(|a, b| {
        let angle = |p: &Point2| Mathf::angle(p.x as f32, p.y as f32);
        angle(a).total_cmp(&angle(b))
    });
    edges
}
pub fn get_inside_edges(size: i32) -> Vec<Point2> {
    let min = -(size - 1) / 2;
    let max = ((size - 1) as f32 / 2.0 + 0.5) as i32;
    get_edges(size)
        .into_iter()
        .map(|p| Point2::new(p.x.clamp(min, max), p.y.clamp(min, max)))
        .collect()
}
pub fn get_facing_edge(
    tiles: &Tiles,
    size: i32,
    tile_x: i32,
    tile_y: i32,
    other_x: i32,
    other_y: i32,
) -> Option<&super::Tile> {
    if size <= 1 {
        return tiles.get(tile_x, tile_y);
    }
    tiles.get(
        tile_x + (other_x - tile_x).clamp(-(size - 1) / 2, size / 2),
        tile_y + (other_y - tile_y).clamp(-(size - 1) / 2, size / 2),
    )
}

/// Edges.getFacingEdge(Tile, Tile) keeps the supplied tile when the world
/// lookup misses (notably for payloads referring to the empty tile).
pub fn get_facing_edge_tile<'a>(
    world: &'a crate::core::World,
    tile: &'a super::Tile,
    other: &super::Tile,
) -> &'a super::Tile {
    get_facing_edge(
        &world.tiles,
        world.resolve_block(&tile.block).size,
        tile.x as i32,
        tile.y as i32,
        other.x as i32,
        other.y as i32,
    )
    .unwrap_or(tile)
}

/// The Building overload uses the source's own block even when it is carried.
pub fn get_facing_edge_building<'a>(
    world: &'a crate::core::World,
    source: &super::Building,
    other: &super::Building,
) -> &'a super::Tile {
    get_facing_edge(
        &world.tiles,
        world.resolve_block(&source.block).size,
        source.tile_x(),
        source.tile_y(),
        other.tile_x(),
        other.tile_y(),
    )
    .unwrap_or_else(|| world.resolve_tile(source.tile_ref()))
}
