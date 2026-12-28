// Source: core/src/mindustry/world/Build.java
// Source: core/src/mindustry/world/blocks/ConstructBlock.java
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use crate::{
    TeamId,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, Unit, UnitCombatAccess, UnitRef, UnitWorld},
    io::{
        data::{Reads, Writes},
        player_serialization,
        type_io::{self, Object},
    },
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::{TileRef, blocks::construct_block::ConstructRuntime, build::Build},
};
use std::{io, rc::Rc};

pub fn handles(id: RpcId) -> bool {
    matches!(
        id,
        RpcId::BeginPlace | RpcId::BeginBreak | RpcId::ConstructFinish | RpcId::DeconstructFinish
    )
}

fn write_config(
    output: &mut Writes<Vec<u8>>,
    config: Option<&Object>,
    world: &World,
    units: &UnitWorld,
    detached: Option<&Unit>,
) -> io::Result<()> {
    type_io::write_object(output, config.unwrap_or(&Object::Null), &|reference| {
        world
            .resolve_building_ref_with_detached(units, reference, &[], detached.as_slice(), &[])
            .tile
    })
}

/// BuilderComp invokes these calls on every peer. Only the host starts the
/// build in multiplayer; clients wait for the authoritative Begin packet.
pub(crate) fn begin_place(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    unit: Option<&UnitRef>,
    result: ContentRef,
    team: TeamId,
    x: i32,
    y: i32,
    rotation: i32,
    config: Option<Rc<Object>>,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::BeginPlace) {
        Build::begin_place(
            world,
            access,
            unit,
            result.clone(),
            team,
            x,
            y,
            rotation,
            config.clone(),
            combat,
            frame,
            detached.as_deref_mut(),
        )?;
    }
    if frame.services.net.transmits(RpcId::BeginPlace) {
        let packet = RpcPacket::new(RpcId::BeginPlace, |output| {
            player_serialization::write_unit_reference_with_detached(
                output,
                unit,
                world,
                access.world,
                frame.services.player_units,
                detached.as_deref(),
            )?;
            output.write_i16(result.id())?;
            output.write_u8(team)?;
            output.write_i32(x)?;
            output.write_i32(y)?;
            output.write_i32(rotation)?;
            write_config(
                output,
                config.as_deref(),
                world,
                access.world,
                detached.as_deref(),
            )
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

pub(crate) fn begin_break(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    unit: Option<&UnitRef>,
    team: TeamId,
    x: i32,
    y: i32,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::BeginBreak) {
        Build::begin_break(
            world,
            access,
            unit,
            team,
            x,
            y,
            combat,
            frame,
            detached.as_deref_mut(),
        )?;
    }
    if frame.services.net.transmits(RpcId::BeginBreak) {
        let packet = RpcPacket::new(RpcId::BeginBreak, |output| {
            player_serialization::write_unit_reference_with_detached(
                output,
                unit,
                world,
                access.world,
                frame.services.player_units,
                detached.as_deref(),
            )?;
            output.write_u8(team)?;
            output.write_i32(x)?;
            output.write_i32(y)
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

/// Generated Call.constructFinish: invoke the source body before serialization.
pub fn construct_finish(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    tile: Option<&TileRef>,
    block: Option<ContentRef>,
    builder: Option<&UnitRef>,
    rotation: i8,
    team: TeamId,
    config: Option<Rc<Object>>,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::ConstructFinish) {
        ConstructRuntime::construct_finish_body(
            world,
            access,
            combat,
            frame,
            tile,
            block.clone(),
            builder,
            rotation,
            team,
            config.clone(),
            detached.as_deref_mut(),
        )?;
    }
    if frame.services.net.transmits(RpcId::ConstructFinish) {
        let packet = RpcPacket::new(RpcId::ConstructFinish, |output| {
            output.write_i32(tile.map_or(-1, TileRef::pos))?;
            output.write_i16(block.as_ref().map_or(-1, ContentRef::id))?;
            player_serialization::write_unit_reference_with_detached(
                output,
                builder,
                world,
                access.world,
                frame.services.player_units,
                detached.as_deref(),
            )?;
            output.write_i8(rotation)?;
            output.write_u8(team)?;
            write_config(
                output,
                config.as_deref(),
                world,
                access.world,
                detached.as_deref(),
            )
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

pub fn deconstruct_finish(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    tile: Option<&TileRef>,
    block: Option<ContentRef>,
    builder: Option<&UnitRef>,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::DeconstructFinish) {
        ConstructRuntime::deconstruct_finish_body(
            world,
            access,
            combat,
            frame,
            tile,
            block.clone(),
            builder,
            detached.as_deref_mut(),
        )?;
    }
    if frame.services.net.transmits(RpcId::DeconstructFinish) {
        let packet = RpcPacket::new(RpcId::DeconstructFinish, |output| {
            output.write_i32(tile.map_or(-1, TileRef::pos))?;
            output.write_i16(block.as_ref().map_or(-1, ContentRef::id))?;
            player_serialization::write_unit_reference_with_detached(
                output,
                builder,
                world,
                access.world,
                frame.services.player_units,
                detached.as_deref(),
            )
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

fn read_unit(
    input: &mut Reads<&[u8]>,
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<Option<UnitRef>> {
    player_serialization::read_unit_reference(
        input,
        world,
        units,
        &frame.state.rules,
        frame.services.player_units,
    )
}

fn read_block(input: &mut Reads<&[u8]>, world: &World) -> io::Result<Option<ContentRef>> {
    Ok(world
        .blocks
        .get(input.read_i16()? as usize)
        .map(|block| block.reference()))
}

/// Decode against actual canonical content and entities, then call the source
/// body directly; a received packet never forwards through a generated wrapper.
pub fn read_call(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    packet: &RpcPacket,
    tech_node_exists: &impl Fn(
        crate::ctype::ContentKey,
        &World,
        &UnitWorld,
        &UnitFrameContext<'_, '_>,
    ) -> io::Result<bool>,
) -> io::Result<()> {
    let read_config = |input: &mut Reads<&[u8]>,
                       world: &World,
                       units: &UnitWorld,
                       frame: &UnitFrameContext<'_, '_>| {
        type_io::read_object_net(input, world, units, frame.services.registry, &|key| {
            tech_node_exists(key, world, units, frame)
        })
        .map(|config| match config {
            Object::Null => None,
            value => Some(Rc::new(value)),
        })
    };
    match packet.id {
        RpcId::BeginPlace => {
            let (unit, result, team, x, y, rotation, config) = packet.read(|input| {
                let unit = read_unit(input, world, units, frame)?;
                let result = read_block(input, world)?;
                let team = input.read_u8()?;
                let x = input.read_i32()?;
                let y = input.read_i32()?;
                let rotation = input.read_i32()?;
                let config = read_config(input, world, units, frame)?;
                Ok((unit, result, team, x, y, rotation, config))
            })?;
            // Build.validPlaceIgnoreUnits rejects a null result.
            let Some(result) = result else {
                return Ok(());
            };
            Build::begin_place(
                world,
                &mut UnitCombatAccess::new(units),
                unit.as_ref(),
                result,
                team,
                x,
                y,
                rotation,
                config,
                combat,
                frame,
                None,
            )?;
            Ok(())
        }
        RpcId::BeginBreak => {
            let (unit, team, x, y) = packet.read(|input| {
                let unit = read_unit(input, world, units, frame)?;
                Ok((unit, input.read_u8()?, input.read_i32()?, input.read_i32()?))
            })?;
            Build::begin_break(
                world,
                &mut UnitCombatAccess::new(units),
                unit.as_ref(),
                team,
                x,
                y,
                combat,
                frame,
                None,
            )?;
            Ok(())
        }
        RpcId::ConstructFinish => {
            let (tile, block, builder, rotation, team, config) = packet.read(|input| {
                let tile = world.tile_ref_at(input.read_i32()?);
                let block = read_block(input, world)?;
                let builder = read_unit(input, world, units, frame)?;
                let rotation = input.read_i8()?;
                let team = input.read_u8()?;
                let config = read_config(input, world, units, frame)?;
                Ok((tile, block, builder, rotation, team, config))
            })?;
            ConstructRuntime::construct_finish_body(
                world,
                &mut UnitCombatAccess::new(units),
                combat,
                frame,
                tile.as_ref(),
                block,
                builder.as_ref(),
                rotation,
                team,
                config,
                None,
            )
        }
        RpcId::DeconstructFinish => {
            let (tile, block, builder) = packet.read(|input| {
                let tile = world.tile_ref_at(input.read_i32()?);
                let block = read_block(input, world)?;
                let builder = read_unit(input, world, units, frame)?;
                Ok((tile, block, builder))
            })?;
            ConstructRuntime::deconstruct_finish_body(
                world,
                &mut UnitCombatAccess::new(units),
                combat,
                frame,
                tile.as_ref(),
                block,
                builder.as_ref(),
                None,
            )
        }
        _ => unreachable!("not a construction RPC"),
    }
}
