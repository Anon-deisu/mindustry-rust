// Source: core/src/mindustry/ai/BlockIndexer.java
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::math::{Mathf, Rect, geom::QuadTree},
    core::World,
    ctype::ContentRef,
    entities::{Unit, UnitWorld, bullet::BulletDefinition},
    game::{GameState, TeamBuildingIndices},
    world::{Building, BuildingRef, Tile, meta::BlockFlag},
};
use std::{cell::RefCell, collections::BTreeMap};

const QUADRANT_SIZE: i32 = 20;
type OreQuadrants = Vec<Vec<Vec<TilePosition>>>;

/// BlockIndexer.TurretQuadtree re-evaluates Ranged.range() on insert,
/// subdivision, query and removal. Changing ammo can change the fitting child.
struct TurretBounds<'a> {
    world: &'a World,
    bullets: &'a [BulletDefinition],
    detached: Option<&'a Building>,
    carriers: Option<(&'a UnitWorld, Option<&'a Unit>)>,
    firing: &'a BTreeMap<u64, Rect>,
}
impl TurretBounds<'_> {
    fn hitbox(building: &Building, range: f32) -> Rect {
        Rect::new(building.x - range, building.y - range, range * 2.0, range * 2.0)
    }
    fn get(&self, reference: &BuildingRef) -> Option<Rect> {
        if let Some(&bounds) = self.firing.get(&reference.object_id()) {
            return Some(bounds);
        }
        let world = self.world;
        if let Some(building) = self.detached
            .filter(|build| build.reference == *reference)
            .or_else(|| world.buildings.get(&reference.id())
                .filter(|build| build.reference == *reference))
        {
            return BlockIndexer::building_range(world, building, self.bullets)
                .map(|range| Self::hitbox(building, range));
        }

        // Arc QuadTree.remove follows the *current* rectangle. If the old
        // child still owns the reference, it follows the actual carried or
        // removed turret, not a new building that reused its numeric ID.
        let (units, detached_unit) = self.carriers.unwrap();
        let payload = detached_unit
            .and_then(|unit| crate::world::building_ref::find_in_unit(unit, reference))
            .or_else(|| world.building_ref_parts(units).find_payload(reference))
            .unwrap();
        let building = &payload.build;
        let range = if let Some(config) = world.defense.turrets.blocks.get(&building.block.object_id()) {
            let state = payload.defense.as_ref().unwrap().turret.as_ref().unwrap();
            state.range(&config.borrow(), building, self.bullets)
        } else {
            BlockIndexer::building_range(world, building, self.bullets)?
        };
        Some(Self::hitbox(building, range))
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
    damaged: RefCell<[Vec<BuildingRef>; 256]>,
    flags: Vec<Vec<Vec<BuildingRef>>>,
    floor_flags: Option<Vec<Vec<TilePosition>>>,
    active_teams: Vec<TeamId>,
    blocks_present: Option<Vec<bool>>,
    building_trees: BTreeMap<TeamId, QuadTree<BuildingRef>>,
    turret_trees: BTreeMap<TeamId, QuadTree<BuildingRef>>,
    firing_turrets: BTreeMap<u64, Rect>,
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
            flags: vec![vec![Vec::new(); BlockFlag::ALL.len()]; 256],
            floor_flags: None,
            active_teams: Vec::new(),
            blocks_present: None,
            building_trees: BTreeMap::new(),
            turret_trees: BTreeMap::new(),
            firing_turrets: BTreeMap::new(),
            team_indices: None,
        }
    }
}
impl BlockIndexer {
    /// LogicBuild implements Ranged independently of BaseTurretBuild. A
    /// processor can be flagged as a turret without being a defense block.
    pub(super) fn building_range(
        world: &World,
        building: &Building,
        bullets: &[BulletDefinition],
    ) -> Option<f32> {
        use crate::world::blocks::logic::runtime::LogicDefinition;
        if let Some(definition) = world.processors.definitions.get(&building.block.object_id()) {
            return match &*definition.borrow() {
                LogicDefinition::Processor(config) => Some(config.range),
                _ => None,
            };
        }
        world.defense.range(building, bullets)
    }

