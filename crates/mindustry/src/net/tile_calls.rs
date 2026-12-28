// Source: core/src/mindustry/world/Tile.java (setTile, setFloor, setOverlay)
// Source: core/src/mindustry/io/TypeIO.java (readTile, readBlock, readTeam)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
//! Server-authored tile calls resolve their arguments at client delivery.
use crate::{
    ContentId, TeamId, TilePosition,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    editor::{EditorTile, MapEditor},
    entities::{CombatWorld, UnitCombatAccess},
    net::{Net, rpc::RpcPacket, rpc_schema::RpcId},
    world::TileRef,
};
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TileUpdate {
    Block {
        block: ContentId,
        team: TeamId,
        rotation: i32,
    },
    Floor {
        floor: ContentId,
        overlay: ContentId,
    },
    Overlay(ContentId),
}

impl TileUpdate {
    fn id(self) -> RpcId {
        match self {
            Self::Block { .. } => RpcId::SetTile,
            Self::Floor { .. } => RpcId::SetFloor,
            Self::Overlay(_) => RpcId::SetOverlay,
        }
    }

    fn packet(self, position: TilePosition) -> io::Result<RpcPacket> {
        RpcPacket::new(self.id(), |output| {
            output.write_i32(position)?;
            match self {
                Self::Block {
                    block,
                    team,
                    rotation,
                } => {
                    output.write_i16(block)?;
                    output.write_u8(team)?;
                    output.write_i32(rotation)
                }
                Self::Floor { floor, overlay } => {
                    output.write_i16(floor)?;
                    output.write_i16(overlay)
                }
                Self::Overlay(overlay) => output.write_i16(overlay),
            }
        })
    }

    pub(crate) fn send(self, net: &mut Net, position: TilePosition) -> io::Result<()> {
        if net.transmits(self.id()) {
            net.send_rpc(&self.packet(position)?)?;
        }
        Ok(())
    }

    fn read(packet: &RpcPacket) -> io::Result<(TilePosition, Self)> {
        packet.read(|input| {
            let position = input.read_i32()?;
            let update = match packet.id {
                RpcId::SetTile => Self::Block {
                    block: input.read_i16()?,
                    team: input.read_u8()?,
                    rotation: input.read_i32()?,
                },
                RpcId::SetFloor => Self::Floor {
                    floor: input.read_i16()?,
                    overlay: input.read_i16()?,
                },
                RpcId::SetOverlay => Self::Overlay(input.read_i16()?),
                _ => unreachable!(),
            };
            Ok((position, update))
        })
    }
}

/// Tile.setFloor always applies the overlay after the floor, including air.
pub(crate) fn apply_layers(
    editor: Option<&mut MapEditor>,
    world: &mut World,
    tile: &TileRef,
    floor: Option<ContentRef>,
    overlay: ContentRef,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) {
    if let Some(editor) = editor {
        let (x, y) = (tile.x(), tile.y());
        let in_game = frame.state.is_game();
        if let Some(floor) = floor {
            EditorTile::set_floor(editor, world, x, y, floor, in_game, access, frame);
        }
        EditorTile::set_overlay(editor, world, x, y, overlay, in_game, access, frame);
    } else {
        if let Some(floor) = floor {
            world.set_floor_on_tile_with_context(tile, floor, access, frame);
        }
        world.set_overlay_on_tile_with_context(tile, overlay, access, frame);
    }
}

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
/// These calls never echo to the server.
pub fn read_set_tile(
    editor: &mut MapEditor,
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    let (position, update) = TileUpdate::read(packet)?;
    let tile = world.tile_at(position).map(|tile| tile.object_ref());
    let (floor, overlay) = match update {
        TileUpdate::Block {
            block,
            team,
            rotation,
        } => {
            let block = world
                .blocks
                .get(block as usize)
                .map(|block| block.reference());
            return apply_set_tile(
                editor,
                world,
                tile.as_ref(),
                block,
                team,
                rotation,
                combat,
                access,
                frame,
            );
        }
        TileUpdate::Floor { floor, overlay } => (Some(world.block_ref(floor)), overlay),
        TileUpdate::Overlay(overlay) => (None, overlay),
    };
    let tile = tile.unwrap();
    let editor = world.resolve_tile(&tile).is_editor_tile().then_some(editor);
    let overlay = world.block_ref(overlay);
    apply_layers(editor, world, &tile, floor, overlay, access, frame);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_updates_preserve_type_io_field_order_and_widths() {
        for (update, id, fields) in [
            (
                TileUpdate::Block {
                    block: 0x105,
                    team: 254,
                    rotation: 3,
                },
                RpcId::SetTile,
                &[1, 5, 254, 0, 0, 0, 3][..],
            ),
            (
                TileUpdate::Floor {
                    floor: 0x106,
                    overlay: 0,
                },
                RpcId::SetFloor,
                &[1, 6, 0, 0][..],
            ),
            (TileUpdate::Overlay(0x107), RpcId::SetOverlay, &[1, 7][..]),
        ] {
            let position = 0x01020304;
            let packet = update.packet(position).unwrap();
            assert_eq!(packet.id, id);
            assert_eq!(&packet.data[..4], &[1, 2, 3, 4]);
            assert_eq!(&packet.data[4..], fields);
            assert_eq!(TileUpdate::read(&packet).unwrap(), (position, update));
        }
    }
}
