// Source: core/src/mindustry/ai/Pathfinder.java

use crate::{
    TeamId,
    arc::{
        math::{Rand, Vec2},
        util::Time,
    },
    core::World,
    entities::application_tasks::ApplicationTask,
    game::GameState,
    world::meta::BlockFlag,
};
use std::cell::{RefCell, RefMut};
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

pub const IMPASSABLE: i32 = -1;
pub const FIELD_CORE: u8 = 0;
pub const MAX_FIELDS: usize = 10;
pub const MAX_COSTS: usize = 8;
pub const UPDATE_INTERVAL_MS: u64 = 1000 / 60;
pub const MAX_UPDATE: Duration = Duration::from_millis(8);
pub const NEVER_REFRESH: i32 = i32::MAX;
const D4: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
const D8: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];
const D8_EDGE: [(i32, i32); 4] = [(1, 1), (-1, 1), (-1, -1), (1, -1)];

/// The 28-bit generated PathTileStruct layout, low fields first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PathTile(pub i32);

impl PathTile {
    pub const NEAR_SOLID_MASK: i32 = 1 << 21;

    pub fn health(self) -> i32 {
        self.0 & 255
    }
    pub fn team(self) -> TeamId {
        ((self.0 as u32 >> 8) & 255) as TeamId
    }
    pub fn solid(self) -> bool {
        self.flag(16)
    }
    pub fn liquid(self) -> bool {
        self.flag(17)
    }
    pub fn leg_solid(self) -> bool {
        self.flag(18)
    }
    pub fn near_liquid(self) -> bool {
        self.flag(19)
    }
    pub fn near_ground(self) -> bool {
        self.flag(20)
    }
    pub fn near_solid(self) -> bool {
        self.flag(21)
    }
    pub fn near_leg_solid(self) -> bool {
        self.flag(22)
    }
    pub fn deep(self) -> bool {
        self.flag(23)
    }
    pub fn damages(self) -> bool {
        self.flag(24)
    }
    pub fn all_deep(self) -> bool {
        self.flag(25)
    }
    pub fn near_deep(self) -> bool {
        self.flag(26)
    }
    pub fn team_passable(self) -> bool {
        self.flag(27)
    }
    fn flag(self, bit: u32) -> bool {
        self.0 & (1 << bit) != 0
    }
    pub fn set_near_solid(&mut self, solid: bool) {
        if solid {
            self.0 |= Self::NEAR_SOLID_MASK;
        } else {
            self.0 &= !Self::NEAR_SOLID_MASK;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum PathCost {
    Ground = 0,
    Legs = 1,
    Naval = 2,
    Neoplasm = 3,
    None = 4,
    Hover = 5,
}

impl PathCost {
    pub fn get_cost(self, team: TeamId, tile: PathTile) -> i32 {
        match self {
            Self::Ground => {
                if tile.all_deep()
                    || (((tile.team() == team && !tile.team_passable()) || tile.team() == 0)
                        && tile.solid())
                {
                    IMPASSABLE
                } else {
                    1 + tile.health() * 5
                        + if tile.near_solid() { 2 } else { 0 }
                        + if tile.near_liquid() { 6 } else { 0 }
                        + if tile.deep() { 6000 } else { 0 }
                        + if tile.damages() { 30 } else { 0 }
                }
            }
            Self::Legs => {
                if tile.leg_solid() {
                    IMPASSABLE
                } else {
                    1 + if tile.deep() { 6000 } else { 0 } + if tile.solid() { 5 } else { 0 }
                }
            }
            Self::Naval => {
                (if !tile.liquid() || (tile.solid() && (tile.team() == team || tile.team() == 0)) {
                    7000
                } else {
                    1 + tile.health() * 5
                }) + if tile.near_ground() || tile.near_solid() {
                    14
                } else {
                    0
                } + if tile.deep() { 0 } else { 1 }
                    + if tile.damages() { 35 } else { 0 }
            }
            Self::Neoplasm => {
                if tile.deep() || (tile.team() == 0 && tile.solid()) {
                    IMPASSABLE
                } else {
                    1 + tile.health() * 3
                        + if tile.near_solid() { 2 } else { 0 }
                        + if tile.near_liquid() { 2 } else { 0 }
                }
            }
            Self::None => 1,
            Self::Hover => {
                if ((tile.team() == team && !tile.team_passable()) || tile.team() == 0)
                    && tile.solid()
                {
                    IMPASSABLE
                } else {
                    1 + tile.health() * 5 + if tile.near_solid() { 2 } else { 0 }
                }
            }
        }
    }
}

/// Borrowed world properties needed to pack a tile for the worker-thread grid.
/// The world adapter resolves these from Tile, Block, Floor and Building.
#[derive(Clone, Copy, Debug)]
pub struct PathTileProperties {
    pub solid: bool,
    pub block_solid: bool,
    pub floor_liquid: bool,
    pub leg_solid: bool,
    pub deep: bool,
    pub damages: bool,
    pub team_passable: bool,
    pub core: bool,
    pub building_health: Option<f32>,
    pub team: TeamId,
}

pub trait PathWorld {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn core_capture(&self) -> bool;
    fn tile_properties(&self, x: i32, y: i32) -> Option<PathTileProperties>;
}

/// The target properties consumed by EnemyCoreField, read from the building
/// index rather than a second collection of game entities.
#[derive(Clone, Copy, Debug)]
pub struct EnemyTarget {
    pub position: i32,
    pub items_any: bool,
    pub no_input: bool,
    pub targetable: bool,
}

#[derive(Clone, Debug)]
pub struct EnemyCoreField {
    rand: Rand,
    pub identity_hash: i32,
}

impl EnemyCoreField {
    pub fn new() -> Self {
        static NEXT_FIELD: AtomicI32 = AtomicI32::new(1);
        Self {
            rand: Rand::new(0),
            identity_hash: NEXT_FIELD.fetch_add(1, Ordering::Relaxed),
        }
    }

    pub fn positions(
        &mut self,
        team: TeamId,
        state: &GameState,
        spawns: &[i32],
        mut enemy_flagged: impl FnMut(TeamId, BlockFlag) -> Vec<EnemyTarget>,
    ) -> Vec<i32> {
        use BlockFlag::*;
        const RANDOM_TARGETS: [BlockFlag; 8] = [
            Storage, Generator, LaunchPad, Factory, Repair, Battery, Reactor, Drill,
        ];
        let mut out = Vec::new();
        if state.rules.random_wave_ai && team == state.rules.wave_team {
            let seed = if state.rules.waves {
                state.wave
            } else {
                ((state.tick / 5400.0) as i32).wrapping_add(self.identity_hash)
            };
            self.rand.set_seed(seed as i64);
            let mut maximum = 1;
            for _ in 0..5 {
                if maximum == 0 {
                    break;
                }
                let targets = enemy_flagged(
                    team,
                    RANDOM_TARGETS
                        [self.rand.random_int_max(RANDOM_TARGETS.len() as i32 - 1) as usize],
                );
                let mut any = false;
                for target in targets {
                    if (target.items_any || !target.no_input) && target.targetable {
                        out.push(target.position);
                        any = true;
                    }
                }
                if any {
                    maximum -= 1;
                }
            }
        }
        out.extend(
            enemy_flagged(team, Core)
                .into_iter()
                .map(|target| target.position),
        );
        if state.rules.waves && team == state.rules.default_team {
            out.extend_from_slice(spawns);
        }
        out
    }
}

/// PositionTarget retains a live position source, not a copy of its coordinates.
pub struct PositionTarget<F> {
    pub position: F,
}

impl<F: Fn(&World) -> Vec2> PositionTarget<F> {
    pub fn new(position: F) -> Self {
        Self { position }
    }

    pub fn positions(&self, world: &World) -> Vec<i32> {
        let point = (self.position)(world);
        vec![world.pack_array(World::to_tile(point.x), World::to_tile(point.y))]
    }
}

#[derive(Clone, Debug)]
pub struct Flowfield {
    pub refresh_rate: i32,
    pub team: TeamId,
    pub cost: PathCost,
    pub has_complete: bool,
    pub dirty: bool,
    pub weights: Vec<i32>,
    pub searches: Vec<i16>,
    pub complete_weights: Vec<i32>,
    pub resolution: i32,
    pub width: i32,
    pub height: i32,
    pub frontier: VecDeque<i32>,
    pub targets: Vec<i32>,
    pub search: i32,
    pub last_update_time: i64,
    pub initialized: bool,
}

impl Flowfield {
    pub fn new(
        world_width: i32,
        world_height: i32,
        resolution: i32,
        team: TeamId,
        cost: PathCost,
    ) -> Self {
        Self {
            refresh_rate: 0,
            team,
            cost,
            has_complete: false,
            dirty: false,
            weights: Vec::new(),
            searches: Vec::new(),
            complete_weights: Vec::new(),
            resolution,
            width: (world_width as f32 / resolution as f32).ceil() as i32,
            height: (world_height as f32 / resolution as f32).ceil() as i32,
            frontier: VecDeque::new(),
            targets: Vec::new(),
            search: 1,
            last_update_time: 0,
            initialized: false,
        }
    }

    pub fn setup(&mut self) {
        let length = (self.width * self.height) as usize;
        self.weights = vec![0; length];
        self.searches = vec![0; length];
        self.complete_weights = vec![0; length];
        self.frontier.reserve(length / 4);
        self.initialized = true;
    }

    pub fn register(&mut self) {
        self.last_update_time = Time::millis();
        self.setup();
        self.weights.fill(IMPASSABLE);
        for &position in &self.targets {
            self.weights[position as usize] = 0;
            self.frontier.push_front(position);
        }
    }

    pub fn has_targets(&self) -> bool {
        !self.targets.is_empty()
    }
    pub fn has_complete_weights(&self) -> bool {
        self.has_complete
    }
    pub fn needs_refresh(&self) -> bool {
        self.refresh_rate == 0
    }
    pub fn get_cost(&self, tiles: &[PathTile], position: i32) -> i32 {
        self.cost.get_cost(self.team, tiles[position as usize])
    }

    pub fn passable(&self, tiles: &[PathTile], position: i32) -> bool {
        let cost = self.get_cost(tiles, position);
        cost != IMPASSABLE && !(self.cost == PathCost::Naval && cost >= 6000)
    }

    pub fn replace_targets(&mut self, targets: impl IntoIterator<Item = i32>) {
        self.targets.clear();
        self.targets.extend(targets);
    }

    /// Start a new search without discarding the existing frontier.
    pub fn update_targets(&mut self) {
        self.search += 1;
        if self.search >= i16::MAX as i32 {
            self.searches.fill(0);
            self.search = 1;
        }
        for &position in &self.targets {
            if position >= self.weights.len() as i32 {
                continue;
            }
            self.weights[position as usize] = 0;
            self.searches[position as usize] = self.search as i16;
            self.frontier.push_front(position);
        }
    }

    /// Expand the reverse weighted flood fill. None is the preload (unlimited) budget.
    pub fn update_frontier(&mut self, tiles: &[PathTile], budget: Option<Duration>) {
        let had_any = !self.frontier.is_empty();
        let start = Instant::now();
        let mut counter = 0;
        while let Some(tile) = self.frontier.pop_back() {
            let cost = self.weights[tile as usize];
            if self.frontier.len() >= (self.width * self.height) as usize {
                self.frontier.clear();
                return;
            }
            if cost != IMPASSABLE {
                for (dx, dy) in D4 {
                    let x = tile % self.width + dx;
                    let y = tile / self.width + dy;
                    if x < 0 || y < 0 || x >= self.width || y >= self.height {
                        continue;
                    }
                    let position = x + y * self.width;
                    let index = position as usize;
                    let other_cost = self.get_cost(tiles, position);
                    let next_cost = cost.wrapping_add(other_cost);
                    if (self.weights[index] > next_cost
                        || (self.searches[index] as i32) < self.search)
                        && other_cost != IMPASSABLE
                    {
                        self.frontier.push_front(position);
                        self.weights[index] = next_cost;
                        self.searches[index] = self.search as i16;
                    }
                }
            }
            if let Some(budget) = budget {
                let previous = counter;
                counter += 1;
                if previous >= 200 {
                    counter = 0;
                    if start.elapsed() >= budget {
                        return;
                    }
                }
            }
        }
        if had_any {
            self.complete_weights.copy_from_slice(&self.weights);
            self.has_complete = true;
        }
    }

    pub fn get_target_tile(
        &self,
        tiles: &[PathTile],
        world_size: (i32, i32),
        from: (i32, i32),
        diagonals: bool,
        avoidance: Option<(&[i32], i32)>,
        dangerous: impl Fn(i32, i32) -> bool,
    ) -> (i32, i32) {
        if !self.initialized || self.targets.is_empty() {
            return from;
        }
        let values = if self.has_complete {
            &self.complete_weights
        } else {
            &self.weights
        };
        let res = self.resolution;
        let (x, y) = from;
        let value = values[(x / res + y / res * self.width) as usize];
        let points: &[(i32, i32)] = if diagonals { &D8 } else { &D4 };
        let mut current = None;
        let mut lowest = 0;
        for &(px, py) in points {
            let dx = x + px * res;
            let dy = y + py * res;
            if dx < 0 || dy < 0 || dx >= world_size.0 || dy >= world_size.1 {
                continue;
            }
            let position = dx / res + dy / res * self.width;
            let avoid = match avoidance {
                Some((values, id)) if id > 0 && values[position as usize] > i32::MAX - id => 1,
                _ => 0,
            };
            let cost = values[position as usize].wrapping_add(avoid);
            let diagonal_blocked = px != 0
                && py != 0
                && (!self.passable(tiles, (x + px) / res + y / res * self.width)
                    || !self.passable(tiles, x / res + (y + py) / res * self.width));
            if cost < value
                && avoid == 0
                && (current.is_none() || cost < lowest)
                && self.passable(tiles, position)
                && !diagonal_blocked
            {
                current = Some((dx, dy));
                lowest = cost;
            }
        }
        match current {
            Some(next)
                if lowest != IMPASSABLE
                    && !(self.cost == PathCost::Ground
                        && dangerous(next.0, next.1)
                        && !dangerous(x, y)) =>
            {
                next
            }
            _ => from,
        }
    }
}

type FlowKey = (TeamId, PathCost, u8);

#[derive(Debug)]
enum FlowTask {
    Register(FlowKey),
    UpdateTargets(FlowKey),
    MarkDirty,
}

/// Owns the packed grid and cached flowfields. Target collection and frontier
/// expansion run on different clocks, as in Pathfinder's listener and worker.
#[derive(Debug)]
pub struct Pathfinder {
    pub width: i32,
    pub height: i32,
    pub tiles: Vec<PathTile>,
    pub fields: RefCell<BTreeMap<FlowKey, Flowfield>>,
    tasks: RefCell<Vec<FlowTask>>,
    thread_list: Vec<FlowKey>,
    main_list: Rc<RefCell<Vec<FlowKey>>>,
    pub needs_refresh: bool,
    pub last_refresh_time: i64,
    next_update: Instant,
}

impl Pathfinder {
    pub fn new(world: &impl PathWorld) -> Self {
        let mut result = Self {
            width: world.width(),
            height: world.height(),
            tiles: vec![PathTile(0); (world.width() * world.height()) as usize],
            fields: RefCell::new(BTreeMap::new()),
            tasks: RefCell::new(Vec::new()),
            thread_list: Vec::new(),
            main_list: Rc::default(),
            needs_refresh: false,
            last_refresh_time: 0,
            next_update: Instant::now(),
        };
        for y in 0..result.height {
            for x in 0..result.width {
                let packed = result.pack_tile(world, x, y);
                result.tiles[(x + y * result.width) as usize] = packed;
            }
        }
        result
    }

    pub fn get(&self, x: i32, y: i32) -> PathTile {
        self.tiles[(x + y * self.width) as usize]
    }

    pub fn pack_tile(&mut self, world: &impl PathWorld, x: i32, y: i32) -> PathTile {
        let tile = world
            .tile_properties(x, y)
            .expect("Pathfinder requires a tile at the supplied world position");
        let mut near_liquid = false;
        let mut near_solid = false;
        let mut near_leg_solid = false;
        let mut near_ground = false;
        let mut all_deep = tile.deep;
        let mut near_deep = all_deep;
        for (dx, dy) in D4 {
            if let Some(other) = world.tile_properties(x + dx, y + dy) {
                near_liquid |= other.floor_liquid && other.deep;
                near_solid |= other.solid && !other.team_passable;
                near_ground |= !other.floor_liquid;
                all_deep &= other.deep;
                near_deep |= other.deep;
                near_leg_solid |= other.leg_solid;
                let position = x + dx + (y + dy) * self.width;
                if tile.solid && !tile.team_passable && position < self.tiles.len() as i32 {
                    self.tiles[position as usize].set_near_solid(true);
                }
            }
        }
        if all_deep {
            for (dx, dy) in D8_EDGE {
                if let Some(other) = world.tile_properties(x + dx, y + dy) {
                    if !other.deep {
                        all_deep = false;
                        break;
                    }
                }
            }
        }
        let health = match tile.building_health {
            Some(health) if tile.solid && !tile.core => (health / 40.0) as i32,
            _ => 0,
        }
        .min(80);
        let team = if tile.team == 0 && tile.building_health.is_some() && world.core_capture() {
            255
        } else {
            tile.team
        };
        let flags = [
            tile.solid,
            tile.floor_liquid && !tile.block_solid,
            tile.leg_solid,
            near_liquid,
            near_ground,
            near_solid,
            near_leg_solid,
            tile.deep,
            tile.damages,
            all_deep,
            near_deep,
            tile.team_passable,
        ];
        let mut value = (health & 255) | ((team as i32) << 8);
        for (index, flag) in flags.into_iter().enumerate() {
            value |= (flag as i32) << (16 + index);
        }
        PathTile(value)
    }

    pub fn update_tile(
        &mut self,
        world: &impl PathWorld,
        linked: impl IntoIterator<Item = (i32, i32)>,
    ) {
        for (x, y) in linked {
            let position = x + y * self.width;
            if position < self.tiles.len() as i32 {
                let packed = self.pack_tile(world, x, y);
                self.tiles[position as usize] = packed;
            }
        }
        self.needs_refresh = true;
    }

    /// TilePreChangeEvent processing, before replacing the world's tile.
    pub fn tile_pre_change(&mut self, world: &impl PathWorld, x: i32, y: i32) {
        let tile = world
            .tile_properties(x, y)
            .expect("TilePreChangeEvent must identify a world tile");
        if !tile.solid {
            return;
        }
        for (dx, dy) in D4 {
            let (ox, oy) = (x + dx, y + dy);
            if let Some(other) = world.tile_properties(ox, oy) {
                if !other.solid {
                    let near_solid = D4.iter().any(|&(nx, ny)| {
                        world
                            .tile_properties(ox + nx, oy + ny)
                            .is_some_and(|tile| tile.solid)
                    });
                    let position = ox + oy * self.width;
                    if !near_solid && position < self.tiles.len() as i32 {
                        self.tiles[position as usize].set_near_solid(false);
                    }
                }
            }
        }
    }

    /// PositionTarget is a field provider, not a second built-in field type.
    pub fn get_position_field(
        &self,
        world: &World,
        team: TeamId,
        cost: PathCost,
        field_type: u8,
        target: &PositionTarget<impl Fn(&World) -> Vec2>,
    ) -> RefMut<'_, Flowfield> {
        let key = (team, cost, field_type);
        let mut field = self.get_field(team, cost, field_type, 900, || target.positions(world));
        if field.initialized
            && field.has_targets()
            && field.refresh_rate > 0
            && field.refresh_rate != NEVER_REFRESH
            && Time::time_since_millis(field.last_update_time) > i64::from(field.refresh_rate)
            && field.frontier.is_empty()
        {
            field.last_update_time = Time::millis();
            // getTargetTile samples once into tmpArray, then again into targets.
            let _ = target.positions(world);
            field.replace_targets(target.positions(world));
            self.tasks.borrow_mut().push(FlowTask::UpdateTargets(key));
        }
        field
    }

    /// The first query records the field's actual targets. Registration and
    /// frontier work happen in the next pathfinder update, or during preload.
    pub fn get_field(
        &self,
        team: TeamId,
        cost: PathCost,
        field_type: u8,
        refresh_rate: i32,
        targets: impl FnOnce() -> Vec<i32>,
    ) -> RefMut<'_, Flowfield> {
        let key = (team, cost, field_type);
        RefMut::map(self.fields.borrow_mut(), |fields| {
            fields.entry(key).or_insert_with(|| {
                let mut field = Flowfield::new(self.width, self.height, 1, team, cost);
                field.refresh_rate = refresh_rate;
                field.replace_targets(targets());
                self.tasks.borrow_mut().push(FlowTask::Register(key));
                field
            })
        })
    }

    pub fn refresh_targets(
        &mut self,
        mut positions: impl FnMut(TeamId, PathCost, u8) -> Vec<i32>,
    ) {
        if !self.needs_refresh {
            return;
        }
        let now = Time::millis();
        if now - self.last_refresh_time < 100 {
            return;
        }
        self.last_refresh_time = now;
        self.needs_refresh = false;
        let fields = self.fields.get_mut();
        for &key in self.main_list.borrow().iter() {
            let field = fields.get_mut(&key).unwrap();
            if field.needs_refresh() {
                let (team, cost, kind) = key;
                field.replace_targets(positions(team, cost, kind));
            }
        }
        self.tasks.get_mut().push(FlowTask::MarkDirty);
    }

    fn register_path(&mut self, world: &World, key: FlowKey) {
        self.fields.get_mut().get_mut(&key).unwrap().register();
        self.thread_list.push(key);
        let main_list = Rc::clone(&self.main_list);
        world.app_tasks.post(ApplicationTask::Runnable(Rc::new(move || {
            main_list.borrow_mut().push(key);
        })));
    }

    pub(super) fn preload_path(&mut self, world: &World, key: FlowKey) {
        self.register_path(world, key);
        let field = self.fields.get_mut().get_mut(&key).unwrap();
        field.update_frontier(&self.tiles, None);
    }

    pub(super) fn start(&mut self) {
        // getField posted registrations that preloadPath has already completed.
        self.tasks.get_mut().clear();
        self.needs_refresh = false;
        self.next_update = Instant::now();
    }

    pub(crate) fn run_if_due(&mut self, world: &World) {
        if Instant::now() >= self.next_update {
            self.update(world);
            self.next_update = Instant::now() + Duration::from_millis(UPDATE_INTERVAL_MS);
        }
    }

    fn update(&mut self, world: &World) {
        for task in std::mem::take(self.tasks.get_mut()) {
            match task {
                FlowTask::Register(key) => self.register_path(world, key),
                FlowTask::UpdateTargets(key) => {
                    self.fields.get_mut().get_mut(&key).unwrap().update_targets();
                }
                FlowTask::MarkDirty => {
                    let fields = self.fields.get_mut();
                    for key in &self.thread_list {
                        fields.get_mut(key).unwrap().dirty = true;
                    }
                }
            }
        }
        let fields = self.fields.get_mut();
        for key in &self.thread_list {
            let field = fields.get_mut(key).unwrap();
            if field.dirty && field.frontier.is_empty() {
                field.update_targets();
                field.dirty = false;
            }
            field.update_frontier(&self.tiles, Some(MAX_UPDATE));
        }
    }
}
