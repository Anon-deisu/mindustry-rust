// Source: core/src/mindustry/input/InputHandler.java:buildingControlSelect,unitBuildingControlSelect
// Source: annotations/src/main/java/mindustry/annotations/remote/RemoteReadGenerator.java
use crate::{
    ContentId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitWorld},
    input::remote_control,
    io::player_serialization,
    net::{arc_net_provider::ConnectionId, rpc::RpcPacket, rpc_schema::RpcId},
};
use std::io;

pub fn read_call(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    connection: Option<ConnectionId>,
    packet: &RpcPacket,
    controlled_type: Option<&mut Option<ContentId>>,
) -> io::Result<()> {
    match packet.id {
        RpcId::BuildingControlSelect => {
            let (player, build) = packet.read(|input| {
                let player = match connection {
                    Some(connection) => frame.services.net.connections.get(&connection).unwrap().player,
                    None => {
                        let id = input.read_i32()?;
                        frame.players.player_group.contains(id).then_some(id)
                    }
                };
                let build = world
                    .build_at(input.read_i32()?)
                    .map(|build| build.object_ref());
                Ok((player, build))
            })?;
            remote_control::building_control_select(
                world,
                units,
                combat,
                frame,
                player,
                build.as_ref(),
            )
        }
        RpcId::UnitBuildingControlSelect => {
            let (unit, build) = packet.read(|input| {
                let unit = player_serialization::read_unit_reference(
                    input,
                    world,
                    units,
                    &frame.state.rules,
                    frame.services.player_units,
                )?;
                let build = world
                    .build_at(input.read_i32()?)
                    .map(|build| build.object_ref());
                Ok((unit, build))
            })?;
            remote_control::unit_building_control_select(
                world,
                units,
                combat,
                frame,
                unit.as_ref(),
                build.as_ref(),
                controlled_type,
            )
        }
        _ => unreachable!("building control reader is dispatched only for its two RPCs"),
    }
}
