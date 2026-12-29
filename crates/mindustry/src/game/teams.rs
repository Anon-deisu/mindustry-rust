// Source: core/src/mindustry/game/Teams.java
use super::{
    Rules, TeamUnitCountRef, TeamUnitCounts,
    team::{CRUX, DERELICT, NEOPLASTIC},
};
use crate::arc::math::Mathf;
use crate::ctype::ContentRef;
use crate::entities::{entity_pool::EntityHandle, unit_ref::UnitRef};
use crate::{ContentId, TeamId};
use crate::{entities::UnitWorld, world::BuildingRef};
use std::collections::{HashMap, VecDeque};
use std::{
    cell::{Cell, OnceCell, Ref, RefCell, RefMut},
    rc::{Rc, Weak},
};

/// A mod can keep the original Teams or TeamRules after a map reset. While
/// attached, access uses the live owner directly. Replacement transfers the
/// original object only when a script still holds a reference.
pub(crate) type TeamHandle<T> = Rc<RefCell<Option<T>>>;
#[derive(Debug)]
pub(crate) struct TeamOwner<T>(Weak<RefCell<Option<T>>>);

impl<T> Default for TeamOwner<T> {
    fn default() -> Self {
        Self(Weak::new())
    }
}

impl<T> Clone for TeamOwner<T> {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl<T> TeamOwner<T> {
    pub(crate) fn handle(&mut self) -> TeamHandle<T> {
        if let Some(active) = self.0.upgrade() {
            return active;
        }
        let handle = Rc::new(RefCell::new(None));
        self.0 = Rc::downgrade(&handle);
        handle
    }
    pub(crate) fn detach(&mut self) -> Option<TeamHandle<T>> {
        std::mem::take(&mut self.0).upgrade()
    }
}

pub(crate) type UnitBuckets = Vec<Option<Vec<UnitRef>>>;

/// Binding the BlockIndexer and UnitWorld must not itself perform 256
/// Teams.get calls. The first access by either consumer creates its store;
/// getOrNull then sees the team even before the first updateTeamStats.
#[derive(Debug)]
pub struct TeamStorage<T>(Rc<OnceCell<RefCell<T>>>);
impl<T> Default for TeamStorage<T> {
    fn default() -> Self {
        Self(Rc::new(OnceCell::new()))
    }
}
impl<T> Clone for TeamStorage<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<T: Default> std::ops::Deref for TeamStorage<T> {
    type Target = RefCell<T>;
    fn deref(&self) -> &Self::Target {
        self.0.get_or_init(Default::default)
    }
}

/// The one building membership index shared by TeamData and BlockIndexer.
pub type TeamBuildingIndexRef = TeamStorage<TeamBuildingIndex>;
pub type TeamBuildingIndices = [TeamBuildingIndexRef; 256];

#[derive(Debug, Default)]
pub struct TeamBuildingIndex {
    pub buildings: Vec<BuildingRef>,
    pub building_types: HashMap<ContentRef, Vec<BuildingRef>>,
    pub unit_cap: i32,
}
impl TeamBuildingIndex {
    /// BlockIndexer.process: append to both unordered sequences and cache their indices.
    pub fn process(&mut self, build: &BuildingRef, block: &ContentRef, unit_cap_modifier: i32) {
        let target_types = self.building_types.entry(block.clone()).or_default();
        build.indexer_build_index().set(self.buildings.len());
        build.indexer_build_type_index().set(target_types.len());
        self.buildings.push(build.clone());
        target_types.push(build.clone());
        self.unit_cap = self.unit_cap.wrapping_add(unit_cap_modifier);
    }

    pub fn remove(&mut self, build: &BuildingRef, block: &ContentRef, unit_cap_modifier: i32) {
        Self::remove_index(&mut self.buildings, build, BuildingRef::indexer_build_index);
        let target_types = self.building_types.entry(block.clone()).or_default();
        Self::remove_index(target_types, build, BuildingRef::indexer_build_type_index);
        self.unit_cap = self.unit_cap.wrapping_sub(unit_cap_modifier);
    }

