// Source: core/src/mindustry/ai/ControlPathfinder.java

mod debug;
pub use debug::{PathDebugTask, SHOW_DEBUG};

use super::pathfinder::IMPASSABLE;
use super::{PathTile, PathfindQueue};
use crate::{
    TeamId,
    arc::{
        math::{
            Vec2,
            geom::{Intersector, Point2},
        },
        structs::{IntFloatMap, IntMap, IntSet, JavaHash, LongMap, ObjectMap, ObjectSet},
        util::Time,
    },
    core::World,
    entities::{
        application_tasks::ApplicationTask, comp::unit_comp::Unit,
        simulation_timers::SimulationTask, unit_ref::UnitRef, unit_world::UnitWorld,
    },
    game::{GameState, Rules, Team},
    type_::UnitType,
};
use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};
use std::{cell::RefCell, rc::Rc};

pub const CLUSTER_SIZE: i32 = 12;
pub const WALL_IMPASSABLE_CAP: i32 = 1_000_000;
pub const SOLID_CAP: i32 = 7000;
const UPDATE_INTERVAL: Duration = Duration::from_millis(1000 / 30);
const MAX_UPDATE: Duration = Duration::from_millis(12);
const INVALIDATE_CHECK_INTERVAL: i64 = 1000;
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
        // StructProcess casts Float.floatToIntBits to long before shifting.
        let cost = crate::arc::math::geom::vec2::java_float_bits(self.cost) as i32 as i64;
        self.direction as i64 | ((self.portal as i64) << 8) | (cost << 16)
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

#[derive(Debug)]
enum PathTask {
    Register(RequestRef),
    Recalculate(RequestRef),
    RemoveRequest(RequestRef),
    UpdateCluster(i32),
    UpdateInner(i32),
    AddFlowCluster(Rc<RefCell<FieldCache>>, i32, i32),
    RemoveField(i64),
}

/// Replacing the destination creates a different PathRequest for the same
/// unit. Worker tasks and invalidation sets refer to that exact request.
#[derive(Clone, Debug)]
struct RequestRef {
    identity: i32,
    data: Rc<RefCell<PathRequest>>,
}
impl RequestRef {
    fn new(request: PathRequest) -> Self {
        use std::sync::atomic::{AtomicI32, Ordering};
        static NEXT_REQUEST: AtomicI32 = AtomicI32::new(1);
        Self {
            identity: NEXT_REQUEST.fetch_add(1, Ordering::Relaxed),
            data: Rc::new(RefCell::new(request)),
        }
    }
}
impl PartialEq for RequestRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.data, &other.data)
    }
}
impl JavaHash for RequestRef {
    fn java_hash_code(&self) -> i32 {
        self.identity
    }
}

type FieldList = Rc<RefCell<Vec<Rc<RefCell<FieldCache>>>>>;

// fieldList is an unordered Seq on the application thread, separate from the
// map that path requests query while a field is being recalculated.
fn remove_field(list: &FieldList, field: &Rc<RefCell<FieldCache>>) {
    let mut list = list.borrow_mut();
    if let Some(index) = list.iter().position(|entry| Rc::ptr_eq(entry, field)) {
        list.swap_remove(index);
    }
}

