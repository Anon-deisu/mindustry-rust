// Source: core/src/mindustry/core/World.java
// Source: core/src/mindustry/world/Tile.java
// Source: core/src/mindustry/world/blocks/ConstructBlock.java
mod map_loader;
pub use map_loader::{CustomMapLoader, MapLoadContext, MapGenerator};
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    ctype::ContentRef,
    type_::{Item, Liquid},
    world::{
        Block, Building, TILE_SIZE, Tile, Tiles,
        blocks::{
            defense::runtime::DefenseRuntime, distribution::runtime::LogisticsRuntime,
            environment::Floor,
            logic::{LogicBlock, runtime::LogicRuntime},
            production::runtime::ProductionRuntime,
        },
        edges,
    },
};
use std::collections::{BTreeMap, BTreeSet};

/// Scalar rules read by World.getDarkness, including LogicBlock.checkForceDark.
#[derive(Clone, Copy, Debug)]
pub struct WorldMapBounds {
    pub border_darkness: bool,
    pub limit_map_area: bool,
    pub limit_x: i32,
    pub limit_y: i32,
    pub limit_width: i32,
    pub limit_height: i32,
    pub can_edit_privileged: bool,
}
impl From<&crate::game::Rules> for WorldMapBounds {
    fn from(rules: &crate::game::Rules) -> Self {
        Self {
            border_darkness: rules.border_darkness,
            limit_map_area: rules.limit_map_area,
            limit_x: rules.limit_x,
            limit_y: rules.limit_y,
            limit_width: rules.limit_width,
            limit_height: rules.limit_height,
            can_edit_privileged: LogicBlock::can_edit_privileged(rules),
        }
    }
}

/// The map's campaign geometry is also needed by placement and fog queries,
/// which borrow World and Rules without the rest of the content registry.
struct LoadedSector {
    key: crate::type_::SectorId,
    polygon: Option<(f32, usize, i32)>,
    legacy_launch_pads: bool,
}

/// The one authoritative tile grid and building store shared by simulation, rendering, and editor.
pub struct World {
    pub entity_free_queue:
        crate::entities::entity_pool::EntityFreeQueue<crate::entities::entity_pool::EntityPoolTask>,
    pub tiles: Tiles,
    pub cache_layers: crate::graphics::cache_layer::CacheLayers,
    pub buildings: BTreeMap<EntityId, Building>,
    /// Removed objects remain in their original complete state bundle while referenced.
    pub retired_buildings: BTreeMap<u64, crate::world::blocks::payloads::BuildPayload>,
    pub block_indexer: crate::ai::BlockIndexer,
    /// Active BuildingComp membership: insertion order with EntityGroup swap removal.
    pub building_group: crate::entities::entity_group::EntityIdGroup,
    pub pending_ambient: crate::audio::AmbientRegistrations,
    pub all_entities: crate::entities::all_group::AllGroup,
    pub collisions: crate::entities::entity_collisions::EntityCollisions,
    pub sync_entities: crate::entities::sync_group::SyncGroup,
    pub draw_entities: crate::entities::draw_group::DrawGroup,
    building_updates_enabled: bool,
    pub blocks: crate::world::BlockStore,
    pub color_mapper: crate::world::color_mapper::ColorMapper,
    pub environment: crate::world::blocks::environment::EnvironmentRuntime,
    pub item_count: usize,
    pub liquid_count: usize,
    pub items: Vec<Item>,
    pub liquids: Vec<Liquid>,
    // Removed patch content can outlive its loader slot through a script or mlog reference.
    retired_items: BTreeMap<u64, Item>,
    retired_liquids: BTreeMap<u64, Liquid>,
    pub unit_commands: Vec<crate::ai::unit_command::UnitCommand>,
    pub unit_stances: crate::ai::unit_stance::UnitStances,
    pub rng: crate::arc::math::Rand,
    pub default_team: TeamId,
    pub time: f32,
    pub timers:
        crate::arc::util::time::DelayQueue<crate::entities::simulation_timers::SimulationTask>,
    pub app_tasks: crate::arc::util::TaskQueue<crate::entities::application_tasks::ApplicationTask>,
    pub tile_changes: i32,
    pub floor_changes: i32,
    pub logistics: LogisticsRuntime,
    pub production: ProductionRuntime,
    pub defense: DefenseRuntime,
    pub processors: LogicRuntime,
    pub construction: crate::world::blocks::construct_block::ConstructRuntime,
    pub cargo: crate::world::blocks::units::CargoRuntime,
    pub payloads: crate::world::blocks::payloads::PayloadRuntime,
    pub puddles: crate::entities::puddles::Puddles,
    pub fires: crate::entities::fires::Fires,
    pub decals: crate::entities::decals::Decals,
    pub world_labels: crate::entities::world_labels::WorldLabels,
    generating: bool,
    invalid_map: bool,
    custom_map_loaders: std::collections::HashMap<crate::maps::map::MapRef, std::rc::Rc<CustomMapLoader>>,
    loaded_sector: Option<LoadedSector>,
    pub events: Vec<WorldEvent>,
    /// Listeners reached inside a detached entity update keep the original
    /// references until the host can borrow the complete Logic again.
    pub(crate) script_events: Vec<super::logic::LogicEvent>,
}

/// Tile.setBlock evaluates its supplier after the previous tile callbacks.
enum BuildingSupplier {
    Owned(crate::world::blocks::payloads::BuildPayload),
    Retained(crate::world::BuildingRef),
}

#[derive(Clone, Debug, PartialEq)]
pub enum WorldEvent {
    LoadBegin,
    LoadEnd,
    Loaded,
    TileChanged(TilePosition),
    FloorChanged {
        tile: TilePosition,
        previous: ContentRef,
        current: ContentRef,
    },
    OverlayChanged {
        tile: TilePosition,
        previous: ContentRef,
        current: ContentRef,
    },
    BuildingRemoved(EntityId),
    BuildingDamaged {
        id: EntityId,
        damage: f32,
    },
}