    /// BlockIndexer.removeIndex tests the original object at its cached position,
    /// then searches by identity. Seq(false) moves the last building into the gap.
    fn remove_index(
        buildings: &mut Vec<BuildingRef>,
        build: &BuildingRef,
        slot: fn(&BuildingRef) -> &Cell<usize>,
    ) {
        let index = slot(build).get();
        let index = if buildings.get(index) == Some(build) {
            Some(index)
        } else {
            buildings.iter().position(|other| other == build)
        };
        if let Some(index) = index {
            buildings.swap_remove(index);
            if let Some(moved) = buildings.get(index) {
                slot(moved).set(index);
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct TeamData {
    pub team: TeamId,
    pub build_ai: Option<Rc<RefCell<crate::ai::BaseBuilderAI>>>,
    pub rts_ai: Option<Rc<RefCell<crate::ai::RtsAI>>>,
    pub core_enemies: Vec<TeamId>,
    pub(crate) enemy_owner: TeamOwner<Vec<TeamId>>,
    pub plans: RefCell<VecDeque<BlockPlanRef>>,
    pub cores: Vec<BuildingRef>,
    pub last_core: Option<BuildingRef>,
    pub building_index: TeamBuildingIndexRef,
    pub unit_counts: TeamUnitCountRef,
    pub units: Vec<UnitRef>,
    pub players: Vec<EntityHandle>,
    pub units_by_type: Vec<Option<Vec<UnitRef>>>,
    pub(crate) type_owner: TeamOwner<UnitBuckets>,
    present_flag: bool,
    clustered_counts: HashMap<i32, i32>,
    last_cluster_update_timer: f32,
}
impl TeamData {
    pub fn new(team: TeamId) -> Self {
        Self::with_stores(team, Default::default(), Default::default())
    }
    fn with_stores(
        team: TeamId,
        building_index: TeamBuildingIndexRef,
        unit_counts: TeamUnitCountRef,
    ) -> Self {
        Self {
            team,
            build_ai: None,
            rts_ai: None,
            core_enemies: Vec::new(),
            enemy_owner: TeamOwner::default(),
            plans: RefCell::new(VecDeque::with_capacity(16)),
            cores: Vec::new(),
            last_core: None,
            building_index,
            unit_counts,
            units: Vec::new(),
            players: Vec::new(),
            units_by_type: Vec::new(),
            type_owner: TeamOwner::default(),
            present_flag: false,
            clustered_counts: HashMap::new(),
            last_cluster_update_timer: -100.0,
        }
    }
    pub fn buildings(&self) -> Ref<'_, Vec<BuildingRef>> {
        Ref::map(self.building_index.borrow(), |index| &index.buildings)
    }
    pub fn get_buildings(&self, block: &ContentRef) -> RefMut<'_, Vec<BuildingRef>> {
        RefMut::map(self.building_index.borrow_mut(), |index| {
            index.building_types.entry(block.clone()).or_default()
        })
    }
    pub fn get_count(&self, block: &ContentRef) -> usize {
        self.building_index
            .borrow()
            .building_types
            .get(block)
            .map_or(0, Vec::len)
    }
    pub fn unit_cap(&self) -> i32 {
        self.building_index.borrow().unit_cap
    }
    pub fn unit_cache(&self, unit_type: ContentId) -> Option<&[UnitRef]> {
        self.units_by_type.get(unit_type as usize)?.as_deref()
    }
    pub fn update_count(&mut self, unit_type: ContentId, amount: i32, content_unit_count: usize) {
        self.unit_counts
            .borrow_mut()
            .update_count(Some(unit_type), amount, content_unit_count);
    }
    pub fn count_type(&self, unit_type: ContentId) -> i32 {
        self.unit_counts.borrow().count_type(unit_type)
    }
    pub fn unit_count(&self) -> i32 {
        self.unit_counts.borrow().unit_count
    }
    pub fn active(&self, rules: &Rules) -> bool {
        (self.team == rules.wave_team && rules.waves)
            || !self.cores.is_empty()
            || !self.building_index.borrow().buildings.is_empty()
            || (self.team == NEOPLASTIC && !self.units.is_empty())
    }
    pub fn has_core(&self) -> bool {
        !self.cores.is_empty()
    }
    pub fn is_alive(&self) -> bool {
        self.has_core()
    }
    pub fn no_cores(&self) -> bool {
        self.cores.is_empty()
    }
    pub fn core(&self) -> Option<&BuildingRef> {
        self.cores.first()
    }
    pub fn has_ai(&self, rules: &Rules) -> bool {
        let rule = rules.teams.get(self.team);
        rule.rts_ai || rule.build_ai
    }
    pub fn get_clustered(
        &mut self,
        x: f32,
        y: f32,
        time: f32,
        mut unit_location: impl FnMut(&UnitRef) -> (f32, f32, bool),
    ) -> i32 {
        if time > self.last_cluster_update_timer + 10.0 {
            self.last_cluster_update_timer = time;
            self.clustered_counts.clear();
            for unit in &self.units {
                let (x, y, flying) = unit_location(unit);
                if !flying {
                    *self
                        .clustered_counts
                        .entry(Self::cluster_key(x, y))
                        .or_default() += 1;
                }
            }
        }
        self.clustered_counts
            .get(&Self::cluster_key(x, y))
            .copied()
            .unwrap_or(0)
    }
    fn cluster_key(x: f32, y: f32) -> i32 {
        ((Mathf::floor(x / 70.0) & 0xfff) << 12) | (Mathf::floor(y / 70.0) & 0xfff)
    }
}

#[derive(Clone, Debug)]
pub struct Teams {
    map: Box<[OnceCell<Box<TeamData>>; 256]>,
    building_indices: Box<TeamBuildingIndices>,
    unit_counts: Box<TeamUnitCounts>,
    pub(crate) owner: TeamOwner<Teams>,
    pub active: Vec<TeamId>,
    pub present: Vec<TeamId>,
    pub bosses: Vec<UnitRef>,
}
impl Default for Teams {
    fn default() -> Self {
        let mut teams = Self {
            map: Box::new(std::array::from_fn(|_| OnceCell::new())),
            building_indices: Box::new(std::array::from_fn(|_| Default::default())),
            unit_counts: Box::new(std::array::from_fn(|_| Default::default())),
            owner: TeamOwner::default(),
            active: vec![CRUX],
            present: Vec::new(),
            bosses: Vec::new(),
        };
        teams.get_mut(CRUX);
        teams
    }
}
impl Drop for Teams {
    fn drop(&mut self) {
        if let Some(handle) = self.owner.detach() {
            handle.replace(Some(std::mem::take(self)));
        }
    }
}
impl Teams {
    /// Bind these identities to the world's BlockIndexer before loading or mutating a world.
    pub fn building_indices(&mut self) -> TeamBuildingIndices {
        (*self.building_indices).clone()
    }
    /// Bind the same counts to UnitWorld before its source add/remove lifecycle can run.
    pub fn unit_counts(&mut self) -> TeamUnitCounts {
        (*self.unit_counts).clone()
    }
    pub fn closest_enemy_core<'a>(
        &self,
        x: f32,
        y: f32,
        team: TeamId,
        world: &'a crate::core::World,
        units: &'a UnitWorld,
    ) -> Option<&'a crate::world::Building> {
        let mut closest = None;
        let mut closest_distance = f32::MAX;
        for &enemy in &self.data(team).core_enemies {
            for reference in self.cores(enemy) {
                let core = world.resolve_building_ref(units, reference, None);
                let distance = (x - core.x) * (x - core.x) + (y - core.y) * (y - core.y);
                if closest_distance > distance {
                    closest = Some(core);
                    closest_distance = distance;
                }
            }
        }
        closest
    }
    pub fn closest_core<'a>(
        &self,
        x: f32,
        y: f32,
        team: TeamId,
        world: &'a crate::core::World,
        units: &'a UnitWorld,
    ) -> Option<&'a crate::world::Building> {
        let mut closest = None;
        let mut closest_distance = f32::MAX;
        for reference in self.cores(team) {
            let core = world.resolve_building_ref(units, reference, None);
            let distance = (x - core.x) * (x - core.x) + (y - core.y) * (y - core.y);
            if closest_distance > distance {
                closest = Some(core);
                closest_distance = distance;
            }
        }
        closest
    }
    pub fn any_enemy_cores_within_build_radius(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        rules: &Rules,
        world: &crate::core::World,
        units: &UnitWorld,
    ) -> bool {
        self.active
            .iter()
            .copied()
            .filter(|&other| other != team && rules.teams.get(other).protect_cores)
            .any(|other| {
                self.cores(other).iter().any(|reference| {
                    let core = world.resolve_building_ref(units, reference, None);
                    let radius = rules.build_radius(core.team) + crate::world::TILE_SIZE;
                    Mathf::within(core.x, core.y, x, y, radius)
                })
            })
    }
    pub fn any_enemy_cores_within(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        radius: f32,
        rules: &Rules,
        world: &crate::core::World,
        units: &UnitWorld,
    ) -> bool {
        self.active
            .iter()
            .copied()
            .filter(|&other| other != team && rules.teams.get(other).protect_cores)
            .any(|other| {
                self.cores(other).iter().any(|reference| {
                    let core = world.resolve_building_ref(units, reference, None);
                    Mathf::within(core.x, core.y, x, y, radius)
                })
            })
    }
    pub fn each_enemy_core(
        &self,
        team: TeamId,
        world: &crate::core::World,
        mut visit: impl FnMut(&crate::world::Building),
        units: &UnitWorld,
    ) {
        for &other in &self.active {
            if other != team {
                for reference in self.cores(other) {
                    visit(world.resolve_building_ref(units, reference, None));
                }
            }
        }
    }
    /// Teams.getOrNull: unlike get, this never allocates a new team.
    pub fn get(&self, team: TeamId) -> Option<&TeamData> {
        let id = usize::from(team);
        if self.map[id].get().is_none()
            && self.building_indices[id].0.get().is_none()
            && self.unit_counts[id].0.get().is_none()
        {
            return None;
        }
        Some(self.data(team))
    }
    /// Teams.get and Team.data share a single lazy slot.
    pub fn data(&self, team: TeamId) -> &TeamData {
        let id = usize::from(team);
        self.map[id].get_or_init(|| {
            Box::new(TeamData::with_stores(
                team,
                self.building_indices[id].clone(),
                self.unit_counts[id].clone(),
            ))
        })
    }
    pub fn get_mut(&mut self, team: TeamId) -> &mut TeamData {
        self.data(team);
        self.map[usize::from(team)].get_mut().unwrap()
    }
    pub fn cores(&self, team: TeamId) -> &[BuildingRef] {
        &self.data(team).cores
    }
    pub fn player_cores(&self, rules: &Rules) -> &[BuildingRef] {
        self.cores(rules.default_team)
    }
    pub fn is_active(&self, team: TeamId, rules: &Rules) -> bool {
        self.data(team).active(rules)
    }
    pub fn can_interact(team: TeamId, other: TeamId) -> bool {
        team == other || other == DERELICT
    }
    pub fn get_active(&mut self, rules: &Rules) -> &[TeamId] {
        let map = &self.map;
        self.active.retain(|&id| map[usize::from(id)].get().unwrap().active(rules));
        &self.active
    }
    pub fn update_active(&mut self, team: TeamId, rules: &Rules) {
        if self.get_mut(team).active(rules) && !self.active.contains(&team) {
            self.active.push(team);
            self.update_enemies(rules);
        }
    }
    pub fn register_core(&mut self, team: TeamId, core: BuildingRef, rules: &Rules) {
        let data = self.get_mut(team);
        if !data.cores.contains(&core) {
            data.cores.push(core);
        }
        self.update_active(team, rules);
    }
    pub fn unregister_core(&mut self, team: TeamId, core: &BuildingRef, rules: &Rules) {
        let data = self.get_mut(team);
        if let Some(index) = data.cores.iter().position(|reference| reference == core) {
            data.cores.remove(index);
        }
        if !data.active(rules) {
            self.active.retain(|&id| id != team);
            self.update_enemies(rules);
        }
    }
    fn update_enemies(&mut self, rules: &Rules) {
        if rules.waves && !self.active.contains(&rules.wave_team) {
            self.get_mut(rules.wave_team);
            self.active.push(rules.wave_team);
        }
        let active = self.active.clone();
        for &id in &active {
            let data = self.get_mut(id);
            if let Some(previous) = data.enemy_owner.detach() {
                previous.replace(Some(std::mem::take(&mut data.core_enemies)));
            }
            data.core_enemies = active
                .iter()
                .copied()
                .filter(|&other| other != id)
                .collect();
        }
    }
    pub fn begin_stats_update(&mut self) {
        self.present.clear();
        self.bosses.clear();
        for id in 0..=255u8 {
            let data = self.get_mut(id);
            data.present_flag = !data.building_index.borrow().buildings.is_empty();
            data.unit_counts.borrow_mut().begin_stats_update();
            data.units.clear();
            data.players.clear();
            if let Some(core) = data.core() {
                data.last_core = Some(core.clone());
            }
            for units in data.units_by_type.iter_mut().flatten() {
                units.clear();
            }
        }
    }
    pub fn record_unit(
        &mut self,
        team: TeamId,
        unit: UnitRef,
        unit_type: ContentId,
        is_boss: bool,
        rules: &Rules,
        unit_type_count: usize,
    ) {
        let data = self.get_mut(team);
        data.units.push(unit.clone());
        data.present_flag = true;
        // Teams.updateTeamStats replaces (rather than copies) the entire
        // unitsByType array on growth. typeCounts retains its earlier counts.
        let index = unit_type as usize;
        if data.units_by_type.len() <= index {
            if let Some(previous) = data.type_owner.detach() {
                previous.replace(Some(std::mem::take(&mut data.units_by_type)));
            }
            data.units_by_type = vec![None; unit_type_count];
        }
        data.units_by_type[index]
            .get_or_insert_with(Vec::new)
            .push(unit.clone());
        data.update_count(unit_type, 1, unit_type_count);
        if team == rules.wave_team && is_boss {
            self.bosses.push(unit);
        }
    }
    pub fn record_payload_unit(
        &mut self,
        team: TeamId,
        unit_type: ContentId,
        unit_type_count: usize,
    ) {
        self.get_mut(team)
            .update_count(unit_type, 1, unit_type_count);
    }
    pub fn record_player(&mut self, team: TeamId, player: EntityHandle) {
        self.get_mut(team).players.push(player);
    }
    pub fn finish_stats_update(&mut self, rules: &Rules) {
        for slot in &*self.map {
            let data = slot.get().unwrap();
            if data.present_flag || data.active(rules) {
                self.present.push(data.team);
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct BlockPlan {
    pub x: i16,
    pub y: i16,
    pub rotation: i16,
    pub block: crate::ctype::ContentRef,
    pub config: Option<Rc<crate::io::type_io::Object>>,
    pub removed: bool,
}
impl BlockPlan {
    pub fn new(
        x: i32,
        y: i32,
        rotation: i16,
        block: crate::ctype::ContentRef,
        config: crate::io::type_io::Object,
    ) -> Self {
        Self {
            x: x as i16,
            y: y as i16,
            rotation,
            block,
            config: if matches!(config, crate::io::type_io::Object::Null) {
                None
            } else {
                Some(Rc::new(config))
            },
            removed: false,
        }
    }
}

/// Shared BlockPlan identity, including `removed`, while builders rotate the canonical team queue.
#[derive(Clone, Debug)]
pub struct BlockPlanRef(Rc<RefCell<BlockPlan>>);
impl BlockPlanRef {
    pub fn new(plan: BlockPlan) -> Self {
        Self(Rc::new(RefCell::new(plan)))
    }
    pub fn borrow(&self) -> Ref<'_, BlockPlan> {
        self.0.borrow()
    }
    pub fn borrow_mut(&self) -> RefMut<'_, BlockPlan> {
        self.0.borrow_mut()
    }
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
    pub fn allocation_id(&self) -> usize {
        Rc::as_ptr(&self.0) as usize
    }
    pub fn reference_count(&self) -> usize {
        Rc::strong_count(&self.0)
    }
}
impl From<BlockPlan> for BlockPlanRef {
    fn from(plan: BlockPlan) -> Self {
        Self::new(plan)
    }
}
