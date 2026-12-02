// Source: core/src/mindustry/core/World.java
// Source: core/src/mindustry/world/Tile.java
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    world::{
        Block, Building, TILE_SIZE, Tile, Tiles,
        blocks::{
            defense::runtime::DefenseRuntime, distribution::runtime::LogisticsRuntime,
            environment::Floor, logic::runtime::LogicRuntime,
            production::runtime::ProductionRuntime,
        },
        edges,
    },
};
use std::collections::{BTreeMap, BTreeSet};

/// The one authoritative tile grid and building store shared by simulation, rendering, and editor.
pub struct World {
    pub entity_free_queue:crate::entities::entity_pool::EntityFreeQueue<crate::entities::entity_pool::EntityPoolTask>,
    pub tiles: Tiles,
    pub buildings: BTreeMap<EntityId, Building>,
    pub block_indexer: crate::ai::BlockIndexer,
    /// Active BuildingComp membership: insertion order with EntityGroup swap removal.
    pub building_group: crate::entities::entity_group::EntityIdGroup,
    pub all_entities: crate::entities::entity_group::EntityIdGroup,
    building_updates_enabled: bool,
    pub blocks: Vec<Block>,
    pub floors: BTreeMap<ContentId, Floor>,
    pub static_walls: BTreeMap<ContentId, crate::world::blocks::environment::StaticWall>,
    pub environment:crate::world::blocks::environment::EnvironmentRuntime,
    pub item_count: usize,
    pub liquid_count: usize,
    pub items: Vec<crate::type_::Item>,
    pub liquids: Vec<crate::type_::Liquid>,
    pub unit_commands: Vec<crate::ai::unit_command::UnitCommand>,
    pub unit_stances: crate::ai::unit_stance::UnitStances,
    pub rng: crate::arc::math::Rand,
    pub default_team: TeamId,
    pub time: f32,
    pub timers:crate::arc::util::time::DelayQueue<crate::entities::simulation_timers::SimulationTask>,
    pub app_tasks: crate::arc::util::TaskQueue<crate::entities::application_tasks::ApplicationTask>,
    pub tile_changes: i32,
    pub floor_changes: i32,
    pub logistics: LogisticsRuntime,
    pub production: ProductionRuntime,
    pub defense: DefenseRuntime,
    pub processors: LogicRuntime,
    pub construction: crate::world::blocks::construct_block::ConstructRuntime,
    pub payloads:crate::world::blocks::payloads::PayloadRuntime,
    pub puddles: crate::entities::puddles::Puddles,
    pub fires: crate::entities::fires::Fires,
    generating: bool,
    invalid_map: bool,
    pub events: Vec<WorldEvent>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WorldEvent {
    LoadBegin,
    LoadEnd,
    Loaded,
    TileChanged(TilePosition),
    FloorChanged {
        tile: TilePosition,
        previous: ContentId,
        current: ContentId,
    },
    OverlayChanged {
        tile: TilePosition,
        previous: ContentId,
        current: ContentId,
    },
    BuildingRemoved(EntityId),
    BuildingDamaged {
        id: EntityId,
        damage: f32,
    },
}

impl World {
    pub fn new(blocks: Vec<Block>, item_count: usize, liquid_count: usize) -> Self {
        Self {
            tiles: Tiles::new(0, 0),
            entity_free_queue:crate::entities::entity_pool::EntityFreeQueue::default(),
            buildings: BTreeMap::new(),
            block_indexer: crate::ai::BlockIndexer::default(),
            building_group: crate::entities::entity_group::EntityIdGroup::new(),
            all_entities: crate::entities::entity_group::EntityIdGroup::new(),
            building_updates_enabled: true,
            blocks,
            floors: BTreeMap::new(),
            static_walls: BTreeMap::new(),
            environment:crate::world::blocks::environment::EnvironmentRuntime::default(),
            item_count,
            liquid_count,
            items: Vec::new(),
            liquids: Vec::new(),
            unit_commands: Vec::new(),
            unit_stances: crate::ai::unit_stance::UnitStances::default(),
            rng: crate::arc::math::Rand::new(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos() as i64,
            ),
            default_team: 1,
            time: 0.0,
            timers:crate::arc::util::time::DelayQueue::default(),
            app_tasks: crate::arc::util::TaskQueue::default(),
            tile_changes: 1,
            floor_changes: 1,
            logistics: LogisticsRuntime::default(),
            production: ProductionRuntime::default(),
            defense: DefenseRuntime::default(),
            processors: LogicRuntime::default(),
            construction: crate::world::blocks::construct_block::ConstructRuntime::default(),
            payloads:crate::world::blocks::payloads::PayloadRuntime::default(),
            puddles: crate::entities::puddles::Puddles::default(),
            fires: crate::entities::fires::Fires::default(),
            generating: false,
            invalid_map: false,
            events: Vec::new(),
        }
    }
    pub fn width(&self) -> i32 {
        self.tiles.width
    }
    pub fn height(&self) -> i32 {
        self.tiles.height
    }
    pub fn unit_width(&self) -> f32 {
        self.width() as f32 * TILE_SIZE
    }
    pub fn unit_height(&self) -> f32 {
        self.height() as f32 * TILE_SIZE
    }
    pub fn fog_radius(&self, id: EntityId) -> f32 {
        self.block(self.buildings[&id].block).fog_radius as f32
    }
    /// Map-border and static-wall darkness. Campaign polygon clipping additionally
    /// needs the active Sector geometry supplied by the campaign world loader.
    pub fn get_darkness(&self, x: i32, y: i32, rules: &crate::game::Rules) -> f32 {
        let mut dark = 0.0_f32;
        if rules.border_darkness {
            let distance = if rules.limit_map_area {
                (x - rules.limit_x)
                    .min(y - rules.limit_y)
                    .min(rules.limit_x + rules.limit_width - 1 - x)
                    .min(rules.limit_y + rules.limit_height - 1 - y)
            } else {
                x.min(y)
                    .min(self.width() - 1 - x)
                    .min(self.height() - 1 - y)
            };
            if distance <= 2 {
                dark = ((2 - distance) * 2) as f32;
            }
        }
        if let Some(tile) = self.tile(x, y) {
            if self.block(tile.block).is_darkened() {
                dark = dark.max(tile.data as f32);
            }
        }
        dark
    }
    /// Procedural campaign-sector polygon clipping from World.getDarkness.
    pub fn get_darkness_sector(&self, x: i32, y: i32, rules: &crate::game::Rules,
        sector: &crate::type_::Sector, planet: &crate::type_::Planet) -> f32 {
        use crate::arc::{math::{Angles, Mathf, Vec2, geom::Intersector}, util::noise::Noise};
        let mut dark = self.get_darkness(x, y, rules);
        if sector.preset.is_none() {
            let offset = sector.rect.rotation + 90.0;
            let angle = Angles::angle_between(x as f32, y as f32, (self.width() / 2) as f32, (self.height() / 2) as f32) + offset;
            let step = 360.0 / sector.tile.corners.len() as f32;
            let previous = Mathf::round_step(angle, step);
            let next = previous + step;
            let length = sector.get_size(planet) as f32 / 2.0;
            let mut from = Vec2::ZERO;
            let mut to = Vec2::ZERO;
            let mut position = Vec2::new((x - self.width() / 2) as f32, (y - self.height() / 2) as f32);
            from.trns(previous, length);
            to.trns(next, length);
            position.rotate(offset);
            let mut raw_distance = Intersector::distance_line_point(from, to, position) / Mathf::SQRT3 - 1.0;
            raw_distance += Noise::noise(x as f32, y as f32, 11.0, 7.0) + Noise::noise(x as f32, y as f32, 22.0, 15.0);
            let circle_distance = (raw_distance - (length - 5.0)) as i32;
            if circle_distance > 0 { dark = dark.max(circle_distance as f32); }
        }
        dark
    }
    pub fn block(&self, id: ContentId) -> &Block {
        &self.blocks[id as usize]
    }
    pub fn tile(&self, x: i32, y: i32) -> Option<&Tile> {
        self.tiles.get(x, y)
    }
    pub fn tile_mut(&mut self, x: i32, y: i32) -> Option<&mut Tile> {
        self.tiles.get_mut(x, y)
    }
    pub fn tile_at(&self, pos: TilePosition) -> Option<&Tile> {
        self.tiles.getp(pos)
    }
    pub fn tile_world(&self, x: f32, y: f32) -> Option<&Tile> {
        self.tile(Self::to_tile(x), Self::to_tile(y))
    }
    pub fn raw_tile(&self, x: i32, y: i32) -> &Tile {
        self.tiles.getn(x, y)
    }
    pub fn build(&self, x: i32, y: i32) -> Option<&Building> {
        self.tile(x, y)
            .and_then(|tile| tile.build)
            .and_then(|id| self.buildings.get(&id))
    }
    pub fn build_mut(&mut self, x: i32, y: i32) -> Option<&mut Building> {
        let id = self.tile(x, y)?.build?;
        self.buildings.get_mut(&id)
    }
    pub fn build_at(&self, pos: TilePosition) -> Option<&Building> {
        self.build((pos >> 16) as i16 as i32, pos as i16 as i32)
    }
    pub fn build_at_mut(&mut self, pos: TilePosition) -> Option<&mut Building> {
        self.build_mut((pos >> 16) as i16 as i32, pos as i16 as i32)
    }
    pub fn build_world(&self, x: f32, y: f32) -> Option<&Building> {
        self.build(Self::to_tile(x), Self::to_tile(y))
    }
    pub fn tile_building(&self, x: i32, y: i32) -> Option<&Tile> {
        let tile = self.tile(x, y)?;
        Some(if let Some(id) = tile.build {
            self.tile_at(self.buildings[&id].tile).unwrap()
        } else {
            tile
        })
    }
    pub fn nearby(&self, pos: TilePosition, direction: i32) -> Option<&Building> {
        let building = self.build_at(pos)?;
        let size = self.block(building.block).size;
        let (dx, dy) = match direction.rem_euclid(4) {
            0 => (size / 2 + 1, 0),
            1 => (0, size / 2 + 1),
            2 => (-(size + 1) / 2, 0),
            _ => (0, -(size + 1) / 2),
        };
        self.build(building.tile_x() + dx, building.tile_y() + dy)
    }
    pub fn solid(&self, x: i32, y: i32) -> bool {
        self.tile(x, y).is_none_or(|tile| {
            tile.solid(
                self.block(tile.block),
                self.block(tile.floor),
                tile.build
                    .is_some_and(|id| self.buildings[&id].check_solid()),
            )
        })
    }
    pub fn passable(&self, x: i32, y: i32) -> bool {
        self.tile(x, y)
            .is_some_and(|tile| tile.passable(self.block(tile.block), self.block(tile.floor)))
    }
    pub fn wall_solid(&self, x: i32, y: i32) -> bool {
        self.tile(x, y)
            .is_none_or(|tile| self.block(tile.block).solid)
    }
    pub fn wall_solid_full(&self, x: i32, y: i32) -> bool {
        self.tile(x, y).is_none_or(|tile| {
            let b = self.block(tile.block);
            b.solid && b.fills_tile
        })
    }
    pub fn is_accessible(&self, x: i32, y: i32) -> bool {
        !self.wall_solid(x, y - 1)
            || !self.wall_solid(x, y + 1)
            || !self.wall_solid(x - 1, y)
            || !self.wall_solid(x + 1, y)
    }
    pub fn is_generating(&self) -> bool {
        self.generating
    }
    pub fn set_generating(&mut self,generating:bool){self.generating=generating;}
    pub fn is_invalid_map(&self) -> bool {
        self.invalid_map
    }
    /// World.getQuadBounds uses Vars.finalWorldBounds (250 world units).
    pub fn get_quad_bounds(&self) -> crate::arc::math::Rect {
        const FINAL_WORLD_BOUNDS: f32 = 250.0;
        crate::arc::math::Rect::new(
            -FINAL_WORLD_BOUNDS,
            -FINAL_WORLD_BOUNDS,
            self.width() as f32 * TILE_SIZE + FINAL_WORLD_BOUNDS * 2.0,
            self.height() as f32 * TILE_SIZE + FINAL_WORLD_BOUNDS * 2.0,
        )
    }
    pub fn conv(coord: f32) -> f32 {
        coord / TILE_SIZE
    }
    pub fn unconv(coord: f32) -> f32 {
        coord * TILE_SIZE
    }
    pub fn to_tile(coord: f32) -> i32 {
        (coord / TILE_SIZE + 0.5).floor() as i32
    }
    pub fn pack_array(&self, x: i32, y: i32) -> i32 {
        x + y * self.width()
    }

