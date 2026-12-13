// Source: core/src/mindustry/ai/BlockIndexer.java
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::math::{Mathf, Rect, geom::QuadTree},
    core::{World, runtime_context::{BorrowedRangedState, BorrowedTurretState}},
    ctype::ContentRef,
    entities::{Unit, UnitWorld, bullet::BulletDefinition},
    game::{GameState, TeamBuildingIndices},
    world::{Building, BuildingRef, Tile, meta::BlockFlag},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashSet},
};

const QUADRANT_SIZE: i32 = 20;
type OreQuadrants = Vec<Vec<Vec<TilePosition>>>;

/// A borrowed view of the existing canonical owner slots. Spatial operations
/// resolve their stored BuildingRef through the same owner accessor as runtime
/// callbacks, including a detached carrier or a temporarily borrowed payload.
pub struct BuildingIndexContext<'a> {
    owners: crate::world::building_ref::BuildingRefParts<'a>,
    detached_buildings: &'a [&'a Building],
    detached_units: &'a [&'a crate::entities::Unit],
    detached_payloads: &'a [&'a crate::world::blocks::payloads::BuildingOwnedState],
}
impl<'a> BuildingIndexContext<'a> {
    pub fn new(world: &'a World, units: &'a crate::entities::UnitWorld) -> Self {
        Self {
            owners: world.building_ref_parts(units),
            detached_buildings: &[],
            detached_units: &[],
            detached_payloads: &[],
        }
    }
    pub fn with_detached(
        mut self,
        buildings: &'a [&'a Building],
        units: &'a [&'a crate::entities::Unit],
        payloads: &'a [&'a crate::world::blocks::payloads::BuildingOwnedState],
    ) -> Self {
        self.detached_buildings = buildings;
        self.detached_units = units;
        self.detached_payloads = payloads;
        self
    }
    fn resolve(&self, reference: &BuildingRef) -> &'a Building {
        self.owners.resolve(reference, self.detached_buildings, self.detached_units, self.detached_payloads)
    }
    fn find_payload(&self, reference: &BuildingRef) -> Option<&'a crate::world::blocks::payloads::BuildingOwnedState> {
        use crate::world::building_ref::find_in_build_payload;
        self.detached_payloads.iter()
            .find_map(|payload| find_in_build_payload(payload, reference))
            .or_else(|| self.owners.find_payload(reference))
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
    all_present_ores: Vec<ContentRef>,
    damaged: RefCell<[Vec<EntityId>; 256]>,
    was_damaged: HashSet<EntityId>,
    flags: Vec<Vec<Vec<EntityId>>>,
    floor_flags: Option<Vec<Vec<TilePosition>>>,
    active_teams: Vec<TeamId>,
    blocks_present: Option<Vec<bool>>,
    building_trees: BTreeMap<TeamId, QuadTree<BuildingRef>>,
    turret_trees: BTreeMap<TeamId, QuadTree<BuildingRef>>,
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
    pub fn world_loaded(
        &mut self,
        world: &World,
        context: &BuildingIndexContext<'_>,
        bullets: &[BulletDefinition],
        detached_turrets: &[BorrowedTurretState<'_>],
    ) {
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
            self.process(world, context, tile, bullets, detached_turrets);
            self.add_floor_index(world, tile, &tile.floor);
            let (qx, qy) = (
                tile.x as usize / QUADRANT_SIZE as usize,
                tile.y as usize / QUADRANT_SIZE as usize,
            );
            if tile.block == air {
                if let Some(item) =
                    Self::drop(world, tile).filter(|item| (item.id() as usize) < self.ores.len())
                {
                    let quadrant = self.ores[item.id() as usize].get_or_insert_with(|| {
                        vec![vec![Vec::new(); self.quad_height]; self.quad_width]
                    });
                    quadrant[qx][qy].push(tile.pos());
                    self.all_ores[item.id() as usize] += 1;
                }
            } else if let Some(item) =
                Self::wall_drop(world, tile).filter(|item| (item.id() as usize) < self.wall_ores.len())
            {
                let quadrant = self.wall_ores[item.id() as usize].get_or_insert_with(|| {
                    vec![vec![Vec::new(); self.quad_height]; self.quad_width]
                });
                quadrant[qx][qy].push(tile.pos());
                self.all_wall_ores[item.id() as usize] += 1;
            }
        }
        self.update_present_ores(world);
    }
    pub fn drop(world: &World, tile: &Tile) -> Option<ContentRef> {
        world
            .resolve_block(&tile.overlay)
            .item_drop.clone()
            .or_else(|| world.resolve_block(&tile.floor).item_drop.clone())
    }
    pub fn wall_drop(world: &World, tile: &Tile) -> Option<ContentRef> {
        let block = world.resolve_block(&tile.block);
        if !block.solid {
            return None;
        }
        block.item_drop.clone().or_else(|| {
            (world.floor(&tile.overlay).unwrap().wall_ore && !block.synthetic())
                .then(|| world.resolve_block(&tile.overlay).item_drop.clone())
                .flatten()
        })
    }
    fn update_present_ores(&mut self, world: &World) {
        self.all_present_ores = (0..self.ores.len())
            .filter(|&id| self.all_ores[id] > 0 || self.all_wall_ores[id] > 0)
            .map(|id| world.items.current_ref(id as ContentId))
            .collect();
    }
    pub fn all_present_ores(&self) -> &[ContentRef] {
        &self.all_present_ores
    }
    pub fn has_building_tree(&self, team: TeamId) -> bool {
        self.building_trees.contains_key(&team)
    }
    pub fn team_buildings(&self, _world: &World, team: TeamId) -> Vec<BuildingRef> {
        let Some(tree) = self.building_trees.get(&team) else {
            return Vec::new();
        };
        let mut objects = Vec::new();
        tree.get_objects(&mut objects);
        objects
    }
    pub fn intersect_team_buildings(
        &self,
        world: &World,
        context: &BuildingIndexContext<'_>,
        team: TeamId,
        rect: Rect,
    ) -> Vec<BuildingRef> {
        self.query_team(world, context, team, rect)
    }
    /// TeamData's live spatial trees are roots, not edges owned by a Building.
    pub(crate) fn visit_building_refs(&self, visit: &mut dyn FnMut(&BuildingRef)) {
        fn visit_tree(tree: &QuadTree<BuildingRef>, visit: &mut dyn FnMut(&BuildingRef)) {
            for reference in &tree.objects {
                visit(reference);
            }
            if !tree.leaf {
                for child in [tree.top_left(), tree.top_right(), tree.bottom_left(), tree.bottom_right()] {
                    visit_tree(child.unwrap(), visit);
                }
            }
        }
        for tree in self.building_trees.values() {
            visit_tree(tree, visit);
        }
    }
    pub fn any_building(&self, world: &World, context: &BuildingIndexContext<'_>, team: TeamId, rectangle: Rect) -> bool {
        !self.query_team(world, context, team, rectangle).is_empty()
    }
    /// BlockIndexer.TurretQuadtree reads Ranged.range for every hitbox query.
    pub fn any_turret(
        &self,
        world: &World,
        units: &UnitWorld,
        team: TeamId,
        rectangle: Rect,
        detached_unit: Option<&Unit>,
        bullets: &[BulletDefinition],
        detached_turrets: &[BorrowedTurretState<'_>],
    ) -> bool {
        let context = BuildingIndexContext::new(world, units)
            .with_detached(&[], detached_unit.as_slice(), &[]);
        self.turret_trees.get(&team).is_some_and(|tree| {
            tree.any(rectangle, &mut |reference| {
                turret_hitbox(world, &context, &reference, bullets, detached_turrets)
            })
        })
    }
    pub(crate) fn visit_turret_refs(&self, visitor: &mut dyn FnMut(&BuildingRef)) {
        for tree in self.turret_trees.values() {
            visit_turret_tree(tree, visitor);
        }
    }
    pub fn has_ore(&self, item: &ContentRef) -> bool {
        self.all_ores
            .get(item.id() as usize)
            .is_some_and(|&count| count > 0)
    }
    pub fn has_wall_ore(&self, item: &ContentRef) -> bool {
        self.all_wall_ores
            .get(item.id() as usize)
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
        self.enemy_flagged_parts(team, flag, &state.teams.present, state.rules.borrow().core_capture)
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
    pub fn add_index(
        &mut self,
        world: &World,
        context: &BuildingIndexContext<'_>,
        base: &Tile,
        bullets: &[BulletDefinition],
        detached_turrets: &[BorrowedTurretState<'_>],
    ) {
        self.process(world, context, base, bullets, detached_turrets);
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
            if let Some(item) = drop.filter(|item| (item.id() as usize) < self.ores.len()) {
                let quadrant = self.ores[item.id() as usize].get_or_insert_with(|| {
                    vec![vec![Vec::new(); self.quad_height]; self.quad_width]
                });
                if !quadrant[qx][qy].contains(&tile.pos()) {
                    quadrant[qx][qy].push(tile.pos());
                    changed |= self.all_ores[item.id() as usize] == 0;
                    self.all_ores[item.id() as usize] += 1;
                }
            }
            if let Some(item) = wall_drop {
                if let Some(quadrants) = &mut self.wall_ores[item.id() as usize] {
                    if remove_unordered(&mut quadrants[qx][qy], tile.pos()) {
                        changed |= self.all_wall_ores[item.id() as usize] == 1;
                        self.all_wall_ores[item.id() as usize] -= 1;
                    }
                }
            }
        } else {
            if let Some(item) = wall_drop.filter(|item| (item.id() as usize) < self.wall_ores.len()) {
                let quadrant = self.wall_ores[item.id() as usize].get_or_insert_with(|| {
                    vec![vec![Vec::new(); self.quad_height]; self.quad_width]
                });
                if !quadrant[qx][qy].contains(&tile.pos()) {
                    quadrant[qx][qy].push(tile.pos());
                    changed |= self.all_wall_ores[item.id() as usize] == 0;
                    self.all_wall_ores[item.id() as usize] += 1;
                }
            }
            if let Some(item) = drop.filter(|item| (item.id() as usize) < self.ores.len()) {
                if let Some(quadrants) = &mut self.ores[item.id() as usize] {
                    if remove_unordered(&mut quadrants[qx][qy], tile.pos()) {
                        changed |= self.all_ores[item.id() as usize] == 1;
                        self.all_ores[item.id() as usize] -= 1;
                    }
                }
            }
        }
        if changed {
            self.update_present_ores(world);
        }
    }
    pub fn remove_index(
        &mut self,
        world: &World,
        context: &BuildingIndexContext<'_>,
        tile: &Tile,
        bullets: &[BulletDefinition],
        detached_turrets: &[BorrowedTurretState<'_>],
    ) {
        self.remove_index_with(world, context, tile, bullets, detached_turrets);
    }
    pub fn remove_index_with(
        &mut self,
        world: &World,
        context: &BuildingIndexContext<'_>,
        tile: &Tile,
        bullets: &[BulletDefinition],
        detached_turrets: &[BorrowedTurretState<'_>],
    ) {
        if let Some(reference) = &tile.build {
            let building = context.resolve(reference);
            let id = building.id;
            if building.tile != tile.pos() {
                return;
            }
            for flag in &world.resolve_block(&tile.block).flags {
                let flags = &mut self.flags[building.team as usize][*flag as usize];
                if let Some(index) = flags.iter().position(|&value| value == id) {
                    flags.remove(index);
                }
            }
            self.team_indices.as_ref().unwrap()[building.team as usize]
                .borrow_mut()
                .remove(
                    id,
                    &building.block,
                    world.resolve_block(&tile.block).unit_cap_modifier,
                );
            if let Some(tree) = self.building_trees.get_mut(&building.team) {
                tree.remove(building.object_ref(), &mut |reference| {
                    building_hitbox(world, context.resolve(&reference))
                });
            }
            if world.resolve_block(&building.block).attacks {
                if let Some(tree) = self.turret_trees.get_mut(&building.team) {
                    tree.remove(building.object_ref(), &mut |reference| {
                        turret_hitbox(world, context, &reference, bullets, detached_turrets)
                    });
                }
            }
            if self.was_damaged.remove(&id) {
                remove_unordered(&mut self.damaged.get_mut()[building.team as usize], id);
            }
        }
    }
    pub fn remove_floor_index(&mut self, world: &World, tile: &Tile, previous: &ContentRef) {
        if self.floor_flags.is_none() {
            return;
        }
        for flag in &world.resolve_block(previous).flags {
            remove_unordered(
                &mut self.floor_flags.as_mut().unwrap()[*flag as usize],
                tile.pos(),
            );
        }
    }
    pub fn add_floor_index(&mut self, world: &World, tile: &Tile, floor: &ContentRef) {
        if world.resolve_block(floor).flags.is_empty() || self.floor_flags.is_none() {
            return;
        }
        if !world.environment.should_index(world, tile, floor) {
            return;
        }
        for flag in &world.resolve_block(floor).flags {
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
        item: &ContentRef,
    ) -> Option<TilePosition> {
        self.closest_ore(world, x, y, item, false)
    }
    pub fn find_closest_wall_ore(
        &self,
        world: &World,
        x: f32,
        y: f32,
        item: &ContentRef,
    ) -> Option<TilePosition> {
        self.closest_ore(world, x, y, item, true)
    }
    fn closest_ore(
        &self,
        world: &World,
        x: f32,
        y: f32,
        item: &ContentRef,
        wall: bool,
    ) -> Option<TilePosition> {
        let quadrants = (if wall { &self.wall_ores } else { &self.ores })
            .get(item.id() as usize)?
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
        context: &BuildingIndexContext<'_>,
        tile: &Tile,
        bullets: &[BulletDefinition],
        detached_turrets: &[BorrowedTurretState<'_>],
    ) {
        if let Some(reference) = &tile.build {
            let building = context.resolve(reference);
            let id = building.id;
            if building.tile == tile.pos() {
                for flag in &world.resolve_block(&tile.block).flags {
                    self.flags[building.team as usize][*flag as usize].push(id);
                }
                self.team_indices.as_ref().unwrap()[building.team as usize]
                    .borrow_mut()
                    .process(
                        reference,
                        &tile.block,
                        world.resolve_block(&tile.block).unit_cap_modifier,
                    );
                if !self.active_teams.contains(&building.team) {
                    self.active_teams.push(building.team);
                }
                let tree = self.building_trees.entry(building.team).or_insert_with(|| {
                    QuadTree::new(Rect::new(0.0, 0.0, world.unit_width(), world.unit_height()))
                });
                tree.insert(building.object_ref(), &mut |reference| {
                    building_hitbox(world, context.resolve(&reference))
                });
                if world.resolve_block(&tile.block).attacks
                    && ranged_range(world, context, building, bullets, detached_turrets).is_some()
                {
                    let tree = self.turret_trees.entry(building.team).or_insert_with(|| {
                        QuadTree::new(Rect::new(0.0, 0.0, world.unit_width(), world.unit_height()))
                    });
                    tree.insert(building.object_ref(), &mut |reference| {
                        turret_hitbox(world, context, &reference, bullets, detached_turrets)
                    });
                }
                self.notify_health_changed(building);
            }
        }
        if let Some(present) = &mut self.blocks_present {
            let block = world.resolve_block(&tile.block);
            if !block.is_static() {
                present[world.resolve_block(&tile.floor).id() as usize] = true;
                present[world.resolve_block(&tile.overlay).id() as usize] = true;
            }
            if (block.id() as usize) < present.len() {
                present[block.id() as usize] = true;
            }
        }
    }
    pub fn each_block(
        &self,
        world: &World,
        context: &BuildingIndexContext<'_>,
        team: Option<TeamId>,
        x: f32,
        y: f32,
        range: f32,
        predicate: impl Fn(&Building) -> bool,
    ) -> Vec<EntityId> {
        self.each_block_with(world, context, team, x, y, range, predicate)
    }
    pub fn each_block_with(
        &self,
        world: &World,
        context: &BuildingIndexContext<'_>,
        team: Option<TeamId>,
        x: f32,
        y: f32,
        range: f32,
        predicate: impl Fn(&Building) -> bool,
    ) -> Vec<EntityId> {
        let candidates = if let Some(team) = team {
            self.query_team_with(
                world,
                context,
                team,
                Rect::new(x - range, y - range, range * 2.0, range * 2.0),
            )
        } else {
            self.active_teams
                .iter()
                .flat_map(|&team| {
                    self.query_team_with(
                        world,
                        context,
                        team,
                        Rect::new(x - range, y - range, range * 2.0, range * 2.0),
                    )
                })
                .collect()
        };
        candidates
            .into_iter()
            .filter(|reference| {
                let b = context.resolve(reference);
                let block = world.resolve_block(&b.block);
                !block.privileged
                    && predicate(b)
                    && Mathf::within(x, y, b.x, b.y, range + block.size as f32 * 4.0)
            })
            .map(|reference| reference.current_id())
            .collect()
    }
    pub fn each_block_rect(
        &self,
        world: &World,
        context: &BuildingIndexContext<'_>,
        team: TeamId,
        rect: Rect,
        predicate: impl Fn(&Building) -> bool,
    ) -> Vec<EntityId> {
        self.each_block_rect_with(world, context, team, rect, predicate)
    }
    pub fn each_block_rect_with(
        &self,
        world: &World,
        context: &BuildingIndexContext<'_>,
        team: TeamId,
        rect: Rect,
        predicate: impl Fn(&Building) -> bool,
    ) -> Vec<EntityId> {
        self.query_team_with(world, context, team, rect)
            .into_iter()
            .filter(|reference| {
                let b = context.resolve(reference);
                !world.resolve_block(&b.block).privileged && predicate(b)
            })
            .map(|reference| reference.current_id())
            .collect()
    }
    pub fn all_buildings(&self, world: &World, context: &BuildingIndexContext<'_>, x: f32, y: f32, range: f32) -> Vec<EntityId> {
        self.active_teams
            .iter()
            .flat_map(|&team| {
                self.query_team(
                    world,
                    context,
                    team,
                    Rect::new(x - range, y - range, range * 2.0, range * 2.0),
                )
            })
            .filter(|reference| {
                let b = context.resolve(reference);
                Mathf::within(
                    x,
                    y,
                    b.x,
                    b.y,
                    range + world.resolve_block(&b.block).size as f32 * 4.0,
                )
            })
            .map(|reference| reference.current_id())
            .collect()
    }
    pub fn find_tile(
        &self,
        world: &World,
        context: &BuildingIndexContext<'_>,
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
            context,
            team,
            x,
            y,
            range,
            predicate,
            use_priority,
            source,
        )
    }
    pub fn find_tile_with(
        &self,
        world: &World,
        context: &BuildingIndexContext<'_>,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        predicate: impl Fn(&Building) -> bool,
        use_priority: bool,
        source: Option<TeamId>,
    ) -> Option<EntityId> {
        self.find_tile_ref_with(world, context, team, x, y, range, predicate, use_priority, source)
            .map(|reference| reference.current_id())
    }
    fn find_tile_ref_with(
        &self,
        world: &World,
        context: &BuildingIndexContext<'_>,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        predicate: impl Fn(&Building) -> bool,
        use_priority: bool,
        source: Option<TeamId>,
    ) -> Option<BuildingRef> {
        let mut result = None;
        let mut distance = 0.0;
        let mut priority = 0.0;
        for reference in self.query_team_with(
            world,
            context,
            team,
            Rect::new(x - range, y - range, range * 2.0, range * 2.0),
        ) {
            let building = context.resolve(&reference);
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
                result = Some(reference);
                distance = current;
                priority = block.priority;
            }
        }
        result
    }
    pub fn find_enemy_tile(
        &self,
        world: &World,
        context: &BuildingIndexContext<'_>,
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
        let mut result = None;
        let mut distance = 0.0;
        let mut last_priority = 0.0;
        for &enemy in &self.active_teams {
            if enemy == team || (enemy == 0 && !core_capture) {
                continue;
            }
            if let Some(reference) = self.find_tile_ref_with(
                world,
                context,
                enemy,
                x,
                y,
                range,
                |b| predicate(b) && discovered(b),
                true,
                source,
            ) {
                let b = context.resolve(&reference);
                let current = Mathf::dst(x, y, b.x, b.y) - world.resolve_block(&b.block).size as f32 * 4.0;
                let p = priority(b);
                if result.is_none()
                    || (current < distance && p >= last_priority)
                    || p > last_priority
                {
                    result = Some(reference.current_id());
                    distance = current;
                    last_priority = p;
                }
            }
        }
        result
    }
    fn query_team(&self, world: &World, context: &BuildingIndexContext<'_>, team: TeamId, rect: Rect) -> Vec<BuildingRef> {
        self.query_team_with(world, context, team, rect)
    }
    fn query_team_with(
        &self,
        world: &World,
        context: &BuildingIndexContext<'_>,
        team: TeamId,
        rect: Rect,
    ) -> Vec<BuildingRef> {
        match self.building_trees.get(&team) {
            Some(tree) => tree.intersect(rect, &mut |reference| {
                building_hitbox(world, context.resolve(&reference))
            }),
            None => Vec::new(),
        }
    }
}
fn building_hitbox(world: &World, building: &Building) -> Rect {
    let size = world.resolve_block(&building.block).size as f32 * 8.0;
    Rect::new(building.x - size / 2.0, building.y - size / 2.0, size, size)
}
fn ranged_range(
    world: &World,
    context: &BuildingIndexContext<'_>,
    building: &Building,
    bullets: &[BulletDefinition],
    detached_turrets: &[BorrowedTurretState<'_>],
) -> Option<f32> {
    use crate::world::blocks::{
        defense::runtime::{DefenseBlock, DefenseState},
        logic::runtime::LogicDefinition,
    };
    if let Some(definition) = world.processors.definitions.get(&building.block.object_id()) {
        if let LogicDefinition::Processor(config) = &*definition.borrow() {
            return Some(config.range);
        }
    }
    let payload = context.find_payload(&building.reference);
    if let Some(config) = world.defense.turrets.blocks.get(&building.block.object_id()) {
        if let Some(borrowed) = detached_turrets.iter().rev()
            .find(|borrowed| borrowed.building == building.reference)
        {
            let BorrowedRangedState::Turret(state) = borrowed.state else { unreachable!() };
            return Some(state.range(&config.borrow(), building, bullets));
        }
        let state = match payload {
            Some(payload) => payload.defense.as_ref().unwrap().turret.as_ref().unwrap(),
            None => &world.defense.turrets.states[&building.id],
        };
        return Some(state.range(&config.borrow(), building, bullets));
    }
    if let Some(definition) = world.defense.blocks.get(&building.block.object_id()) {
        if let DefenseBlock::Force(config) = &*definition.borrow() {
            if let Some(borrowed) = detached_turrets.iter().rev()
                .find(|borrowed| borrowed.building == building.reference)
            {
                let BorrowedRangedState::Force { phase_heat, radscl, .. } = borrowed.state else {
                    unreachable!()
                };
                return Some((config.radius + phase_heat * config.phase_radius_boost) * radscl);
            }
            let state = match payload {
                Some(payload) => payload.defense.as_ref().unwrap().defense.as_ref().unwrap(),
                None => &world.defense.states[&building.id],
            };
            let DefenseState::Force { phase_heat, radscl, .. } = state else {
                unreachable!()
            };
            return Some((config.radius + phase_heat * config.phase_radius_boost) * radscl);
        }
    }
    world.defense.range(building, bullets)
}
fn turret_hitbox(
    world: &World,
    context: &BuildingIndexContext<'_>,
    reference: &BuildingRef,
    bullets: &[BulletDefinition],
    detached_turrets: &[BorrowedTurretState<'_>],
) -> Rect {
    let building = context.resolve(reference);
    let range = ranged_range(world, context, building, bullets, detached_turrets).unwrap();
    Rect::new(building.x - range, building.y - range, range * 2.0, range * 2.0)
}
fn visit_turret_tree(tree: &QuadTree<BuildingRef>, visitor: &mut dyn FnMut(&BuildingRef)) {
    for reference in &tree.objects {
        visitor(reference);
    }
    if !tree.leaf {
        for child in [tree.top_left(), tree.top_right(), tree.bottom_left(), tree.bottom_right()] {
            visit_turret_tree(child.unwrap(), visitor);
        }
    }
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
