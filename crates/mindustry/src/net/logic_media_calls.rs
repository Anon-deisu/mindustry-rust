// Source: core/src/mindustry/logic/LExecutor.java (SyncI, ClientDataI and syncVariable)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use crate::{
    core::{Logic, World, runtime_context::RuntimeServices},
    entities::UnitWorld,
    io::type_io,
    logic::value_io::{self, ResolvedValue},
    net::{Net, rpc::RpcPacket, rpc_schema::RpcId},
    world::{BuildingRef, blocks::logic::{building_state, runtime::LogicState}},
};
use std::io;

/// Generated Call.syncVariable has called=none and targets=server: it sends to
/// clients without invoking the body on the sender (including offline games).
pub fn sync_variable_call(
    world: &World,
    units: &UnitWorld,
    net: &mut Net,
    building: &BuildingRef,
    variable: i32,
    value: &ResolvedValue,
) -> io::Result<()> {
    if net.transmits(RpcId::SyncVariable) {
        let packet = RpcPacket::new(RpcId::SyncVariable, |output| {
            output.write_i32(world.resolve_building_ref(units, building, None).tile)?;
            output.write_i32(variable)?;
            value_io::write_value(output, value, &|reference| {
                world.resolve_building_ref(units, reference, None).tile
            })
        })?;
        net.send_rpc(&packet)?;
    }
    Ok(())
}

/// These generated client-only calls omit their Player argument on the wire.
/// The existing server reader binds its current connection's original Player.
pub fn client_data_call(
    world: &World,
    units: &UnitWorld,
    net: &mut Net,
    channel: &[u16],
    value: &ResolvedValue,
    reliable: bool,
) -> io::Result<()> {
    let id = if reliable {
        RpcId::ClientLogicDataReliable
    } else {
        RpcId::ClientLogicDataUnreliable
    };
    if net.transmits(id) {
        let packet = RpcPacket::new(id, |output| {
            type_io::write_string_utf16(output, Some(channel))?;
            value_io::write_value(output, value, &|reference| {
                world.resolve_building_ref(units, reference, None).tile
            })
        })?;
        net.send_rpc(&packet)?;
    }
    Ok(())
}

/// Decode the original Building once, then the complete unboxed value before
/// the method body. Object-array members retain their decoded object handles.
pub fn read_sync_variable(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    let (building, variable, value) = packet.read(|input| {
        let building = logic.world.current_build_ref(input.read_i32()?);
        let variable = input.read_i32()?;
        let value = value_io::read_runtime(
            input, &logic.world, &logic.units, services.registry, &|key| {
                crate::content::runtime_context::read_tech_node(
                    &logic.world, &logic.units, &logic.weather.definitions,
                    services.planets, services.presets, key,
                )
            },
        )?;
        Ok((building, variable, value))
    })?;
    let Some(building) = building else { return Ok(()); };
    let Some(LogicState::Processor(processor)) = building_state::logic_state(
        &logic.world.processors, &logic.world, &logic.units, &building,
    ) else {
        return Ok(());
    };
    if let Some(variable) = processor.executor.optional_var(variable) {
        let mut variable = variable.borrow_mut();
        if !variable.constant {
            value.apply(&mut variable);
        }
    }
    Ok(())
}
