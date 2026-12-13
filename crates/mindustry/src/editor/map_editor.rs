// Source: core/src/mindustry/editor/MapEditor.java
use super::{
    DrawOperation, EditorTile, OperationStack, OperationType, TileOp, TileOpData,
    WorldOperationTarget,
};
use crate::{
    TeamId, TilePosition,
    arc::math::Mathf,
    core::World,
    core::runtime_context::UnitFrameContext,
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess},
    maps::Map,
    world::Tile,
};
use std::{
    collections::{BTreeSet, HashMap},
    path::PathBuf,
};

/// Renderer dirty queues, consumed by the editor rendering pass.
#[derive(Debug, Default)]
pub struct EditorInvalidations {
    pub static_tiles: BTreeSet<TilePosition>,
    pub block_tiles: BTreeSet<TilePosition>,
    pub resized: Option<(i32, i32)>,
}

#[derive(Debug)]
pub struct MapEditor {
    pub tags: HashMap<String, String>,
    pub invalidations: EditorInvalidations,
    stack: OperationStack,
    current_op: Option<DrawOperation>,
    loading: bool,
    pub brush_size: f32,
    pub rotation: i32,
    pub draw_block: ContentRef,
    pub draw_team: TeamId,
    pub show_terrain: bool,
    pub show_floor: bool,
    pub show_buildings: bool,
}

impl MapEditor {
    pub const BRUSH_SIZES: [f32; 9] = [1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 9.0, 15.0, 20.0];