    pub fn clear_buildings(&mut self) {
        let ids: Vec<_> = self.buildings.keys().copied().collect();
        for id in ids {
            self.remove_building(id);
        }
    }
    /// Tile.init only adds update-enabled buildings outside the editor.
    /// The map loader configures this when its GameState rules become available.
    pub fn set_building_updates_enabled(&mut self, enabled: bool) {
        if self.building_updates_enabled == enabled {
            return;
        }
        self.building_updates_enabled = enabled;
        self.building_group.clear();
        for building in self.buildings.values_mut() {
            if enabled && self.blocks[building.block as usize].update {
                building.update_group = Some(self.building_group.clone());
                if !building.sleeping {
                    self.building_group.add(building.id);
                }
            } else {
                building.update_group = None;
            }
        }
    }
    pub fn resize(&mut self, width: i32, height: i32) -> &mut Tiles {
        self.clear_buildings();
        if self.width() != width || self.height() != height {
            self.tiles = Tiles::new(width, height);
        }
        &mut self.tiles
    }
    pub fn begin_map_load(&mut self) {
        self.generating = true;
        self.events.push(WorldEvent::LoadBegin);
    }
    pub fn end_map_load(&mut self) {
        self.events.push(WorldEvent::LoadEnd);
        self.rebuild_proximity();
        self.add_darkness();
        self.generating = false;
        self.tile_changes = -1;
        self.floor_changes = -1;
        let mut indexer = std::mem::take(&mut self.block_indexer);
        indexer.world_loaded(self);
        self.block_indexer = indexer;
        self.events.push(WorldEvent::Loaded);
    }