    /// TurretBuild is borrowed outside its map while executing a shot or an
    /// exploding consumer. Both can remove that same building synchronously.
    pub(crate) fn with_detached_turret<T>(
        world: &mut World,
        building: &mut Building,
        range: f32,
        run: impl FnOnce(&mut World, &mut Building) -> T,
    ) -> T {
        let key = building.object_id;
        world.block_indexer.firing_turrets.insert(key, TurretBounds::hitbox(building, range));
        let result = run(world, building);
        world.block_indexer.firing_turrets.remove(&key);
        result
    }
    pub fn bind_team_indices(&mut self, indices: TeamBuildingIndices) {
        self.team_indices = Some(indices);
    }
    pub fn world_loaded(&mut self, world: &World, bullets: &[BulletDefinition]) {
        // WorldLoadEvent clears the trees, not TeamData.buildings,
        // buildingTypes or unitCap. They belong to the Teams instance.
        *self = Self {
            team_indices: self.team_indices.take(),
            ..Self::default()
        };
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
            self.process(world, tile, bullets, None, None);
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
        tile.item_drop(world)
    }
    pub fn wall_drop(world: &World, tile: &Tile) -> Option<ContentId> {
        tile.wall_drop(world)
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
    pub fn team_buildings(&self, team: TeamId) -> Vec<BuildingRef> {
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
        team: TeamId,
        rect: Rect,
    ) -> Vec<BuildingRef> {
        self.query_team_with(world, team, rect, None)
    }
    pub fn any_building(&self, world: &World, team: TeamId, rectangle: Rect) -> bool {
        self.building_trees.get(&team).is_some_and(|tree| {
            tree.any(rectangle, &mut |reference| {
                building_hitbox(world, reference.placed(&world.buildings))
            })
        })
    }
    pub fn any_turret(
        &self,
        world: &World,
        bullets: &[BulletDefinition],
        units: &UnitWorld,
        detached: &Unit,
        team: TeamId,
        area: Rect,
    ) -> bool {
        let bounds = TurretBounds {
            world, bullets, detached: None, carriers: Some((units, Some(detached))),
            firing: &self.firing_turrets,
        };
        self.turret_trees
            .get(&team)
            .is_some_and(|tree| tree.any(area, &mut |reference| bounds.get(&reference).unwrap()))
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
    pub fn flagged(&self, team: TeamId, flag: BlockFlag) -> &[BuildingRef] {
        &self.flags[team as usize][flag as usize]
    }
    pub fn flagged_floors(&self, flag: BlockFlag) -> &[TilePosition] {
        &self.floor_flags.as_ref().unwrap()[flag as usize]
    }
    pub fn enemy_flagged(&self, team: TeamId, flag: BlockFlag, state: &GameState) -> Vec<BuildingRef> {
        self.enemy_flagged_parts(team, flag, &state.teams.present, state.rules.core_capture)
    }
    pub fn enemy_flagged_parts(
        &self,
        team: TeamId,
        flag: BlockFlag,
        present: &[TeamId],
        core_capture: bool,
    ) -> Vec<BuildingRef> {
        let present: Vec<TeamId> = if present.is_empty() {
            (0..=255).collect()
        } else {
            present.to_vec()
        };
        present
            .into_iter()
            .filter(|&enemy| enemy != team && (enemy != 0 || core_capture))
            .flat_map(|enemy| self.flagged(enemy, flag).iter().cloned())
            .collect()
    }
    pub fn add_index(&mut self, world: &World, base: &Tile, bullets: &[BulletDefinition]) {
        self.add_index_with(world, base, bullets, None, None);
    }
    pub fn add_index_with(
        &mut self,
        world: &World,
        base: &Tile,
        bullets: &[BulletDefinition],
        detached: Option<&Building>,
        carriers: Option<(&UnitWorld, Option<&Unit>)>,
    ) {
        self.process(world, base, bullets, detached, carriers);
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
    pub fn remove_index(&mut self, world: &World, tile: &Tile, bullets: &[BulletDefinition]) {
        self.remove_index_with(world, tile, bullets, None);
    }
    pub fn remove_index_with(
        &mut self,
        world: &World,
        tile: &Tile,
        bullets: &[BulletDefinition],
        detached: Option<&Building>,
    ) {
        if let Some(reference) = &tile.build {
            let building = resolve_building(world, reference, detached);
            if building.tile_ref().object_id() != tile.object_id() {
                return;
            }
            let block = world.resolve_block(&tile.block);
            let (size, array) = block.indexed_flags();
            if size > 0 {
                for flag in array {
                    let flags = &mut self.flags[building.team as usize][*flag as usize];
                    if let Some(index) = flags.iter().position(|value| value == reference) {
                        flags.remove(index);
                    }
                }
            }
            self.team_indices.as_ref().unwrap()[building.team as usize]
                .borrow_mut()
                .remove(&building.reference, &building.block, block.unit_cap_modifier);
            if let Some(tree) = self.building_trees.get_mut(&building.team) {
                tree.remove(reference.clone(), &mut |reference| {
                    building_hitbox(world, resolve_building(world, &reference, detached))
                });
            }
            if block.attacks {
                if let Some(tree) = self.turret_trees.get_mut(&building.team) {
                    let bounds = TurretBounds {
                        world, bullets, detached, carriers: None, firing: &self.firing_turrets,
                    };
                    tree.remove(building.object_ref(), &mut |reference| bounds.get(&reference).unwrap());
                }
            }
            if reference.was_damaged().replace(false) {
                remove_unordered(
                    &mut self.damaged.get_mut()[building.team as usize],
                    reference.clone(),
                );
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
        if damaged != building.reference.was_damaged().replace(damaged) {
            let list = &mut self.damaged.get_mut()[building.team as usize];
            if damaged {
                list.push(building.object_ref());
            } else {
                remove_unordered(list, building.object_ref());
            }
        }
    }
    pub fn damaged(
        &self,
        world: &World,
        units: &UnitWorld,
        team: TeamId,
        detached: Option<&Unit>,
    ) -> Vec<BuildingRef> {
        let mut damaged = self.damaged.borrow_mut();
        let list = &mut damaged[team as usize];
        let mut index = 0;
        while index < list.len() {
            let building = world.resolve_building_ref_with_detached(
                units, &list[index], &[], detached.as_slice(), &[],
            );
            if !building.damaged() {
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
    ) -> Option<BuildingRef> {
        self.flagged(team, flag)
            .iter()
            .min_by(|a, b| {
                let a = a.placed(&world.buildings);
                let b = b.placed(&world.buildings);
                Mathf::dst2(x, y, a.x, a.y).total_cmp(&Mathf::dst2(x, y, b.x, b.y))
            })
            .cloned()
    }
    pub fn find_damaged(
        &self,
        world: &World,
        units: &UnitWorld,
        team: TeamId,
        x: f32,
        y: f32,
        detached: Option<&Unit>,
    ) -> Option<BuildingRef> {
        let mut result = None;
        let mut minimum = f32::MAX;
        // Units.findDamagedTile uses Seq.min(Floatf), which keeps the last tie.
        for reference in self.damaged(world, units, team, detached) {
            let building = world.resolve_building_ref_with_detached(
                units, &reference, &[], detached.as_slice(), &[],
            );
            let distance = Mathf::dst2(x, y, building.x, building.y);
            if distance <= minimum {
                minimum = distance;
                result = Some(reference);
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
        carriers: Option<(&UnitWorld, Option<&Unit>)>,
    ) {
        if let Some(reference) = &tile.build {
            let building = resolve_building(world, reference, detached);
            if building.tile_ref().object_id() == tile.object_id() {
                let block = world.resolve_block(&tile.block);
                let (size, array) = block.indexed_flags();
                if size > 0 {
                    for flag in array {
                        self.flags[building.team as usize][*flag as usize].push(reference.clone());
                    }
                }
                self.team_indices.as_ref().unwrap()[building.team as usize]
                    .borrow_mut()
                    .process(&building.reference, &tile.block, block.unit_cap_modifier);
                if !self.active_teams.contains(&building.team) {
                    self.active_teams.push(building.team);
                }
                let tree = self.building_trees.entry(building.team).or_insert_with(|| {
                    QuadTree::new(Rect::new(0.0, 0.0, world.unit_width(), world.unit_height()))
                });
                tree.insert(reference.clone(), &mut |reference| {
                    building_hitbox(world, resolve_building(world, &reference, detached))
                });
                if block.attacks {
                    let bounds = TurretBounds {
                        world, bullets, detached, carriers, firing: &self.firing_turrets,
                    };
                    if let Some(current) = bounds.get(&building.reference) {
                        let tree = self.turret_trees.entry(building.team).or_insert_with(|| {
                            QuadTree::new(Rect::new(0.0, 0.0, world.unit_width(), world.unit_height()))
                        });
                        tree.insert(building.object_ref(), &mut |reference| {
                            if reference == building.reference {
                                current
                            } else {
                                bounds.get(&reference).unwrap()
                            }
                        });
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
            .filter(|reference| {
                let b = resolve_building(world, reference, detached);
                let block = world.resolve_block(&b.block);
                Mathf::within(x, y, b.x, b.y, range + block.size as f32 * 4.0)
                    && predicate(b)
                    && !block.privileged
            })
            .map(|reference| reference.id())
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
            .filter(|reference| {
                let b = resolve_building(world, reference, detached);
                predicate(b) && !world.resolve_block(&b.block).privileged
            })
            .map(|reference| reference.id())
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
            .filter(|reference| {
                let b = resolve_building(world, reference, detached);
                Mathf::within(
                    x,
                    y,
                    b.x,
                    b.y,
                    range + world.resolve_block(&b.block).size as f32 * 4.0,
                )
            })
            .map(|reference| reference.id())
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
        self.find_tile_ref(world, team, x, y, range, predicate, use_priority, source, detached)
            .map(|reference| reference.id())
    }
    fn find_tile_ref(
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
    ) -> Option<BuildingRef> {
        let mut result = None;
        let mut distance = 0.0;
        let mut priority = 0.0;
        for reference in self.query_team_with(
            world,
            team,
            Rect::new(x - range, y - range, range * 2.0, range * 2.0),
            detached,
        ) {
            let building = resolve_building(world, &reference, detached);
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
            if let Some(candidate) = self.find_tile_ref(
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
                let b = resolve_building(world, &candidate, detached);
                let current =
                    Mathf::dst(x, y, b.x, b.y) - world.resolve_block(&b.block).size as f32 * 4.0;
                let p = priority(b);
                if result.is_none()
                    || (current < distance && p >= last_priority)
                    || p > last_priority
                {
                    result = Some(candidate.id());
                    distance = current;
                    last_priority = p;
                }
            }
        }
        result
    }
    fn query_team_with(
        &self,
        world: &World,
        team: TeamId,
        rect: Rect,
        detached: Option<&Building>,
    ) -> Vec<BuildingRef> {
        match self.building_trees.get(&team) {
            Some(tree) => tree.intersect(rect, &mut |reference| {
                building_hitbox(world, resolve_building(world, &reference, detached))
            }),
            None => Vec::new(),
        }
    }
}
fn resolve_building<'a>(
    world: &'a World,
    reference: &BuildingRef,
    detached: Option<&'a Building>,
) -> &'a Building {
    if let Some(building) = detached.filter(|building| building.reference == *reference) {
        building
    } else {
        reference.placed(&world.buildings)
    }
}
fn building_hitbox(world: &World, building: &Building) -> Rect {
    let size = world.resolve_block(&building.block).size as f32 * 8.0;
    Rect::new(building.x - size / 2.0, building.y - size / 2.0, size, size)
}
fn remove_unordered<T: PartialEq>(values: &mut Vec<T>, value: T) -> bool {
    if let Some(index) = values.iter().position(|entry| *entry == value) {
        values.swap_remove(index);
        true
    } else {
        false
    }
}
