// Source: core/src/mindustry/ai/Astar.java

use super::PathfindQueue;
use crate::world::{Tile, Tiles};

pub fn manhattan(x1: i32, y1: i32, x2: i32, y2: i32) -> f32 {
    ((x1 - x2).abs() + (y1 - y2).abs()) as f32
}

// Astar's Arc PQueue uses Float.compare; PathfindQueue itself uses primitive
// comparisons. Keep their different NaN and signed-zero ordering explicit.
fn float_compare(a: &f32, b: &f32) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering;
    if a < b {
        return Some(Ordering::Less);
    }
    if a > b {
        return Some(Ordering::Greater);
    }
    let a = if a.is_nan() { 0x7fc0_0000 } else { a.to_bits() } as i32;
    let b = if b.is_nan() { 0x7fc0_0000 } else { b.to_bits() } as i32;
    Some(a.cmp(&b))
}

/// Reusable A* workspace. The output excludes the starting tile.
#[derive(Debug)]
pub struct Astar {
    queue: PathfindQueue,
    costs: Vec<f32>,
    rotations: Vec<u8>,
    closed: Vec<bool>,
}

impl Default for Astar {
    fn default() -> Self {
        Self {
            queue: PathfindQueue::new(200 * 200 / 4),
            costs: Vec::new(),
            rotations: Vec::new(),
            closed: Vec::new(),
        }
    }
}

impl Astar {
    pub fn pathfind<'a>(
        &mut self,
        tiles: &'a Tiles,
        start: (i32, i32),
        end: (i32, i32),
        tile_cost: impl FnMut(&Tile, &Tile) -> f32,
        passable: impl FnMut(&Tile) -> bool,
    ) -> Vec<&'a Tile> {
        self.pathfind_with_heuristic(tiles, start, end, tile_cost, manhattan, passable)
    }

    pub fn pathfind_with_heuristic<'a>(
        &mut self,
        tiles: &'a Tiles,
        start: (i32, i32),
        end: (i32, i32),
        mut tile_cost: impl FnMut(&Tile, &Tile) -> f32,
        distance: impl Fn(i32, i32, i32, i32) -> f32,
        mut passable: impl FnMut(&Tile) -> bool,
    ) -> Vec<&'a Tile> {
        const D4: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
        let start_tile = tiles.getn(start.0, start.1);
        let end_tile = tiles.getn(end.0, end.1);
        let start_index = start_tile.x as i32 + start_tile.y as i32 * tiles.width;
        let end_index = end_tile.x as i32 + end_tile.y as i32 * tiles.width;
        let length = (tiles.width * tiles.height) as usize;
        self.costs.resize(length, 0.0);
        self.costs.fill(0.0);
        self.rotations.resize(length, 0);
        self.closed.resize(length, false);
        self.closed.fill(false);
        self.queue.clear();
        self.queue.add_by(
            start_index,
            distance(start.0, start.1, end.0, end.1),
            float_compare,
        );

        let mut found = false;
        while !self.queue.empty() {
            let next_index = self.queue.poll_by(float_compare);
            let next = tiles.getn(next_index % tiles.width, next_index / tiles.width);
            let base_cost = self.costs[next_index as usize];
            if next_index == end_index {
                found = true;
                break;
            }
            self.closed[next_index as usize] = true;
            for (rotation, &(dx, dy)) in D4.iter().enumerate() {
                let x = next.x as i32 + dx;
                let y = next.y as i32 + dy;
                if let Some(child) = tiles.get(x, y) {
                    if passable(child) {
                        let child_index = (x + y * tiles.width) as usize;
                        let cost = tile_cost(next, child) + base_cost;
                        // Upstream closes each child on discovery rather than relaxing it.
                        if !self.closed[child_index] {
                            self.closed[child_index] = true;
                            self.rotations[child_index] = ((rotation + 2) % 4) as u8;
                            self.costs[child_index] = cost;
                            self.queue.add_by(
                                child_index as i32,
                                cost + distance(x, y, end.0, end.1),
                                float_compare,
                            );
                        }
                    }
                }
            }
        }

        let mut result = Vec::new();
        if !found {
            return result;
        }
        let mut current = end_index;
        while current != start_index {
            let tile = tiles.getn(current % tiles.width, current / tiles.width);
            result.push(tile);
            let (dx, dy) = D4[self.rotations[current as usize] as usize];
            current = tile.x as i32 + dx + (tile.y as i32 + dy) * tiles.width;
        }
        result.reverse();
        result
    }
}
