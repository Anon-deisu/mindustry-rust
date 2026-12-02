// Source: core/src/mindustry/ai/ControlPathfinder.java

use super::pathfinder::IMPASSABLE;
use super::{PathTile, PathfindQueue};
use crate::{
    EntityId, TeamId,
    arc::math::{Vec2, geom::Intersector},
    core::World,
    entities::{comp::unit_comp::Unit, unit_world::UnitWorld},
    game::{GameState, Rules, Team},
    type_::UnitType,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::time::{Duration, Instant};

pub const CLUSTER_SIZE: i32 = 12;
pub const WALL_IMPASSABLE_CAP: i32 = 1_000_000;
pub const SOLID_CAP: i32 = 7000;
const D4: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
const OFFSETS: [(i32, i32); 4] = [(1, 0), (0, 1), (0, 0), (0, 0)];
const MOVE_DIRS: [(i32, i32); 4] = [(0, 1), (1, 0), (0, 1), (1, 0)];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum ControlPathCost {
    Ground = 0,
    Hover = 1,
    Legs = 2,
    Naval = 3,
}

impl ControlPathCost {
    pub fn get_cost(self, team: TeamId, tile: PathTile) -> i32 {
        let own_solid =
            tile.solid() && ((tile.team() == team && !tile.team_passable()) || tile.team() == 0);
        let enemy_solid = if tile.team() != team && tile.team() != 0 && tile.solid() {
            WALL_IMPASSABLE_CAP
        } else {
            0
        };
        match self {
            Self::Ground => {
                if tile.all_deep() || own_solid {
                    IMPASSABLE
                } else {
                    enemy_solid
                        + 1
                        + if tile.near_solid() { 6 } else { 0 }
                        + if tile.near_liquid() { 8 } else { 0 }
                        + if tile.deep() { 6000 } else { 0 }
                        + if tile.damages() { 50 } else { 0 }
                }
            }
            Self::Hover => {
                if own_solid {
                    IMPASSABLE
                } else {
                    enemy_solid + 1 + if tile.near_solid() { 6 } else { 0 }
                }
            }
            Self::Legs => {
                if tile.leg_solid() {
                    IMPASSABLE
                } else {
                    1 + if tile.near_deep() { 8 } else { 0 }
                        + if tile.deep() { 6000 } else { 0 }
                        + if tile.near_leg_solid() { 3 } else { 0 }
                }
            }
            Self::Naval => {
                if own_solid {
                    IMPASSABLE
                } else {
                    (if !tile.liquid() { 6000 } else { 1 })
                        + enemy_solid
                        + if tile.near_ground() || tile.near_solid() {
                            6
                        } else {
                            0
                        }
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MapArea {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Uses the authoritative Pathfinder packed grid. `map_area` is present only
/// when limitMapArea is enabled and the requesting team is not an AI team.
pub struct ControlPathGrid<'a> {
    pub width: i32,
    pub height: i32,
    pub tiles: &'a [PathTile],
    pub team: TeamId,
    pub path_cost: ControlPathCost,
    pub map_area: Option<MapArea>,
}

impl ControlPathGrid<'_> {
    pub fn for_unit<'a>(
        world: &World,
        rules: &Rules,
        tiles: &'a [PathTile],
        unit: &Unit,
        definition: &UnitType,
    ) -> ControlPathGrid<'a> {
        let path_cost = [
            ControlPathCost::Ground,
            ControlPathCost::Hover,
            ControlPathCost::Legs,
            ControlPathCost::Naval,
        ][definition.path_cost_id as usize];
        Self::for_team(world, rules, tiles, unit.team, path_cost)
    }
    pub fn for_team<'a>(
        world: &World,
        rules: &Rules,
        tiles: &'a [PathTile],
        team: TeamId,
        path_cost: ControlPathCost,
    ) -> ControlPathGrid<'a> {
        ControlPathGrid {
            width: world.width(),
            height: world.height(),
            tiles,
            team,
            path_cost,
            map_area: if rules.limit_map_area
                && !Team::get(team.into()).is_ai(rules, rules.sector.is_some())
            {
                Some(MapArea {
                    x: rules.limit_x,
                    y: rules.limit_y,
                    width: rules.limit_width,
                    height: rules.limit_height,
                })
            } else {
                None
            },
        }
    }
    pub fn raw_cost(&self, position: i32) -> i32 {
        self.path_cost
            .get_cost(self.team, self.tiles[position as usize])
    }
    pub fn cost(&self, position: i32) -> i32 {
        if let Some(area) = self.map_area {
            let x = position % self.width;
            let y = position / self.width;
            if x < area.x || y < area.y || x > area.x + area.width || y > area.y + area.height {
                return IMPASSABLE;
            }
        }
        self.raw_cost(position)
    }
    pub fn passable(&self, position: i32) -> bool {
        let cost = self.raw_cost(position);
        cost != IMPASSABLE && cost < SOLID_CAP
    }
    pub fn near_passable(&self, initial_cost: i32, position: i32) -> bool {
        let amount = self.raw_cost(position);
        amount != IMPASSABLE && amount < initial_cost.wrapping_add(1).max(50).min(SOLID_CAP)
    }
    pub fn avoid(&self, position: i32) -> bool {
        let cost = self.cost(position);
        cost == IMPASSABLE || cost >= 2
    }
    pub fn solid(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return true;
        }
        let cost = self.cost(x + y * self.width);
        cost == IMPASSABLE || cost >= SOLID_CAP
    }
    pub fn heuristic(&self, from: i32, to: i32) -> f32 {
        ((from % self.width - to % self.width).abs() + (from / self.width - to / self.width).abs())
            as f32
    }

    pub fn raycast(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        let (mut x, mut y) = from;
        let dx = (to.0 - x).abs();
        let sx = if x < to.0 { 1 } else { -1 };
        let dy = (to.1 - y).abs();
        let sy = if y < to.1 { 1 } else { -1 };
        let mut error = dx - dy;
        while x >= 0 && y >= 0 && x < self.width && y < self.height {
            if self.avoid(x + y * self.width) {
                return true;
            }
            if (x, y) == to {
                return false;
            }
            let twice = 2 * error;
            if twice > -dy {
                error -= dy;
                x += sx;
            }
            if twice < dx {
                error += dx;
                y += sy;
            }
        }
        true
    }

    /// Zero means no hit; otherwise this is the original signed-short Point2 packing.
    pub fn raycast_fast_avoid(&self, from: (i32, i32), to: (i32, i32)) -> i32 {
        let (mut x, mut y) = from;
        let dx = (to.0 - x).abs();
        let sx = if x < to.0 { 1 } else { -1 };
        let dy = (to.1 - y).abs();
        let sy = if y < to.1 { 1 } else { -1 };
        let mut error = dx - dy;
        while x >= 0 && y >= 0 && x < self.width && y < self.height {
            if self.avoid(x + y * self.width) {
                return ((x as i16 as i32) << 16) | y as i16 as u16 as i32;
            }
            if (x, y) == to {
                return 0;
            }
            if 2 * error + dy > dx - 2 * error {
                error -= dy;
                x += sx;
            } else {
                error += dx;
                y += sy;
            }
        }
        0
    }

    fn overlaps(
        &self,
        initial_cost: i32,
        x: i32,
        y: i32,
        start: Vec2,
        end: Vec2,
        rectangle_size: f32,
    ) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        !self.near_passable(initial_cost, x + y * self.width)
            && Intersector::intersect_segment_rectangle_fast(
                start.x,
                start.y,
                end.x,
                end.y,
                x as f32 * 8.0 - rectangle_size / 2.0,
                y as f32 * 8.0 - rectangle_size / 2.0,
                rectangle_size,
                rectangle_size,
            )
    }
    pub fn raycast_rect(
        &self,
        initial_cost: i32,
        start: Vec2,
        end: Vec2,
        from: (i32, i32),
        to: (i32, i32),
        rectangle_size: f32,
    ) -> bool {
        let (mut x, mut y) = from;
        let dx = (to.0 - x).abs();
        let sx = if x < to.0 { 1 } else { -1 };
        let dy = (to.1 - y).abs();
        let sy = if y < to.1 { 1 } else { -1 };
        let mut error = dx - dy;
        while x >= 0 && y >= 0 && x < self.width && y < self.height {
            if !self.near_passable(initial_cost, x + y * self.width)
                || D4.iter().any(|&(ox, oy)| {
                    self.overlaps(initial_cost, x + ox, y + oy, start, end, rectangle_size)
                })
            {
                return true;
            }
            if (x, y) == to {
                return false;
            }
            let twice = 2 * error;
            if twice > -dy {
                error -= dy;
                x += sx;
            }
            if twice < dx {
                error += dx;
                y += sy;
            }
        }
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Portal {
    pub from: i16,
    pub to: i16,
}
impl Portal {
    pub fn packed(self) -> i32 {
        ((self.from as i32) << 16) | self.to as u16 as i32
    }
    pub fn unpack(value: i32) -> Self {
        Self {
            from: (value >> 16) as i16,
            to: value as i16,
        }
    }
    pub fn average(self) -> i32 {
        (self.from as i32 + self.to as i32) / 2
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntraEdge {
    pub direction: u8,
    pub portal: u8,
    pub cost: f32,
}
impl IntraEdge {
    pub fn packed(self) -> i64 {
        self.direction as i64 | ((self.portal as i64) << 8) | ((self.cost.to_bits() as i64) << 16)
    }
    pub fn unpack(value: i64) -> Self {
        Self {
            direction: value as u8,
            portal: (value >> 8) as u8,
            cost: f32::from_bits((value >> 16) as u32),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeIndex(pub i32);
impl NodeIndex {
    pub fn new(cluster: i32, direction: i32, portal: i32) -> Self {
        Self((cluster & 0x3f_ffff) | ((direction & 3) << 22) | ((portal & 255) << 24))
    }
    pub fn cluster(self) -> i32 {
        self.0 & 0x3f_ffff
    }
    pub fn direction(self) -> usize {
        ((self.0 as u32 >> 22) & 3) as usize
    }
    pub fn portal(self) -> usize {
        (self.0 as u32 >> 24) as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldIndex(pub i64);
impl FieldIndex {
    pub fn new(position: i32, cost: ControlPathCost, team: TeamId) -> Self {
        Self(position as u32 as i64 | ((cost as i64) << 32) | ((team as i64) << 40))
    }
    pub fn position(self) -> i32 {
        self.0 as i32
    }
    pub fn cost_id(self) -> u8 {
        (self.0 >> 32) as u8
    }
    pub fn team(self) -> TeamId {
        (self.0 >> 40) as u8
    }
}

#[derive(Clone, Debug, Default)]
pub struct Cluster {
    pub portals: [Vec<Portal>; 4],
    pub portal_connections: [Vec<Vec<IntraEdge>>; 4],
}

/// The hierarchical cluster graph, local A* workspaces, and shared flow caches.
/// Per-unit request lifetime and steering belong to the command-controller runtime.
#[derive(Debug)]
pub struct ControlPathfinder {
    pub width: i32,
    pub height: i32,
    pub cluster_width: i32,
    pub cluster_height: i32,
    pub clusters: BTreeMap<(TeamId, ControlPathCost, i32), Cluster>,
    pub clusters_to_update: BTreeSet<i32>,
    pub clusters_to_inner_update: BTreeSet<i32>,
    pub fields: BTreeMap<i64, FieldCache>,
    pub requests: BTreeMap<EntityId, PathRequest>,
    pending_requests: BTreeSet<EntityId>,
    invalid_requests: BTreeSet<EntityId>,
    last_invalid_check: u64,
    world_tile_changes: i32,
    world_floor_changes: i32,
    inner_costs: HashMap<i32, f32>,
    inner_frontier: PathfindQueue,
}

impl ControlPathfinder {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            cluster_width: (width as f32 / CLUSTER_SIZE as f32).ceil() as i32,
            cluster_height: (height as f32 / CLUSTER_SIZE as f32).ceil() as i32,
            clusters: BTreeMap::new(),
            clusters_to_update: BTreeSet::new(),
            clusters_to_inner_update: BTreeSet::new(),
            fields: BTreeMap::new(),
            requests: BTreeMap::new(),
            pending_requests: BTreeSet::new(),
            invalid_requests: BTreeSet::new(),
            last_invalid_check: 0,
            world_tile_changes: -1,
            world_floor_changes: -1,
            inner_costs: HashMap::new(),
            inner_frontier: PathfindQueue::default(),
        }
    }

    pub fn update_single_tile(&mut self, x: i32, y: i32) {
        let (mx, my, cx, cy) = (
            x % CLUSTER_SIZE,
            y % CLUSTER_SIZE,
            x / CLUSTER_SIZE,
            y / CLUSTER_SIZE,
        );
        let cluster = cx + cy * self.cluster_width;
        if mx == 0 || my == 0 || mx == CLUSTER_SIZE - 1 || my == CLUSTER_SIZE - 1 {
            if mx == 0 {
                self.queue_cluster_update(cx - 1, cy);
            }
            if my == 0 {
                self.queue_cluster_update(cx, cy - 1);
            }
            if mx == CLUSTER_SIZE - 1 {
                self.queue_cluster_update(cx + 1, cy);
            }
            if my == CLUSTER_SIZE - 1 {
                self.queue_cluster_update(cx, cy + 1);
            }
            self.queue_cluster_update(cx, cy);
        } else {
            self.clusters_to_inner_update.insert(cluster);
        }
    }

    pub fn queue_cluster_update(&mut self, x: i32, y: i32) {
        if x >= 0 && y >= 0 && x < self.cluster_width && y < self.cluster_height {
            self.clusters_to_update.insert(x + y * self.cluster_width);
        }
    }

    pub fn get_cluster(
        &self,
        team: TeamId,
        cost: ControlPathCost,
        x: i32,
        y: i32,
    ) -> Option<&Cluster> {
        self.clusters.get(&(team, cost, x + y * self.cluster_width))
    }

    pub fn get_create_cluster(&mut self, grid: &ControlPathGrid<'_>, x: i32, y: i32) -> &Cluster {
        let key = (grid.team, grid.path_cost, x + y * self.cluster_width);
        if !self.clusters.contains_key(&key) {
            self.update_cluster(grid, x, y);
        }
        &self.clusters[&key]
    }

    pub fn update_cluster(&mut self, grid: &ControlPathGrid<'_>, cx: i32, cy: i32) {
        let mut cluster = Cluster::default();
        for direction in 0..4 {
            let (nx, ny) = (cx + D4[direction].0, cy + D4[direction].1);
            if nx < 0 || ny < 0 || nx >= self.cluster_width || ny >= self.cluster_height {
                continue;
            }
            let (ax, ay) = MOVE_DIRS[direction];
            let (bx, by) = (
                cx * CLUSTER_SIZE + OFFSETS[direction].0 * (CLUSTER_SIZE - 1),
                cy * CLUSTER_SIZE + OFFSETS[direction].1 * (CLUSTER_SIZE - 1),
            );
            let (next_x, next_y) = (bx + D4[direction].0, by + D4[direction].1);
            let mut last_portal = -1;
            let mut previous_solid = true;
            for index in 0..CLUSTER_SIZE {
                if grid.solid(bx + ax * index, by + ay * index)
                    || grid.solid(next_x + ax * index, next_y + ay * index)
                {
                    let previous = index - 1;
                    if !previous_solid && previous >= last_portal {
                        cluster.portals[direction].push(Portal {
                            from: previous as i16,
                            to: last_portal as i16,
                        });
                    }
                    previous_solid = true;
                } else {
                    if previous_solid {
                        last_portal = index;
                    }
                    previous_solid = false;
                }
            }
            if !previous_solid && CLUSTER_SIZE - 1 >= last_portal {
                cluster.portals[direction].push(Portal {
                    from: (CLUSTER_SIZE - 1) as i16,
                    to: last_portal as i16,
                });
            }
            if let Some(other) =
                self.clusters
                    .get_mut(&(grid.team, grid.path_cost, nx + ny * self.cluster_width))
            {
                other.portals[(direction + 2) % 4] = cluster.portals[direction].clone();
            }
        }
        self.compute_inner_edges(grid, cx, cy, &mut cluster);
        self.clusters.insert(
            (grid.team, grid.path_cost, cx + cy * self.cluster_width),
            cluster,
        );
    }

    pub fn update_inner_edges(&mut self, grid: &ControlPathGrid<'_>, cx: i32, cy: i32) {
        let key = (grid.team, grid.path_cost, cx + cy * self.cluster_width);
        let mut cluster = self
            .clusters
            .remove(&key)
            .expect("Inner-edge update requires an existing cluster");
        self.compute_inner_edges(grid, cx, cy, &mut cluster);
        self.clusters.insert(key, cluster);
    }

    fn portal_position(cx: i32, cy: i32, direction: usize, along: i32) -> (i32, i32) {
        (
            MOVE_DIRS[direction].0 * along
                + cx * CLUSTER_SIZE
                + OFFSETS[direction].0 * (CLUSTER_SIZE - 1),
            MOVE_DIRS[direction].1 * along
                + cy * CLUSTER_SIZE
                + OFFSETS[direction].1 * (CLUSTER_SIZE - 1),
        )
    }

    fn compute_inner_edges(
        &mut self,
        grid: &ControlPathGrid<'_>,
        cx: i32,
        cy: i32,
        cluster: &mut Cluster,
    ) {
        let minimum = (cx * CLUSTER_SIZE, cy * CLUSTER_SIZE);
        let maximum = (
            (minimum.0 + CLUSTER_SIZE - 1).min(grid.width - 1),
            (minimum.1 + CLUSTER_SIZE - 1).min(grid.height - 1),
        );
        let mut used = BTreeSet::new();
        cluster.portal_connections =
            std::array::from_fn(|direction| vec![Vec::new(); cluster.portals[direction].len()]);
        for direction in 0..4 {
            for index in 0..cluster.portals[direction].len() {
                used.insert((direction, index));
                let (x, y) = Self::portal_position(
                    cx,
                    cy,
                    direction,
                    cluster.portals[direction][index].average(),
                );
                for other_direction in 0..4 {
                    for other_index in 0..cluster.portals[other_direction].len() {
                        if used.contains(&(other_direction, other_index)) {
                            continue;
                        }
                        let other = cluster.portals[other_direction][other_index];
                        let (other_x, other_y) =
                            Self::portal_position(cx, cy, other_direction, other.average());
                        if (x, y) == (other_x, other_y) {
                            continue;
                        }
                        let goal_from =
                            Self::portal_position(cx, cy, other_direction, other.from as i32);
                        let goal_to =
                            Self::portal_position(cx, cy, other_direction, other.to as i32);
                        let cost = self.inner_astar(
                            grid,
                            minimum,
                            maximum,
                            x + y * grid.width,
                            other_x + other_y * grid.width,
                            goal_from,
                            goal_to,
                        );
                        if cost != -1.0 {
                            cluster.portal_connections[direction][index].push(IntraEdge {
                                direction: other_direction as u8,
                                portal: other_index as u8,
                                cost,
                            });
                            cluster.portal_connections[other_direction][other_index].push(
                                IntraEdge {
                                    direction: direction as u8,
                                    portal: index as u8,
                                    cost,
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    /// Returns -1 when no route reaches the requested portal rectangle.
    pub fn inner_astar(
        &mut self,
        grid: &ControlPathGrid<'_>,
        minimum: (i32, i32),
        maximum: (i32, i32),
        start: i32,
        goal: i32,
        goal_a: (i32, i32),
        goal_b: (i32, i32),
    ) -> f32 {
        self.inner_costs.clear();
        self.inner_frontier.clear();
        self.inner_costs.insert(start, 0.0);
        self.inner_frontier.add(start, 0.0);
        let (gx1, gy1) = (goal_a.0.min(goal_b.0), goal_a.1.min(goal_b.1));
        let (gx2, gy2) = (goal_a.0.max(goal_b.0), goal_a.1.max(goal_b.1));
        while !self.inner_frontier.empty() {
            let current = self.inner_frontier.poll();
            let (x, y) = (current % grid.width, current / grid.width);
            if (x >= gx1 && y >= gy1 && x <= gx2 && y <= gy2) || current == goal {
                return self.inner_costs[&current];
            }
            for (dx, dy) in D4 {
                let (nx, ny) = (x + dx, y + dy);
                let next = nx + grid.width * ny;
                if nx > maximum.0
                    || ny > maximum.1
                    || nx < minimum.0
                    || ny < minimum.1
                    || grid.raw_cost(next) == IMPASSABLE
                {
                    continue;
                }
                let add = grid.cost(next) as f32;
                if add < 0.0 {
                    continue;
                }
                let cost = self.inner_costs[&current] + add;
                if cost
                    < self
                        .inner_costs
                        .get(&next)
                        .copied()
                        .unwrap_or(f32::INFINITY)
                {
                    self.inner_costs.insert(next, cost);
                    self.inner_frontier
                        .add(next, cost + grid.heuristic(next, goal));
                }
            }
        }
        -1.0
    }

    pub fn make_node_index(
        &self,
        mut cx: i32,
        mut cy: i32,
        mut direction: i32,
        portal: i32,
    ) -> NodeIndex {
        if direction == 2 && cx != 0 {
            direction = 0;
            cx -= 1;
        }
        if direction == 3 && cy != 0 {
            direction = 1;
            cy -= 1;
        }
        NodeIndex::new(cx + cy * self.cluster_width, direction, portal)
    }

    pub fn find_closest_node(&mut self, grid: &ControlPathGrid<'_>, x: i32, y: i32) -> NodeIndex {
        let (cx, cy) = (x / CLUSTER_SIZE, y / CLUSTER_SIZE);
        if cx < 0 || cy < 0 || cx >= self.cluster_width || cy >= self.cluster_height {
            return NodeIndex(i32::MAX);
        }
        let portals = self.get_create_cluster(grid, cx, cy).portals.clone();
        let minimum = (cx * CLUSTER_SIZE, cy * CLUSTER_SIZE);
        let maximum = (
            (minimum.0 + CLUSTER_SIZE - 1).min(grid.width - 1),
            (minimum.1 + CLUSTER_SIZE - 1).min(grid.height - 1),
        );
        let mut best = NodeIndex(i32::MAX);
        let mut best_cost = f32::MAX;
        for direction in 0..4 {
            for (index, &portal) in portals[direction].iter().enumerate() {
                let (gx, gy) = Self::portal_position(cx, cy, direction, portal.average());
                let goal_a = Self::portal_position(cx, cy, direction, portal.from as i32);
                let goal_b = Self::portal_position(cx, cy, direction, portal.to as i32);
                let cost = self.inner_astar(
                    grid,
                    minimum,
                    maximum,
                    x + y * grid.width,
                    gx + gy * grid.width,
                    goal_a,
                    goal_b,
                );
                if cost != -1.0 && cost < best_cost {
                    best = self.make_node_index(cx, cy, direction as i32, index as i32);
                    best_cost = cost;
                }
            }
        }
        best
    }
}

#[derive(Clone, Debug)]
pub struct FieldCache {
    pub cost: ControlPathCost,
    pub team: TeamId,
    pub goal_position: i32,
    pub frontier: VecDeque<i32>,
    pub fields: BTreeMap<i32, Vec<i32>>,
    pub map_key: FieldIndex,
    pub last_update_id: i64,
}

#[derive(Clone, Debug)]
pub struct PathRequest {
    pub unit: EntityId,
    pub destination: i32,
    pub team: TeamId,
    pub cost: ControlPathCost,
    pub last_update_id: i64,
    pub last_recompute_time: u64,
    pub not_found: bool,
    pub old_cache: Option<FieldCache>,
    pub last_raycast_result: bool,
    pub last_raycast_tile: i32,
    pub last_world_update: i32,
    pub last_tile: i32,
    pub last_target_tile: Option<(i32, i32)>,
}
impl PathRequest {
    fn new(
        unit: EntityId,
        destination: i32,
        team: TeamId,
        cost: ControlPathCost,
        update_id: i64,
        now_ms: u64,
    ) -> Self {
        Self {
            unit,
            destination,
            team,
            cost,
            last_update_id: update_id,
            last_recompute_time: now_ms,
            not_found: false,
            old_cache: None,
            last_raycast_result: false,
            last_raycast_tile: 0,
            last_world_update: 0,
            last_tile: 0,
            last_target_tile: None,
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct PathfindResult {
    pub unreachable: bool,
    pub move_unit: bool,
    pub next: Option<(i32, i32)>,
    pub destination: Vec2,
}

impl ControlPathfinder {
    pub fn is_near_obstacle(grid: &ControlPathGrid<'_>, unit: &Unit, other: &Unit) -> bool {
        grid.raycast(
            (unit.tile_x(), unit.tile_y()),
            (other.tile_x(), other.tile_y()),
        )
    }
    /// Per-unit request/cache lifetime and worker work use the same request IDs;
    /// the caller schedules this once per simulation update, never per query.
    pub fn update_world(
        &mut self,
        world: &World,
        units: &UnitWorld,
        state: &GameState,
        tiles: &[PathTile],
        now_ms: u64,
        budget: Option<Duration>,
    ) {
        if self.width != world.width() || self.height != world.height() {
            *self = Self::new(world.width(), world.height());
        }
        self.requests.retain(|id, request| {
            request.last_update_id > state.update_id - 10
                && units.units.get(id).is_some_and(|unit| unit.added)
        });
        self.fields
            .retain(|_, field| field.last_update_id > state.update_id - 30);
        let pending = std::mem::take(&mut self.pending_requests);
        for id in pending {
            let Some(mut request) = self.requests.remove(&id) else {
                continue;
            };
            let unit = &units.units[&id];
            let grid =
                ControlPathGrid::for_team(world, &state.rules, tiles, request.team, request.cost);
            let goal = (
                request.destination % self.width,
                request.destination / self.width,
            );
            request.not_found = self
                .initialize_path(&grid, (unit.tile_x(), unit.tile_y()), goal, state.update_id)
                .is_none();
            if request.not_found {
                request.old_cache = None;
            }
            self.requests.insert(id, request);
        }
        if self.world_tile_changes != world.tile_changes
            || self.world_floor_changes != world.floor_changes
        {
            // World publishes change counters; invalidate all instantiated clusters
            // when no narrower TilePreChangeEvent batch is supplied.
            self.clusters_to_update
                .extend(self.clusters.keys().map(|(_, _, index)| *index));
            self.world_tile_changes = world.tile_changes;
            self.world_floor_changes = world.floor_changes;
        }
        let complete = std::mem::take(&mut self.clusters_to_update);
        for cluster in &complete {
            self.clusters_to_inner_update.remove(cluster);
        }
        let inner = std::mem::take(&mut self.clusters_to_inner_update);
        for (cluster, full) in complete
            .iter()
            .map(|v| (*v, true))
            .chain(inner.iter().map(|v| (*v, false)))
        {
            let keys: Vec<_> = self
                .clusters
                .keys()
                .copied()
                .filter(|(_, _, index)| *index == cluster)
                .collect();
            for (team, cost, _) in keys {
                let grid = ControlPathGrid::for_team(world, &state.rules, tiles, team, cost);
                if full {
                    self.update_cluster(
                        &grid,
                        cluster % self.cluster_width,
                        cluster / self.cluster_width,
                    );
                } else {
                    self.update_inner_edges(
                        &grid,
                        cluster % self.cluster_width,
                        cluster / self.cluster_width,
                    );
                }
                for (id, request) in &self.requests {
                    let key = FieldIndex::new(request.destination, cost, team).0;
                    if request.not_found
                        || self
                            .fields
                            .get(&key)
                            .is_some_and(|field| field.fields.contains_key(&cluster))
                    {
                        self.invalid_requests.insert(*id);
                    }
                }
            }
        }
        if self.last_invalid_check == 0 {
            self.last_invalid_check = now_ms + 1000;
        }
        if now_ms.saturating_sub(self.last_invalid_check) > 1000 {
            self.last_invalid_check = now_ms;
            let invalid = std::mem::take(&mut self.invalid_requests);
            for id in invalid {
                let Some(request) = self.requests.get(&id) else {
                    continue;
                };
                let destination = request.destination;
                let key = FieldIndex::new(destination, request.cost, request.team).0;
                if self
                    .fields
                    .get(&key)
                    .is_some_and(|field| !field.frontier.is_empty())
                {
                    self.invalid_requests.insert(id);
                    continue;
                }
                if let Some(field) = self.fields.remove(&key) {
                    for (other_id, other) in &mut self.requests {
                        if other.destination == destination {
                            other.old_cache = Some(field.clone());
                            self.pending_requests.insert(*other_id);
                        }
                    }
                }
                self.pending_requests.insert(id);
            }
        }
        self.update_fields(world.width(), world.height(), tiles, budget);
    }

    pub fn get_path_position(
        &mut self,
        unit: &Unit,
        definition: &UnitType,
        world: &World,
        rules: &Rules,
        grid: &ControlPathGrid<'_>,
        destination: Vec2,
        main_destination: Vec2,
        update_id: i64,
        now_ms: u64,
        dangerous: impl Fn(i32, i32) -> bool,
    ) -> PathfindResult {
        let mut result = PathfindResult::default();
        let tile = (unit.tile_x(), unit.tile_y());
        let packed = tile.0 + tile.1 * grid.width;
        let goal = (
            World::to_tile(main_destination.x),
            World::to_tile(main_destination.y),
        );
        let actual = (World::to_tile(destination.x), World::to_tile(destination.y));
        let actual_position = actual.0 + actual.1 * grid.width;
        let goal_position = goal.0 + goal.1 * grid.width;
        let tile_on = world.tile(tile.0, tile.1);
        let initial_cost = tile_on.map_or(0, |tile| {
            grid.raw_cost(tile.x as i32 + tile.y as i32 * grid.width)
        });
        if world.tile(actual.0, actual.1).is_none()
            || (rules.limit_map_area
                && (actual.0 < rules.limit_x
                    || actual.1 < rules.limit_y
                    || actual.0 > rules.limit_x + rules.limit_width
                    || actual.1 > rules.limit_y + rules.limit_height))
        {
            result.unreachable = true;
            return result;
        }
        let mut request = self.requests.remove(&unit.id);
        let rectangle_size = 8.0 + unit.hitbox.hitbox_tile(unit.x, unit.y).height;
        let previous_tile = request
            .as_ref()
            .filter(|request| request.last_world_update == world.tile_changes)
            .map_or(-1, |request| request.last_raycast_tile);
        let mut raycast_result = request
            .as_ref()
            .is_some_and(|request| request.last_raycast_result);
        if previous_tile != packed {
            raycast_result = if unit.within(destination.x, destination.y, 20.0) {
                !grid.raycast_rect(
                    initial_cost,
                    Vec2::new(unit.x, unit.y),
                    destination,
                    tile,
                    actual,
                    rectangle_size,
                )
            } else {
                !grid.raycast(tile, actual)
            };
            if let Some(request) = &mut request {
                request.last_raycast_tile = packed;
                request.last_raycast_result = raycast_result;
                request.last_world_update = world.tile_changes;
            }
        }
        if raycast_result {
            result.destination = destination;
            result.move_unit = true;
            if let Some(request) = request {
                self.requests.insert(unit.id, request);
            }
            return result;
        }
        let reuse = request.as_ref().is_some_and(|request| {
            request.destination == goal_position
                || (now_ms.saturating_sub(request.last_recompute_time) < 1000
                    && Vec2::new(goal.0 as f32, goal.1 as f32).dst(Vec2::new(
                        (request.destination % grid.width) as f32,
                        (request.destination / grid.width) as f32,
                    )) <= 4.0)
        });
        if !reuse {
            let mut new = PathRequest::new(
                unit.id,
                goal_position,
                unit.team,
                grid.path_cost,
                update_id,
                now_ms,
            );
            if let Some(previous) = request {
                let current = self
                    .fields
                    .get(&FieldIndex::new(previous.destination, grid.path_cost, unit.team).0);
                new.old_cache = match current {
                    Some(field) if field.frontier.is_empty() => Some(field.clone()),
                    _ => previous.old_cache.or_else(|| current.cloned()),
                };
            }
            self.requests.insert(unit.id, new);
            self.pending_requests.insert(unit.id);
            return result;
        }
        let mut request = request.unwrap();
        request.last_update_id = update_id;
        let key = FieldIndex::new(request.destination, grid.path_cost, unit.team).0;
        if let Some(initial_tile) = tile_on {
            let initial = (initial_tile.x as i32, initial_tile.y as i32);
            let mut old = request.old_cache.take();
            let current = self.fields.get_mut(&key);
            let clear_old = current
                .as_ref()
                .is_some_and(|cache| cache.frontier.is_empty())
                && old.is_some();
            if let Some(cache) = current {
                cache.last_update_id = update_id;
                if let Some(old_cache) = old.as_mut() {
                    result = steer_request(
                        &mut request,
                        old_cache,
                        false,
                        grid,
                        self.cluster_width,
                        self.cluster_height,
                        unit,
                        definition,
                        initial,
                        actual_position,
                        goal_position,
                        initial_cost,
                        rectangle_size,
                        &dangerous,
                    );
                } else {
                    result = steer_request(
                        &mut request,
                        cache,
                        true,
                        grid,
                        self.cluster_width,
                        self.cluster_height,
                        unit,
                        definition,
                        initial,
                        actual_position,
                        goal_position,
                        initial_cost,
                        rectangle_size,
                        &dangerous,
                    );
                }
            } else if let Some(cache) = old.as_mut() {
                cache.last_update_id = update_id;
                result = steer_request(
                    &mut request,
                    cache,
                    false,
                    grid,
                    self.cluster_width,
                    self.cluster_height,
                    unit,
                    definition,
                    initial,
                    actual_position,
                    goal_position,
                    initial_cost,
                    rectangle_size,
                    &dangerous,
                );
            }
            if !clear_old {
                request.old_cache = old;
            }
        }
        if !result.move_unit {
            result.unreachable = request.not_found;
        }
        self.requests.insert(unit.id, request);
        result
    }
}

fn flow_cost(
    cache: &mut FieldCache,
    x: i32,
    y: i32,
    requeue: bool,
    width: i32,
    cluster_width: i32,
    cluster_height: i32,
) -> i32 {
    let key = x / CLUSTER_SIZE + y / CLUSTER_SIZE * cluster_width;
    if let Some(field) = cache.fields.get(&key) {
        return field[(x % CLUSTER_SIZE + y % CLUSTER_SIZE * CLUSTER_SIZE) as usize];
    }
    if requeue {
        cache.add_flow_cluster(
            width,
            cluster_width,
            cluster_height,
            x / CLUSTER_SIZE,
            y / CLUSTER_SIZE,
            true,
        );
    }
    0
}
fn steer_request(
    request: &mut PathRequest,
    cache: &mut FieldCache,
    requeue: bool,
    grid: &ControlPathGrid<'_>,
    cluster_width: i32,
    cluster_height: i32,
    unit: &Unit,
    definition: &UnitType,
    initial: (i32, i32),
    actual_position: i32,
    goal_position: i32,
    initial_cost: i32,
    rectangle_size: f32,
    dangerous: &impl Fn(i32, i32) -> bool,
) -> PathfindResult {
    let mut result = PathfindResult::default();
    let mut tile = initial;
    let mut recalculate = false;
    let initial_packed = ((initial.0 as i16 as i32) << 16) | initial.1 as i16 as u16 as i32;
    if initial.0 + initial.1 * grid.width == actual_position {
        request.last_target_tile = Some(tile);
    } else if initial_packed != request.last_tile || request.last_target_tile.is_none() {
        let mut near_solid = false;
        let mut moved = false;
        for _ in 0..30 {
            let value = flow_cost(
                cache,
                tile.0,
                tile.1,
                requeue,
                grid.width,
                cluster_width,
                cluster_height,
            );
            let mut current = None;
            let mut minimum = 0;
            for (dx, dy) in D4 {
                let next = (tile.0 + dx, tile.1 + dy);
                if next.0 < 0 || next.1 < 0 || next.0 >= grid.width || next.1 >= grid.height {
                    continue;
                }
                let packed = next.0 + next.1 * grid.width;
                let other = flow_cost(
                    cache,
                    next.0,
                    next.1,
                    requeue,
                    grid.width,
                    cluster_width,
                    cluster_height,
                );
                let relative = other.wrapping_sub(value);
                if relative > 2 || other <= 0 {
                    near_solid = true;
                }
                if (value == 0 || other < value)
                    && other != IMPASSABLE
                    && ((other != 0 && (current.is_none() || other < minimum))
                        || packed == actual_position
                        || packed == goal_position)
                    && grid.passable(packed)
                {
                    current = Some(next);
                    minimum = other;
                    if packed == goal_position || packed == actual_position {
                        break;
                    }
                }
            }
            let Some(next) = current else {
                break;
            };
            if definition.can_drown && dangerous(next.0, next.1) && !dangerous(tile.0, tile.1) {
                break;
            }
            if near_solid
                && !(dangerous(tile.0, tile.1) && grid.path_cost == ControlPathCost::Ground)
                && grid.raycast_rect(
                    initial_cost,
                    Vec2::new(unit.x, unit.y),
                    Vec2::new(next.0 as f32 * 8.0, next.1 as f32 * 8.0),
                    initial,
                    next,
                    rectangle_size,
                )
            {
                if tile == initial {
                    recalculate = true;
                    moved = true;
                }
                result.next = Some(next);
                break;
            }
            tile = next;
            moved = true;
            let packed = tile.0 + tile.1 * grid.width;
            if packed == goal_position || packed == actual_position {
                break;
            }
        }
        request.last_target_tile = moved.then_some(tile);
    }
    if let Some(target) = request.last_target_tile {
        result.destination = Vec2::new(target.0 as f32 * 8.0, target.1 as f32 * 8.0);
        result.move_unit = true;
        request.last_tile = if recalculate { -1 } else { initial_packed };
    }
    result
}

impl FieldCache {
    pub fn new(team: TeamId, cost: ControlPathCost, goal_position: i32, update_id: i64) -> Self {
        Self {
            cost,
            team,
            goal_position,
            frontier: VecDeque::new(),
            fields: BTreeMap::new(),
            map_key: FieldIndex::new(goal_position, cost, team),
            last_update_id: update_id,
        }
    }

    pub fn add_flow_cluster(
        &mut self,
        width: i32,
        cluster_width: i32,
        cluster_height: i32,
        cx: i32,
        cy: i32,
        adding_frontier: bool,
    ) {
        if cx < 0 || cy < 0 || cx >= cluster_width || cy >= cluster_height {
            return;
        }
        let key = cx + cy * cluster_width;
        if self.fields.contains_key(&key) {
            return;
        }
        self.fields
            .insert(key, vec![0; (CLUSTER_SIZE * CLUSTER_SIZE) as usize]);
        if adding_frontier {
            for direction in 0..4 {
                let (ox, oy) = (cx + D4[direction].0, cy + D4[direction].1);
                if ox < 0 || oy < 0 || ox >= cluster_width || oy >= cluster_height {
                    continue;
                }
                if let Some(other) = self.fields.get(&(ox + oy * cluster_width)) {
                    let relative = (direction + 2) % 4;
                    let (mx, my) = MOVE_DIRS[relative];
                    let (base_x, base_y) = (
                        OFFSETS[relative].0 * (CLUSTER_SIZE - 1),
                        OFFSETS[relative].1 * (CLUSTER_SIZE - 1),
                    );
                    for index in 0..CLUSTER_SIZE {
                        let (x, y) = (base_x + mx * index, base_y + my * index);
                        if other[(x + y * CLUSTER_SIZE) as usize] > 0 {
                            self.frontier.push_front(
                                x + ox * CLUSTER_SIZE + (y + oy * CLUSTER_SIZE) * width,
                            );
                        }
                    }
                }
            }
        }
    }

    pub fn update_fields(
        &mut self,
        width: i32,
        height: i32,
        tiles: &[PathTile],
        cluster_width: i32,
        budget: Option<Duration>,
    ) {
        let started = Instant::now();
        let mut counter = 0;
        while let Some(tile) = self.frontier.pop_back() {
            let (base_x, base_y) = (tile % width, tile / width);
            let current_index = base_x / CLUSTER_SIZE + base_y / CLUSTER_SIZE * cluster_width;
            let Some(current) = self.fields.get(&current_index) else {
                continue;
            };
            let cost =
                current[(base_x % CLUSTER_SIZE + base_y % CLUSTER_SIZE * CLUSTER_SIZE) as usize];
            if cost != IMPASSABLE {
                for (px, py) in D4 {
                    let (dx, dy) = (base_x + px, base_y + py);
                    let (cx, cy) = (dx / CLUSTER_SIZE, dy / CLUSTER_SIZE);
                    if cx < 0 || cy < 0 || dx >= width || dy >= height {
                        continue;
                    }
                    let Some(weights) = self.fields.get_mut(&(cx + cy * cluster_width)) else {
                        continue;
                    };
                    let position = tile + px + py * width;
                    if position == self.goal_position {
                        continue;
                    }
                    if dx - cx * CLUSTER_SIZE < 0 || dy - cy * CLUSTER_SIZE < 0 {
                        continue;
                    }
                    let index =
                        (dx - cx * CLUSTER_SIZE + (dy - cy * CLUSTER_SIZE) * CLUSTER_SIZE) as usize;
                    let other_cost = self.cost.get_cost(self.team, tiles[position as usize]);
                    let next_cost = cost.wrapping_add(other_cost);
                    if (weights[index] == 0 || weights[index] > next_cost)
                        && other_cost != IMPASSABLE
                    {
                        self.frontier.push_front(position);
                        weights[index] = next_cost;
                    }
                }
            }
            if let Some(budget) = budget {
                let previous = counter;
                counter += 1;
                if previous >= 200 {
                    counter = 0;
                    if started.elapsed() >= budget {
                        return;
                    }
                }
            }
        }
    }
}

impl ControlPathfinder {
    fn node_position(&mut self, grid: &ControlPathGrid<'_>, node: NodeIndex) -> (f32, f32) {
        let (cx, cy) = (
            node.cluster() % self.cluster_width,
            node.cluster() / self.cluster_width,
        );
        let direction = node.direction();
        let portal = self.get_create_cluster(grid, cx, cy).portals[direction][node.portal()];
        let average = (portal.from as i32 + portal.to as i32) as f32 / 2.0;
        (
            MOVE_DIRS[direction].0 as f32 * average
                + (cx * CLUSTER_SIZE + OFFSETS[direction].0 * (CLUSTER_SIZE - 1)) as f32
                + D4[direction].0 as f32 / 2.0,
            MOVE_DIRS[direction].1 as f32 * average
                + (cy * CLUSTER_SIZE + OFFSETS[direction].1 * (CLUSTER_SIZE - 1)) as f32
                + D4[direction].1 as f32 / 2.0,
        )
    }

    pub fn cluster_node_heuristic(
        &mut self,
        grid: &ControlPathGrid<'_>,
        from: NodeIndex,
        to: NodeIndex,
    ) -> f32 {
        let a = self.node_position(grid, from);
        let b = self.node_position(grid, to);
        (a.0 - b.0).abs() + (a.1 - b.1).abs()
    }

    pub fn cluster_astar(
        &mut self,
        grid: &ControlPathGrid<'_>,
        start: NodeIndex,
        end: NodeIndex,
    ) -> Option<Vec<NodeIndex>> {
        if start == end {
            return Some(vec![start]);
        }
        let mut costs = HashMap::from([(start.0, 0.0f32)]);
        let mut came_from = HashMap::from([(start.0, start.0)]);
        let mut frontier = PathfindQueue::default();
        frontier.add(start.0, 0.0);
        while !frontier.empty() {
            let current = NodeIndex(frontier.poll());
            if current == end {
                let mut path = Vec::new();
                let mut node = end;
                while node != start {
                    path.push(node);
                    node = NodeIndex(came_from[&node.0]);
                }
                path.reverse();
                return Some(path);
            }
            let (cx, cy) = (
                current.cluster() % self.cluster_width,
                current.cluster() / self.cluster_width,
            );
            if cx < 0 || cy < 0 || cx >= self.cluster_width || cy >= self.cluster_height {
                continue;
            }
            let direction = current.direction();
            let portal = current.portal();
            let inner = self.get_create_cluster(grid, cx, cy).portal_connections[direction]
                .get(portal)
                .cloned();
            if let Some(connections) = inner {
                self.check_edges(
                    grid,
                    current,
                    end,
                    (cx, cy),
                    &connections,
                    &mut costs,
                    &mut came_from,
                    &mut frontier,
                );
            }
            let (nx, ny) = (cx + D4[direction].0, cy + D4[direction].1);
            if nx >= 0 && ny >= 0 && nx < self.cluster_width && ny < self.cluster_height {
                let outer = self.get_create_cluster(grid, nx, ny).portal_connections
                    [(direction + 2) % 4]
                    .get(portal)
                    .cloned();
                if let Some(connections) = outer {
                    self.check_edges(
                        grid,
                        current,
                        end,
                        (nx, ny),
                        &connections,
                        &mut costs,
                        &mut came_from,
                        &mut frontier,
                    );
                }
            }
        }
        None
    }

    fn check_edges(
        &mut self,
        grid: &ControlPathGrid<'_>,
        current: NodeIndex,
        goal: NodeIndex,
        cluster: (i32, i32),
        connections: &[IntraEdge],
        costs: &mut HashMap<i32, f32>,
        came_from: &mut HashMap<i32, i32>,
        frontier: &mut PathfindQueue,
    ) {
        for connection in connections {
            let next = self.make_node_index(
                cluster.0,
                cluster.1,
                connection.direction as i32,
                connection.portal as i32,
            );
            let cost = costs[&current.0] + connection.cost;
            if cost < costs.get(&next.0).copied().unwrap_or(f32::INFINITY) {
                costs.insert(next.0, cost);
                frontier.add(next.0, cost + self.cluster_node_heuristic(grid, next, goal));
                came_from.insert(next.0, current.0);
            }
        }
    }

    /// Create/extend the shared cluster flowfield for a command destination.
    /// The UnitController owns request expiry, old-cache switching, and steering.
    pub fn initialize_path(
        &mut self,
        grid: &ControlPathGrid<'_>,
        unit: (i32, i32),
        goal: (i32, i32),
        update_id: i64,
    ) -> Option<FieldIndex> {
        let node = self.find_closest_node(grid, unit.0, unit.1);
        let destination = self.find_closest_node(grid, goal.0, goal.1);
        if destination.0 == i32::MAX {
            return None;
        }
        let path = self.cluster_astar(grid, node, destination)?;
        let position = goal.0 + goal.1 * grid.width;
        let key = FieldIndex::new(position, grid.path_cost, grid.team);
        let adding_frontier = self.fields.contains_key(&key.0);
        let cache = self.fields.entry(key.0).or_insert_with(|| {
            let mut cache = FieldCache::new(grid.team, grid.path_cost, position, update_id);
            cache.frontier.push_front(position);
            cache
        });
        cache.add_flow_cluster(
            grid.width,
            self.cluster_width,
            self.cluster_height,
            unit.0 / CLUSTER_SIZE,
            unit.1 / CLUSTER_SIZE,
            adding_frontier,
        );
        for current in std::iter::once(node).chain(path) {
            let cluster = current.cluster();
            let direction = current.direction();
            let (cx, cy) = (cluster % self.cluster_width, cluster / self.cluster_width);
            cache.add_flow_cluster(
                grid.width,
                self.cluster_width,
                self.cluster_height,
                cx,
                cy,
                adding_frontier,
            );
            cache.add_flow_cluster(
                grid.width,
                self.cluster_width,
                self.cluster_height,
                cx + D4[direction].0,
                cy + D4[direction].1,
                adding_frontier,
            );
        }
        Some(key)
    }

    pub fn update_fields(
        &mut self,
        width: i32,
        height: i32,
        tiles: &[PathTile],
        budget: Option<Duration>,
    ) {
        for cache in self.fields.values_mut() {
            cache.update_fields(width, height, tiles, self.cluster_width, budget);
        }
    }
}