impl World {
    pub fn new(blocks: crate::world::BlockStore, item_count: usize, liquid_count: usize) -> Self {
        let air = blocks.current_ref(crate::content::Blocks::AIR);
        Self {
            tiles: Tiles::new(0, 0, air.clone()),
            cache_layers: crate::graphics::cache_layer::CacheLayers::init(),
            entity_free_queue: crate::entities::entity_pool::EntityFreeQueue::default(),
            buildings: BTreeMap::new(),
            retired_buildings: BTreeMap::new(),
            block_indexer: crate::ai::BlockIndexer::default(),
            building_group: crate::entities::entity_group::EntityIdGroup::new(),
            pending_ambient: Default::default(),
            all_entities: crate::entities::all_group::AllGroup::new(),
            collisions: crate::entities::entity_collisions::EntityCollisions::default(),
            sync_entities: crate::entities::sync_group::SyncGroup::new(),
            draw_entities: crate::entities::draw_group::DrawGroup::new(),
            building_updates_enabled: true,
            blocks,
            color_mapper: crate::world::color_mapper::ColorMapper::new(air),
            environment: crate::world::blocks::environment::EnvironmentRuntime::default(),
            item_count,
            liquid_count,
            items: Vec::new(),
            liquids: Vec::new(),
            retired_items: BTreeMap::new(),
            retired_liquids: BTreeMap::new(),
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
            timers: crate::arc::util::time::DelayQueue::default(),
            app_tasks: crate::arc::util::TaskQueue::default(),
            tile_changes: 1,
            floor_changes: 1,
            logistics: LogisticsRuntime::default(),
            production: ProductionRuntime::default(),
            defense: DefenseRuntime::default(),
            processors: LogicRuntime::default(),
            construction: crate::world::blocks::construct_block::ConstructRuntime::default(),
            cargo: crate::world::blocks::units::CargoRuntime::default(),
            payloads: crate::world::blocks::payloads::PayloadRuntime::default(),
            puddles: crate::entities::puddles::Puddles::default(),
            fires: crate::entities::fires::Fires::default(),
            decals: crate::entities::decals::Decals::default(),
            world_labels: crate::entities::world_labels::WorldLabels::default(),
            generating: false,
            invalid_map: false,
            custom_map_loaders: Default::default(),
            loaded_sector: None,
            events: Vec::new(),
            script_events: Vec::new(),
        }
    }
    pub fn width(&self) -> i32 {
        self.tiles.width
    }
    pub fn height(&self) -> i32 {
        self.tiles.height
    }
    /// World.isInMapArea: checks both the physical tile grid and the active
    /// map-area rectangle when it is enabled by the rules.
    pub fn is_in_map_area(&self, x: i32, y: i32, rules: &crate::game::Rules) -> bool {
        self.tiles.in_bounds(x, y)
            && (!rules.limit_map_area
                || (x >= rules.limit_x
                    && y >= rules.limit_y
                    && x <= rules.limit_x + rules.limit_width
                    && y <= rules.limit_y + rules.limit_height))
    }
    /// World.checkMapArea restores auto-reset blocks outside the previous
    /// rectangle, then runs each present building's normal allowUpdate check.
    pub fn check_map_area(
        &mut self,
        previous: crate::arc::math::Rect,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) {
        for &team in &frame.state.teams.present {
            let buildings = frame.state.teams.get(team).unwrap().buildings();
            for reference in buildings.iter() {
                let building = self.resolve_building_ref(units.world, reference, None);
                if !building.enabled
                    && self.blocks.resolve(&building.block).auto_reset_enabled
                    && !previous.contains(building.tile_x() as f32, building.tile_y() as f32)
                {
                    self.resolve_building_ref_mut(units.world, reference, None).enabled = true;
                }
                crate::world::blocks::defense::block_unit_world::check_allow_update(
                    self, units, frame, reference, None, None,
                );
            }
        }
    }
    pub fn unit_width(&self) -> f32 {
        self.width() as f32 * TILE_SIZE
    }
    pub fn unit_height(&self) -> f32 {
        self.height() as f32 * TILE_SIZE
    }
    pub fn fog_radius(
        &self,
        id: EntityId,
        combat: &crate::entities::CombatWorld,
        rules: &crate::game::Rules,
    ) -> f32 {
        self.building_fog_radius(&self.buildings[&id], combat, rules)
    }
    pub(crate) fn building_fog_radius(
        &self,
        building: &Building,
        combat: &crate::entities::CombatWorld,
        rules: &crate::game::Rules,
    ) -> f32 {
        let block = self.resolve_block(&building.block);
        self.defense
            .fog_radius(building, block, combat, rules)
            .unwrap_or(block.fog_radius as f32)
    }
    pub(crate) fn bind_sector(
        &mut self,
        rules: &crate::game::Rules,
        planets: &[crate::type_::Planet],
    ) {
        self.loaded_sector = rules.sector.map(|key| {
            let planet = &planets[key.planet as usize];
            let sector = planet.get_sector(key.id);
            LoadedSector {
                key,
                polygon: sector.preset.is_none().then(|| {
                    (sector.rect.rotation, sector.tile.corners.len(), sector.get_size(planet))
                }),
                legacy_launch_pads: planet.campaign_rules.legacy_launch_pads,
            }
        });
    }
    fn sector_for(&self, rules: &crate::game::Rules) -> Option<&LoadedSector> {
        self.loaded_sector.as_ref().filter(|sector| Some(sector.key) == rules.sector)
    }
    pub(crate) fn legacy_launch_pads(&self, rules: &crate::game::Rules) -> bool {
        self.sector_for(rules).is_some_and(|sector| sector.legacy_launch_pads)
    }
    pub fn get_darkness(&self, x: i32, y: i32, rules: &crate::game::Rules) -> f32 {
        match self.sector_for(rules).and_then(|sector| sector.polygon) {
            Some((rotation, sides, size)) => {
                self.get_darkness_polygon(x, y, rules, rotation, sides, size)
            }
            None => self.get_darkness_bounds(x, y, &WorldMapBounds::from(rules)),
        }
    }
    pub fn get_darkness_bounds(&self, x: i32, y: i32, rules: &WorldMapBounds) -> f32 {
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
            if self.tile_is_darkened(tile, rules.can_edit_privileged) {
                dark = dark.max(tile.data as f32);
            }
        }
        dark
    }
    /// Tile.isDarkened delegates to Block.isDarkened(tile), allowing dynamic
    /// environment blocks such as ColoredWall to inspect tile.extraData.
    fn tile_is_darkened(&self, tile: &Tile, can_edit_privileged: bool) -> bool {
        self.environment.is_darkened(tile).unwrap_or_else(|| {
            let block = self.resolve_block(&tile.block);
            if block.subclass.as_deref() == Some("LogicBlock") {
                block.solid
                    && ((!block.synthetic() && block.fills_tile)
                        || (block.privileged && !can_edit_privileged))
            } else {
                block.is_darkened()
            }
        })
    }
    /// Procedural campaign-sector polygon clipping from World.getDarkness.
    pub fn get_darkness_sector(
        &self,
        x: i32,
        y: i32,
        rules: &crate::game::Rules,
        sector: &crate::type_::Sector,
        planet: &crate::type_::Planet,
    ) -> f32 {
        if sector.preset.is_none() {
            self.get_darkness_polygon(
                x,
                y,
                rules,
                sector.rect.rotation,
                sector.tile.corners.len(),
                sector.get_size(planet),
            )
        } else {
            self.get_darkness_bounds(x, y, &WorldMapBounds::from(rules))
        }
    }
    /// Same campaign clipping calculation with only the immutable sector geometry.
    pub fn get_darkness_polygon(
        &self,
        x: i32,
        y: i32,
        rules: &crate::game::Rules,
        rotation: f32,
        sides: usize,
        sector_size: i32,
    ) -> f32 {
        self.get_darkness_polygon_bounds(
            x,
            y,
            &WorldMapBounds::from(rules),
            rotation,
            sides,
            sector_size,
        )
    }
    pub fn get_darkness_polygon_bounds(
        &self,
        x: i32,
        y: i32,
        rules: &WorldMapBounds,
        rotation: f32,
        sides: usize,
        sector_size: i32,
    ) -> f32 {
        use crate::arc::{
            math::{Angles, Mathf, Vec2, geom::Intersector},
            util::noise::Noise,
        };
        let mut dark = self.get_darkness_bounds(x, y, rules);
        {
            let offset = rotation + 90.0;
            let angle = Angles::angle_between(
                x as f32,
                y as f32,
                (self.width() / 2) as f32,
                (self.height() / 2) as f32,
            ) + offset;
            let step = 360.0 / sides as f32;
            let previous = Mathf::round_step(angle, step);
            let next = previous + step;
            let length = sector_size as f32 / 2.0;
            let mut from = Vec2::ZERO;
            let mut to = Vec2::ZERO;
            let mut position = Vec2::new(
                (x - self.width() / 2) as f32,
                (y - self.height() / 2) as f32,
            );
            from.trns(previous, length);
            to.trns(next, length);
            position.rotate(offset);
            let mut raw_distance =
                Intersector::distance_line_point(from, to, position) / Mathf::SQRT3 - 1.0;
            raw_distance += Noise::noise(x as f32, y as f32, 11.0, 7.0)
                + Noise::noise(x as f32, y as f32, 22.0, 15.0);
            let circle_distance = (raw_distance - (length - 5.0)) as i32;
            if circle_distance > 0 {
                dark = dark.max(circle_distance as f32);
            }
        }
        dark
    }
    pub fn block(&self, id: ContentId) -> &Block {
        self.blocks.current(id)
    }
    pub fn block_ref(&self, id: ContentId) -> crate::ctype::ContentRef {
        self.blocks.current_ref(id)
    }
    pub fn resolve_block(&self, reference: &crate::ctype::ContentRef) -> &Block {
        self.blocks.resolve(reference)
    }
    pub fn resolve_block_mut(&mut self, reference: &crate::ctype::ContentRef) -> &mut Block {
        self.blocks.resolve_mut(reference)
    }
    pub fn resolve_item(&self, reference: &ContentRef) -> &Item {
        match self.items.get(reference.id() as usize) {
            Some(item) if item.object_id() == reference.object_id() => item,
            _ => &self.retired_items[&reference.object_id()],
        }
    }
    pub fn resolve_item_mut(&mut self, reference: &ContentRef) -> &mut Item {
        match self.items.get_mut(reference.id() as usize) {
            Some(item) if item.object_id() == reference.object_id() => item,
            _ => self.retired_items.get_mut(&reference.object_id()).unwrap(),
        }
    }
    pub fn resolve_liquid(&self, reference: &ContentRef) -> &Liquid {
        match self.liquids.get(reference.id() as usize) {
            Some(liquid) if liquid.object_id() == reference.object_id() => liquid,
            _ => &self.retired_liquids[&reference.object_id()],
        }
    }
    pub fn resolve_liquid_mut(&mut self, reference: &ContentRef) -> &mut Liquid {
        match self.liquids.get_mut(reference.id() as usize) {
            Some(liquid) if liquid.object_id() == reference.object_id() => liquid,
            _ => self.retired_liquids.get_mut(&reference.object_id()).unwrap(),
        }
    }
    /// DataPatcher restores active ordinals. Move referenced originals out of
    /// the reusable suffix; each body owns one strong identity token itself.
    pub fn retire_resources(&mut self, item_count: usize, liquid_count: usize) {
        for item in self.items.drain(item_count..) {
            if item.reference_count() > 1 {
                self.retired_items.insert(item.object_id(), item);
            }
        }
        for liquid in self.liquids.drain(liquid_count..) {
            if liquid.reference_count() > 1 {
                self.retired_liquids.insert(liquid.object_id(), liquid);
            }
        }
    }
    pub(crate) fn sweep_retired_resources(&mut self) {
        self.retired_items.retain(|_, item| item.reference_count() > 1);
        self.retired_liquids.retain(|_, liquid| liquid.reference_count() > 1);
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
    pub fn floor_at(&self, x: i32, y: i32) -> ContentRef {
        self.tile(x, y).map_or_else(
            || self.block_ref(crate::content::Blocks::AIR),
            |tile| tile.floor.clone(),
        )
    }
    pub fn floor_world(&self, x: f32, y: f32) -> ContentRef {
        self.floor_at(Self::to_tile(x), Self::to_tile(y))
    }

    /// Resolve a retained Tile object identity after resize/move. Coordinates
    /// are mutable Java fields, so script handles must retain object identity.
    pub fn tile_object(&self, object_id: u64) -> Option<&Tile> {
        self.tiles
            .array
            .iter()
            .chain(self.tiles.retired.values())
            .find(|tile| tile.object_id() == object_id)
            .or_else(|| (self.tiles.empty().object_id() == object_id).then(|| self.tiles.empty()))
    }
    pub fn empty_tile_ref(&self) -> crate::world::TileRef {
        self.tiles.empty_ref()
    }
    pub fn resolve_tile(&self, reference: &crate::world::TileRef) -> &Tile {
        self.tiles.resolve(reference)
    }
    pub fn resolve_tile_mut(&mut self, reference: &crate::world::TileRef) -> &mut Tile {
        self.tiles.resolve_mut(reference)
    }
    pub fn tile_ref_at(&self, position: TilePosition) -> Option<crate::world::TileRef> {
        self.tile_at(position).map(Tile::object_ref)
    }
    pub fn current_build_ref(&self, position: TilePosition) -> Option<crate::world::BuildingRef> {
        self.tile_at(position).and_then(|tile| tile.build.clone())
    }
    pub fn tile_build_ref(
        &self,
        reference: &crate::world::TileRef,
    ) -> Option<crate::world::BuildingRef> {
        self.resolve_tile(reference).build.clone()
    }
    pub fn building_is_valid(&self, building: &Building) -> bool {
        !building.dead
            && self.resolve_tile(building.tile_ref()).build.as_ref() == Some(&building.reference)
    }
    pub fn raw_tile(&self, x: i32, y: i32) -> &Tile {
        self.tiles.getn(x, y)
    }
    pub fn build(&self, x: i32, y: i32) -> Option<&Building> {
        self.tile(x, y)
            .and_then(|tile| tile.build_id())
            .and_then(|id| self.buildings.get(&id))
    }
    pub fn build_mut(&mut self, x: i32, y: i32) -> Option<&mut Building> {
        let id = self.tile(x, y)?.build_id()?;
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
        Some(if let Some(id) = tile.build_id() {
            self.resolve_tile(self.buildings[&id].tile_ref())
        } else {
            tile
        })
    }
    pub fn nearby(&self, pos: TilePosition, direction: i32) -> Option<&Building> {
        let building = self.build_at(pos)?;
        let size = self.resolve_block(&building.block).size;
        let distance = size / 2 + 1;
        let (dx, dy) = match direction.rem_euclid(4) {
            0 => (distance, 0),
            1 => (0, distance),
            2 => (-distance, 0),
            _ => (0, -distance),
        };
        self.build(building.tile_x() + dx, building.tile_y() + dy)
    }
    /// Tile.solid and pathfinding dispatch checkSolid on the same live building.
    pub fn building_solid(&self, building: &Building) -> bool {
        if let Some(construction) = self.construction.states.get(&building.id) {
            return construction.check_solid(&self.blocks);
        }
        self.defense
            .check_solid(building)
            .unwrap_or_else(|| building.check_solid())
    }
    pub fn solid(&self, x: i32, y: i32) -> bool {
        self.tile(x, y).is_none_or(|tile| {
            tile.solid(
                self.resolve_block(&tile.block),
                self.resolve_block(&tile.floor),
                tile.build_id()
                    .is_some_and(|id| self.building_solid(&self.buildings[&id])),
            )
        })
    }
    pub fn passable(&self, x: i32, y: i32) -> bool {
        self.tile(x, y).is_some_and(|tile| {
            tile.passable(
                self.resolve_block(&tile.block),
                self.resolve_block(&tile.floor),
            )
        })
    }
    pub fn wall_solid(&self, x: i32, y: i32) -> bool {
        self.tile(x, y)
            .is_none_or(|tile| self.resolve_block(&tile.block).solid)
    }
    pub fn wall_solid_full(&self, x: i32, y: i32) -> bool {
        self.tile(x, y).is_none_or(|tile| {
            let b = self.resolve_block(&tile.block);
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
    pub fn set_generating(&mut self, generating: bool) {
        self.generating = generating;
    }
    pub fn is_invalid_map(&self) -> bool {
        self.invalid_map
    }
    pub fn set_invalid_map(&mut self, invalid: bool) {
        self.invalid_map = invalid;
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
        // Math.round(float) rounds ties toward positive infinity without first
        // rounding a float one ulp below 0.5 up to the next whole number.
        (f64::from(coord / TILE_SIZE) + 0.5).floor() as i32
    }
    pub fn pack_array(&self, x: i32, y: i32) -> i32 {
        x + y * self.width()
    }

    pub fn clear_buildings(&mut self) {
        // World.clearBuildings walks tiles, including multiblock proxies;
        // virtual remove changes membership and render resources, not tile contents.
        let ids: Vec<_> = self
            .tiles
            .iter()
            .filter_map(|tile| tile.build_id())
            .collect();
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
            if enabled && self.blocks.resolve(&building.block).update {
                building.update_group = Some(self.building_group.clone());
                if !building.sleeping {
                    self.building_group.add(building.id);
                    if let Some(power) = &building.power {
                        self.logistics
                            .graphs
                            .get_mut(&power.graph)
                            .unwrap()
                            .check_add(&self.logistics.power_graph_group);
                    }
                    if !building.added {
                        building.added = true;
                        self.processors.added(building.id);
                    }
                }
            } else {
                building.update_group = None;
                if building.added {
                    self.processors.remove_render_state(building.id);
                }
                building.added = false;
            }
        }
    }
    pub fn resize(&mut self, width: i32, height: i32) -> &mut Tiles {
        self.clear_buildings();
        if self.width() != width || self.height() != height {
            // Replacing the grid releases tile ownership, not references held
            // by Control or other objects. Membership removal has run above;
            // do not invoke Tile.remove or pickup callbacks here.
            let buildings = std::mem::take(&mut self.buildings);
            for (_, building) in buildings {
                self.finish_removed_building(building);
            }
            self.tiles.replace_grid(width, height);
        }
        &mut self.tiles
    }
    /// World.Context.create replaces the grid entry without removing the old
    /// Tile or invoking its Building lifecycle. Map loading has already removed
    /// group membership through resize; retain the original complete body once
    /// when its first center/proxy grid entry is replaced.
    pub(crate) fn create_map_tile(&mut self, index: usize, floor: ContentId, overlay: ContentId) {
        let previous = self.tiles.geti(index).build_id();
        if let Some(building) = previous.and_then(|id| self.buildings.remove(&id)) {
            self.finish_removed_building(building);
        }
        let x = index as i32 % self.width();
        let y = index as i32 / self.width();
        self.tiles.seti(
            index,
            Tile::with_blocks(
                x,
                y,
                self.block_ref(floor),
                self.block_ref(overlay),
                self.block_ref(crate::content::Blocks::AIR),
            ),
        );
    }
    pub fn begin_map_load(&mut self) {
        self.events.clear();
        self.loaded_sector = None;
        self.generating = true;
        self.events.push(WorldEvent::LoadBegin);
    }
    pub(crate) fn fire_map_load_end(
        &mut self,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        self.bind_sector(&frame.state.rules, frame.services.planets);
        self.events.push(WorldEvent::LoadEnd);
        frame.fire_event(
            self,
            access,
            &mut crate::game::event_type::WorldLoadEndEvent,
            None,
            None,
        )
    }
    pub(crate) fn finish_map_load(
        &mut self,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        // Source iterates every tile, including multiblock proxies, while the
        // world is still generating. Core registration belongs to these calls.
        for index in 0..self.tiles.array.len() {
            let tile = self.tiles.geti(index);
            if let Some(legacy) = self.blocks.resolve(&tile.block).legacy.clone() {
                let reference = tile.object_ref();
                legacy.remove_self(self, &reference, combat, access, frame)?;
                continue;
            }
            if let Some(id) = self.tiles.geti(index).build_id() {
                self.update_building_proximity_with_context(id, combat, access, frame)?;
            }
        }
        self.add_darkness_with_rules(&frame.state.rules);
        self.generating = false;
        self.tile_changes = -1;
        self.floor_changes = -1;
        for id in self.building_group.copy() {
            let reference = self.buildings[&id].object_ref();
            crate::world::blocks::defense::block_unit_world::check_allow_update(
                self, access, frame, &reference, None, None,
            );
        }
        let mut indexer = std::mem::take(&mut self.block_indexer);
        indexer.world_loaded(self, &combat.bullet_types);
        self.block_indexer = indexer;
        // BlockIndexer is registered before the other WorldLoadEvent listeners.
        for team in 0..=255u8 {
            let data = frame.state.teams.get_mut(team);
            if frame.state.rules.teams.get(team).prebuild_ai && data.has_core() {
                crate::ai::types::PrebuildAI::sort_plans(&mut data.plans.borrow_mut(), self);
            }
        }
        self.events.push(WorldEvent::Loaded);
        frame.fire_combat_event(
            self,
            access,
            combat,
            &mut crate::game::event_type::WorldLoadEvent,
            None,
            None,
            None,
        )
    }

    // Source: core/src/mindustry/entities/comp/BuildingComp.java (init/created)
    /// Tile.setBlock, with the application's canonical services at created().
    pub fn set_block(
        &mut self,
        x: i32,
        y: i32,
        block: ContentId,
        team: TeamId,
        rotation: i32,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<Option<EntityId>> {
        let block = self.block_ref(block);
        self.set_block_ref(x, y, block, team, rotation, combat, access, frame)
    }
    /// Original-object placement entry for retained Tile, Building and payload definitions.
    pub fn set_block_ref(
        &mut self,
        x: i32,
        y: i32,
        block: ContentRef,
        team: TeamId,
        rotation: i32,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<Option<EntityId>> {
        self.set_block_with(x, y, block, team, rotation, None, combat, access, frame)
    }
    pub fn set_block_live(
        &mut self,
        x: i32,
        y: i32,
        block: ContentId,
        team: TeamId,
        rotation: i32,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<Option<EntityId>> {
        self.set_block(x, y, block, team, rotation, combat, access, frame)
    }
    /// Tile.setBlock while the updating builder is borrowed outside UnitWorld.
    pub fn set_block_with_detached(
        &mut self,
        x: i32,
        y: i32,
        block: ContentRef,
        team: TeamId,
        rotation: i32,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<EntityId>> {
        self.change_block(
            x,
            y,
            block,
            team,
            rotation,
            None,
            true,
            combat,
            access,
            frame,
            detached_unit,
        )
    }
    /// Structural writes used by static map generation. Runtime changes,
    /// including replacing a building with air, use set_block with its frame.
    pub fn set_block_static(
        &mut self,
        x: i32,
        y: i32,
        block: ContentRef,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        assert!(!self.resolve_block(&block).has_building());
        // Tile.setBlock still removes the old Building while generating; only
        // its changed events/proximity-add phase are suppressed by that flag.
        self.set_block_ref(
            x,
            y,
            block,
            crate::game::team::DERELICT,
            0,
            combat,
            access,
            frame,
        )?;
        Ok(())
    }
    pub fn set_block_editor(
        &mut self,
        x: i32,
        y: i32,
        block: ContentRef,
        team: TeamId,
        rotation: i32,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<Option<EntityId>> {
        self.change_block(
            x, y, block, team, rotation, None, false, combat, access, frame, None,
        )
    }
    pub fn set_block_with(
        &mut self,
        x: i32,
        y: i32,
        block: ContentRef,
        team: TeamId,
        rotation: i32,
        existing: Option<crate::world::blocks::payloads::BuildPayload>,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<Option<EntityId>> {
        self.change_block(
            x,
            y,
            block,
            team,
            rotation,
            existing.map(BuildingSupplier::Owned),
            true,
            combat,
            access,
            frame,
            None,
        )
    }
    /// Reuses the original body at Tile.setBlock's supplier call. Until then
    /// lifecycle callbacks resolve the body in the canonical retired store.
    pub fn set_block_from_ref(
        &mut self,
        x: i32,
        y: i32,
        block: ContentRef,
        team: TeamId,
        rotation: i32,
        reference: &crate::world::BuildingRef,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<Option<EntityId>> {
        self.change_block(
            x,
            y,
            block,
            team,
            rotation,
            Some(BuildingSupplier::Retained(reference.clone())),
            true,
            combat,
            access,
            frame,
            None,
        )
    }
    fn change_block(
        &mut self,
        x: i32,
        y: i32,
        block_ref: ContentRef,
        team: TeamId,
        rotation: i32,
        existing: Option<BuildingSupplier>,
        should_add: bool,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<EntityId>> {
        let original_tile = self.tiles.getn(x, y).object_ref();
        self.change_block_original(
            original_tile,
            block_ref,
            team,
            rotation,
            existing,
            should_add,
            combat,
            access,
            frame,
            detached_unit,
        )
    }
    pub fn set_block_editor_on_tile(
        &mut self,
        tile: &crate::world::TileRef,
        block: ContentRef,
        team: TeamId,
        rotation: i32,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<Option<EntityId>> {
        self.change_block_original(
            tile.clone(),
            block,
            team,
            rotation,
            None,
            false,
            combat,
            access,
            frame,
            None,
        )
    }
    pub fn set_block_on_tile(
        &mut self,
        tile: &crate::world::TileRef,
        block: ContentRef,
        team: TeamId,
        rotation: i32,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<EntityId>> {
        self.change_block_original(
            tile.clone(),
            block,
            team,
            rotation,
            None,
            true,
            combat,
            access,
            frame,
            detached_unit,
        )
    }
    fn change_block_original(
        &mut self,
        original_tile: crate::world::TileRef,
        block_ref: ContentRef,
        team: TeamId,
        rotation: i32,
        existing: Option<BuildingSupplier>,
        should_add: bool,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        mut detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<EntityId>> {
        use crate::game::event_type::{TileChangeEvent, TilePreChangeEvent};
        use crate::world::blocks::defense::block_unit_world;
        use crate::world::blocks::distribution::runtime::LogisticsBlock;
        use crate::world::blocks::storage::core_lifecycle;

        self.resolve_tile_mut(&original_tile).changing = true;
        let team = self.blocks.resolve(&block_ref).force_team.unwrap_or(team);
        if !self.generating
            && (!self.resolve_tile(&original_tile).is_editor_tile() || frame.state.is_game())
        {
            frame.fire_event(
                self,
                access,
                &mut TilePreChangeEvent {
                    tile: Some(original_tile.clone()),
                },
                detached_unit.as_deref_mut(),
                None,
            )?;
        }
        if let Some(id) = self.resolve_tile(&original_tile).build_id() {
            self.remove_building_for_change_with_context(
                id,
                original_tile.clone(),
                combat,
                access,
                frame,
                detached_unit.as_deref_mut(),
            )?;
        }
        {
            let tile = self.resolve_tile_mut(&original_tile);
            tile.block = block_ref.clone();
            tile.build = None;
        }

        let editor_init = !should_add;
        let should_add = should_add && !frame.state.is_editor();
        let id = if self.blocks.resolve(&block_ref).has_building() {
            let existing = existing.map(|supplier| match supplier {
                BuildingSupplier::Owned(payload) => payload,
                BuildingSupplier::Retained(reference) => self
                    .retired_buildings
                    .remove(&reference.object_id())
                    .unwrap(),
            });
            let mut restored_states = None;
            let block = self.blocks.resolve(&block_ref);
            let mut building = match existing {
                Some(payload) => {
                    let crate::world::blocks::payloads::BuildPayload {
                        build: mut building,
                        production,
                        defense,
                        logistics,
                        logic,
                        payloads,
                        construction,
                        cargo,
                    } = payload;
                    restored_states = Some((
                        production,
                        defense,
                        logistics,
                        logic,
                        payloads,
                        construction,
                        cargo,
                    ));
                    if let Some(power) = &mut building.power {
                        power.init = false;
                    }
                    building
                }
                None => {
                    let id = crate::entities::entity_group::next_id();
                    let mut building =
                        Building::new(block, team, (self.item_count, self.liquid_count), id);
                    building.set_id(id);
                    building
                }
            };
            let id = building.id;
            let reference = building.object_ref();
            // A supplier can return an initialized Building whose Block is not
            // the Tile's newly mapped Block. Its virtual callbacks keep that
            // original definition, while Tile.drawx/drawy use the Tile block.
            let building_block = building.block.clone();
            let position = original_tile.pos();
            building.set_tile(
                self.resolve_tile(&original_tile),
                block,
                rotation.rem_euclid(4),
            );
            // Generated Building.add returns when already added. Editor
            // updateRenderer supplies the same live Building on a new Tile.
            let should_add = block.update && should_add;
            let add_to_group = should_add && !building.added;
            if add_to_group {
                building.update_group = Some(self.building_group.clone());
                self.building_group.add(id);
            }
            self.buildings.insert(id, building);
            if let Some((production, defense, logistics, logic, payloads, construction, cargo)) =
                restored_states
            {
                if let Some(state) = production {
                    self.production.restore_payload_state(id, *state);
                }
                if let Some(state) = defense {
                    self.defense.restore_payload_state(id, *state);
                }
                if let Some(state) = logistics {
                    self.logistics
                        .states
                        .insert_for(&reference, position, *state);
                }
                if let Some(state) = logic {
                    self.processors.restore_payload_state(id, position, *state);
                }
                if let Some(state) = payloads {
                    self.payloads.restore_payload_state(id, *state);
                }
                if let Some(state) = construction {
                    self.construction.states.insert(id, *state);
                }
                if let Some(state) = cargo {
                    self.cargo.insert_state(&reference, state);
                }
            } else {
                // Source: world/blocks/ConstructBlock.java (ConstructBuild field initializers)
                if self.blocks.resolve(&building_block).subclass.as_deref() == Some("ConstructBlock") {
                    let state = crate::world::blocks::construct_block::ConstructState::new(
                        self.block_ref(crate::content::Blocks::AIR),
                    );
                    self.construction.states.insert(id, state);
                }
                if let Some(state) = self.cargo.create_state(&building_block) {
                    self.cargo.insert_state(&reference, state);
                }
                self.initialize_new_logistics_state_for(id);
                self.production.install_new_state(id, &building_block);
                self.defense.initialize_new_state(
                    self.buildings.get_mut(&id).unwrap(),
                    self.blocks.resolve(&building_block),
                    self.time,
                    &mut self.rng,
                    access.world,
                );
                self.payloads
                    .install_new_state(id, &building_block, self.buildings[&id].rotation);
                self.processors.construct(
                    &reference,
                    &building_block,
                    self.blocks.resolve(&building_block).privileged,
                );
            }
            self.init_building_power(id, add_to_group);
            if add_to_group {
                // Generated add runs BuildingComp's power hook before EntityComp.added.
                self.buildings.get_mut(&id).unwrap().added = true;
                self.payloads.on_added(id, self.buildings[&id].rotation);
                self.processors.added(id);
            }
            // BuildingComp.init registers even when a repeated add() returned
            // early. The ambient source uses the retained Building's own Block.
            if should_add && !frame.services.headless
                && self.blocks.resolve(&building_block).ambient_sound != "none"
            {
                self.pending_ambient.add(&reference, &self.app_tasks);
            }
            block_unit_world::check_allow_update(
                self,
                access,
                frame,
                &reference,
                detached_unit.as_deref_mut(),
                None,
            );
            crate::world::blocks::power::placement_callbacks::created(self, &building_block);
            self.production.created(id, &building_block, position);
            self.defense.created(&self.buildings[&id]);
            self.payloads.created(
                id,
                &building_block,
                crate::world::BuildingCreateContext {
                    state: frame.state,
                    unit_types: &access.world.unit_types,
                    network_client: frame.services.net.client(),
                },
            );
            if self
                .logistics
                .definitions
                .get(&building_block.object_id())
                .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)))
            {
                core_lifecycle::created(
                    self,
                    access,
                    frame,
                    &reference,
                    detached_unit.as_deref_mut(),
                    None,
                )?;
            }
            // Java assigns Tile.build only after Building.init/created returns.
            self.resolve_tile_mut(&original_tile).build = Some(reference.clone());
            if editor_init {
                let block = self.blocks.resolve(&block_ref);
                let has_items = block.has_items;
                let has_liquids = block.has_liquids;
                let has_power = block.has_power;
                let building = self.buildings.get_mut(&id).unwrap();
                if has_items {
                    building.items = Some(crate::world::modules::ItemModule::new(self.item_count));
                }
                if has_liquids {
                    building.liquids =
                        Some(crate::world::modules::LiquidModule::new(self.liquid_count));
                }
                if has_power {
                    let graph = crate::world::blocks::power::PowerGraph::new();
                    building.power = Some(crate::world::modules::PowerModule::new(graph.id()));
                    self.logistics.graphs.insert(graph.id(), graph);
                }
            }
            block_unit_world::resolve_building_mut(
                self,
                access,
                &reference,
                detached_unit.as_deref_mut(),
                None,
            )
            .team = team;
            Some(id)
        } else {
            None
        };

        // Tile.setBlock captures the center's post-created block and building
        // before the two passes. Every non-center tile executes setBlock(air).
        let block = self.resolve_tile(&original_tile).block.clone();
        let occupant = self.resolve_tile(&original_tile).build.clone();
        let size = self.resolve_block(&block).size;
        if size > 1 {
            let offset = -(size - 1) / 2;
            for pass in 0..2 {
                let mut dx = 0;
                while dx < self.resolve_block(&block).size {
                    let mut dy = 0;
                    while dy < self.resolve_block(&block).size {
                        let (center_x, center_y) = (original_tile.x(), original_tile.y());
                        let (wx, wy) = (center_x + offset + dx, center_y + offset + dy);
                        if (wx != center_x || wy != center_y) && self.tile(wx, wy).is_some() {
                            if pass == 0 {
                                self.set_block_with_detached(
                                    wx,
                                    wy,
                                    self.block_ref(crate::content::Blocks::AIR),
                                    0,
                                    0,
                                    combat,
                                    access,
                                    frame,
                                    detached_unit.as_deref_mut(),
                                )?;
                            } else {
                                let tile = self.tiles.getn_mut(wx, wy);
                                tile.block = block.clone();
                                tile.build = occupant.clone();
                            }
                        }
                        dy += 1;
                    }
                    dx += 1;
                }
            }
            let tile = self.resolve_tile_mut(&original_tile);
            tile.block = block.clone();
            tile.build = occupant.clone();
        }

        if !self.generating
            && (!self.resolve_tile(&original_tile).is_editor_tile() || frame.state.is_game())
        {
            if let Some(id) = self.resolve_tile(&original_tile).build_id() {
                self.update_building_proximity_with_context(id, combat, access, frame)?;
            } else {
                for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                    if let Some(build) = self.build(original_tile.x() + dx, original_tile.y() + dy)
                    {
                        if !self.resolve_tile(build.tile_ref()).changing {
                            if self
                                .logistics
                                .definitions
                                .get(&build.block.object_id())
                                .is_some_and(|definition| {
                                    matches!(&*definition.borrow(), LogisticsBlock::Core(_))
                                })
                            {
                                let reference = build.object_ref();
                                core_lifecycle::on_proximity_update(
                                    self,
                                    access,
                                    frame.state,
                                    &reference,
                                );
                            } else {
                                let reference = build.object_ref();
                                self.building_proximity_updated_ref(&reference, access, frame);
                            }
                        }
                    }
                }
            }
            let mut indexer = std::mem::take(&mut self.block_indexer);
            indexer.add_index_with(
                self,
                self.resolve_tile(&original_tile),
                &combat.bullet_types,
                None,
                Some((access.world, detached_unit.as_deref())),
            );
            self.block_indexer = indexer;
            self.tile_changes = self.tile_changes.wrapping_add(1);
            self.events
                .push(WorldEvent::TileChanged(original_tile.pos()));
            frame.fire_combat_event(
                self,
                access,
                combat,
                &mut TileChangeEvent {
                    tile: Some(original_tile.clone()),
                },
                detached_unit.as_deref_mut(),
                None,
                None,
            )?;
        }
        self.resolve_tile_mut(&original_tile).changing = false;
        crate::world::blocks::environment::EnvironmentRuntime::block_changed_on_tile(
            self,
            &original_tile,
            frame.services.headless,
        );
        Ok(self.resolve_tile(&original_tile).build_id())
    }
    /// Building.remove is distinct from Tile.remove and Building.onRemoved.
    /// Its overrides release render resources even on an unadded editor build.
    pub fn remove_building(&mut self, id: EntityId) {
        let building = self.buildings.get_mut(&id).unwrap();
        if building.added {
            if let Some(group) = building.update_group.take() {
                group.remove(id);
            }
            self.building_group.remove(id);
            building.added = false;
            self.defense.turrets.stop_sound_loop(building.block.object_id(), building.object_id);
            self.events.push(WorldEvent::BuildingRemoved(id));
        }
        self.processors.remove_render_state(id);
    }
    /// Removes membership and moves the original body and every runtime state.
    /// Payload pickup and permanent removal share these onRemoved hooks, not
    /// pickedUp/afterPickedUp resets.
    pub fn take_building_bundle(
        &mut self,
        id: EntityId,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<crate::world::blocks::payloads::BuildPayload>> {
        self.take_building_bundle_with_context(id, combat, access, frame, detached_unit)
    }
    fn detach_building_bundle<E>(
        &mut self,
        id: EntityId,
        changing: Option<crate::world::TileRef>,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        mut detached_unit: Option<&mut crate::entities::Unit>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        delta: f32,
        mut observe: impl FnMut(
            &mut World,
            &mut crate::entities::UnitCombatAccess<'_>,
            Option<&mut crate::entities::Unit>,
            &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
            crate::world::blocks::defense::block_unit_world::BuildingRemovalStep,
        ) -> Result<(), E>,
    ) -> Result<Option<crate::world::blocks::payloads::BuildPayload>, E> {
        use crate::world::blocks::defense::block_unit_world::{
            BuildingRemovalStep as Step, proximity_buildings,
        };
        let Some(building) = self.buildings.get(&id) else {
            return Ok(None);
        };
        let position = building.tile;
        let reference = building.object_ref();
        let (x, y, size, offset) = (
            building.tile_x(),
            building.tile_y(),
            self.resolve_block(&building.block).size,
            self.resolve_block(&building.block).size_offset,
        );
        let original_center = building.tile_ref().clone();
        let (logic, links) = self.processors.take_removed_state(id);
        if let Some(logic) = logic {
            self.processors.states.insert(id, logic);
        }
        for linked in links {
            let target = crate::world::blocks::defense::block_unit_world::resolve_building_mut(
                self,
                units,
                &linked,
                detached_unit.as_deref_mut(),
                None,
            );
            if !target.enabled && target.last_disabler.as_ref() == Some(&reference) {
                target.enabled = true;
            }
        }
        let logistics = self.logistics_removed_after_core(
            position,
            &reference,
            units,
            frame.state,
            delta,
            detached_unit.as_deref_mut(),
            None,
        );
        if let Some(logistics) = logistics {
            self.logistics.states.restore_ref(&reference, logistics);
            if self.tile_at(position).is_some_and(|tile| {
                tile.object_ref() == original_center && tile.build.as_ref() == Some(&reference)
            }) {
                self.logistics.states.bind_tile(&reference, position);
            }
        }
        let mut building = self.buildings.remove(&id).unwrap();
        crate::world::blocks::logic::runtime::LogicRuntime::proximity_removed(
            self,
            units,
            &building,
            detached_unit.as_deref_mut(),
        );
        crate::world::blocks::defense::runtime::DefenseRuntime::wall_proximity_removed(
            self, &building, frame,
        );
        if self
            .defense
            .blocks
            .get(&building.block.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    crate::world::blocks::defense::runtime::DefenseBlock::Door(_)
                )
            })
        {
            let mut state = self.defense.states.remove(&id).unwrap();
            let crate::world::blocks::defense::runtime::DefenseState::Door(door) = &mut state
            else {
                unreachable!()
            };
            crate::world::blocks::defense::runtime::DefenseRuntime::door_proximity_removed(
                self,
                units.world,
                &mut building,
                door,
                detached_unit.as_deref_mut(),
            );
            self.defense.states.insert(id, state);
        }
        self.buildings.insert(id, building);
        let nearby = proximity_buildings(self, x, y, size, None);
        for other_ref in &nearby {
            let other = crate::world::blocks::defense::block_unit_world::resolve_building_mut(
                self,
                units,
                other_ref,
                detached_unit.as_deref_mut(),
                None,
            );
            other.proximity.retain(|other| other != &reference);
            observe(
                self,
                units,
                detached_unit.as_deref_mut(),
                frame,
                Step::ProximityUpdate(other_ref.clone()),
            )?;
        }
        self.buildings.get_mut(&id).unwrap().proximity.clear();
        if !self.generating {
            observe(
                self,
                units,
                detached_unit.as_deref_mut(),
                frame,
                Step::RemoveIndex(original_center.clone()),
            )?;
        }
        // Tile.preChanged clears every linked non-target tile with its own
        // synchronous before/after event while the original object still lives.
        for dx in 0..size {
            for dy in 0..size {
                let Some(tile) = self.tile(x + dx + offset, y + dy + offset) else {
                    continue;
                };
                let other_tile = tile.object_ref();
                if changing.as_ref() == Some(&other_tile) {
                    continue;
                }
                observe(
                    self,
                    units,
                    detached_unit.as_deref_mut(),
                    frame,
                    Step::BeforeTile(other_tile.clone()),
                )?;
                let air = self.block_ref(crate::content::Blocks::AIR);
                let tile = self.resolve_tile_mut(&other_tile);
                tile.block = air;
                tile.build = None;
                tile.data = 0;
                observe(
                    self,
                    units,
                    detached_unit.as_deref_mut(),
                    frame,
                    Step::AfterTile(other_tile),
                )?;
            }
        }
        let defense = Some(Box::new(self.defense.remove_state(&self.buildings[&id])));
        let production = self.production.detach_payload_state(id).map(Box::new);
        let payloads = self.payloads.states.remove(&id).map(Box::new);
        let logistics = self.logistics.states.remove_ref(&reference).map(Box::new);
        let logic = self.processors.states.remove(&id).map(Box::new);
        let mut building = self.buildings.remove(&id).unwrap();
        if building.added {
            self.building_group.remove(id);
            building.added = false;
        }
        building.update_group = None;
        let air = self.block_ref(crate::content::Blocks::AIR);
        for tile in self.tiles.iter_mut() {
            if tile.build.as_ref() == Some(&reference) {
                tile.build = None;
                tile.block = air.clone();
                tile.data = 0;
            }
        }
        let construction = self.construction.states.remove(&id).map(Box::new);
        let cargo = self.cargo.remove_state(&reference);
        let object_id = building.object_id;
        self.retain_removed_building(crate::world::blocks::payloads::BuildPayload {
            build: building,
            production,
            defense,
            logistics,
            logic,
            payloads,
            construction,
            cargo,
        });
        let changed = changing.as_ref().unwrap_or(&original_center).pos();
        let (changed_x, changed_y) = ((changed >> 16) as i16 as i32, changed as i16 as i32);
        let rebuild = proximity_buildings(self, changed_x, changed_y, size, None);
        for reference in rebuild {
            observe(
                self,
                units,
                detached_unit.as_deref_mut(),
                frame,
                Step::ProximityRebuild(reference),
            )?;
        }
        self.events.push(WorldEvent::BuildingRemoved(id));
        Ok(self.retired_buildings.remove(&object_id))
    }
    /// Source virtual removal callbacks execute while the building and state
    /// still belong to their canonical slots, before their complete move.
    pub fn take_building_bundle_with_context(
        &mut self,
        id: EntityId,
        combat: &mut crate::entities::CombatWorld,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<crate::world::blocks::payloads::BuildPayload>> {
        self.take_building_bundle_for_change_with_context(
            id,
            None,
            combat,
            units,
            frame,
            detached_unit,
        )
    }
    fn take_building_bundle_for_change_with_context(
        &mut self,
        id: EntityId,
        changing: Option<crate::world::TileRef>,
        combat: &mut crate::entities::CombatWorld,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        mut detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<crate::world::blocks::payloads::BuildPayload>> {
        use crate::world::blocks::defense::block_unit_world::BuildingRemovalStep as Step;
        if !self.buildings.contains_key(&id) {
            return Ok(None);
        }
        let center_tile = self.buildings[&id].tile_ref().clone();
        let center = center_tile.pos();
        if changing.is_none() && !self.generating {
            frame.fire_event(
                self,
                units,
                &mut crate::game::event_type::TilePreChangeEvent {
                    tile: Some(center_tile.clone()),
                },
                detached_unit.as_deref_mut(),
                None,
            )?;
        }
        self.defense
            .building_on_removed(&self.buildings[&id], &self.timers, frame);
        crate::world::blocks::units::UnitDefinition::removed_access(
            self,
            units,
            id,
            detached_unit.as_deref_mut(),
        );
        let position = self.buildings[&id].tile;
        let reference = self.buildings[&id].object_ref();
        if matches!(
            self.logistics.states.get_ref(&reference),
            Some(crate::world::blocks::distribution::runtime::LogisticsState::Core(_))
        ) {
            let building = self.buildings.remove(&id).unwrap();
            let runtime = self.logistics.states.remove_ref(&reference).unwrap();
            let crate::world::blocks::distribution::runtime::LogisticsState::Core(core) = &runtime
            else {
                unreachable!()
            };
            crate::world::blocks::storage::core_lifecycle::on_removed(
                self,
                units,
                frame.state,
                &building,
                core,
            );
            self.logistics
                .states
                .insert_for(&reference, position, runtime);
            self.buildings.insert(id, building);
        }
        let payload = self.detach_building_bundle(
            id,
            Some(changing.clone().unwrap_or_else(|| center_tile.clone())),
            units,
            detached_unit.as_deref_mut(),
            frame,
            combat.environment.delta,
            |world, units, mut detached_unit, frame, step| {
                match step {
                    Step::ProximityUpdate(reference) => {
                        world.building_proximity_updated_ref(&reference, units, frame)
                    }
                    Step::ProximityRebuild(reference) => {
                        world.update_building_proximity_ref(&reference, combat, units, frame)?;
                    }
                    Step::RemoveIndex(position) => {
                        let mut indexer = std::mem::take(&mut world.block_indexer);
                        indexer.remove_index(world, world.resolve_tile(&position), &combat.bullet_types);
                        world.block_indexer = indexer;
                    }
                    Step::BeforeTile(position) if !world.generating => {
                        frame.fire_event(
                            world,
                            units,
                            &mut crate::game::event_type::TilePreChangeEvent {
                                tile: Some(position.clone()),
                            },
                            detached_unit.as_deref_mut(),
                            None,
                        )?;
                    }
                    Step::AfterTile(position) if !world.generating => {
                        let mut indexer = std::mem::take(&mut world.block_indexer);
                        indexer.add_index_with(
                            world,
                            world.resolve_tile(&position),
                            &combat.bullet_types,
                            None,
                            Some((units.world, detached_unit.as_deref())),
                        );
                        world.block_indexer = indexer;
                        world.tile_changes = world.tile_changes.wrapping_add(1);
                        world.events.push(WorldEvent::TileChanged(position.pos()));
                        frame.fire_combat_event(
                            world,
                            units,
                            combat,
                            &mut crate::game::event_type::TileChangeEvent {
                                tile: Some(position.clone()),
                            },
                            detached_unit.as_deref_mut(),
                            None,
                            None,
                        )?;
                    }
                    Step::BeforeTile(_) | Step::AfterTile(_) => {}
                }
                Ok::<(), std::io::Error>(())
            },
        )?;
        let object = payload.map(|payload| {
            let object = payload.build.object_id;
            self.retain_removed_building(payload);
            object
        });
        if changing.is_none() && !self.generating {
            self.tile_changes = self.tile_changes.wrapping_add(1);
            self.events.push(WorldEvent::TileChanged(center));
            frame.fire_combat_event(
                self,
                units,
                combat,
                &mut crate::game::event_type::TileChangeEvent {
                    tile: Some(center_tile.clone()),
                },
                detached_unit,
                None,
                None,
            )?;
        }
        Ok(object.and_then(|object| self.retired_buildings.remove(&object)))
    }
    pub fn remove_building_for_change_with_context(
        &mut self,
        id: EntityId,
        changing: crate::world::TileRef,
        combat: &mut crate::entities::CombatWorld,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        if let Some(payload) = self.take_building_bundle_for_change_with_context(
            id,
            Some(changing),
            combat,
            units,
            frame,
            detached_unit,
        )? {
            self.retain_removed_building(payload);
        }
        Ok(())
    }
    pub fn remove_building_with_context(
        &mut self,
        id: EntityId,
        combat: &mut crate::entities::CombatWorld,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        if let Some(payload) =
            self.take_building_bundle_with_context(id, combat, units, frame, detached_unit)?
        {
            self.retain_removed_building(payload);
        }
        Ok(())
    }
    /// The update owner keeps its original borrowed body. Removal hooks run
    /// synchronously here; subclass state is returned to its original slot
    /// until that owner can move the complete object into retired_buildings.
    pub fn remove_detached_building(
        &mut self,
        building: &mut Building,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        self.remove_detached_building_with_context(building, combat, access, frame, detached_unit)
    }
    pub fn remove_detached_building_with_context(
        &mut self,
        building: &mut Building,
        combat: &mut crate::entities::CombatWorld,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        mut detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        use crate::world::blocks::defense::block_unit_world::BuildingRemovalStep as Step;
        let center_tile = building.tile_ref().clone();
        let position = center_tile.pos();
        let reference = building.object_ref();
        if !self.generating {
            frame.fire_event(
                self,
                units,
                &mut crate::game::event_type::TilePreChangeEvent {
                    tile: Some(center_tile.clone()),
                },
                detached_unit.as_deref_mut(),
                Some(building),
            )?;
        }
        self.defense
            .building_on_removed(building, &self.timers, frame);
        crate::world::blocks::units::UnitDefinition::removed_ref_access(
            self,
            units,
            &building.object_ref(),
            detached_unit.as_deref_mut(),
        );
        if matches!(
            self.logistics.states.get_ref(&reference),
            Some(crate::world::blocks::distribution::runtime::LogisticsState::Core(_))
        ) {
            let runtime = self.logistics.states.remove_ref(&reference).unwrap();
            let crate::world::blocks::distribution::runtime::LogisticsState::Core(core) = &runtime
            else {
                unreachable!()
            };
            crate::world::blocks::storage::core_lifecycle::on_removed(
                self,
                units,
                frame.state,
                building,
                core,
            );
            self.logistics
                .states
                .insert_for(&reference, position, runtime);
        }
        self.remove_detached_building_inner(
            building,
            units,
            detached_unit.as_deref_mut(),
            frame,
            combat.environment.delta,
            |world, building, units, mut detached_unit, frame, step| {
                match step {
                    Step::ProximityUpdate(reference) => {
                        world.building_proximity_updated_ref(&reference, units, frame)
                    }
                    Step::ProximityRebuild(reference) => {
                        world.update_building_proximity_ref(&reference, combat, units, frame)?;
                    }
                    Step::RemoveIndex(position) => {
                        let mut indexer = std::mem::take(&mut world.block_indexer);
                        indexer.remove_index_with(
                            world, world.resolve_tile(&position), &combat.bullet_types, Some(building),
                        );
                        world.block_indexer = indexer;
                    }
                    Step::BeforeTile(position) if !world.generating => frame.fire_event(
                        world,
                        units,
                        &mut crate::game::event_type::TilePreChangeEvent {
                            tile: Some(position.clone()),
                        },
                        detached_unit.as_deref_mut(),
                        Some(building),
                    )?,
                    Step::AfterTile(position) if !world.generating => {
                        let mut indexer = std::mem::take(&mut world.block_indexer);
                        indexer.add_index_with(
                            world,
                            world.resolve_tile(&position),
                            &combat.bullet_types,
                            Some(building),
                            Some((units.world, detached_unit.as_deref())),
                        );
                        world.block_indexer = indexer;
                        world.tile_changes = world.tile_changes.wrapping_add(1);
                        world.events.push(WorldEvent::TileChanged(position.pos()));
                        frame.fire_combat_event(
                            world,
                            units,
                            combat,
                            &mut crate::game::event_type::TileChangeEvent {
                                tile: Some(position.clone()),
                            },
                            detached_unit.as_deref_mut(),
                            Some(building),
                            None,
                        )?;
                    }
                    Step::BeforeTile(_) | Step::AfterTile(_) => {}
                }
                Ok::<(), std::io::Error>(())
            },
        )?;
        if !self.generating {
            self.tile_changes = self.tile_changes.wrapping_add(1);
            self.events.push(WorldEvent::TileChanged(position));
            frame.fire_combat_event(
                self,
                units,
                combat,
                &mut crate::game::event_type::TileChangeEvent {
                    tile: Some(center_tile.clone()),
                },
                detached_unit,
                Some(building),
                None,
            )?;
        }
        Ok(())
    }
    fn remove_detached_building_inner<E>(
        &mut self,
        building: &mut Building,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        mut detached_unit: Option<&mut crate::entities::Unit>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        delta: f32,
        mut observe: impl FnMut(
            &mut World,
            &mut Building,
            &mut crate::entities::UnitCombatAccess<'_>,
            Option<&mut crate::entities::Unit>,
            &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
            crate::world::blocks::defense::block_unit_world::BuildingRemovalStep,
        ) -> Result<(), E>,
    ) -> Result<(), E> {
        use crate::world::blocks::defense::block_unit_world::BuildingRemovalStep as Step;
        let id = building.id;
        let position = building.tile;
        let reference = building.object_ref();
        let (x, y, size, offset) = (
            building.tile_x(),
            building.tile_y(),
            self.resolve_block(&building.block).size,
            self.resolve_block(&building.block).size_offset,
        );
        let (logic, links) = self.processors.take_removed_state(id);
        if let Some(logic) = logic {
            self.processors.states.insert(id, logic);
        }
        for linked in links {
            let target = crate::world::blocks::defense::block_unit_world::resolve_building_mut(
                self,
                units,
                &linked,
                detached_unit.as_deref_mut(),
                Some(building),
            );
            if !target.enabled && target.last_disabler.as_ref() == Some(&reference) {
                target.enabled = true;
            }
        }
        let logistics = self.logistics_removed_after_core(
            position,
            &reference,
            units,
            frame.state,
            delta,
            detached_unit.as_deref_mut(),
            Some(building),
        );
        if let Some(logistics) = logistics {
            self.logistics.states.restore_ref(&reference, logistics);
            if self.tile_at(position).is_some_and(|tile| {
                tile.object_ref() == *building.tile_ref() && tile.build.as_ref() == Some(&reference)
            }) {
                self.logistics.states.bind_tile(&reference, position);
            }
        }
        crate::world::blocks::logic::runtime::LogicRuntime::proximity_removed(
            self,
            units,
            building,
            detached_unit.as_deref_mut(),
        );
        crate::world::blocks::defense::runtime::DefenseRuntime::wall_proximity_removed(
            self, building, frame,
        );
        if self
            .defense
            .blocks
            .get(&building.block.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    crate::world::blocks::defense::runtime::DefenseBlock::Door(_)
                )
            })
        {
            let mut state = self.defense.states.remove(&id).unwrap();
            let crate::world::blocks::defense::runtime::DefenseState::Door(door) = &mut state
            else {
                unreachable!()
            };
            crate::world::blocks::defense::runtime::DefenseRuntime::door_proximity_removed(
                self,
                units.world,
                building,
                door,
                detached_unit.as_deref_mut(),
            );
            self.defense.states.insert(id, state);
        }
        let nearby = crate::world::blocks::defense::block_unit_world::proximity_buildings(
            self, x, y, size, None,
        );
        for other_ref in &nearby {
            let other = crate::world::blocks::defense::block_unit_world::resolve_building_mut(
                self,
                units,
                other_ref,
                detached_unit.as_deref_mut(),
                None,
            );
            other.proximity.retain(|other| other != &reference);
            observe(
                self,
                building,
                units,
                detached_unit.as_deref_mut(),
                frame,
                Step::ProximityUpdate(other_ref.clone()),
            )?;
        }
        building.proximity.clear();
        if !self.generating {
            let center = building.tile_ref().clone();
            observe(
                self,
                building,
                units,
                detached_unit.as_deref_mut(),
                frame,
                Step::RemoveIndex(center),
            )?;
        }
        for dx in 0..size {
            for dy in 0..size {
                let Some(tile) = self.tile(x + dx + offset, y + dy + offset) else {
                    continue;
                };
                let other_tile = tile.object_ref();
                if &other_tile == building.tile_ref() {
                    continue;
                }
                observe(
                    self,
                    building,
                    units,
                    detached_unit.as_deref_mut(),
                    frame,
                    Step::BeforeTile(other_tile.clone()),
                )?;
                let air = self.block_ref(crate::content::Blocks::AIR);
                let tile = self.resolve_tile_mut(&other_tile);
                tile.block = air;
                tile.build = None;
                tile.data = 0;
                observe(
                    self,
                    building,
                    units,
                    detached_unit.as_deref_mut(),
                    frame,
                    Step::AfterTile(other_tile),
                )?;
            }
        }
        if building.added {
            self.building_group.remove(id);
            building.added = false;
        }
        building.update_group = None;
        let defense = self.defense.remove_state(building);
        self.defense.restore_payload_state(id, defense);
        let air = self.block_ref(crate::content::Blocks::AIR);
        for tile in self.tiles.iter_mut() {
            if tile.build.as_ref() == Some(&reference) {
                tile.block = air.clone();
                tile.build = None;
                tile.data = 0;
            }
        }
        let rebuild = crate::world::blocks::defense::block_unit_world::proximity_buildings(
            self, x, y, size, None,
        );
        for reference in rebuild {
            observe(
                self,
                building,
                units,
                detached_unit.as_deref_mut(),
                frame,
                Step::ProximityRebuild(reference),
            )?;
        }
        self.events.push(WorldEvent::BuildingRemoved(id));
        Ok(())
    }
    /// Ownership transfer only. The removal path already ran its callbacks;
    /// MapEditor.updateRenderer also uses this to rebind a still-live object.
    pub fn finish_removed_building(&mut self, building: Building) {
        let id = building.id;
        let position = building.tile;
        let reference = building.object_ref();
        let payload = crate::world::blocks::payloads::BuildPayload {
            build: building,
            production: self.production.detach_payload_state(id).map(Box::new),
            defense: Some(Box::new(self.defense.detach_payload_state(id))),
            logistics: self.logistics.states.remove_ref(&reference).map(Box::new),
            logic: self.processors.states.remove(&id).map(Box::new),
            payloads: self.payloads.states.remove(&id).map(Box::new),
            construction: self.construction.states.remove(&id).map(Box::new),
            cargo: self.cargo.remove_state(&reference),
        };
        self.retain_removed_building(payload);
    }
    pub fn set_floor(&mut self, x: i32, y: i32, id: ContentId) {
        self.set_floor_ref(x, y, self.block_ref(id));
    }
    pub fn set_floor_ref(&mut self, x: i32, y: i32, floor: ContentRef) {
        let tile = self.tiles.getn(x, y).object_ref();
        self.set_floor_on_tile(&tile, floor);
    }
    pub fn set_floor_ref_with_context(
        &mut self,
        x: i32,
        y: i32,
        floor: ContentRef,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let tile = self.tiles.getn(x, y).object_ref();
        self.set_floor_on_tile_with_context(&tile, floor, access, frame)
    }
    pub fn set_floor_on_tile(&mut self, source: &crate::world::TileRef, floor: ContentRef) {
        if let Some(previous) = self.set_floor_on_tile_raw(source, &floor) {
            if !self.generating {
                self.record_floor_change(source, &previous, &floor);
            }
            crate::world::blocks::environment::EnvironmentRuntime::floor_changed_on_tile(
                self, source, false,
            );
        }
    }
    fn set_floor_on_tile_raw(
        &mut self,
        source: &crate::world::TileRef,
        floor: &ContentRef,
    ) -> Option<ContentRef> {
        let tile = self.resolve_tile_mut(source);
        if tile.floor == *floor {
            return None;
        }
        Some(std::mem::replace(&mut tile.floor, floor.clone()))
    }
    fn record_floor_change(
        &mut self,
        source: &crate::world::TileRef,
        previous: &ContentRef,
        floor: &ContentRef,
    ) {
        let mut indexer = std::mem::take(&mut self.block_indexer);
        let tile = self.resolve_tile(source);
        indexer.remove_floor_index(self, tile, previous);
        indexer.add_floor_index(self, tile, floor);
        self.block_indexer = indexer;
        self.floor_changes = self.floor_changes.wrapping_add(1);
        self.events.push(WorldEvent::FloorChanged {
            tile: source.pos(),
            previous: previous.clone(),
            current: floor.clone(),
        });
    }
    pub fn set_floor_on_tile_with_context(
        &mut self,
        source: &crate::world::TileRef,
        floor: ContentRef,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let Some(previous) = self.set_floor_on_tile_raw(source, &floor) else {
            return Ok(());
        };
        if let Some(reference) = self.resolve_tile(source).build.clone() {
            self.building_proximity_updated_ref(&reference, access, frame);
        }
        if !self.generating {
            if !frame.state.is_editor() {
                let units = &mut *access.world;
                let adapter = crate::ai::WorldPathAdapter {
                    world: self,
                    rules: &frame.state.rules,
                    status_damage: &|id| units.status_effects[id as usize].damage,
                    building_solid: &|building| self.building_solid(building),
                };
                frame.paths.update_tile(
                    &adapter,
                    self.resolve_tile(source),
                    &mut units.ai.control_pathfinder,
                    frame.services.net.client(),
                );
            }
            self.record_floor_change(source, &previous, &floor);
            frame.fire_event(
                self,
                access,
                crate::game::event_type::TileFloorChangeEvent::default()
                    .set(source.clone(), previous.clone(), floor),
                None,
                None,
            )?;
        }
        if self.resolve_tile(source).floor != previous {
            crate::world::blocks::environment::EnvironmentRuntime::floor_changed_on_tile(
                self, source, frame.services.headless,
            );
        }
        Ok(())
    }
    pub fn set_overlay(&mut self, x: i32, y: i32, id: ContentId) {
        self.set_overlay_ref(x, y, self.block_ref(id));
    }
    pub fn set_overlay_ref(&mut self, x: i32, y: i32, overlay: ContentRef) {
        let tile = self.tiles.getn(x, y).object_ref();
        self.set_overlay_on_tile(&tile, overlay);
    }
    pub fn set_overlay_ref_with_context(
        &mut self,
        x: i32,
        y: i32,
        overlay: ContentRef,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let tile = self.tiles.getn(x, y).object_ref();
        self.set_overlay_on_tile_with_context(&tile, overlay, access, frame)
    }
    pub fn set_overlay_on_tile(&mut self, tile: &crate::world::TileRef, overlay: ContentRef) {
        self.set_overlay_on_tile_raw(tile, overlay);
    }
    fn set_overlay_on_tile_raw(
        &mut self,
        tile: &crate::world::TileRef,
        overlay: ContentRef,
    ) -> Option<ContentRef> {
        let tile = self.tiles.resolve_mut(tile);
        if tile.overlay == overlay {
            return None;
        }
        let previous = tile.overlay.clone();
        tile.overlay = overlay.clone();
        let position = tile.pos();
        if !self.generating {
            self.events.push(WorldEvent::OverlayChanged {
                tile: position,
                previous: previous.clone(),
                current: overlay,
            });
        }
        Some(previous)
    }
    pub fn set_overlay_on_tile_with_context(
        &mut self,
        tile: &crate::world::TileRef,
        overlay: ContentRef,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let Some(previous) = self.set_overlay_on_tile_raw(tile, overlay.clone()) else {
            return Ok(());
        };
        if !self.generating {
            let position = self.resolve_tile(tile).pos();
            let spawn_overlay = self.block_ref(crate::content::Blocks::SPAWN);
            frame
                .spawner
                .overlay_changed(position, &previous, &overlay, &spawn_overlay);
            frame.fire_event(
                self,
                access,
                crate::game::event_type::TileOverlayChangeEvent::default()
                    .set(tile.clone(), previous, overlay),
                None,
                None,
            )?;
            if let Some(reference) = self.resolve_tile(tile).build.clone() {
                self.building_proximity_updated_ref(&reference, access, frame);
            }
        }
        Ok(())
    }
    pub fn rebuild_proximity(
        &mut self,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) {
        let mut updated = Vec::with_capacity(self.buildings.len());
        for (id, building) in &self.buildings {
            let mut proximity = Vec::new();
            for edge in edges::get_edges(self.resolve_block(&building.block).size) {
                if let Some(other) =
                    self.build(building.tile_x() + edge.x, building.tile_y() + edge.y)
                {
                    if other.id != *id
                        && other.team == building.team
                        && !proximity.contains(&other.reference)
                    {
                        proximity.push(other.object_ref());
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
            self.logistics_proximity_changed(position, access, frame);
        }
    }

    pub fn add_darkness(&mut self) {
        self.add_darkness_with_rules(&crate::game::Rules::default());
    }
    pub fn add_darkness_with_rules(&mut self, rules: &crate::game::Rules) {
        const RADIUS: i8 = 4;
        let can_edit_privileged = LogicBlock::can_edit_privileged(rules);
        let darkened: Vec<bool> = self
            .tiles
            .iter()
            .map(|tile| self.tile_is_darkened(tile, can_edit_privileged))
            .collect();
        let mut darkness: Vec<i8> = darkened
            .iter()
            .map(|darkened| if *darkened { RADIUS } else { 0 })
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
            if darkened[index] {
                tile.data = darkness[index];
            }
            if darkness[index] == RADIUS {
                // Java only marks a fully enclosed *darkened* wall as
                // darkRadius+1. Propagated darkness on a non-wall tile does
                // not qualify even when every neighbour is dark.
                let full = darkened[index]
                    && [(1, 0), (0, 1), (-1, 0), (0, -1)]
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
        self.wall_darkness_with_rules(tile, &crate::game::Rules::default())
    }
    pub fn wall_darkness_with_rules(&self, tile: &Tile, rules: &crate::game::Rules) -> i8 {
        let can_edit_privileged = LogicBlock::can_edit_privileged(rules);
        if !self.tile_is_darkened(tile, can_edit_privileged) {
            return 0;
        }
        let mut min = 5;
        for x in tile.x as i32 - 4..=tile.x as i32 + 4 {
            for y in tile.y as i32 - 4..=tile.y as i32 + 4 {
                if let Some(other) = self.tile(x, y) {
                    if !self.tile_is_darkened(other, can_edit_privileged) {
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
    /// Java `World.raycastEach`: visits the same inclusive Bresenham path as
    /// `raycast`, stopping when the consumer returns true.
    pub fn raycast_each(
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        consumer: impl FnMut(i32, i32) -> bool,
    ) {
        let _ = Self::raycast(x1, y1, x2, y2, consumer);
    }
    /// Java `World.raycastEachWorld` coordinate conversion wrapper.
    pub fn raycast_each_world(
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        consumer: impl FnMut(i32, i32) -> bool,
    ) {
        Self::raycast_each(
            Self::to_tile(x1),
            Self::to_tile(y1),
            Self::to_tile(x2),
            Self::to_tile(y2),
            consumer,
        );
    }
    /// Java `World.raycastEachNoDiagonal` wrapper.
    pub fn raycast_each_no_diagonal(
        start_x: i32,
        start_y: i32,
        end_x: i32,
        end_y: i32,
        consumer: impl FnMut(i32, i32) -> bool,
    ) {
        Self::raycast_no_diagonal(start_x, start_y, end_x, end_y, consumer);
    }
    /// Java `World.raycastEachNoDiagonalWorld` coordinate conversion wrapper.
    pub fn raycast_each_no_diagonal_world(
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        consumer: impl FnMut(i32, i32) -> bool,
    ) {
        Self::raycast_each_no_diagonal(
            Self::to_tile(x1),
            Self::to_tile(y1),
            Self::to_tile(x2),
            Self::to_tile(y2),
            consumer,
        );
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