    pub fn new(stone: ContentRef) -> Self {
        Self {
            tags: HashMap::new(),
            invalidations: EditorInvalidations::default(),
            stack: OperationStack::new(),
            current_op: None,
            loading: false,
            brush_size: 1.0,
            rotation: 0,
            draw_block: stone,
            draw_team: 1,
            show_terrain: true,
            show_floor: true,
            show_buildings: true,
        }
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    pub fn begin_edit(&mut self, world: &mut World, width: i32, height: i32, stone: ContentRef) {
        self.clear_op();
        self.brush_size = 1.0;
        self.draw_block = stone.clone();
        self.tags.clear();
        self.loading = true;
        world.resize(width, height);
        let air = world.block_ref(crate::content::Blocks::AIR);
        for tile in world.tiles.iter_mut() {
            *tile = Tile::with_editor_blocks(
                tile.x as i32,
                tile.y as i32,
                stone.clone(),
                air.clone(),
                air.clone(),
            );
        }
        self.invalidations.resized = Some((width, height));
        self.loading = false;
    }

    pub fn begin_edit_map(
        &mut self,
        world: &mut World,
        source: crate::io::map_io::EditorMap,
        stone: ContentRef,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        self.clear_op();
        self.brush_size = 1.0;
        self.draw_block = stone;
        self.tags = source.tags;
        self.loading = true;
        // MapEditor.Context creates EditorTiles. The shared reader installs its own
        // grid, so apply the editor policy to those same tiles before endMapLoad.
        let registry = frame.services.registry;
        crate::io::map_io::install_stored_map(
            world,
            registry,
            &source.header,
            &source.stored,
            source.version,
            Some(&mut |world| {
                for tile in world.tiles.iter_mut() {
                    tile.kind = crate::world::TileKind::Editor;
                }
                Ok(())
            }),
            true,
            None,
            combat,
            access,
            frame,
        )?;
        self.invalidations.resized = Some((world.width(), world.height()));
        self.loading = false;
        Ok(())
    }

    /// MapEditor.beginEdit(Pixmap), including MapIO.readImage's exact RGBA palette.
    // Source: core/src/mindustry/io/MapIO.java (readImage)
    pub fn begin_edit_image(
        &mut self,
        world: &mut World,
        width: i32,
        height: i32,
        pixel_rgba: impl Fn(i32, i32) -> u32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        use crate::content::Blocks;
        self.clear_op();
        self.brush_size = 1.0;
        self.draw_block = world.block_ref(Blocks::STONE);
        self.tags.clear();
        world.resize(width, height);
        for x in 0..width {
            for y in 0..height {
                let index = (y * width + x) as usize;
                world.create_map_tile(index, Blocks::STONE, Blocks::AIR);
                world.tiles.geti_mut(index).kind = crate::world::tile::TileKind::Editor;
            }
        }
        self.loading = true;
        for index in 0..(width * height) as usize {
            let x = index as i32 % width;
            let y = index as i32 / width;
            let block = world.color_mapper.get(pixel_rgba(x, height - 1 - y));
            let definition = world.resolve_block(&block);
            if definition.has_building() {
                continue;
            }
            if definition.is_overlay() {
                EditorTile::set_overlay(self, world, x, y, block, false, access, combat, frame)?;
            } else if definition.is_floor() {
                EditorTile::set_floor(self, world, x, y, block, false, access, combat, frame)?;
            } else {
                // Both original setBlock overloads use Team.derelict and rotation zero.
                EditorTile::set_block(
                    self,
                    world,
                    x,
                    y,
                    block,
                    crate::game::team::DERELICT,
                    0,
                    false,
                    combat,
                    access,
                    frame,
                )?;
            }
        }
        for index in 0..(width * height) as usize {
            if world.tiles.geti(index).floor == world.block_ref(Blocks::AIR) {
                let stone = world.block_ref(Blocks::STONE);
                EditorTile::set_floor(
                    self,
                    world,
                    index as i32 % width,
                    index as i32 / width,
                    stone,
                    false,
                    access,
                    combat,
                    frame,
                )?;
            }
        }
        self.loading = false;
        if !frame.services.headless {
            // EditorRenderer.resize clears StaticWall darkness before recaching.
            for tile in world.tiles.iter_mut() {
                if world.environment.static_wall(&tile.block).is_some() {
                    tile.data = 0;
                }
            }
            self.invalidations.resized = Some((width, height));
        }
        Ok(())
    }

    pub fn load(&mut self, action: impl FnOnce(&mut Self)) {
        self.begin_load();
        action(self);
        self.end_load();
    }

    /// Original resize retains Tile and Building objects. It is not a new-map load.
    pub fn resize_map(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        size: super::map_resize_dialog::MapResizeValues,
    ) -> std::io::Result<()> {
        use crate::{
            content::Blocks, entities::units::BuildPlan, io::type_io::Object,
            world::building_configuration::configuration_for_reference,
        };
        use std::rc::Rc;
        self.clear_op();
        let (old_width, old_height) = (world.width(), world.height());
        let offset_x = (old_width - size.width) / 2 - size.shift_x;
        let offset_y = (old_height - size.height) / 2 - size.shift_y;
        let previous: Vec<_> = world.tiles.iter().map(Tile::object_ref).collect();
        self.loading = true;
        world.clear_buildings();
        world.tiles.replace_grid(size.width, size.height);
        world.logistics.states.clear_tile_bindings();
        let stone = world.block_ref(Blocks::STONE);
        let air = world.block_ref(Blocks::AIR);
        for x in 0..size.width {
            for y in 0..size.height {
                let (px, py) = (offset_x + x, offset_y + y);
                if px < 0 || py < 0 || px >= old_width || py >= old_height {
                    world.tiles.set(
                        x,
                        y,
                        Tile::with_editor_blocks(x, y, stone.clone(), air.clone(), air.clone()),
                    );
                    continue;
                }
                let tile_ref = &previous[(py * old_width + px) as usize];
                world.tiles.restore_grid_tile(tile_ref, x, y);
                let center = world
                    .resolve_tile(tile_ref)
                    .build
                    .as_ref()
                    .filter(|reference| {
                        world
                            .resolve_building_ref(units, reference, None)
                            .tile_ref()
                            == tile_ref
                    })
                    .cloned();
                let config = center
                    .as_ref()
                    .map(|reference| {
                        configuration_for_reference(world, units, reference).map(Rc::new)
                    })
                    .transpose()?;
                world.tiles.position_restored_tile(tile_ref, x, y);
                if let Some(reference) = center {
                    let block = world.resolve_tile(tile_ref).block.clone();
                    let offset = world.resolve_block(&block).offset;
                    let ignore_resize_config = {
                        let building = world.resolve_building_ref(units, &reference, None);
                        world.resolve_block(&building.block).ignore_resize_config
                    };
                    {
                        let building = world.resolve_building_ref_mut(units, &reference, None);
                        building.bind_tile_ref(tile_ref.clone());
                        building.x = x as f32 * crate::world::TILE_SIZE + offset;
                        building.y = y as f32 * crate::world::TILE_SIZE + offset;
                    }
                    world.logistics.states.bind_tile(&reference, tile_ref.pos());
                    let config = config.unwrap();
                    if !matches!(config.as_ref(), Object::Null) {
                        let transformed =
                            BuildPlan::point_config_shared(world, &block, &config, |point| {
                                if !ignore_resize_config {
                                    point.x = point.x.wrapping_sub(offset_x);
                                    point.y = point.y.wrapping_sub(offset_y);
                                }
                            })?;
                        if !Rc::ptr_eq(&transformed, &config) {
                            let editor = frame.state.rules.borrow().editor;
                            frame.state.rules.borrow_mut().editor = true;
                            crate::net::input_calls::tile_config(
                                frame,
                                world,
                                units,
                                combat,
                                None,
                                Some(&reference),
                                &transformed,
                            )?;
                            frame.state.rules.borrow_mut().editor = editor;
                        }
                    }
                }
            }
        }
        // A cropped center may still be referenced by a retained multiblock
        // proxy. That same Building stays in the world owner, with membership
        // still removed; only objects with no current tile move to retirement.
        let current_buildings: BTreeSet<_> = world
            .tiles
            .iter()
            .filter_map(|tile| tile.build.as_ref().map(|reference| reference.object_id()))
            .collect();
        let cropped: Vec<_> = world
            .buildings
            .values()
            .filter(|building| !current_buildings.contains(&building.object_ref().object_id()))
            .map(|building| building.id)
            .collect();
        for id in cropped {
            let building = world.buildings.remove(&id).unwrap();
            world.finish_removed_building(building);
        }
        // EditorRenderer.resize clears darkness before its full recache.
        for tile in world.tiles.iter_mut() {
            if world.environment.static_wall(&tile.block).is_some() {
                tile.data = 0;
            }
        }
        self.invalidations.resized = Some((size.width, size.height));
        self.loading = false;
        Ok(())
    }

    /// The desktop's canonical load spans reset, sector generation and renderer
    /// conversion; these phases hold the same MapEditor.load scope.
    pub fn begin_load(&mut self) {
        self.loading = true;
    }

    pub fn end_load(&mut self) {
        self.loading = false;
    }

    pub fn create_map(&self, world: &World, file: PathBuf) -> Map {
        Map::new(
            file,
            world.tiles.width,
            world.tiles.height,
            self.tags.clone(),
            true,
            -1,
            -1,
        )
    }

    pub fn draw_circle(
        &self,
        world: &mut World,
        x: i32,
        y: i32,
        mut drawer: impl FnMut(&mut Tile),
    ) {
        let radius = self.brush_size as i32;
        let distance = self.brush_size - 0.5 + 0.0001;
        for rx in -radius..=radius {
            for ry in -radius..=radius {
                if ((rx * rx + ry * ry) as f32) < distance * distance {
                    if let Some(tile) = world.tiles.get_mut(x + rx, y + ry) {
                        drawer(tile);
                    }
                }
            }
        }
    }

    pub fn draw_square(
        &self,
        world: &mut World,
        x: i32,
        y: i32,
        mut drawer: impl FnMut(&mut Tile),
    ) {
        let radius = self.brush_size as i32;
        for rx in -radius..=radius {
            for ry in -radius..=radius {
                if let Some(tile) = world.tiles.get_mut(x + rx, y + ry) {
                    drawer(tile);
                }
            }
        }
    }

    pub fn has_overlap(&self, world: &World, x: i32, y: i32) -> bool {
        let block = world.resolve_block(&self.draw_block);
        if let Some(tile) = world.tile(x, y) {
            // A surviving proxy can occupy its cropped center's old position.
            let is_center = world
                .build(x, y)
                .is_none_or(|building| building.tile_ref() == &tile.object_ref());
            if is_center
                && tile.block != self.draw_block
                && world.resolve_block(&tile.block).size == block.size
            {
                return false;
            }
        }
        let offset = -(block.size - 1) / 2;
        for dx in 0..block.size {
            for dy in 0..block.size {
                if world
                    .tile(x + offset + dx, y + offset + dy)
                    .is_some_and(|tile| world.resolve_block(&tile.block).is_multiblock())
                {
                    return true;
                }
            }
        }
        false
    }

    pub(super) fn record_tile_data(&mut self, tile: &Tile) {
        let (x, y) = (tile.x as i32, tile.y as i32);
        let data = TileOpData::get(tile.data, tile.floor_data, tile.overlay_data);
        self.add_tile_op(TileOp::get(x, y, OperationType::Data, data));
        self.add_tile_op(TileOp::get(x, y, OperationType::DataExtra, tile.extra_data));
    }

    // Java's Tile.setBlock clears occupied neighbors through EditorTile.setBlock.
    // Record those cells before the center so undo removes the footprint first
    // and redo places the new block last, at its original center.
    fn record_covered_blocks(
        &mut self,
        world: &World,
        x: i32,
        y: i32,
        access: &UnitCombatAccess<'_>,
    ) {
        // has_overlap admits an existing multiblock only for same-size replacement.
        // Its proxies share the old building recorded by the center setter.
        if world.resolve_block(&world.tiles.getn(x, y).block).is_multiblock() {
            return;
        }
        let block = world.resolve_block(&self.draw_block);
        let offset = -(block.size - 1) / 2;
        for dx in 0..block.size {
            for dy in 0..block.size {
                let (wx, wy) = (x + offset + dx, y + offset + dy);
                // Tile.setBlock only clears linked cells inside the map.
                let Some(tile) = world.tile(wx, wy) else {
                    continue;
                };
                let previous = world.resolve_block(&tile.block);
                if previous.is_air() {
                    continue;
                }
                // Detaching a building in World clears tile.data, including cliff masks.
                if block.has_building() && previous.save_data {
                    self.record_tile_data(tile);
                }
                if (wx, wy) != (x, y) {
                    let building = tile.build.as_ref().map(|reference| {
                        world.resolve_building_ref(access.world, reference, None)
                    });
                    EditorTile::record_block(
                        self, &tile.object_ref(), previous.id(), building,
                    );
                }
            }
        }
    }

    /// Paints with the selected block. The content-specific `placeEnded` callback
    /// receives the same tile/rotation when a block has saveConfig enabled.
    pub fn draw_blocks(
        &mut self,
        world: &mut World,
        mut x: i32,
        mut y: i32,
        square: bool,
        force_overlay: bool,
        mut tester: impl FnMut(&mut World, &crate::world::TileRef) -> bool,
        mut place_ended: impl FnMut(
            &mut World,
            i32,
            i32,
            &ContentRef,
            i32,
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
        ) -> std::io::Result<()>,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let block = world.resolve_block(&self.draw_block);
        let team = self.draw_team;
        let rotation = self.rotation;
        if block.is_multiblock() {
            // An imported image can be narrower than the footprint. Arc's
            // clamp selects the lower bound when the limits cross.
            let min = (block.size - 1) / 2;
            let margin = block.size / 2 + 1;
            x = Mathf::clamp_int(x, min, world.width() - margin);
            y = Mathf::clamp_int(y, min, world.height() - margin);
            if !self.has_overlap(world, x, y) {
                self.record_covered_blocks(world, x, y, access);
                let reference = self.draw_block.clone();
                EditorTile::set_block(
                    self, world, x, y, reference, team, rotation, false, combat, access, frame,
                )?;
                self.add_tile_op(TileOp::get(x, y, OperationType::Team, team as i8 as i32));
            }
            return Ok(());
        }
        let is_floor =
            block.is_floor() && self.draw_block != world.block_ref(crate::content::Blocks::AIR);
        let radius = self.brush_size as i32;
        let distance = self.brush_size - 0.5 + 0.0001;
        for rx in -radius..=radius {
            for ry in -radius..=radius {
                if !square && (rx * rx + ry * ry) as f32 >= distance * distance {
                    continue;
                }
                let (wx, wy) = (x + rx, y + ry);
                let Some(tile_ref) = world.tile(wx, wy).map(Tile::object_ref) else {
                    continue;
                };
                if !tester(world, &tile_ref) {
                    continue;
                }
                let tile = world.resolve_tile(&tile_ref);
                let old_data = TileOpData::get(tile.data, tile.floor_data, tile.overlay_data);
                let old_extra_data = tile.extra_data;
                let record_data = world.resolve_block(&self.draw_block).save_data
                    || world.resolve_block(&tile.floor).save_data
                    || world.resolve_block(&tile.overlay).save_data
                    || world.resolve_block(&tile.block).save_data;
                if record_data {
                    self.record_tile_data(tile);
                }
                let before = self.ops();
                let mut changed = false;
                if is_floor {
                    if force_overlay {
                        let reference = self.draw_block.clone();
                        EditorTile::set_overlay(self, world, wx, wy, reference, false, access, combat, frame)?;
                        changed = true;
                    } else if !(world.floor(&self.draw_block).unwrap().wall_ore
                        && !world.resolve_block(&world.tiles.getn(wx, wy).block).solid)
                    {
                        let reference = self.draw_block.clone();
                        EditorTile::set_floor(self, world, wx, wy, reference, false, access, combat, frame)?;
                        if !world
                            .resolve_block(&world.tiles.getn(wx, wy).overlay)
                            .is_overlay()
                            && !world.floor(&self.draw_block).unwrap().supports_overlay
                        {
                            let air = world.block_ref(crate::content::Blocks::AIR);
                            EditorTile::set_overlay(self, world, wx, wy, air, false, access, combat, frame)?;
                        }
                        changed = true;
                    }
                } else if !(world
                    .resolve_block(&world.tiles.getn(wx, wy).block)
                    .is_multiblock()
                    && !world.resolve_block(&self.draw_block).is_multiblock())
                {
                    if world.resolve_block(&self.draw_block).rotate
                        && world
                            .build(wx, wy)
                            .is_some_and(|building| building.rotation != rotation)
                    {
                        self.add_tile_op(TileOp::get(
                            wx,
                            wy,
                            OperationType::Rotation,
                            rotation as i8 as i32,
                        ));
                    }
                    let reference = self.draw_block.clone();
                    EditorTile::set_block(
                        self, world, wx, wy, reference, team, rotation, false, combat, access,
                        frame,
                    )?;
                    changed = !world.resolve_block(&self.draw_block).synthetic();
                    if world.resolve_block(&self.draw_block).synthetic() {
                        self.add_tile_op(TileOp::get(
                            wx,
                            wy,
                            OperationType::Team,
                            team as i8 as i32,
                        ));
                    }
                }
                if changed && world.resolve_block(&self.draw_block).save_config {
                    let block = self.draw_block.clone();
                    place_ended(world, wx, wy, &block, rotation, combat, access, frame)?;
                    self.invalidations
                        .static_tiles
                        .insert(world.tiles.getn(wx, wy).pos());
                }
                let tile = world.tiles.getn(wx, wy);
                if record_data
                    && self.ops() == before
                    && old_data == TileOpData::get(tile.data, tile.floor_data, tile.overlay_data)
                    && old_extra_data == tile.extra_data
                {
                    self.remove_last_ops(2);
                }
            }
        }
        Ok(())
    }

    pub fn add_cliffs(
        &mut self,
        world: &mut World,
        cliff: ContentRef,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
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
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if !world.resolve_block(&tile.block).is_static() || tile.block == cliff {
                continue;
            }
            let (x, y) = (tile.x as i32, tile.y as i32);
            let mut rotation = 0;
            for (bit, (dx, dy)) in D8.iter().copied().enumerate() {
                if world
                    .tile(x + dx, y + dy)
                    .is_some_and(|other| !world.resolve_block(&other.block).is_static())
                {
                    rotation |= 1 << bit;
                }
            }
            if rotation != 0 {
                EditorTile::set_block(
                    self,
                    world,
                    x,
                    y,
                    cliff.clone(),
                    0,
                    0,
                    false,
                    combat,
                    access,
                    frame,
                )?;
            }
            world.tiles.geti_mut(index).data = rotation as i8;
        }
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if tile.block != cliff && world.resolve_block(&tile.block).is_static() {
                let (x, y) = (tile.x as i32, tile.y as i32);
                let air = world.block_ref(crate::content::Blocks::AIR);
                EditorTile::set_block(self, world, x, y, air, 0, 0, false, combat, access, frame)?;
            }
        }
        self.flush_op();
        Ok(())
    }

    pub fn apply_filters(
        &mut self,
        world: &mut World,
        filters: &mut [crate::maps::filters::Filter],
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        // Source MapEditor.load leaves loading set when its action throws.
        self.loading = true;
        for filter in filters {
            filter.apply_editor(world, combat, access, frame)?;
        }
        self.loading = false;
        self.invalidations
            .static_tiles
            .extend(world.tiles.iter().map(Tile::pos));
        self.invalidations
            .block_tiles
            .extend(world.tiles.iter().map(Tile::pos));
        self.clear_op();
        Ok(())
    }

    pub fn clear_op(&mut self) {
        self.stack.clear();
    }
    pub fn can_undo(&self) -> bool {
        self.stack.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.stack.can_redo()
    }

    pub fn undo(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        self.stack.undo(&mut WorldOperationTarget {
            world,
            combat,
            access,
            frame,
            invalidations: &mut self.invalidations,
            loading: &mut self.loading,
        })?;
        Ok(())
    }

    pub fn redo(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        self.stack.redo(&mut WorldOperationTarget {
            world,
            combat,
            access,
            frame,
            invalidations: &mut self.invalidations,
            loading: &mut self.loading,
        })?;
        Ok(())
    }

    pub fn flush_op(&mut self) {
        if self
            .current_op
            .as_ref()
            .is_some_and(|operation| !operation.is_empty())
        {
            self.stack.add(self.current_op.take().unwrap());
        }
    }

    pub fn add_tile_op(&mut self, data: i64) {
        if self.loading {
            return;
        }
        self.current_op
            .get_or_insert_with(DrawOperation::new)
            .add_operation(data);
        self.invalidations
            .static_tiles
            .insert((TileOp::x(data) << 16) | (TileOp::y(data) & 0xffff));
    }

    pub fn ops(&self) -> usize {
        self.current_op.as_ref().map_or(0, DrawOperation::size)
    }

    pub fn remove_last_ops(&mut self, amount: usize) {
        if self.loading {
            return;
        }
        if let Some(operation) = self.current_op.as_mut() {
            operation.remove(amount);
        }
    }
}
