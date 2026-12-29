// Source: core/src/mindustry/ai/BlockIndexer.java
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::math::{Mathf, Rect, geom::QuadTree},
    core::World,
    ctype::ContentRef,
    entities::bullet::BulletDefinition,
    game::{GameState, TeamBuildingIndices},
    world::{Building, BuildingRef, Tile, meta::BlockFlag},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashSet},
};

const QUADRANT_SIZE: i32 = 20;
type OreQuadrants = Vec<Vec<Vec<TilePosition>>>;

/// BlockIndexer.TurretQuadtree indexes the square of Ranged.range(), not
/// the footprint used by the ordinary building tree. Ammo can change range
/// between a split and removal, so retain each object's partition bounds.
struct TurretQuadtree {
    tree: QuadTree<BuildingRef>,
    partitions: BTreeMap<u64, Rect>,
}
impl TurretQuadtree {
    fn new(world: &World) -> Self {
        Self {
            tree: QuadTree::new(Rect::new(0.0, 0.0, world.unit_width(), world.unit_height())),
            partitions: BTreeMap::new(),
        }
    }
    fn hitbox(building: &Building, range: f32) -> Rect {
        Rect::new(building.x - range, building.y - range, range * 2.0, range * 2.0)
    }
    fn insert(
        &mut self,
        world: &World,
        bullets: &[BulletDefinition],
        building: &Building,
        range: f32,
        detached: Option<&Building>,
    ) {
        self.tree.insert(building.object_ref(), &mut |reference| {
            let bounds = if reference == building.reference {
                Self::hitbox(building, range)
            } else {
                let other = resolve_building(world, reference.id(), detached);
                Self::hitbox(other, world.defense.range(other, bullets).unwrap())
            };
            self.partitions.insert(reference.object_id(), bounds);
            bounds
        });
    }
    fn remove(&mut self, building: &Building) {
        if let Some(bounds) = self.partitions.remove(&building.object_id) {
            self.tree.remove(building.object_ref(), &mut |_| bounds);
        }
    }
    fn any(&self, world: &World, bullets: &[BulletDefinition], area: Rect) -> bool {
        self.tree.any(area, &mut |reference| {
            let building = &world.buildings[&reference.id()];
            Self::hitbox(building, world.defense.range(building, bullets).unwrap())
        })
    }
}

