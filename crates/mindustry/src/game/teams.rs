// Source: core/src/mindustry/game/Teams.java
use super::{
    Rules, TeamUnitCount, TeamUnitCountRef, TeamUnitCounts,
    team::{CRUX, DERELICT, NEOPLASTIC},
};
use crate::entities::{comp::Player, entity_pool::EntityHandle, unit_ref::UnitRef};
use crate::ctype::ContentRef;
use crate::{ContentId, EntityId, TeamId};
use crate::{entities::UnitWorld, world::BuildingRef};
use std::collections::{HashMap, VecDeque};
use std::{
    cell::{Ref, RefCell, RefMut},
    rc::Rc,
};

/// The one building membership index shared by TeamData and BlockIndexer.
pub type TeamBuildingIndexRef = Rc<RefCell<TeamBuildingIndex>>;
pub type TeamBuildingIndices = [TeamBuildingIndexRef; 256];

#[derive(Debug, Default)]
pub struct TeamBuildingIndex {
    pub buildings: Vec<EntityId>,
    pub building_types: HashMap<ContentRef, Vec<EntityId>>,
    pub unit_cap: i32,
    indices: HashMap<EntityId, IndexedBuilding>,
}

#[derive(Debug)]
struct IndexedBuilding {
    reference: BuildingRef,
    index: usize,
    type_index: usize,
}
impl TeamBuildingIndex {
    pub fn clear(&mut self) {
        self.buildings.clear();
        self.building_types.clear();
        self.unit_cap = 0;
        self.indices.clear();
    }

    /// BlockIndexer.process: append to both unordered sequences and cache their indices.
    pub fn process(&mut self, reference: &BuildingRef, block: &ContentRef, unit_cap_modifier: i32) {
        let id = reference.current_id();
        let target_types = self.building_types.entry(block.clone()).or_default();
        self.indices.insert(id, IndexedBuilding {
            reference: reference.clone(),
            index: self.buildings.len(),
            type_index: target_types.len(),
        });
        self.buildings.push(id);
        target_types.push(id);
        self.unit_cap = self.unit_cap.wrapping_add(unit_cap_modifier);
    }

    /// BlockIndexer.removeIndex: use the cached index, then the source identity search.
    pub fn remove(&mut self, id: EntityId, block: &ContentRef, unit_cap_modifier: i32) {
        // A newly created Java Building has both cached index fields initialized to zero.
        let (build_index, type_index) = self.indices.remove(&id)
            .map_or((0, 0), |entry| (entry.index, entry.type_index));
        let index = if self.buildings.get(build_index) == Some(&id) {
            Some(build_index)
        } else {
            self.buildings.iter().position(|&other| other == id)
        };
        if let Some(index) = index {
            self.buildings.swap_remove(index);
            if let Some(&moved) = self.buildings.get(index) {
                self.indices.get_mut(&moved).unwrap().index = index;
            }
        }
        let target_types = self.building_types.entry(block.clone()).or_default();
        let index = if target_types.get(type_index) == Some(&id) {
            Some(type_index)
        } else {
            target_types.iter().position(|&other| other == id)
        };
        if let Some(index) = index {
            target_types.swap_remove(index);
            if let Some(&moved) = target_types.get(index) {
                self.indices.get_mut(&moved).unwrap().type_index = index;
            }
        }
        self.unit_cap = self.unit_cap.wrapping_sub(unit_cap_modifier);
    }
}

#[derive(Clone, Debug)]
pub struct TeamData {
    pub team: TeamId,
    pub core_enemies: Vec<TeamId>,
    pub plans: RefCell<VecDeque<BlockPlanRef>>,
    pub cores: Vec<BuildingRef>,
    pub last_core: Option<BuildingRef>,
    pub building_index: TeamBuildingIndexRef,
    pub unit_counts: TeamUnitCountRef,
    pub units: Vec<UnitRef>,
    pub players: Vec<EntityId>,
    // FetchI keeps the Player at each frame slot and reads its unit at instruction time.
    pub(crate) player_refs: Vec<EntityHandle>,
    pub units_by_type: HashMap<ContentId, Vec<UnitRef>>,
    present_flag: bool,
    clustered_counts: HashMap<i32, i32>,
    last_cluster_update_timer: f32,
}
impl TeamData {
    pub fn new(team: TeamId) -> Self {
        Self {
            team,
            core_enemies: Vec::new(),
            plans: RefCell::new(VecDeque::with_capacity(16)),
            cores: Vec::new(),
            last_core: None,
            building_index: Rc::new(RefCell::new(TeamBuildingIndex::default())),
            unit_counts: Rc::new(RefCell::new(TeamUnitCount::default())),
            units: Vec::new(),
            players: Vec::new(),
            player_refs: Vec::new(),
            units_by_type: HashMap::new(),
            present_flag: false,
            clustered_counts: HashMap::new(),
            last_cluster_update_timer: -100.0,
        }
    }
    pub fn buildings(&self) -> Ref<'_, Vec<EntityId>> {
        Ref::map(self.building_index.borrow(), |index| &index.buildings)
    }
    pub fn get_buildings(&self, block: &ContentRef) -> RefMut<'_, Vec<EntityId>> {
        RefMut::map(self.building_index.borrow_mut(), |index| {
            index.building_types.entry(block.clone()).or_default()
        })
    }
    /// FetchI reads the original object held by the team index, even after tile replacement.
    pub(crate) fn building_at(&self, block: Option<&ContentRef>, index: usize) -> Option<BuildingRef> {
        let id = match block {
            Some(block) => self.get_buildings(block).get(index).copied(),
            None => self.buildings().get(index).copied(),
        }?;
        Some(self.building_index.borrow().indices[&id].reference.clone())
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
        self.units_by_type.get(&unit_type).map(Vec::as_slice)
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
        (((x / 70.0).floor() as i32 & 0xfff) << 12) | ((y / 70.0).floor() as i32 & 0xfff)
    }
}

