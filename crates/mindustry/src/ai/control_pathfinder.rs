// Source: core/src/mindustry/ai/ControlPathfinder.java

use super::pathfinder::IMPASSABLE;
use super::{PathTile, PathfindQueue};
use crate::TeamId;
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
    pub cluster_width: i32,
    pub cluster_height: i32,
    pub clusters: BTreeMap<(TeamId, ControlPathCost, i32), Cluster>,
    pub clusters_to_update: BTreeSet<i32>,
    pub clusters_to_inner_update: BTreeSet<i32>,
    pub fields: BTreeMap<i64, FieldCache>,
    inner_costs: HashMap<i32, f32>,
    inner_frontier: PathfindQueue,
}

impl ControlPathfinder {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            cluster_width: (width as f32 / CLUSTER_SIZE as f32).ceil() as i32,
            cluster_height: (height as f32 / CLUSTER_SIZE as f32).ceil() as i32,
            clusters: BTreeMap::new(),
            clusters_to_update: BTreeSet::new(),
            clusters_to_inner_update: BTreeSet::new(),
            fields: BTreeMap::new(),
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