    pub fn set_block(
        &mut self,
        x: i32,
        y: i32,
        block_id: ContentId,
        team: TeamId,
        rotation: i32,
    ) -> Option<EntityId> {
        self.set_block_with(x,y,block_id,team,rotation,None)
    }
    pub fn set_block_with(
        &mut self,
        x:i32,
        y:i32,
        block_id:ContentId,
        team:TeamId,
        rotation:i32,
        existing:Option<Building>,
    )->Option<EntityId>{
        let old = self.tiles.getn(x, y).build;
        if let Some(id) = old {
            let _ = self.take_building_for_change(id, Some(self.tiles.getn(x, y).pos()));
        }
        let block = &self.blocks[block_id as usize];
        let size = block.size;
        let offset = -(size - 1) / 2;
        let team = block.force_team.unwrap_or(team);
        let mut overlapping = BTreeSet::new();
        for dx in 0..size {
            for dy in 0..size {
                if let Some(tile) = self.tile(x + offset + dx, y + offset + dy) {
                    if let Some(id) = tile.build {
                        overlapping.insert(id);
                    }
                }
            }
        }
        for id in overlapping {
            self.remove_building(id);
        }
        let id = if self.blocks[block_id as usize].synthetic() {
            let block = &self.blocks[block_id as usize];
            let mut building=match existing{
                Some(mut building)=>{
                    if let Some(power)=&mut building.power{power.init=false;power.graph=crate::world::blocks::power::PowerGraph::new().id();}
                    building
                },
                None=>{
                    let id=crate::entities::entity_group::next_id();
                    let mut building=Building::new(block,team,(self.item_count,self.liquid_count),id);building.id=id;building
                }
            };
            let id=building.id;
            building.team=team;
            building.set_tile(self.tiles.getn(x, y), block, rotation.rem_euclid(4));
            if block.update && self.building_updates_enabled {
                building.update_group = Some(self.building_group.clone());
                self.building_group.add(id);
            }
            self.buildings.insert(id, building);
            Some(id)
        } else {
            None
        };
        for dx in 0..size {
            for dy in 0..size {
                if let Some(tile) = self.tiles.get_mut(x + offset + dx, y + offset + dy) {
                    tile.block = block_id;
                    tile.build = id;
                    tile.data = 0;
                }
            }
        }
        let position = self.tiles.getn(x, y).pos();
        if let Some(id) = id {
            self.logistics_created(position);
            self.production.created(id, block_id, position);
            self.defense.created(&self.buildings[&id]);
            self.payloads.created(id,block_id,self.buildings[&id].rotation);
            self.processors
                .created(id, block_id, self.blocks[block_id as usize].privileged);
        }
        if !self.generating {
            let mut indexer = std::mem::take(&mut self.block_indexer);
            indexer.add_index(self, self.tiles.getn(x, y));
            self.block_indexer = indexer;
            self.tile_changes = self.tile_changes.wrapping_add(1);
            self.events.push(WorldEvent::TileChanged(position));
            self.rebuild_proximity();
        }
        id
    }
    pub fn remove_building(&mut self, id: EntityId) {
        let _ = self.take_building(id);
    }
    /// Removes world membership while returning the unique building instance.
    pub fn take_building(&mut self, id: EntityId) -> Option<Building> {
        self.take_building_for_change(id, None)
    }
    fn take_building_for_change(&mut self, id: EntityId, changing: Option<TilePosition>) -> Option<Building> {
        let mut changed_tiles = Vec::new();
        if !self.generating {
            if let Some(building) = self.buildings.get(&id) {
                let block = self.block(building.block);
                for dx in 0..block.size { for dy in 0..block.size {
                    if let Some(tile) = self.tile(building.tile_x() + dx + block.size_offset, building.tile_y() + dy + block.size_offset) {
                        if Some(tile.pos()) != changing && tile.pos() != building.tile { changed_tiles.push(tile.pos()); }
                    }
                }}
                if Some(building.tile) != changing { changed_tiles.push(building.tile); }
                let mut indexer = std::mem::take(&mut self.block_indexer);
                indexer.remove_index(self, self.tile_at(building.tile).unwrap());
                self.block_indexer = indexer;
            }
        }
        self.payloads.states.remove(&id);
        self.building_group.remove(id);
        if let Some(building) = self.buildings.get(&id) {
            self.logistics_removed(building.tile);
        }
        if let Some(building) = self.buildings.get(&id) {
            self.defense.on_removed(building);
        }
        self.production.states.remove(&id);
        let processor_tile = self.buildings.get(&id).map(|building| building.tile);
        for linked in self.processors.removed(id) {
            if let Some(target) = self.buildings.get_mut(&linked) {
                if !target.enabled && target.last_disabler == processor_tile {
                    target.enabled = true;
                }
            }
        }
        if let Some(building) = self.buildings.remove(&id) {
            for tile in self.tiles.iter_mut() {
                if tile.build == Some(id) {
                    tile.block = 0;
                    tile.build = None;
                    tile.data = 0;
                }
            }
            for other in self.buildings.values_mut() {
                other.proximity.retain(|pos| *pos != building.tile);
                if let Some(power) = &mut other.power {
                    power.links.retain(|pos| *pos != building.tile);
                }
            }
            if !self.generating {
                let mut indexer = std::mem::take(&mut self.block_indexer);
                for position in changed_tiles { indexer.add_index(self, self.tile_at(position).unwrap()); }
                self.block_indexer = indexer;
            }
            self.events.push(WorldEvent::BuildingRemoved(id));
            Some(building)
        } else {
            None
        }
    }
    /// Raw building damage; bullet armor and rule multipliers are applied by the hit caller.
    pub fn damage_building(&mut self, id: EntityId, damage: f32) -> bool {
        let mut building = self.buildings.remove(&id).unwrap();
        let damage = self.defense.filter_damage(&building, damage);
        let destroyed = self.damage_detached_building(&mut building, damage);
        self.buildings.insert(id, building);
        if destroyed {
            self.remove_building(id);
        }
        destroyed
    }
    pub fn damage_detached_building(&mut self, building: &mut Building, damage: f32) -> bool {
        if building.dead {
            return false;
        }
        building.last_damage_time = self.time;
        building.health -= damage;
        self.block_indexer.notify_health_changed(building);
        self.events.push(WorldEvent::BuildingDamaged {
            id: building.id,
            damage,
        });
        if building.health <= 0.0 {
            building.dead = true;
        }
        building.dead
    }
    pub fn set_floor(&mut self, x: i32, y: i32, id: ContentId) {
        let tile = self.tiles.getn_mut(x, y);
        if tile.floor == id {
            return;
        }
        let previous = tile.floor;
        tile.floor = id;
        if !self.generating {
            let position = tile.pos();
            let mut indexer = std::mem::take(&mut self.block_indexer);
            let tile = self.tile_at(position).unwrap();
            indexer.remove_floor_index(self, tile, previous);
            indexer.add_floor_index(self, tile, id);
            self.block_indexer = indexer;
            self.floor_changes = self.floor_changes.wrapping_add(1);
            self.events.push(WorldEvent::FloorChanged {
                tile: position,
                previous,
                current: id,
            });
        }
    }
    pub fn set_overlay(&mut self, x: i32, y: i32, id: ContentId) {
        let tile = self.tiles.getn_mut(x, y);
        if tile.overlay == id {
            return;
        }
        let previous = tile.overlay;
        tile.overlay = id;
        if !self.generating {
            self.events.push(WorldEvent::OverlayChanged {
                tile: tile.pos(),
                previous,
                current: id,
            });
        }
    }
    pub fn rebuild_proximity(&mut self) {
        let mut updated = Vec::with_capacity(self.buildings.len());
        for (id, building) in &self.buildings {
            let mut proximity = Vec::new();
            for edge in edges::get_edges(self.block(building.block).size) {
                if let Some(other) =
                    self.build(building.tile_x() + edge.x, building.tile_y() + edge.y)
                {
                    if other.id != *id
                        && other.team == building.team
                        && !proximity.contains(&other.tile)
                    {
                        proximity.push(other.tile);
                    }
                }
            }
            updated.push((*id, proximity));
        }
        for (id, proximity) in updated {
            self.buildings.get_mut(&id).unwrap().proximity = proximity;
        }
        let positions: Vec<_> = self.buildings.values().map(|b| b.tile).collect();
        for position in positions {
            self.logistics_proximity_changed(position);
        }
    }

