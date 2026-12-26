// Source: core/src/mindustry/world/Tile.java (setTile)
// Source: core/src/mindustry/io/TypeIO.java (readTile, readBlock, readTeam)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
//! The server-authored SetTile packet resolves its arguments at client delivery.
use crate::{
    TeamId,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    editor::{EditorTile, MapEditor},
    entities::{CombatWorld, UnitCombatAccess},
    net::rpc::RpcPacket,
    world::TileRef,
};
use std::io;

/// Original Tile.setTile body, including the receiver's EditorTile override.
/// Both local Call.setTile and packet delivery use the original editor owner.
pub fn apply_set_tile(
    editor: &mut MapEditor,
    world: &mut World,
    tile: Option<&TileRef>,
    block: Option<ContentRef>,
    team: TeamId,
    rotation: i32,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<()> {
    let Some(tile) = tile else {
        return Ok(());
    };
    // The Java body checks only tile; a non-null receiver requires a Block.
    let block = block.unwrap();
    if world.resolve_tile(tile).is_editor_tile() {
        EditorTile::set_block_ref(
            editor,
            world,
            tile,
            block,
            team,
            rotation,
            frame.state.is_game(),
            combat,
            access,
            frame,
        )
    } else {
        world.set_block_on_tile(tile, block, team, rotation, combat, access, frame, None)?;
        Ok(())
    }
}

/// Decode only when Net delivers the packet, after any world-loading queue.
/// This body does not forward or send: SetTile is a reliable server-to-client call.
pub fn read_set_tile(
    editor: &mut MapEditor,
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    let (tile, block, team, rotation) = packet.read(|input| {
        let tile = world
            .tile_at(input.read_i32()?)
            .map(|tile| tile.object_ref());
        let block_id = input.read_i16()?;
        let block = if block_id == -1 {
            None
        } else {
            world
                .blocks
                .get(block_id as usize)
                .map(|block| block.reference())
        };
        let team = input.read_u8()?;
        let rotation = input.read_i32()?;
        Ok((tile, block, team, rotation))
    })?;
    apply_set_tile(
        editor,
        world,
        tile.as_ref(),
        block,
        team,
        rotation,
        combat,
        access,
        frame,
    )
}
