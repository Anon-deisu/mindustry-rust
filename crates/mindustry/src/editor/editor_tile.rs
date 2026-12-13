// Source: core/src/mindustry/editor/EditorTile.java
use super::{MapEditor, OperationType, TileOp};
use crate::{
    TeamId,
    core::World,
    core::runtime_context::UnitFrameContext,
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess},
    world::{BlockKind, Building, TileRef, blocks::environment::runtime::EnvironmentBlock},
};

/// Editor-specific setters operating on the shared world tile arena. EditorTile
/// is a mutation policy rather than a second copy of each world Tile.
pub struct EditorTile;

impl EditorTile {
    fn skip(
        editor: &MapEditor,
        world: &World,
        in_game: bool,
        frame: &UnitFrameContext<'_, '_>,
    ) -> bool {
        in_game || frame.state.is_game() || editor.is_loading() || world.is_generating()
    }

    pub fn set_floor(
        editor: &mut MapEditor,
        world: &mut World,
        x: i32,
        y: i32,
        floor: ContentRef,
        in_game: bool,
        access: &mut UnitCombatAccess<'_>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let tile = world.tiles.getn(x, y).object_ref();
        Self::set_floor_ref(editor, world, &tile, floor, in_game, access, combat, frame)
    }

    pub fn set_floor_ref(
        editor: &mut MapEditor,
        world: &mut World,
        tile: &crate::world::TileRef,
        floor: ContentRef,
        in_game: bool,
        access: &mut UnitCombatAccess<'_>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        if Self::skip(editor, world, in_game, frame) {
            return world.set_floor_on_tile(tile, floor, access, combat, frame, None);
        }
        let previous = world.resolve_tile(tile).floor.clone();
        if world.resolve_block(&floor).is_overlay() {
            let allowed = world
                .floor(&previous)
                .unwrap()
                .has_surface(world.resolve_block(&previous))
                || !world.floor(&floor).unwrap().needs_surface;
            if allowed {
                Self::set_overlay_ref(editor, world, tile, floor, in_game, access, combat, frame)?;
            }
            return Ok(());
        }
        if previous == floor {
            return Ok(());
        }
        editor.add_tile_op(TileOp::get(
            tile.x(),
            tile.y(),
            OperationType::Floor,
            world.resolve_block(&previous).id() as i32,
        ));
        world.floor_changes = world.floor_changes.wrapping_add(1);
        world.resolve_tile_mut(tile).floor = floor.clone();
        crate::world::blocks::environment::EnvironmentRuntime::floor_changed_content_on_tile(
            world, &floor, tile, frame.services.headless,
        );
        Ok(())
    }

    pub fn set_overlay(
        editor: &mut MapEditor,
        world: &mut World,
        x: i32,
        y: i32,
        overlay: ContentRef,
        in_game: bool,
        access: &mut UnitCombatAccess<'_>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let tile = world.tiles.getn(x, y).object_ref();
        Self::set_overlay_ref(editor, world, &tile, overlay, in_game, access, combat, frame)
    }

    pub fn set_overlay_ref(
        editor: &mut MapEditor,
        world: &mut World,
        tile_ref: &crate::world::TileRef,
        overlay: ContentRef,
        in_game: bool,
        access: &mut UnitCombatAccess<'_>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        if Self::skip(editor, world, in_game, frame) {
            return world.set_overlay_on_tile(tile_ref, overlay, access, combat, frame, None);
        }
        let tile = world.resolve_tile(tile_ref);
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
            return Ok(());
        }
        if tile.overlay == overlay {
            return Ok(());
        }
        editor.add_tile_op(TileOp::get(
            tile_ref.x(),
            tile_ref.y(),
            OperationType::Overlay,
            world.resolve_block(&tile.overlay).id() as i32,
        ));
        // EditorTile.recache is suppressed in this normal-edit branch, while
        // Tile.setOverlay's synchronous event and proximity call still run.
        world.set_overlay_on_tile_with_recache(
            tile_ref, overlay.clone(), access, combat, frame, None, false,
        )?;
        world.floor_changes = world.floor_changes.wrapping_add(1);
        crate::world::blocks::environment::EnvironmentRuntime::floor_changed_content_on_tile(
            world, &overlay, tile_ref, frame.services.headless,
        );
        Ok(())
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
        if Self::skip(editor, world, in_game, frame) {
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
        let center =
            building.map_or_else(|| tile_ref.clone(), |building| building.tile_ref().clone());
        let replacement = world.resolve_block(&block);
        if replacement.is_multiblock() {
            Self::record_covered_blocks(editor, world, tile_ref, replacement.size, access);
        }
        Self::record_block(editor, &center, world.resolve_block(previous).id(), building);
        editor.invalidations.invalidate_linked_ref(world, &center);
        world.set_block_editor_on_tile(
            tile_ref, block.clone(), team, rotation, combat, access, frame,
        )?;
        if let Some(reference) = world.resolve_tile(tile_ref).build.clone() {
            world
                .resolve_building_ref_mut(access.world, &reference, None)
                .was_visible = true;
        }
        editor.invalidations.invalidate_linked_ref(world, tile_ref);
        // EditorTile.changed suppresses the live TileChangeEvent. The successful
        // editor setter advances the revision itself, outside history replay.
        world.tile_changes = world.tile_changes.wrapping_add(1);
        // EditorTile calls type.blockChanged a second time after advancing the
        // revision. Its receiver is the requested block even after nested edits.
        if let Some(definition) = world.environment.definitions.get(&block.object_id()).cloned() {
            match &*definition.borrow() {
                EnvironmentBlock::ColoredWall(wall) => {
                    wall.block_changed(world.resolve_tile_mut(tile_ref))
                }
                EnvironmentBlock::TiledWall(wall) => wall.block_changed(
                    world.resolve_block(&block),
                    world,
                    world.resolve_tile(tile_ref),
                    frame.services.headless,
                ),
                _ => {}
            }
        }
        Ok(())
    }

    // Tile.setBlock clears occupied neighbors through virtual EditorTile setters.
    // Record them before the new center so undo detaches the footprint first and
    // redo places the building last, at the original center.
    fn record_covered_blocks(
        editor: &mut MapEditor,
        world: &World,
        tile: &TileRef,
        size: i32,
        access: &UnitCombatAccess<'_>,
    ) {
        // Tile.preChanged removes every proxy of a building on the first hit.
        let mut removed = std::collections::HashSet::new();
        if let Some(building) = &world.resolve_tile(tile).build {
            removed.insert(building.object_id());
        }
        let air = world.block_ref(crate::content::Blocks::AIR);
        let offset = -(size - 1) / 2;
        for dx in 0..size {
            for dy in 0..size {
                let x = tile.x() + dx + offset;
                let y = tile.y() + dy + offset;
                if x == tile.x() && y == tile.y() {
                    continue;
                }
                let Some(other) = world.tile(x, y) else {
                    continue;
                };
                if other.block == air {
                    continue;
                }
                let building = if let Some(reference) = &other.build {
                    if !removed.insert(reference.object_id()) {
                        continue;
                    }
                    Some(world.resolve_building_ref(access.world, reference, None))
                } else {
                    None
                };
                if !other.is_editor_tile() {
                    continue;
                }
                let center =
                    building.map_or_else(|| other.object_ref(), |build| build.tile_ref().clone());
                Self::record_block(editor, &center, world.resolve_block(&other.block).id(), building);
                editor.invalidations.invalidate_linked_ref(world, &center);
            }
        }
    }

    fn record_block(
        editor: &mut MapEditor,
        center: &TileRef,
        previous: crate::ContentId,
        building: Option<&Building>,
    ) {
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
            previous as i32,
        ));
    }

    pub fn set_team(
        editor: &mut MapEditor,
        world: &mut World,
        x: i32,
        y: i32,
        team: TeamId,
        in_game: bool,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let tile = world.tiles.getn(x, y);
        let building = tile.build.clone();
        let previous = building.as_ref().map_or(0, |reference| {
            world.resolve_building_ref(access.world, reference, None).team
        });
        let editing = !Self::skip(editor, world, in_game, frame);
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
        // Tile.setTeam assigns Building.team directly, without changeTeam's
        // indexing, power or proximity callbacks. Undo uses the same assignment.
        if let Some(reference) = building {
            world.resolve_building_ref_mut(access.world, &reference, None).team = team;
        }
        if editing {
            editor.invalidations.invalidate_linked(world, x, y);
        }
    }
}