    pub fn add_darkness(&mut self) {
        const RADIUS: i8 = 4;
        let mut darkness: Vec<i8> = self
            .tiles
            .iter()
            .map(|tile| {
                if self.block(tile.block).is_darkened() {
                    RADIUS
                } else {
                    0
                }
            })
            .collect();
        let mut output = vec![0; darkness.len()];
        for _ in 0..RADIUS {
            for tile in &self.tiles {
                let index = tile.array(self.width());
                let smaller = [(1, 0), (0, 1), (-1, 0), (0, -1)]
                    .into_iter()
                    .any(|(dx, dy)| {
                        self.tile(tile.x as i32 + dx, tile.y as i32 + dy)
                            .is_some_and(|other| {
                                darkness[other.array(self.width())] < darkness[index]
                            })
                    });
                output[index] = (darkness[index] - i8::from(smaller)).max(0);
            }
            darkness.copy_from_slice(&output);
        }
        let width = self.width();
        let height = self.height();
        for tile in self.tiles.iter_mut() {
            let index = tile.array(width);
            if self.blocks[tile.block as usize].is_darkened() {
                tile.data = darkness[index];
            }
            if darkness[index] == RADIUS {
                let full = [(1, 0), (0, 1), (-1, 0), (0, -1)]
                    .into_iter()
                    .all(|(dx, dy)| {
                        let x = tile.x as i32 + dx;
                        let y = tile.y as i32 + dy;
                        x < 0
                            || y < 0
                            || x >= width
                            || y >= height
                            || darkness[(y * width + x) as usize] == RADIUS
                    });
                if full {
                    tile.data = RADIUS + 1;
                }
            }
        }
    }
    pub fn wall_darkness(&self, tile: &Tile) -> i8 {
        if !self.block(tile.block).is_darkened() {
            return 0;
        }
        let mut min = 5;
        for x in tile.x as i32 - 4..=tile.x as i32 + 4 {
            for y in tile.y as i32 - 4..=tile.y as i32 + 4 {
                if let Some(other) = self.tile(x, y) {
                    if !self.block(other.block).is_darkened() {
                        min = min.min((x - tile.x as i32).abs() + (y - tile.y as i32).abs());
                    }
                }
            }
        }
        (min - 1).max(0) as i8
    }
    pub fn raycast(
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        mut consumer: impl FnMut(i32, i32) -> bool,
    ) -> bool {
        let (mut x, mut y) = (x1, y1);
        let dx = (x2 - x).abs();
        let dy = (y2 - y).abs();
        let sx = if x < x2 { 1 } else { -1 };
        let sy = if y < y2 { 1 } else { -1 };
        let mut error = dx - dy;
        loop {
            if consumer(x, y) {
                return true;
            }
            if x == x2 && y == y2 {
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
    }
    pub fn raycast_no_diagonal(
        mut x: i32,
        mut y: i32,
        end_x: i32,
        end_y: i32,
        mut consumer: impl FnMut(i32, i32) -> bool,
    ) {
        let xd = (end_x - x).abs();
        let yd = -(end_y - y).abs();
        let xs = if x < end_x { 1 } else { -1 };
        let ys = if y < end_y { 1 } else { -1 };
        let mut error = xd + yd;
        loop {
            if consumer(x, y) || (x == end_x && y == end_y) {
                break;
            }
            if 2 * error - yd > xd - 2 * error {
                error += yd;
                x += xs;
            } else {
                error += xd;
                y += ys;
            }
        }
    }
}
