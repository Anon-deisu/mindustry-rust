// Source: core/src/mindustry/editor/EditorTile.java
use super::{MapEditor, OperationType, TileOp};
use crate::{
    TeamId,
    core::World,
    core::runtime_context::UnitFrameContext,
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess},
    world::{
        BlockKind, Building, Tile, TileRef,
        blocks::environment::{EnvironmentBlock, EnvironmentRuntime},
    },
};

/// Editor-specific setters operating on the shared world tile arena. EditorTile
/// is a mutation policy rather than a second copy of each world Tile.
pub struct EditorTile;

impl EditorTile {
    pub fn set_floor(
        editor: &mut MapEditor,
        world: &mut World,
        x: i32,
        y: i32,
        floor: ContentRef,
        in_game: bool,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        if in_game || editor.is_loading() || world.is_generating() {
            world.set_floor_ref_with_context(x, y, floor, access, frame);
            return;
        }
        let previous = world.tiles.getn(x, y).floor.clone();
        if world.resolve_block(&floor).is_overlay() {
            let allowed = world
                .floor(&previous)
                .unwrap()
                .has_surface(world.resolve_block(&previous))
                || !world.floor(&floor).unwrap().needs_surface;
            if allowed {
                Self::set_overlay(editor, world, x, y, floor, in_game, access, frame);
            }
            return;
        }
        if previous == floor {
            return;
        }
        editor.add_tile_op(TileOp::get(
            x,
            y,
            OperationType::Floor,
            world.resolve_block(&previous).id as i32,
        ));
        // EditorTile.setFloor writes the floor directly, without dispatching
        // the in-game floor/indexer change path.
        world.floor_changes = world.floor_changes.wrapping_add(1);
        world.tiles.getn_mut(x, y).floor = floor;
        EnvironmentRuntime::floor_changed(world, x, y);
    }

    pub fn set_overlay(
        editor: &mut MapEditor,
        world: &mut World,
        x: i32,
        y: i32,
        overlay: ContentRef,
        in_game: bool,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        if in_game || editor.is_loading() || world.is_generating() {
            world.set_overlay_ref_with_context(x, y, overlay, access, frame);
            return;
        }
        let tile = world.tiles.getn(x, y);
        let disallowed = {
            let floor = world.floor(&tile.floor).unwrap();
            let target = world.floor(&overlay).unwrap();
            !floor.has_surface(world.resolve_block(&tile.floor))
                && target.needs_surface
                && (world.resolve_block(&overlay).kind == BlockKind::OreBlock
                    || !floor.supports_overlay
                    || !target.supports_being_overlaid)
        };
        if disallowed {
            return;
        }
        if tile.overlay == overlay {
            return;
        }
        editor.add_tile_op(TileOp::get(
            x,
            y,
            OperationType::Overlay,
            world.resolve_block(&tile.overlay).id as i32,
        ));
        world.set_overlay_ref_with_context(x, y, overlay, access, frame);
        world.floor_changes = world.floor_changes.wrapping_add(1);
        let tile = world.tiles.getn_mut(x, y);
        if let Some(definition) = world.environment.definitions.get(&tile.overlay.object_id()) {
            if let EnvironmentBlock::ColoredFloor(config) = &*definition.borrow() {
                config.floor_changed(tile);
            }
        }
    }

    pub fn set_block(
        editor: &mut MapEditor,
        world: &mut World,
        x: i32,
        y: i32,
        block: ContentRef,
        team: TeamId,
        rotation: i32,
        in_game: bool,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let tile = world.tiles.getn(x, y).object_ref();
        Self::set_block_ref(
            editor, world, &tile, block, team, rotation, in_game, combat, access, frame,
        )
    }

