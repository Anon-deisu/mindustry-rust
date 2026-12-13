// Source: core/src/mindustry/editor/EditorTile.java
use crate::{ContentId, TeamId, core::World, world::BlockKind};
use super::{MapEditor, OperationType, TileOp, WorldOperationTarget};

/// Editor-specific setters operating on the shared world tile arena. EditorTile
/// is a mutation policy rather than a second copy of each world Tile.
pub struct EditorTile;

impl EditorTile {
    pub fn set_floor(editor: &mut MapEditor, world: &mut World, x: i32, y: i32, floor: ContentId, in_game: bool) {
        if in_game || editor.is_loading() || world.is_generating() {
            world.set_floor(x, y, floor);
            return;
        }
        let previous = world.tiles.getn(x, y).floor;
        if world.blocks[floor as usize].is_overlay() {
            if world.floors[&previous].has_surface() || !world.floors[&floor].needs_surface {
                Self::set_overlay(editor, world, x, y, floor, in_game);
            }
            return;
        }
        if previous == floor { return; }
        editor.add_tile_op(TileOp::get(x, y, OperationType::Floor, previous as i32));
        world.set_floor(x, y, floor);
    }

    pub fn set_overlay(editor: &mut MapEditor, world: &mut World, x: i32, y: i32, overlay: ContentId, in_game: bool) {
        if in_game || editor.is_loading() || world.is_generating() {
            world.set_overlay(x, y, overlay);
            return;
        }
        let tile = world.tiles.getn(x, y);
        let floor = &world.floors[&tile.floor];
        let target = &world.floors[&overlay];
        if !floor.has_surface() && target.needs_surface
            && (target.block.kind == BlockKind::OreBlock || !floor.supports_overlay || !target.supports_being_overlaid) { return; }
        if tile.overlay == overlay { return; }
        editor.add_tile_op(TileOp::get(x, y, OperationType::Overlay, tile.overlay as i32));
        world.set_overlay(x, y, overlay);
        world.floor_changes = world.floor_changes.wrapping_add(1);
    }

    pub fn set_block(editor: &mut MapEditor, world: &mut World, x: i32, y: i32, block: ContentId, team: TeamId, rotation: i32, in_game: bool) {
        if in_game || editor.is_loading() || world.is_generating() {
            world.set_block(x, y, block, team, rotation);
            return;
        }
        let tile = world.tiles.getn(x, y);
        let previous = tile.block;
        let building = world.build(x, y);
        if previous == block && building.is_none_or(|building| building.rotation == rotation) { return; }
        let (center_x, center_y) = building.map_or((x, y), |building| (building.tile_x(), building.tile_y()));
        if let Some(building) = building {
            editor.add_tile_op(TileOp::get(center_x, center_y, OperationType::Rotation, building.rotation as i8 as i32));
            editor.add_tile_op(TileOp::get(center_x, center_y, OperationType::Team, building.team as i8 as i32));
        }
        editor.add_tile_op(TileOp::get(center_x, center_y, OperationType::Block, previous as i32));
        WorldOperationTarget { world, invalidations: &mut editor.invalidations }.invalidate_linked(center_x, center_y);
        world.set_block(x, y, block, team, rotation);
        if let Some(building) = world.build_mut(x, y) { building.was_visible = true; }
        WorldOperationTarget { world, invalidations: &mut editor.invalidations }.invalidate_linked(x, y);
    }

    pub fn set_team(editor: &mut MapEditor, world: &mut World, x: i32, y: i32, team: TeamId, in_game: bool) {
        let tile = world.tiles.getn(x, y);
        let previous = world.build(x, y).map_or(0, |building| building.team);
        if !(in_game || editor.is_loading() || world.is_generating()) {
            if previous == team || !world.blocks[tile.block as usize].synthetic() { return; }
            editor.add_tile_op(TileOp::get(x, y, OperationType::Team, previous as i8 as i32));
        }
        if let Some(building) = world.build_mut(x, y) { building.team = team; }
        world.rebuild_proximity();
        WorldOperationTarget { world, invalidations: &mut editor.invalidations }.invalidate_linked(x, y);
    }
}
