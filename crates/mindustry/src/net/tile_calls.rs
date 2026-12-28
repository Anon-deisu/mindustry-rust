// Source: core/src/mindustry/world/Tile.java (remote utility methods)
// Source: core/src/mindustry/io/TypeIO.java (readTile, readBlock, readTeam)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
//! Server-authored tile calls resolve their arguments at client delivery.
use crate::{
    ContentId, TeamId, TilePosition,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    editor::{EditorTile, MapEditor},
    entities::{CombatWorld, UnitCombatAccess},
    io::type_io,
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

enum Selection {
    Positions(Vec<TilePosition>),
    Rectangle([i32; 4]),
}

impl Selection {
    fn visit(
        self,
        world: &mut World,
        mut apply: impl FnMut(&mut World, TileRef) -> io::Result<()>,
    ) -> io::Result<()> {
        match self {
            Self::Positions(positions) => {
                for pos in positions {
                    if let Some(tile) = world.tile_ref_at(pos) {
                        apply(world, tile)?;
                    }
                }
            }
            Self::Rectangle([x, y, x2, y2]) => {
                // The original inclusive fill stops at the first missing tile.
                for tx in x..=x2 {
                    for ty in y..=y2 {
                        let Some(tile) = world.tile(tx, ty).map(|tile| tile.object_ref()) else {
                            return Ok(());
                        };
                        apply(world, tile)?;
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layer {
    Block(TeamId),
    Floor,
    Overlay,
}

fn read_batch(packet: &RpcPacket) -> io::Result<(Selection, ContentId, Layer)> {
    packet.read(|input| {
        let rectangle = match packet.id {
            RpcId::FillTileBlocks | RpcId::FillTileFloors | RpcId::FillTileOverlays => Some([
                input.read_i32()?,
                input.read_i32()?,
                input.read_i32()?,
                input.read_i32()?,
            ]),
            _ => None,
        };
        let block = input.read_i16()?;
        let layer = match packet.id {
            RpcId::SetTileBlocks | RpcId::FillTileBlocks => Layer::Block(input.read_u8()?),
            RpcId::SetTileFloors | RpcId::FillTileFloors => Layer::Floor,
            RpcId::SetTileOverlays | RpcId::FillTileOverlays => Layer::Overlay,
            _ => unreachable!(),
        };
        let selection = match rectangle {
            Some(bounds) => Selection::Rectangle(bounds),
            None => Selection::Positions(type_io::read_ints(input)?),
        };
        Ok((selection, block, layer))
    })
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
    match packet.id {
        RpcId::SetTeam => {
            let (pos, team) = packet.read(|input| Ok((input.read_i32()?, input.read_u8()?)))?;
            if let Some(build) = world.current_build_ref(pos) {
                crate::world::blocks::defense::block_unit_world::change_team(
                    world,
                    combat,
                    access.world,
                    frame,
                    &build,
                    team,
                    true,
                    None,
                    None,
                )?;
            }
            return Ok(());
        }
        RpcId::SetTeams => {
            let (positions, team) =
                packet.read(|input| Ok((type_io::read_ints(input)?, input.read_u8()?)))?;
            return crate::game::team_cleanup::apply_team_changes(
                world, combat, access, frame, &positions, team,
            );
        }
        RpcId::RemoveTile => {
            let position = packet.read(|input| input.read_i32())?;
            let tile = world.tile_ref_at(position);
            return apply_set_tile(
                editor,
                world,
                tile.as_ref(),
                Some(world.block_ref(0)),
                crate::game::team::DERELICT,
                0,
                combat,
                access,
                frame,
            );
        }
        RpcId::SetTileBlocks
        | RpcId::SetTileFloors
        | RpcId::SetTileOverlays
        | RpcId::FillTileBlocks
        | RpcId::FillTileFloors
        | RpcId::FillTileOverlays => {
            let (selection, block, layer) = read_batch(packet)?;
            let Some(block) = world.blocks.get(block as usize) else {
                return Ok(());
            };
            if (layer == Layer::Floor && !block.is_floor())
                || (layer == Layer::Overlay && !block.is_overlay())
            {
                return Ok(());
            }
            let block = block.reference();
            return selection.visit(world, |world, tile| {
                let is_editor = world.resolve_tile(&tile).is_editor_tile();
                match layer {
                    Layer::Block(team) => apply_set_tile(
                        editor,
                        world,
                        Some(&tile),
                        Some(block.clone()),
                        team,
                        0,
                        combat,
                        access,
                        frame,
                    ),
                    Layer::Floor => {
                        // Unlike the two-layer SetFloor packet, a bulk floor change
                        // leaves the current overlay untouched.
                        if is_editor {
                            EditorTile::set_floor(
                                editor,
                                world,
                                tile.x(),
                                tile.y(),
                                block.clone(),
                                frame.state.is_game(),
                                access,
                                frame,
                            );
                        } else {
                            world.set_floor_on_tile_with_context(
                                &tile,
                                block.clone(),
                                access,
                                frame,
                            );
                        }
                        Ok(())
                    }
                    Layer::Overlay => {
                        apply_layers(
                            is_editor.then_some(&mut *editor),
                            world,
                            &tile,
                            None,
                            block.clone(),
                            access,
                            frame,
                        );
                        Ok(())
                    }
                }
            });
        }
        RpcId::SetTile | RpcId::SetFloor | RpcId::SetOverlay => {}
        _ => unreachable!(),
    }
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

#[cfg(test)]
mod batch_tests {
    use super::*;
    use crate::world::{Block, BlockClass, BlockStore};

    fn visit(selection: Selection) -> io::Result<Vec<(i32, i32)>> {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut world = World::new(blocks, 0, 0);
        world.resize(3, 3);
        let mut order = Vec::new();
        selection.visit(&mut world, |_, tile| {
            order.push((tile.x(), tile.y()));
            Ok(())
        })?;
        Ok(order)
    }

    #[test]
    fn packed_positions_skip_missing_tiles_but_keep_duplicates() -> io::Result<()> {
        for (id, layer) in [
            (RpcId::SetTileBlocks, Layer::Block(254)),
            (RpcId::SetTileFloors, Layer::Floor),
            (RpcId::SetTileOverlays, Layer::Overlay),
        ] {
            let mut data = vec![1, 5];
            if id == RpcId::SetTileBlocks {
                data.push(254);
            }
            data.extend([0, 4, 0, 1, 0, 2, 0, 3, 0, 0, 0, 2, 0, 1, 0, 1, 0, 2]);
            let (selection, block, actual) = read_batch(&RpcPacket { id, data })?;
            assert_eq!((block, actual), (261, layer));
            assert_eq!(visit(selection)?, [(1, 2), (2, 1), (1, 2)]);
        }
        Ok(())
    }

    #[test]
    fn fills_are_inclusive_column_first_and_stop_on_first_missing_tile() -> io::Result<()> {
        for (id, layer) in [
            (RpcId::FillTileBlocks, Layer::Block(4)),
            (RpcId::FillTileFloors, Layer::Floor),
            (RpcId::FillTileOverlays, Layer::Overlay),
        ] {
            let mut data = vec![0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 2, 1, 5];
            if id == RpcId::FillTileBlocks {
                data.push(4);
            }
            let (selection, block, actual) = read_batch(&RpcPacket { id, data })?;
            assert_eq!((block, actual), (261, layer));
            assert_eq!(visit(selection)?, [(0, 1), (0, 2), (1, 1), (1, 2)]);
        }
        assert_eq!(visit(Selection::Rectangle([0, 1, 1, 3]))?, [(0, 1), (0, 2)]);
        assert!(visit(Selection::Rectangle([2, 2, 1, 2]))?.is_empty());
        Ok(())
    }
}
