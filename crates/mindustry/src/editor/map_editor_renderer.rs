// Source: core/src/mindustry/editor/MapEditor.java (updateRenderer)
// Source: core/src/mindustry/editor/EditorRenderer.java (resize)
use super::MapEditor;
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess},
    world::Tile,
};

impl MapEditor {
    pub(super) fn resize_renderer(&mut self, world: &mut World) {
        // EditorRenderer.resize clears StaticWall darkness before recaching.
        for tile in world.tiles.iter_mut() {
            if world.environment.static_wall(&tile.block).is_some() {
                tile.data = 0;
            }
        }
        self.invalidations.resized = Some((world.width(), world.height()));
    }

    /// Replace generated Tile objects with EditorTiles, retaining each original
    /// Building and its complete subclass state through the supplier call.
    pub fn update_renderer(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let mut builds = Vec::new();
        let air = world.block_ref(crate::content::Blocks::AIR);
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if let Some(reference) = &tile.build {
                if world.buildings[&reference.current_id()].tile_ref() == &tile.object_ref() {
                    builds.push(reference.clone());
                }
            }
            let mut replacement = Tile::with_editor_blocks(
                tile.x as i32,
                tile.y as i32,
                // The original EditorTile constructor accepts the old tile's
                // numeric IDs, then binds each through the current loader.
                // Its Building supplier below still retains the original body.
                world.block_ref(world.resolve_block(&tile.floor).id),
                world.block_ref(world.resolve_block(&tile.overlay).id),
                if tile.build.is_none() {
                    world.block_ref(world.resolve_block(&tile.block).id)
                } else {
                    air.clone()
                },
            );
            replacement.floor_data = tile.floor_data;
            replacement.extra_data = tile.extra_data;
            world.tiles.seti(index, replacement);
        }
        for reference in builds {
            let building = world.buildings.remove(&reference.current_id()).unwrap();
            let (x, y, block, team, rotation) = (
                building.tile_x(),
                building.tile_y(),
                building.block.clone(),
                building.team,
                building.rotation,
            );
            // This is an ownership move, not Tile.remove/onRemoved or payload
            // pickup. Other references continue resolving the same body.
            world.finish_removed_building(building);
            world.set_block_from_ref(
                x, y, block, team, rotation, &reference, combat, access, frame,
            )?;
        }
        self.resize_renderer(world);
        self.invalidations
            .static_tiles
            .extend(world.tiles.iter().map(Tile::pos));
        self.invalidations
            .block_tiles
            .extend(world.tiles.iter().map(Tile::pos));
        Ok(())
    }
}