/// Spatial and content indices refer to canonical tiles/buildings by identity.
pub struct BlockIndexer {
    quad_width: usize,
    quad_height: usize,
    ores: Vec<Option<OreQuadrants>>,
    wall_ores: Vec<Option<OreQuadrants>>,
    all_ores: Vec<i32>,
    all_wall_ores: Vec<i32>,
    all_present_ores: Vec<ContentId>,
    damaged: RefCell<[Vec<EntityId>; 256]>,
    was_damaged: HashSet<EntityId>,
    flags: Vec<Vec<Vec<EntityId>>>,
    floor_flags: Option<Vec<Vec<TilePosition>>>,
    active_teams: Vec<TeamId>,
    blocks_present: Option<Vec<bool>>,
    building_trees: BTreeMap<TeamId, QuadTree<EntityId>>,
    turret_trees: BTreeMap<TeamId, TurretQuadtree>,
    team_indices: Option<TeamBuildingIndices>,
}
impl Default for BlockIndexer {
    fn default() -> Self {
        Self {
            quad_width: 0,
            quad_height: 0,
            ores: Vec::new(),
            wall_ores: Vec::new(),
            all_ores: Vec::new(),
            all_wall_ores: Vec::new(),
            all_present_ores: Vec::new(),
            damaged: RefCell::new(std::array::from_fn(|_| Vec::new())),
            was_damaged: HashSet::new(),
            flags: vec![vec![Vec::new(); BlockFlag::ALL.len()]; 256],
            floor_flags: None,
            active_teams: Vec::new(),
            blocks_present: None,
            building_trees: BTreeMap::new(),
            turret_trees: BTreeMap::new(),
            team_indices: None,
        }
    }
}
impl BlockIndexer {
    pub fn bind_team_indices(&mut self, indices: TeamBuildingIndices) {
        self.team_indices = Some(indices);
    }
    pub fn world_loaded(&mut self, world: &World, bullets: &[BulletDefinition]) {
        let indices = self.team_indices.take().unwrap();
        for index in &indices {
            index.borrow_mut().clear();
        }
        *self = Self::default();
        self.team_indices = Some(indices);
        self.quad_width = (world.width() as f32 / QUADRANT_SIZE as f32).ceil() as usize;
        self.quad_height = (world.height() as f32 / QUADRANT_SIZE as f32).ceil() as usize;
        self.ores = vec![None; world.items.len()];
        self.wall_ores = vec![None; world.items.len()];
        self.all_ores = vec![0; world.items.len()];
        self.all_wall_ores = vec![0; world.items.len()];
        self.blocks_present = Some(vec![false; world.blocks.len()]);
        self.floor_flags = Some(vec![Vec::new(); BlockFlag::ALL.len()]);
        let air = world.block_ref(crate::content::Blocks::AIR);
        for tile in &world.tiles {
            self.process(world, tile, bullets, None);
            self.add_floor_index(world, tile, &tile.floor);
            let (qx, qy) = (
                tile.x as usize / QUADRANT_SIZE as usize,
                tile.y as usize / QUADRANT_SIZE as usize,
            );
            if tile.block == air {
                if let Some(item) =
                    Self::drop(world, tile).filter(|&item| (item as usize) < self.ores.len())
                {
                    let quadrant = self.ores[item as usize].get_or_insert_with(|| {
                        vec![vec![Vec::new(); self.quad_height]; self.quad_width]
                    });
                    quadrant[qx][qy].push(tile.pos());
                    self.all_ores[item as usize] += 1;
                }
            } else if let Some(item) =
                Self::wall_drop(world, tile).filter(|&item| (item as usize) < self.wall_ores.len())
            {
                let quadrant = self.wall_ores[item as usize].get_or_insert_with(|| {
                    vec![vec![Vec::new(); self.quad_height]; self.quad_width]
                });
                quadrant[qx][qy].push(tile.pos());
                self.all_wall_ores[item as usize] += 1;
            }
        }
        self.update_present_ores();
    }
    pub fn drop(world: &World, tile: &Tile) -> Option<ContentId> {
        world
            .resolve_block(&tile.overlay)
            .item_drop
            .or(world.resolve_block(&tile.floor).item_drop)
    }
    pub fn wall_drop(world: &World, tile: &Tile) -> Option<ContentId> {
        let block = world.resolve_block(&tile.block);
        if !block.solid {
            return None;
        }
        block.item_drop.or_else(|| {
            (world.floor(&tile.overlay).unwrap().wall_ore && !block.synthetic())
                .then(|| world.resolve_block(&tile.overlay).item_drop)
                .flatten()
        })
    }
    fn update_present_ores(&mut self) {
        self.all_present_ores = (0..self.ores.len())
            .filter(|&id| self.all_ores[id] > 0 || self.all_wall_ores[id] > 0)
            .map(|id| id as ContentId)
            .collect();
    }
    pub fn all_present_ores(&self) -> &[ContentId] {
        &self.all_present_ores
    }
    pub fn has_building_tree(&self, team: TeamId) -> bool {
        self.building_trees.contains_key(&team)
    }
    pub fn team_buildings(&self, world: &World, team: TeamId) -> Vec<BuildingRef> {
        let Some(tree) = self.building_trees.get(&team) else {
            return Vec::new();
        };
        let mut objects = Vec::new();
        tree.get_objects(&mut objects);
        objects
            .into_iter()
            .map(|id| world.buildings[&id].object_ref())
            .collect()
    }
    pub fn intersect_team_buildings(
        &self,
        world: &World,
        team: TeamId,
        rect: Rect,
    ) -> Vec<BuildingRef> {
        self.query_team(world, team, rect)
            .into_iter()
            .map(|id| world.buildings[&id].object_ref())
            .collect()
    }
    pub fn any_building(&self, world: &World, team: TeamId, rectangle: Rect) -> bool {
        !self.query_team(world, team, rectangle).is_empty()
    }
    pub fn any_turret(
        &self,
        world: &World,
        bullets: &[BulletDefinition],
        team: TeamId,
        area: Rect,
    ) -> bool {
        self.turret_trees
            .get(&team)
            .is_some_and(|tree| tree.any(world, bullets, area))
    }
    pub fn has_ore(&self, item: ContentId) -> bool {
        self.all_ores
            .get(item as usize)
            .is_some_and(|&count| count > 0)
    }
    pub fn has_wall_ore(&self, item: ContentId) -> bool {
        self.all_wall_ores
            .get(item as usize)
            .is_some_and(|&count| count > 0)
    }
    pub fn is_block_present(&self, block: ContentId) -> bool {
        self.blocks_present
            .as_ref()
            .is_some_and(|present| (block as usize) < present.len() && present[block as usize])
    }
    pub fn flagged(&self, team: TeamId, flag: BlockFlag) -> &[EntityId] {
        &self.flags[team as usize][flag as usize]
    }
    pub fn flagged_floors(&self, flag: BlockFlag) -> &[TilePosition] {
        &self.floor_flags.as_ref().unwrap()[flag as usize]
    }
    pub fn enemy_flagged(&self, team: TeamId, flag: BlockFlag, state: &GameState) -> Vec<EntityId> {
        self.enemy_flagged_parts(team, flag, &state.teams.present, state.rules.core_capture)
    }
    pub fn enemy_flagged_parts(
        &self,
        team: TeamId,
        flag: BlockFlag,
        present: &[TeamId],
        core_capture: bool,
    ) -> Vec<EntityId> {
        let present: Vec<TeamId> = if present.is_empty() {
            (0..=255).collect()
        } else {
            present.to_vec()
        };
        present
            .into_iter()
            .filter(|&enemy| enemy != team && (enemy != 0 || core_capture))
            .flat_map(|enemy| self.flagged(enemy, flag).iter().copied())
            .collect()
    }
    pub fn add_index(&mut self, world: &World, base: &Tile, bullets: &[BulletDefinition]) {
        self.add_index_with(world, base, bullets, None);
    }
    pub fn add_index_with(
        &mut self,
        world: &World,
        base: &Tile,
        bullets: &[BulletDefinition],
        detached: Option<&Building>,
    ) {
        self.process(world, base, bullets, detached);
        let block = world.resolve_block(&base.block);
        if block.size > 1 {
            for dx in 0..block.size {
                for dy in 0..block.size {
                    if let Some(tile) = world.tile(
                        base.x as i32 + dx + block.size_offset,
                        base.y as i32 + dy + block.size_offset,
                    ) {
                        self.add_ore_index(world, tile);
                    }
                }
            }
        } else {
            self.add_ore_index(world, base);
        }
    }
    pub fn add_ore_index(&mut self, world: &World, tile: &Tile) {
        let drop = Self::drop(world, tile);
        let wall_drop = Self::wall_drop(world, tile);
        if drop.is_none() && wall_drop.is_none() {
            return;
        }
        let (qx, qy) = (
            tile.x as usize / QUADRANT_SIZE as usize,
            tile.y as usize / QUADRANT_SIZE as usize,
        );
        let mut changed = false;
        let air = world.block_ref(crate::content::Blocks::AIR);
        if tile.block == air {
            if let Some(item) = drop.filter(|&item| (item as usize) < self.ores.len()) {
                let quadrant = self.ores[item as usize].get_or_insert_with(|| {
                    vec![vec![Vec::new(); self.quad_height]; self.quad_width]
                });
                if !quadrant[qx][qy].contains(&tile.pos()) {
                    quadrant[qx][qy].push(tile.pos());
                    changed |= self.all_ores[item as usize] == 0;
                    self.all_ores[item as usize] += 1;
                }
            }
            if let Some(item) = wall_drop {
                if let Some(quadrants) = &mut self.wall_ores[item as usize] {
                    if remove_unordered(&mut quadrants[qx][qy], tile.pos()) {
                        changed |= self.all_wall_ores[item as usize] == 1;
                        self.all_wall_ores[item as usize] -= 1;
                    }
                }
            }
        } else {
            if let Some(item) = wall_drop.filter(|&item| (item as usize) < self.wall_ores.len()) {
                let quadrant = self.wall_ores[item as usize].get_or_insert_with(|| {
                    vec![vec![Vec::new(); self.quad_height]; self.quad_width]
                });
                if !quadrant[qx][qy].contains(&tile.pos()) {
                    quadrant[qx][qy].push(tile.pos());
                    changed |= self.all_wall_ores[item as usize] == 0;
                    self.all_wall_ores[item as usize] += 1;
                }
            }
            if let Some(item) = drop.filter(|&item| (item as usize) < self.ores.len()) {
                if let Some(quadrants) = &mut self.ores[item as usize] {
                    if remove_unordered(&mut quadrants[qx][qy], tile.pos()) {
                        changed |= self.all_ores[item as usize] == 1;
                        self.all_ores[item as usize] -= 1;
                    }
                }
            }
        }
        if changed {
            self.update_present_ores();
        }
    }
    pub fn remove_index(&mut self, world: &World, tile: &Tile) {
        self.remove_index_with(world, tile, None);
    }
    pub fn remove_index_with(&mut self, world: &World, tile: &Tile, detached: Option<&Building>) {
        if let Some(id) = tile.build_id() {
            let building = resolve_building(world, id, detached);
            if building.tile_ref().object_id() != tile.object_id() {
                return;
            }
            let block = world.resolve_block(&tile.block);
            let (size, array) = block.indexed_flags();
            if size > 0 {
                for flag in array {
                    let flags = &mut self.flags[building.team as usize][*flag as usize];
                    if let Some(index) = flags.iter().position(|&value| value == id) {
                        flags.remove(index);
                    }
                }
            }
            self.team_indices.as_ref().unwrap()[building.team as usize]
                .borrow_mut()
                .remove(id, &building.block, block.unit_cap_modifier);
            if let Some(tree) = self.building_trees.get_mut(&building.team) {
                tree.remove(id, &mut |id| {
                    building_hitbox(world, resolve_building(world, id, detached))
                });
            }
            if let Some(tree) = self.turret_trees.get_mut(&building.team) {
                tree.remove(building);
            }
            if self.was_damaged.remove(&id) {
                remove_unordered(&mut self.damaged.get_mut()[building.team as usize], id);
            }
        }
    }
    pub fn remove_floor_index(&mut self, world: &World, tile: &Tile, previous: &ContentRef) {
        let (size, array) = world.resolve_block(previous).indexed_flags();
        if size == 0 || self.floor_flags.is_none() {
            return;
        }
        for flag in array {
            remove_unordered(
                &mut self.floor_flags.as_mut().unwrap()[*flag as usize],
                tile.pos(),
            );
        }
    }
    pub fn add_floor_index(&mut self, world: &World, tile: &Tile, floor: &ContentRef) {
        let (size, array) = world.resolve_block(floor).indexed_flags();
        if size == 0 || self.floor_flags.is_none() {
            return;
        }
        if !world.environment.should_index(world, tile, floor) {
            return;
        }
        for flag in array {
            self.floor_flags.as_mut().unwrap()[*flag as usize].push(tile.pos());
        }
    }
    pub fn notify_health_changed(&mut self, building: &Building) {
        let damaged = building.damaged();
        if damaged != self.was_damaged.contains(&building.id) {
            if damaged {
                self.was_damaged.insert(building.id);
                self.damaged.get_mut()[building.team as usize].push(building.id);
            } else {
                self.was_damaged.remove(&building.id);
                remove_unordered(
                    &mut self.damaged.get_mut()[building.team as usize],
                    building.id,
                );
            }
        }
    }
    pub fn damaged(&self, world: &World, team: TeamId) -> Vec<EntityId> {
        let mut damaged = self.damaged.borrow_mut();
        let list = &mut damaged[team as usize];
        let mut index = 0;
        while index < list.len() {
            if !world
                .buildings
                .get(&list[index])
                .is_some_and(Building::damaged)
            {
                list.swap_remove(index);
            } else {
                index += 1;
            }
        }
        list.clone()
    }
    pub fn find_closest_flag(
        &self,
        world: &World,
        x: f32,
        y: f32,
        team: TeamId,
        flag: BlockFlag,
    ) -> Option<EntityId> {
        closest(world, self.flagged(team, flag), x, y)
    }
    pub fn find_damaged(&self, world: &World, team: TeamId, x: f32, y: f32) -> Option<EntityId> {
        let mut result = None;
        let mut minimum = f32::MAX;
        // Units.findDamagedTile uses Seq.min(Floatf), which keeps the last tie.
        for id in self.damaged(world, team) {
            let building = &world.buildings[&id];
            let distance = Mathf::dst2(x, y, building.x, building.y);
            if distance <= minimum {
                minimum = distance;
                result = Some(id);
            }
        }
        result
    }
    pub fn find_closest_ore(
        &self,
        world: &World,
        x: f32,
        y: f32,
        item: ContentId,
    ) -> Option<TilePosition> {
        self.closest_ore(world, x, y, item, false)
    }
    pub fn find_closest_wall_ore(
        &self,
        world: &World,
        x: f32,
        y: f32,
        item: ContentId,
    ) -> Option<TilePosition> {
        self.closest_ore(world, x, y, item, true)
    }
    fn closest_ore(
        &self,
        world: &World,
        x: f32,
        y: f32,
        item: ContentId,
        wall: bool,
    ) -> Option<TilePosition> {
        let quadrants = (if wall { &self.wall_ores } else { &self.ores })
            .get(item as usize)?
            .as_ref()?;
        let mut best = None;
        let mut distance = 0.0;
        let air = world.block_ref(crate::content::Blocks::AIR);
        // The source compares only the first IntSeq tile of each quadrant.
        for column in quadrants {
            for tiles in column {
                if let Some(&position) = tiles.first() {
                    let tile = world.tile_at(position).unwrap();
                    if (tile.block != air) == wall {
                        let current = Mathf::dst2(x, y, tile.worldx(), tile.worldy());
                        if best.is_none() || current < distance {
                            best = Some(position);
                            distance = current;
                        }
                    }
                }
            }
        }
        best
    }
    fn process(
        &mut self,
        world: &World,
        tile: &Tile,
        bullets: &[BulletDefinition],
        detached: Option<&Building>,
    ) {
        if let Some(id) = tile.build_id() {
            let building = resolve_building(world, id, detached);
            if building.tile_ref().object_id() == tile.object_id() {
                let block = world.resolve_block(&tile.block);
                let (size, array) = block.indexed_flags();
                if size > 0 {
                    for flag in array {
                        self.flags[building.team as usize][*flag as usize].push(id);
                    }
                }
                self.team_indices.as_ref().unwrap()[building.team as usize]
                    .borrow_mut()
                    .process(id, &tile.block, block.unit_cap_modifier);
                if !self.active_teams.contains(&building.team) {
                    self.active_teams.push(building.team);
                }
                let tree = self.building_trees.entry(building.team).or_insert_with(|| {
                    QuadTree::new(Rect::new(0.0, 0.0, world.unit_width(), world.unit_height()))
                });
                tree.insert(id, &mut |id| {
                    building_hitbox(world, resolve_building(world, id, detached))
                });
                if block.attacks {
                    if let Some(range) = world.defense.range(building, bullets) {
                        self.turret_trees
                            .entry(building.team)
                            .or_insert_with(|| TurretQuadtree::new(world))
                            .insert(world, bullets, building, range, detached);
                    }
                }
                self.notify_health_changed(building);
            }
        }
        if let Some(present) = &mut self.blocks_present {
            let block = world.resolve_block(&tile.block);
            if !block.is_static() {
                present[world.resolve_block(&tile.floor).id as usize] = true;
                present[world.resolve_block(&tile.overlay).id as usize] = true;
            }
            if (block.id as usize) < present.len() {
                present[block.id as usize] = true;
            }
        }
    }
    pub fn each_block(
        &self,
        world: &World,
        team: Option<TeamId>,
        x: f32,
        y: f32,
        range: f32,
        predicate: impl Fn(&Building) -> bool,
    ) -> Vec<EntityId> {
        self.each_block_with(world, team, x, y, range, None, predicate)
    }
    pub fn each_block_with(
        &self,
        world: &World,
        team: Option<TeamId>,
        x: f32,
        y: f32,
        range: f32,
        detached: Option<&Building>,
        predicate: impl Fn(&Building) -> bool,
    ) -> Vec<EntityId> {
        let candidates = if let Some(team) = team {
            self.query_team_with(
                world,
                team,
                Rect::new(x - range, y - range, range * 2.0, range * 2.0),
                detached,
            )
        } else {
            self.active_teams
                .iter()
                .flat_map(|&team| {
                    self.query_team_with(
                        world,
                        team,
                        Rect::new(x - range, y - range, range * 2.0, range * 2.0),
                        detached,
                    )
                })
                .collect()
        };
        candidates
            .into_iter()
            .filter(|id| {
                let b = resolve_building(world, *id, detached);
                let block = world.resolve_block(&b.block);
                Mathf::within(x, y, b.x, b.y, range + block.size as f32 * 4.0)
                    && predicate(b)
                    && !block.privileged
            })
            .collect()
    }
    pub fn each_block_rect(
        &self,
        world: &World,
        team: TeamId,
        rect: Rect,
        predicate: impl Fn(&Building) -> bool,
    ) -> Vec<EntityId> {
        self.each_block_rect_with(world, team, rect, None, predicate)
    }
    pub fn each_block_rect_with(
        &self,
        world: &World,
        team: TeamId,
        rect: Rect,
        detached: Option<&Building>,
        predicate: impl Fn(&Building) -> bool,
    ) -> Vec<EntityId> {
        self.query_team_with(world, team, rect, detached)
            .into_iter()
            .filter(|id| {
                let b = resolve_building(world, *id, detached);
                predicate(b) && !world.resolve_block(&b.block).privileged
            })
            .collect()
    }
    pub fn all_buildings(&self, world: &World, x: f32, y: f32, range: f32) -> Vec<EntityId> {
        self.all_buildings_with(world, x, y, range, None)
    }
    pub fn all_buildings_with(
        &self,
        world: &World,
        x: f32,
        y: f32,
        range: f32,
        detached: Option<&Building>,
    ) -> Vec<EntityId> {
        self.active_teams
            .iter()
            .flat_map(|&team| {
                self.query_team_with(
                    world,
                    team,
                    Rect::new(x - range, y - range, range * 2.0, range * 2.0),
                    detached,
                )
            })
            .filter(|id| {
                let b = resolve_building(world, *id, detached);
                Mathf::within(
                    x,
                    y,
                    b.x,
                    b.y,
                    range + world.resolve_block(&b.block).size as f32 * 4.0,
                )
            })
            .collect()
    }
    pub fn find_tile(
        &self,
        world: &World,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        predicate: impl Fn(&Building) -> bool,
        use_priority: bool,
        source: Option<TeamId>,
    ) -> Option<EntityId> {
        self.find_tile_with(
            world,
            team,
            x,
            y,
            range,
            predicate,
            use_priority,
            source,
            None,
        )
    }
    pub fn find_tile_with(
        &self,
        world: &World,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        predicate: impl Fn(&Building) -> bool,
        use_priority: bool,
        source: Option<TeamId>,
        detached: Option<&Building>,
    ) -> Option<EntityId> {
        let mut result = None;
        let mut distance = 0.0;
        let mut priority = 0.0;
        for id in self.query_team_with(
            world,
            team,
            Rect::new(x - range, y - range, range * 2.0, range * 2.0),
            detached,
        ) {
            let building = resolve_building(world, id, detached);
            let block = world.resolve_block(&building.block);
            if !predicate(building) || (Some(building.team) != source && !block.targetable) {
                continue;
            }
            let current = Mathf::dst(x, y, building.x, building.y) - block.size as f32 * 4.0;
            if current < range
                && (result.is_none()
                    || (current < distance && (!use_priority || priority <= block.priority))
                    || (use_priority && priority < block.priority))
            {
                result = Some(id);
                distance = current;
                priority = block.priority;
            }
        }
        result
    }
    pub fn find_enemy_tile(
        &self,
        world: &World,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        core_capture: bool,
        priority: impl Fn(&Building) -> f32,
        predicate: impl Fn(&Building) -> bool,
        discovered: impl Fn(&Building) -> bool,
        source: Option<TeamId>,
    ) -> Option<EntityId> {
        self.find_enemy_tile_with(
            world, Some(team), x, y, range, core_capture, priority, predicate, discovered, source,
            None,
        )
    }
    pub fn find_enemy_tile_with(
        &self,
        world: &World,
        team: Option<TeamId>,
        x: f32,
        y: f32,
        range: f32,
        core_capture: bool,
        priority: impl Fn(&Building) -> f32,
        predicate: impl Fn(&Building) -> bool,
        discovered: impl Fn(&Building) -> bool,
        source: Option<TeamId>,
        detached: Option<&Building>,
    ) -> Option<EntityId> {
        let mut result = None;
        let mut distance = 0.0;
        let mut last_priority = 0.0;
        for &enemy in &self.active_teams {
            if Some(enemy) == team || (enemy == 0 && !core_capture) {
                continue;
            }
            if let Some(id) = self.find_tile_with(
                world,
                enemy,
                x,
                y,
                range,
                |b| predicate(b) && discovered(b),
                true,
                source,
                detached,
            ) {
                let b = resolve_building(world, id, detached);
                let current =
                    Mathf::dst(x, y, b.x, b.y) - world.resolve_block(&b.block).size as f32 * 4.0;
                let p = priority(b);
                if result.is_none()
                    || (current < distance && p >= last_priority)
                    || p > last_priority
                {
                    result = Some(id);
                    distance = current;
                    last_priority = p;
                }
            }
        }
        result
    }
    fn query_team(&self, world: &World, team: TeamId, rect: Rect) -> Vec<EntityId> {
        self.query_team_with(world, team, rect, None)
    }
    fn query_team_with(
        &self,
        world: &World,
        team: TeamId,
        rect: Rect,
        detached: Option<&Building>,
    ) -> Vec<EntityId> {
        match self.building_trees.get(&team) {
            Some(tree) => tree.intersect(rect, &mut |id| {
                building_hitbox(world, resolve_building(world, id, detached))
            }),
            None => Vec::new(),
        }
    }
}
fn resolve_building<'a>(
    world: &'a World,
    id: EntityId,
    detached: Option<&'a Building>,
) -> &'a Building {
    if let Some(building) = detached.filter(|building| building.id == id) {
        building
    } else {
        &world.buildings[&id]
    }
}
fn building_hitbox(world: &World, building: &Building) -> Rect {
    let size = world.resolve_block(&building.block).size as f32 * 8.0;
    Rect::new(building.x - size / 2.0, building.y - size / 2.0, size, size)
}
fn closest(world: &World, ids: &[EntityId], x: f32, y: f32) -> Option<EntityId> {
    ids.iter().copied().min_by(|a, b| {
        let a = &world.buildings[a];
        let b = &world.buildings[b];
        Mathf::dst2(x, y, a.x, a.y).total_cmp(&Mathf::dst2(x, y, b.x, b.y))
    })
}
fn remove_unordered<T: PartialEq>(values: &mut Vec<T>, value: T) -> bool {
    if let Some(index) = values.iter().position(|entry| *entry == value) {
        values.swap_remove(index);
        true
    } else {
        false
    }
}
