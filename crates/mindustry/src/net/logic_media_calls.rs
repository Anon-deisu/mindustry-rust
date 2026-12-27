// Source: core/src/mindustry/logic/LExecutor.java (syncVariable/clientData)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
//! Generated logic media RPCs.  The packet body is deliberately kept here so
//! processors use the same TypeIO object codec as the rest of the network.
use crate::{
    core::{runtime_context::RuntimeServices, Logic},
    entities::unit_world::UnitWorld,
    io::type_io,
    logic::value_io,
    net::{rpc::RpcPacket, rpc_schema::RpcId, Net},
    world::{blocks::logic::{building_state, runtime::LogicState}, BuildingRef},
};
use std::io;

/// SyncI calls the generated client-to-server method.  The generated wire
/// method has no local body and does nothing while offline.
pub fn sync_variable_call(
    world: &crate::core::World,
    units: &UnitWorld,
    net: &mut Net,
    building: &BuildingRef,
    variable: i32,
    value: &value_io::ResolvedValue,
) -> io::Result<()> {
    if !net.transmits(RpcId::SyncVariable) {
        return Ok(());
    }
    let tile = world.resolve_building_ref(units, building, None).tile;
    let packet = RpcPacket::new(RpcId::SyncVariable, |output| {
        output.write_i32(tile)?;
        output.write_i32(variable)?;
        value_io::write_value(output, value, &|reference| {
            world.resolve_building_ref(units, reference, None).tile
        })
    })?;
    net.send_rpc(&packet)
}

/// ClientDataI is a client-to-server generated RPC.  Player is an implicit
/// generated argument and is not present in this packet variant.
pub fn client_data_call(
    world: &crate::core::World,
    units: &UnitWorld,
    net: &mut Net,
    channel: &[u16],
    value: &value_io::ResolvedValue,
    reliable: bool,
) -> io::Result<()> {
    let id = if reliable {
        RpcId::ClientLogicDataReliable
    } else {
        RpcId::ClientLogicDataUnreliable
    };
    if !net.transmits(id) {
        return Ok(());
    }
    let packet = RpcPacket::new(id, |output| {
        type_io::write_string_utf16(output, Some(channel))?;
        value_io::write_value(output, value, &|reference| {
            world.resolve_building_ref(units, reference, None).tile
        })
    })?;
    net.send_rpc(&packet)
}

/// Client-side SyncVariable listener.  TypeIO resolves content and entity
/// handles before mutating the canonical processor variable.
pub fn read_sync_variable(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    let (tile, variable, value) = packet.read(|input| {
        let tile = input.read_i32()?;
        let variable = input.read_i32()?;
        let value = value_io::read_runtime(input, &logic.world, &logic.units, services.registry)?;
        Ok((tile, variable, value))
    })?;
    let Some(building) = logic.world.current_build_ref(tile) else {
        return Ok(());
    };
    let Some(LogicState::Processor(processor)) = building_state::logic_state(
        &logic.world.processors,
        &logic.world,
        &logic.units,
        &building,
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