#[derive(Clone, Debug)]
pub struct Teams {
    map: Box<[Option<Box<TeamData>>; 256]>,
    pub active: Vec<TeamId>,
    pub present: Vec<TeamId>,
    pub bosses: Vec<UnitRef>,
}
impl Default for Teams {
    fn default() -> Self {
        let mut teams = Self {
            map: Box::new(std::array::from_fn(|_| None)),
            active: vec![CRUX],
            present: Vec::new(),
            bosses: Vec::new(),
        };
        teams.get_mut(CRUX);
        teams
    }
}
impl Teams {
    /// Bind these identities to the world's BlockIndexer before loading or mutating a world.
    pub fn building_indices(&mut self) -> TeamBuildingIndices {
        std::array::from_fn(|id| Rc::clone(&self.get_mut(id as TeamId).building_index))
    }
    /// Bind the same counts to UnitWorld before its source add/remove lifecycle can run.
    pub fn unit_counts(&mut self) -> TeamUnitCounts {
        std::array::from_fn(|id| Rc::clone(&self.get_mut(id as TeamId).unit_counts))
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
        if let Some(data) = self.get(team) {
            for &enemy in &data.core_enemies {
                for reference in self.cores(enemy) {
                    let core = world.resolve_building_ref(units, reference, None);
                    let distance = (x - core.x) * (x - core.x) + (y - core.y) * (y - core.y);
                    if closest_distance > distance {
                        closest = Some(core);
                        closest_distance = distance;
                    }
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
                let radius = rules.build_radius(other) + crate::world::TILE_SIZE;
                self.cores(other).iter().any(|reference| {
                    let core = world.resolve_building_ref(units, reference, None);
                    (core.x - x) * (core.x - x) + (core.y - y) * (core.y - y) <= radius * radius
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
                    (core.x - x) * (core.x - x) + (core.y - y) * (core.y - y) <= radius * radius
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
    pub fn get(&self, team: TeamId) -> Option<&TeamData> {
        self.map[usize::from(team)].as_deref()
    }
    pub fn get_mut(&mut self, team: TeamId) -> &mut TeamData {
        self.map[usize::from(team)].get_or_insert_with(|| Box::new(TeamData::new(team)))
    }
    pub fn cores(&self, team: TeamId) -> &[BuildingRef] {
        self.get(team).map_or(&[], |data| data.cores.as_slice())
    }
    pub fn player_cores(&self, rules: &Rules) -> &[BuildingRef] {
        self.cores(rules.default_team)
    }
    pub fn is_active(&self, team: TeamId, rules: &Rules) -> bool {
        self.get(team)
            .map_or(team == rules.wave_team && rules.waves, |data| {
                data.active(rules)
            })
    }
    pub fn can_interact(team: TeamId, other: TeamId) -> bool {
        team == other || other == DERELICT
    }
    pub fn get_active(&mut self, rules: &Rules) -> &[TeamId] {
        let map = &self.map;
        self.active.retain(|&id| {
            map[usize::from(id)]
                .as_ref()
                .is_some_and(|data| data.active(rules))
        });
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
            self.get_mut(id).core_enemies = active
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
            data.player_refs.clear();
            if let Some(core) = data.core() {
                data.last_core = Some(core.clone());
            }
            for units in data.units_by_type.values_mut() {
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
        data.units_by_type.entry(unit_type).or_default().push(unit.clone());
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
    pub fn record_player(&mut self, player: &Player) {
        let data = self.get_mut(player.team);
        data.players.push(player.id);
        data.player_refs.push(player.reference.clone());
    }
    pub fn finish_stats_update(&mut self, rules: &Rules) {
        self.present = self
            .map
            .iter()
            .flatten()
            .filter(|data| data.present_flag || data.active(rules))
            .map(|data| data.team)
            .collect();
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
