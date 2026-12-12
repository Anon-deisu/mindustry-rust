// Source: core/src/mindustry/world/Tile.java (setTile)
// Source: core/src/mindustry/io/TypeIO.java (readTile, readBlock, readTeam)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
//! Server-authored tile calls resolve their arguments against the world at delivery.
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

/// Tile.java:758-829. Resolve the block once at delivery, but look up each
/// receiver only after the preceding tile's synchronous callbacks have run.
pub fn read_bulk_tiles(
    editor: &mut MapEditor,
    logic: &mut crate::core::Logic,
    services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    use crate::{io::type_io, net::rpc_schema::RpcId};

    enum Targets {
        Rectangle(i32, i32, i32, i32),
        Positions(Vec<crate::TilePosition>),
    }
    enum Change {
        Block(ContentRef, TeamId),
        Floor(ContentRef),
        Overlay(ContentRef),
    }

    let world = &mut logic.world;
    let (targets, change) = packet.read(|input| {
        let rectangle = match packet.id {
            RpcId::FillTileBlocks | RpcId::FillTileFloors | RpcId::FillTileOverlays => {
                Some(Targets::Rectangle(
                    input.read_i32()?, input.read_i32()?, input.read_i32()?, input.read_i32()?,
                ))
            }
            _ => None,
        };
        let block = type_io::read_content_id(input)?.and_then(|id| world.blocks.get(id as usize));
        let change = match packet.id {
            RpcId::FillTileBlocks | RpcId::SetTileBlocks => {
                let team = input.read_u8()?;
                block.map(|block| Change::Block(block.reference(), team))
            }
            RpcId::FillTileFloors | RpcId::SetTileFloors => {
                block.filter(|block| block.is_floor())
                    .map(|block| Change::Floor(block.reference()))
            }
            RpcId::FillTileOverlays | RpcId::SetTileOverlays => {
                block.filter(|block| block.is_overlay())
                    .map(|block| Change::Overlay(block.reference()))
            }
            _ => unreachable!("bulk Tile receiver"),
        };
        let targets = match rectangle {
            Some(rectangle) => rectangle,
            None => Targets::Positions(type_io::read_ints(input)?),
        };
        Ok((targets, change))
    })?;

    // setTileBlocks ignores null. Floor and overlay calls require the matching
    // runtime type. fillTileBlocks dereferences its block only on a present tile.
    if change.is_none() && packet.id != RpcId::FillTileBlocks {
        return Ok(());
    }

    let mut frame = UnitFrameContext {
        event_owners: crate::core::simulation_events::EventOwners::default(),
        detached_turrets: Vec::new(),
        weather: &mut logic.weather,
        state: &mut logic.state,
        paths: &mut logic.pathfinder,
        fog: &mut logic.fog,
        players: &mut logic.players,
        effects: &mut logic.effects,
        spawner: &mut logic.spawner,
        unit_physics: &mut logic.physics,
        services,
    };
    let mut access = UnitCombatAccess::new(&mut logic.units);
    let combat = &mut logic.combat;
    let mut apply = |world: &mut World, tile: TileRef| {
        match &change {
            Some(Change::Block(block, team)) => apply_set_tile(
                editor, world, Some(&tile), Some(block.clone()), *team, 0,
                combat, &mut access, &mut frame,
            ),
            Some(Change::Floor(floor)) if world.resolve_tile(&tile).is_editor_tile() => {
                EditorTile::set_floor_ref(
                    editor, world, &tile, floor.clone(), frame.state.is_game(),
                    &mut access, combat, &mut frame,
                )
            }
            Some(Change::Floor(floor)) => {
                world.set_floor_on_tile(&tile, floor.clone(), &mut access, combat, &mut frame, None)
            }
            Some(Change::Overlay(overlay)) if world.resolve_tile(&tile).is_editor_tile() => {
                EditorTile::set_overlay_ref(
                    editor, world, &tile, overlay.clone(), frame.state.is_game(),
                    &mut access, combat, &mut frame,
                )
            }
            Some(Change::Overlay(overlay)) => {
                world.set_overlay_on_tile(&tile, overlay.clone(), &mut access, combat, &mut frame, None)
            }
            None => Err(io::Error::new(
                io::ErrorKind::InvalidData, "fillTileBlocks requires a block",
            )),
        }
    };
    match targets {
        Targets::Rectangle(x, y, x2, y2) => {
            for tx in x..=x2 {
                for ty in y..=y2 {
                    let Some(tile) = world.tile(tx, ty).map(|tile| tile.object_ref()) else {
                        return Ok(());
                    };
                    apply(world, tile)?;
                }
            }
        }
        Targets::Positions(positions) => {
            for position in positions {
                if let Some(tile) = world.tile_ref_at(position) {
                    apply(world, tile)?;
                }
            }
        }
    }
    Ok(())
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
        let tile = world.tile_at(input.read_i32()?).map(|tile| tile.object_ref());
        let block_id = input.read_i16()?;
        let block = if block_id == -1 {
            None
        } else {
            world.blocks.get(block_id as usize).map(|block| block.reference())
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

/// Single-tile calls share the live editor and frame used by SetTile.
pub fn read_single_tile(
    editor: &mut MapEditor,
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    use crate::{io::type_io, net::rpc_schema::RpcId, world::blocks::defense::block_unit_world};

    match packet.id {
        RpcId::SetTile => read_set_tile(editor, world, combat, access, frame, packet),
        RpcId::SetTeam => {
            let (build, team) = packet.read(|input| {
                Ok((world.current_build_ref(input.read_i32()?), input.read_u8()?))
            })?;
            let Some(build) = build else { return Ok(()); };
            block_unit_world::change_team(
                world, combat, access.world, frame, &build, team, true, None, None,
            )
        }
        RpcId::BuildDestroyed => {
            let build = packet.read(|input| Ok(world.current_build_ref(input.read_i32()?)))?;
            let Some(build) = build else { return Ok(()); };
            // The received body calls Building.killed directly. kill() would
            // enter the server-side Call.buildDestroyed gate again.
            block_unit_world::killed(world, combat, access, frame, &build, None, None)
        }
        RpcId::RemoveTile => {
            let tile = packet.read(|input| Ok(world.tile_ref_at(input.read_i32()?)))?
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "removeTile requires a tile"))?;
            let air = world.block_ref(crate::content::Blocks::AIR);
            apply_set_tile(
                editor, world, Some(&tile), Some(air), crate::game::team::DERELICT, 0,
                combat, access, frame,
            )
        }
        RpcId::SetFloor | RpcId::SetOverlay => {
            let (tile, floor, overlay) = packet.read(|input| {
                let tile = world.tile_ref_at(input.read_i32()?).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "terrain change requires a tile")
                })?;
                let layer = |id: Option<crate::ContentId>| {
                    id.and_then(|id| world.blocks.get(id as usize))
                        .filter(|block| block.is_floor())
                        .map(|block| block.reference())
                        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "expected Floor"))
                };
                let floor = if packet.id == RpcId::SetFloor {
                    Some(layer(type_io::read_content_id(input)?)?)
                } else {
                    None
                };
                Ok((tile, floor, layer(type_io::read_content_id(input)?)?))
            })?;
            let editor = world.resolve_tile(&tile).is_editor_tile().then_some(editor);
            apply_terrain(editor, world, &tile, floor, overlay, combat, access, frame)
        }
        _ => unreachable!("single-tile RPC dispatch"),
    }
}