    /// The virtual EditorTile setter operates on the captured original tile.
    pub fn set_block_ref(
        editor: &mut MapEditor,
        world: &mut World,
        tile_ref: &crate::world::TileRef,
        block: ContentRef,
        team: TeamId,
        rotation: i32,
        in_game: bool,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        if in_game || editor.is_loading() || world.is_generating() {
            world
                .set_block_on_tile(tile_ref, block, team, rotation, combat, access, frame, None)?;
            return Ok(());
        }
        let tile = world.resolve_tile(tile_ref);
        let previous = &tile.block;
        let building = tile
            .build
            .as_ref()
            .map(|reference| world.resolve_building_ref(access.world, reference, None));
        if previous == &block && building.is_none_or(|building| building.rotation == rotation) {
            return Ok(());
        }
        let center = Self::record_block(editor, world, tile, building);
        let size = world.resolve_block(&block).size;
        if size > 1 {
            // Tile.setBlock's first pass clears the other cells via virtual
            // EditorTile.setBlock(air). World performs that pass internally;
            // capture each displaced block here in the same dx/dy order.
            let offset = -(size - 1) / 2;
            let mut cleared = std::collections::HashSet::new();
            if let Some(building) = building {
                cleared.insert(building.object_id);
            }
            for dx in 0..size {
                for dy in 0..size {
                    let (x, y) = (tile_ref.x() + offset + dx, tile_ref.y() + offset + dy);
                    if (x, y) == (tile_ref.x(), tile_ref.y()) {
                        continue;
                    }
                    let Some(other) = world.tile(x, y) else {
                        continue;
                    };
                    if world.resolve_block(&other.block).is_air()
                        || other
                            .build
                            .as_ref()
                            .is_some_and(|reference| !cleared.insert(reference.object_id()))
                    {
                        continue;
                    }
                    let displaced = other
                        .build
                        .as_ref()
                        .map(|reference| world.resolve_building_ref(access.world, reference, None));
                    Self::record_block(editor, world, other, displaced);
                    world.tile_changes = world.tile_changes.wrapping_add(1);
                }
            }
        }
        editor.invalidations.invalidate_linked_ref(world, &center);
        world.set_block_editor_on_tile(tile_ref, block, team, rotation, combat, access, frame)?;
        if let Some(reference) = world.resolve_tile(tile_ref).build.clone() {
            world
                .resolve_building_ref_mut(access.world, &reference, None)
                .was_visible = true;
        }
        editor.invalidations.invalidate_linked_ref(world, tile_ref);
        world.tile_changes = world.tile_changes.wrapping_add(1);
        EnvironmentRuntime::block_changed_on_tile(world, tile_ref);
        Ok(())
    }

    fn record_block(
        editor: &mut MapEditor,
        world: &World,
        tile: &Tile,
        building: Option<&Building>,
    ) -> TileRef {
        let center =
            building.map_or_else(|| tile.object_ref(), |building| building.tile_ref().clone());
        if let Some(building) = building {
            editor.add_tile_op(TileOp::get(
                center.x(),
                center.y(),
                OperationType::Rotation,
                building.rotation as i8 as i32,
            ));
            editor.add_tile_op(TileOp::get(
                center.x(),
                center.y(),
                OperationType::Team,
                building.team as i8 as i32,
            ));
        }
        editor.add_tile_op(TileOp::get(
            center.x(),
            center.y(),
            OperationType::Block,
            world.resolve_block(&tile.block).id as i32,
        ));
        center
    }

    pub fn set_team(
        editor: &mut MapEditor,
        world: &mut World,
        x: i32,
        y: i32,
        team: TeamId,
        in_game: bool,
        _access: &mut UnitCombatAccess<'_>,
        _frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let tile = world.tiles.getn(x, y);
        let previous = world.build(x, y).map_or(0, |building| building.team);
        let editing = !in_game && !editor.is_loading() && !world.is_generating();
        if editing {
            if previous == team || !world.resolve_block(&tile.block).synthetic() {
                return;
            }
            editor.add_tile_op(TileOp::get(
                x,
                y,
                OperationType::Team,
                previous as i8 as i32,
            ));
        }
        if let Some(building) = world.build_mut(x, y) {
            building.team = team;
        }
        if editing {
            editor.invalidations.invalidate_linked(world, x, y);
        }
    }
}