#[derive(Clone)]
pub enum PathfinderExpire {
    Request(UnitRef),
    Field(Rc<RefCell<FieldCache>>),
}
impl PathfinderExpire {
    pub(crate) fn run(self, paths: &mut ControlPathfinder) {
        match self {
            Self::Request(unit) => {
                paths.requests.remove(&unit);
            }
            Self::Field(field) => remove_field(&paths.field_list, &field),
        }
    }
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
    pub clusters_to_update: IntSet,
    pub clusters_to_inner_update: IntSet,
    pub fields: LongMap<Rc<RefCell<FieldCache>>>,
    field_list: FieldList,
    requests: ObjectMap<UnitRef, RequestRef>,
    thread_requests: Vec<RequestRef>,
    pub(crate) debug_steering: bool,
    tasks: Vec<PathTask>,
    invalid_requests: ObjectSet<RequestRef>,
    requests_to_recalculate: ObjectSet<RequestRef>,
    next_update: Instant,
    last_invalid_check: i64,
    used_edges: IntSet,
    inner_costs: IntFloatMap,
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
            clusters_to_update: IntSet::new(),
            clusters_to_inner_update: IntSet::new(),
            fields: LongMap::new(),
            field_list: FieldList::default(),
            requests: ObjectMap::new(),
            thread_requests: Vec::new(),
            debug_steering: false,
            tasks: Vec::new(),
            invalid_requests: ObjectSet::new(),
            requests_to_recalculate: ObjectSet::new(),
            next_update: Instant::now(),
            last_invalid_check: Time::millis() + INVALIDATE_CHECK_INTERVAL,
            used_edges: IntSet::new(),
            inner_costs: IntFloatMap::new(),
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
            self.tasks.push(PathTask::UpdateInner(cluster));
        }
    }

    pub fn queue_cluster_update(&mut self, x: i32, y: i32) {
        if x >= 0 && y >= 0 && x < self.cluster_width && y < self.cluster_height {
            self.tasks.push(PathTask::UpdateCluster(x + y * self.cluster_width));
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
        self.used_edges.clear();
        cluster.portal_connections =
            std::array::from_fn(|direction| vec![Vec::new(); cluster.portals[direction].len()]);
        for direction in 0..4 {
            for index in 0..cluster.portals[direction].len() {
                self.used_edges.add(Point2::pack(direction as i32, index as i32));
                let (x, y) = Self::portal_position(
                    cx,
                    cy,
                    direction,
                    cluster.portals[direction][index].average(),
                );
                for other_direction in 0..4 {
                    for other_index in 0..cluster.portals[other_direction].len() {
                        if self.used_edges.contains_key(&Point2::pack(
                            other_direction as i32, other_index as i32,
                        )) {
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
        self.inner_costs.put(start, 0.0);
        self.inner_frontier.add(start, 0.0);
        let (gx1, gy1) = (goal_a.0.min(goal_b.0), goal_a.1.min(goal_b.1));
        let (gx2, gy2) = (goal_a.0.max(goal_b.0), goal_a.1.max(goal_b.1));
        while !self.inner_frontier.empty() {
            let current = self.inner_frontier.poll();
            let (x, y) = (current % grid.width, current / grid.width);
            if (x >= gx1 && y >= gy1 && x <= gx2 && y <= gy2) || current == goal {
                return self.inner_costs.get(current);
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
                let cost = self.inner_costs.get(current) + add;
                if cost < self.inner_costs.get_or(next, f32::INFINITY) {
                    self.inner_costs.put(next, cost);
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
    pub fields: IntMap<Vec<i32>>,
    pub map_key: FieldIndex,
    pub last_update_id: i64,
}

#[derive(Clone, Debug)]
pub struct PathRequest {
    pub unit: UnitRef,
    pub destination: i32,
    pub team: TeamId,
    pub cost: ControlPathCost,
    pub last_update_id: i64,
    pub last_recompute_time: i64,
    pub not_found: bool,
    pub invalidated: bool,
    pub old_cache: Option<Rc<RefCell<FieldCache>>>,
    pub last_raycast_result: bool,
    pub last_raycast_tile: i32,
    pub last_world_update: i32,
    pub last_tile: i32,
    pub last_target_tile: Option<(i32, i32)>,
}
impl PathRequest {
    fn new(
        unit: UnitRef,
        destination: i32,
        team: TeamId,
        cost: ControlPathCost,
        update_id: i64,
        now_ms: i64,
    ) -> Self {
        Self {
            unit,
            destination,
            team,
            cost,
            last_update_id: update_id,
            last_recompute_time: now_ms,
            not_found: false,
            invalidated: false,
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
    debug_placement: Option<(i32, i32)>,
    debug_target: bool,
}

impl ControlPathfinder {
    pub fn is_near_obstacle(grid: &ControlPathGrid<'_>, unit: &Unit, other: &Unit) -> bool {
        grid.raycast(
            (unit.tile_x(), unit.tile_y()),
            (other.tile_x(), other.tile_y()),
        )
    }
    /// Trigger.update runs before Logic advances updateId and before units move.
    pub(crate) fn expire_requests(
        &mut self,
        world: &World,
        update_id: i64,
        mut added: impl FnMut(&UnitRef) -> bool,
    ) {
        for handle in self.requests.values().flatten() {
            let mut request = handle.data.borrow_mut();
            if request.last_update_id <= update_id - 10 || !added(&request.unit) {
                request.invalidated = true;
                self.tasks.push(PathTask::RemoveRequest(handle.clone()));
                world.timers.run(
                    0.0,
                    SimulationTask::PathfinderExpire(PathfinderExpire::Request(request.unit.clone())),
                );
            }
        }
        for field in self.field_list.borrow().iter() {
            if field.borrow().last_update_id <= update_id - 30 {
                self.tasks.push(PathTask::RemoveField(field.borrow().map_key.0));
                world.timers.run(
                    0.0,
                    SimulationTask::PathfinderExpire(PathfinderExpire::Field(field.clone())),
                );
            }
        }
    }

    /// The worker waits one interval after each batch, independently of tick speed.
    pub(crate) fn run_if_due(
        &mut self,
        world: &World,
        units: &UnitWorld,
        state: &GameState,
        tiles: &[PathTile],
    ) {
        if units.network_client || !state.is_playing() || Instant::now() < self.next_update {
            return;
        }
        self.update_world(world, units, state, tiles, Some(MAX_UPDATE));
        self.next_update = Instant::now() + UPDATE_INTERVAL;
    }

    /// Process queued requests, the clusters touched by TileChangeEvent, and flow fields.
    pub fn update_world(
        &mut self,
        world: &World,
        units: &UnitWorld,
        state: &GameState,
        tiles: &[PathTile],
        budget: Option<Duration>,
    ) {
        // TaskQueue.run takes the current batch in insertion order. New tasks
        // posted while invalidating fields wait for the next worker update.
        for task in std::mem::take(&mut self.tasks) {
            let handle = match task {
                PathTask::Register(handle) => {
                    self.thread_requests.push(handle.clone());
                    handle
                }
                PathTask::Recalculate(handle) => handle,
                PathTask::RemoveRequest(handle) => {
                    if let Some(index) = self.thread_requests.iter().position(|r| *r == handle) {
                        self.thread_requests.swap_remove(index);
                    }
                    continue;
                }
                PathTask::UpdateCluster(cluster) => {
                    self.clusters_to_update.add(cluster);
                    continue;
                }
                PathTask::UpdateInner(cluster) => {
                    self.clusters_to_inner_update.add(cluster);
                    continue;
                }
                PathTask::RemoveField(key) => {
                    self.fields.remove(&key);
                    continue;
                }
                PathTask::AddFlowCluster(cache, cx, cy) => {
                    cache.borrow_mut().add_flow_cluster(
                        world,
                        self.width,
                        self.cluster_width,
                        self.cluster_height,
                        cx,
                        cy,
                        true,
                    );
                    continue;
                }
            };
            let mut request = handle.data.borrow_mut();
            if request.invalidated {
                continue;
            }
            let unit = units.resolve_ref(world, &request.unit, None);
            let grid =
                ControlPathGrid::for_team(world, &state.rules, tiles, request.team, request.cost);
            let goal = (
                request.destination % self.width,
                request.destination / self.width,
            );
            if self
                .initialize_path(world, &grid, (unit.tile_x(), unit.tile_y()), goal, state.update_id)
                .is_none()
            {
                request.not_found = true;
                request.old_cache = None;
            }
        }
        let complete: Vec<_> = self.clusters_to_update.keys().copied().collect();
        for cluster in complete {
            self.update_changed_cluster(world, state, tiles, cluster, true);
            self.clusters_to_inner_update.remove(&cluster);
        }
        let inner: Vec<_> = self.clusters_to_inner_update.keys().copied().collect();
        for cluster in inner {
            self.update_changed_cluster(world, state, tiles, cluster, false);
        }
        self.clusters_to_inner_update.clear();
        self.clusters_to_update.clear();
        if Time::time_since_millis(self.last_invalid_check) > INVALIDATE_CHECK_INTERVAL {
            self.last_invalid_check = Time::millis();
            let mut invalid = self.invalid_requests.iterator();
            while let Some(handle) = invalid.next() {
                let request = handle.data.borrow();
                if request.invalidated {
                    invalid.remove();
                    continue;
                }
                let destination = request.destination;
                let key = FieldIndex::new(destination, request.cost, request.team).0;
                drop(request);
                if self
                    .fields
                    .get(&key)
                    .is_some_and(|field| !field.borrow().frontier.is_empty())
                {
                    continue;
                }
                if let Some(field) = self.fields.remove(&key) {
                    let list = self.field_list.clone();
                    let retired = field.clone();
                    world.app_tasks.post(ApplicationTask::Runnable(Rc::new(move || {
                        remove_field(&list, &retired);
                    })));
                    for other in &self.thread_requests {
                        let mut data = other.data.borrow_mut();
                        if data.destination == destination {
                            data.old_cache = Some(field.clone());
                            self.requests_to_recalculate.add(other.clone());
                        }
                    }
                }
                self.requests_to_recalculate.add(handle);
                invalid.remove();
            }
            self.tasks.extend(
                self.requests_to_recalculate.iter().cloned().map(PathTask::Recalculate),
            );
            self.requests_to_recalculate.clear();
        }
        self.update_fields(world.width(), world.height(), tiles, budget);
    }

    fn update_changed_cluster(
        &mut self,
        world: &World,
        state: &GameState,
        tiles: &[PathTile],
        cluster: i32,
        full: bool,
    ) {
        // The Java cluster array visits teams, then cost IDs, in ascending order.
        let keys: Vec<_> = self
            .clusters
            .keys()
            .copied()
            .filter(|(_, _, index)| *index == cluster)
            .collect();
        let (cx, cy) = (cluster % self.cluster_width, cluster / self.cluster_width);
        for (team, cost, _) in keys {
            let grid = ControlPathGrid::for_team(world, &state.rules, tiles, team, cost);
            if full {
                self.update_cluster(&grid, cx, cy);
            } else {
                self.update_inner_edges(&grid, cx, cy);
            }
            for handle in &self.thread_requests {
                let request = handle.data.borrow();
                let key = FieldIndex::new(request.destination, cost, team).0;
                if request.not_found
                    || self
                        .fields
                        .get(&key)
                        .is_some_and(|field| field.borrow().fields.contains_key(&cluster))
                {
                    self.invalid_requests.add(handle.clone());
                }
            }
        }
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
        if !world.is_in_map_area(actual.0, actual.1, rules) {
            result.unreachable = true;
            return result;
        }
        let handle = self.requests.get(&unit.reference).cloned();
        let mut request = handle.as_ref().map(|handle| handle.data.borrow_mut());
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
            return result;
        }
        let reuse = request.as_ref().is_some_and(|request| {
            request.destination == goal_position
                || (Time::time_since_millis(request.last_recompute_time) < 1000
                    && Vec2::new(goal.0 as f32, goal.1 as f32).dst(Vec2::new(
                        (request.destination % grid.width) as f32,
                        (request.destination / grid.width) as f32,
                    )) <= 4.0)
        });
        if !reuse {
            let mut new = PathRequest::new(
                unit.unit_ref(),
                goal_position,
                unit.team,
                grid.path_cost,
                update_id,
                Time::millis(),
            );
            if let Some(mut previous) = request {
                previous.last_update_id = -1000;
                previous.invalidated = true;
                self.tasks.push(PathTask::RemoveRequest(handle.as_ref().unwrap().clone()));
                let current = self
                    .fields
                    .get(&FieldIndex::new(previous.destination, grid.path_cost, unit.team).0);
                new.old_cache = match current {
                    Some(field) if field.borrow().frontier.is_empty() => Some(field.clone()),
                    _ => previous.old_cache.clone().or_else(|| current.cloned()),
                };
            }
            let request = RequestRef::new(new);
            self.requests.put(unit.unit_ref(), request.clone());
            self.tasks.push(PathTask::Register(request));
            return result;
        }
        let mut request = request.unwrap();
        request.last_update_id = update_id;
        let key = FieldIndex::new(request.destination, grid.path_cost, unit.team).0;
        if let Some(initial_tile) = tile_on {
            let initial = (initial_tile.x as i32, initial_tile.y as i32);
            let old = request.old_cache.take();
            let current = self.fields.get(&key).cloned().or_else(|| old.clone());
            if let Some(current) = current {
                let clear_old = old.as_ref().is_some_and(|old| !Rc::ptr_eq(&current, old))
                    && current.borrow().frontier.is_empty();
                current.borrow_mut().last_update_id = update_id;
                let target = old.as_ref().unwrap_or(&current);
                result = steer_request(
                    &mut request,
                    grid,
                    |x, y| {
                        let (cx, cy) = (x / CLUSTER_SIZE, y / CLUSTER_SIZE);
                        let key = cx + cy * self.cluster_width;
                        if let Some(field) = target.borrow().fields.get(&key) {
                            let index = x % CLUSTER_SIZE + y % CLUSTER_SIZE * CLUSTER_SIZE;
                            return field[index as usize];
                        }
                        if old.is_none() {
                            self.tasks
                                .push(PathTask::AddFlowCluster(target.clone(), cx, cy));
                        }
                        0
                    },
                    unit,
                    definition,
                    initial,
                    actual_position,
                    goal_position,
                    initial_cost,
                    rectangle_size,
                    &dangerous,
                );
                if !clear_old {
                    request.old_cache = old;
                }
            }
        }
        if !result.move_unit {
            result.unreachable = request.not_found;
        }
        result
    }
}

fn steer_request(
    request: &mut PathRequest,
    grid: &ControlPathGrid<'_>,
    mut flow_cost: impl FnMut(i32, i32) -> i32,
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
            let value = flow_cost(tile.0, tile.1);
            let mut current = None;
            let mut minimum = 0;
            for (dx, dy) in D4 {
                let next = (tile.0 + dx, tile.1 + dy);
                if next.0 < 0 || next.1 < 0 || next.0 >= grid.width || next.1 >= grid.height {
                    continue;
                }
                let packed = next.0 + next.1 * grid.width;
                let other = flow_cost(next.0, next.1);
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
        result.debug_placement = Some(tile);
    }
    if let Some(target) = request.last_target_tile {
        result.destination = Vec2::new(target.0 as f32 * 8.0, target.1 as f32 * 8.0);
        result.move_unit = true;
        result.debug_target = true;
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
            fields: IntMap::new(),
            map_key: FieldIndex::new(goal_position, cost, team),
            last_update_id: update_id,
        }
    }

    pub fn add_flow_cluster(
        &mut self,
        world: &World,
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
                            let wx = x + ox * CLUSTER_SIZE;
                            let wy = y + oy * CLUSTER_SIZE;
                            self.frontier.push_front(wx + wy * width);
                            if ControlPathfinder::show_debug() {
                                PathDebugTask::Boundary(wx, wy).post(world);
                            }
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
        let mut costs = IntFloatMap::new();
        let mut came_from = IntMap::new();
        costs.put(start.0, 0.0);
        came_from.insert(start.0, start.0);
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
        costs: &mut IntFloatMap,
        came_from: &mut IntMap<i32>,
        frontier: &mut PathfindQueue,
    ) {
        for connection in connections {
            let next = self.make_node_index(
                cluster.0,
                cluster.1,
                connection.direction as i32,
                connection.portal as i32,
            );
            let cost = costs.get(current.0) + connection.cost;
            if cost < costs.get_or(next.0, f32::INFINITY) {
                costs.put(next.0, cost);
                frontier.add(next.0, cost + self.cluster_node_heuristic(grid, next, goal));
                came_from.insert(next.0, current.0);
            }
        }
    }

    /// Create/extend the shared cluster flowfield for a command destination.
    /// The UnitController owns request expiry, old-cache switching, and steering.
    pub fn initialize_path(
        &mut self,
        world: &World,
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
        if !adding_frontier {
            let cache = FieldCache::new(grid.team, grid.path_cost, position, update_id);
            let cache = Rc::new(RefCell::new(cache));
            self.fields.insert(key.0, cache.clone());
            let published = cache.clone();
            let list = self.field_list.clone();
            world.app_tasks.post(ApplicationTask::Runnable(Rc::new(move || {
                list.borrow_mut().push(published.clone());
            })));
            cache.borrow_mut().frontier.push_front(position);
        }
        let mut cache = self.fields[&key.0].borrow_mut();
        cache.add_flow_cluster(
            world,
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
                world,
                grid.width,
                self.cluster_width,
                self.cluster_height,
                cx,
                cy,
                adding_frontier,
            );
            cache.add_flow_cluster(
                world,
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
        self.fields.each_value(|cache| {
            cache
                .borrow_mut()
                .update_fields(width, height, tiles, self.cluster_width, budget);
        });
    }
}