/// Tile.setFloor applies both fields to the original receiver. A floor-change
/// listener may run between the two writes, including when it changes the map.
fn apply_terrain(
    editor: Option<&mut MapEditor>,
    world: &mut World,
    tile: &TileRef,
    floor: Option<ContentRef>,
    overlay: ContentRef,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<()> {
    if let Some(editor) = editor {
        if let Some(floor) = floor {
            EditorTile::set_floor_ref(
                editor, world, tile, floor, frame.state.is_game(), access, combat, frame,
            )?;
        }
        EditorTile::set_overlay_ref(
            editor, world, tile, overlay, frame.state.is_game(), access, combat, frame,
        )
    } else {
        if let Some(floor) = floor {
            world.set_floor_on_tile(tile, floor, access, combat, frame, None)?;
        }
        world.set_overlay_on_tile(tile, overlay, access, combat, frame, None)
    }
}

/// LExecutor.SetBlockI runs in-game, where EditorTile.skip() delegates to Tile.
/// Keep references through local callbacks and serialize only on the server.
pub(crate) fn set_terrain_net(
    world: &mut World,
    tile: &TileRef,
    floor: Option<&ContentRef>,
    overlay: &ContentRef,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<()> {
    use crate::net::rpc_schema::RpcId;
    let id = if floor.is_some() { RpcId::SetFloor } else { RpcId::SetOverlay };
    if frame.services.net.invokes_locally(id) {
        apply_terrain(None, world, tile, floor.cloned(), overlay.clone(), combat, access, frame)?;
    }
    if frame.services.net.transmits(id) {
        let packet = RpcPacket::new(id, |out| {
            out.write_i32(tile.pos())?;
            if let Some(floor) = floor {
                out.write_i16(world.resolve_block(floor).id())?;
            }
            out.write_i16(world.resolve_block(overlay).id())
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}
