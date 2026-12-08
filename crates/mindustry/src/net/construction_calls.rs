// Source: core/src/mindustry/world/blocks/ConstructBlock.java
// Source: core/src/mindustry/world/Build.java
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use crate::{
    TeamId,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, Unit, UnitCombatAccess, UnitRef, UnitWorld},
    io::{
        player_serialization,
        type_io::{self, Object},
    },
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::{TileRef, build::Build, blocks::construct_block::{ConstructActor, ConstructRuntime}},
};
use std::{io, rc::Rc};

pub fn handles(id: RpcId) -> bool {
    matches!(id, RpcId::BeginPlace | RpcId::BeginBreak | RpcId::ConstructFinish | RpcId::DeconstructFinish)
}

fn construct_actor(world: &World, units: &UnitWorld, reference: Option<UnitRef>) -> Option<ConstructActor> {
    reference.map(|reference| {
        let unit = units.resolve_ref(world, &reference, None);
        ConstructActor {
            id: unit.id,
            team: unit.team,
            is_player: unit.is_player(),
            unit: reference,
        }
    })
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
            type_io::write_object(
                output,
                config.as_deref().unwrap_or(&Object::Null),
                &|reference| {
                    world.resolve_building_ref_with_detached(
                        access.world, reference, &[], detached.as_deref().as_slice(), &[],
                    ).tile
                },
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

/// Decode against actual canonical content and entities, then call the source
/// body directly; a received packet never forwards through a generated wrapper.
pub fn read_call(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    packet: &RpcPacket,
    tech_node_ref: &impl Fn(
        crate::ctype::ContentKey,
        &World,
        &UnitWorld,
        &UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<crate::content::TechNodeRef>>,
) -> io::Result<()> {
    match packet.id {
        RpcId::BeginPlace => {
            let (builder, block, team, x, y, rotation, config) = packet.read(|input| {
                let builder = player_serialization::read_unit_reference(
                    input,
                    world,
                    units,
                    &frame.state.rules.borrow(),
                    frame.services.player_units,
                )?;
                let block = world
                    .blocks
                    .get(input.read_i16()? as usize)
                    .map(|block| block.reference());
                let team = input.read_u8()?;
                let x = input.read_i32()?;
                let y = input.read_i32()?;
                let rotation = input.read_i32()?;
                let config = type_io::read_object_net(
                    input,
                    world,
                    units,
                    frame.services.registry,
                    &|key| tech_node_ref(key, world, units, frame),
                )?;
                let config = match config {
                    Object::Null => None,
                    value => Some(Rc::new(value)),
                };
                Ok((builder, block, team, x, y, rotation, config))
            })?;
            let actor = construct_actor(world, units, builder);
            Build::begin_place(
                world,
                &mut UnitCombatAccess::new(units),
                actor,
                block.unwrap(),
                team,
                x,
                y,
                rotation,
                config,
                combat,
                frame,
                None,
            ).map(|_| ())
        }
        RpcId::BeginBreak => {
            let (builder, team, x, y) = packet.read(|input| {
                let builder = player_serialization::read_unit_reference(
                    input,
                    world,
                    units,
                    &frame.state.rules.borrow(),
                    frame.services.player_units,
                )?;
                Ok((builder, input.read_u8()?, input.read_i32()?, input.read_i32()?))
            })?;
            let actor = construct_actor(world, units, builder);
            Build::begin_break(
                world,
                &mut UnitCombatAccess::new(units),
                actor,
                team,
                x,
                y,
                combat,
                frame,
                None,
            ).map(|_| ())
        }
        RpcId::ConstructFinish => {
            let (tile, block, builder, rotation, team, config) = packet.read(|input| {
                let tile = world.tile_ref_at(input.read_i32()?);
                let block = world
                    .blocks
                    .get(input.read_i16()? as usize)
                    .map(|block| block.reference());
                let builder = player_serialization::read_unit_reference(
                    input,
                    world,
                    units,
                    &frame.state.rules.borrow(),
                    frame.services.player_units,
                )?;
                let rotation = input.read_i8()?;
                let team = input.read_u8()?;
                let config = type_io::read_object_net(
                    input,
                    world,
                    units,
                    frame.services.registry,
                    &|key| tech_node_ref(key, world, units, frame),
                )?;
                let config = match config {
                    Object::Null => None,
                    value => Some(Rc::new(value)),
                };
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
                let block = world
                    .blocks
                    .get(input.read_i16()? as usize)
                    .map(|block| block.reference());
                let builder = player_serialization::read_unit_reference(
                    input,
                    world,
                    units,
                    &frame.state.rules.borrow(),
                    frame.services.player_units,
                )?;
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
        _ => unreachable!("construction receiver handles only begin/finish RPCs"),
    }
}
