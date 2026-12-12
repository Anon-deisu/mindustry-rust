// Source: core/src/mindustry/logic/LExecutor.java (SyncI, ClientDataI and syncVariable)
// Source: core/src/mindustry/logic/LExecutor.java (marker RPCs and setFlag)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use crate::{
    core::{Logic, World, runtime_context::RuntimeServices},
    entities::UnitWorld,
    game::{ObjectiveMarker, Rules, objective_markers::TextureReference},
    graphics::objective_marker_renderer::MarkerGraphics,
    io::type_io,
    logic::{LMarkerControl, LogicObject, marker_control, value_io::{self, ResolvedValue}},
    net::{Net, arc_net_provider::ConnectionId, rpc::RpcPacket, rpc_schema::RpcId},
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

/// LExecutor.setFlag shares the existing Rules set with objectives and scripts.
pub fn set_flag_body(rules: &Rules, flag: Option<String>, add: bool) -> io::Result<()> {
    // Arc ObjectSet.add(null) returns false. remove(null) calls locateKey(null).
    match (flag, add) {
        (Some(flag), true) => { rules.objective_flags.insert(flag); }
        (Some(flag), false) => { rules.objective_flags.remove(&flag); }
        (None, true) => {}
        (None, false) => return Err(io::Error::new(io::ErrorKind::InvalidData, "key cannot be null.")),
    }
    Ok(())
}

/// Generated marker arguments. Update carries three doubles, including NaN,
/// and Texture retains the original TypeIO object and its runtime references.
pub enum MarkerCall {
    Create(Option<ObjectiveMarker>),
    Remove,
    Update(LMarkerControl, [f64; 3]),
    Text(LMarkerControl, bool, Option<String>),
    Texture(Option<LogicObject>),
}

pub fn read_marker_call(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    let (id, mut call) = packet.read(|input| {
        let id = input.read_i32()?;
        let call = match packet.id {
            RpcId::CreateMarker => MarkerCall::Create(type_io::read_objective_marker(
                input, services.registry, &|pos| logic.world.current_build_ref(pos),
                services.marker_textures,
            )?),
            RpcId::RemoveMarker => MarkerCall::Remove,
            RpcId::UpdateMarker => MarkerCall::Update(
                type_io::read_marker_control(input)?,
                [input.read_f64()?, input.read_f64()?, input.read_f64()?],
            ),
            RpcId::UpdateMarkerText => MarkerCall::Text(
                type_io::read_marker_control(input)?, input.read_bool()?, type_io::read_string(input)?,
            ),
            RpcId::UpdateMarkerTexture => MarkerCall::Texture(value_io::read_runtime_object(
                input, &logic.world, &logic.units, services.registry, &|key| {
                    crate::content::runtime_context::read_tech_node(
                        &logic.world, &logic.units, &logic.weather.definitions,
                        services.planets, services.presets, key,
                    )
                },
            )?),
            _ => unreachable!(),
        };
        Ok((id, call))
    })?;
    call.apply(id, logic, services)
}

impl MarkerCall {
    fn apply(
        &mut self,
        id: i32,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        let markers = &mut logic.state.markers;
        match self {
            Self::Create(marker) => {
                if let Some(marker) = marker.take() {
                    markers.add(id, marker);
                }
            }
            Self::Remove => markers.remove(id),
            Self::Update(control, params) => {
                if markers.has(id) {
                    let graphics = services.marker_graphics.as_mut()
                        .map(|graphics| &mut **graphics as &mut dyn MarkerGraphics);
                    marker_control::update_marker(
                        markers, id, *control, *params, &mut logic.world, &mut logic.units, graphics,
                    )?;
                }
            }
            Self::Text(control, fetch, text) => {
                if *control != LMarkerControl::FlushText {
                    return Ok(());
                }
                if let Some(marker) = markers.get_mut(id) {
                    let locales = &logic.state.map_locales;
                    marker.set_text(text.clone(), *fetch, |key| {
                        services.logic_text.marker(locales, services.settings, key)
                    });
                }
            }
            Self::Texture(value) => {
                if let Some(marker) = markers.get_mut(id) {
                    let graphics = services.marker_graphics.as_mut()
                        .map(|graphics| &mut **graphics as &mut dyn MarkerGraphics);
                    let weathers = &logic.weather.definitions;
                    let planets = &*services.planets;
                    let presets = services.presets;
                    marker_control::update_marker_texture(
                        marker, TextureReference::from_logic(value.clone()),
                        &mut logic.world, &mut logic.units, graphics,
                        |value, world, units| marker_control::marker_content_icon(
                            value, world, units, weathers, planets, presets,
                        ),
                    )?;
                }
            }
        }
        Ok(())
    }

    /// CallGenerator's broadcast and single-connection variants both execute
    /// the server body first. Direct MakeMarkerI/SetMarkerI stay local.
    pub fn call(
        mut self,
        id: i32,
        target: Option<ConnectionId>,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        let rpc = match &self {
            Self::Create(_) => RpcId::CreateMarker,
            Self::Remove => RpcId::RemoveMarker,
            Self::Update(..) => RpcId::UpdateMarker,
            Self::Text(..) => RpcId::UpdateMarkerText,
            Self::Texture(_) => RpcId::UpdateMarkerTexture,
        };
        let creating = matches!(&self, Self::Create(Some(_)));
        if services.net.invokes_locally(rpc) {
            self.apply(id, logic, services)?;
        }
        if services.net.transmits(rpc) {
            let packet = RpcPacket::new(rpc, |out| {
                out.write_i32(id)?;
                let position = |reference: &BuildingRef| {
                    logic.world.resolve_building_ref(&logic.units, reference, None).tile
                };
                match &self {
                    // add() assigns channel indices on the original marker.
                    Self::Create(_) => type_io::write_objective_marker(
                        out, if creating { logic.state.markers.get(id) } else { None },
                        services.registry, &logic.world.blocks, &position,
                    ),
                    Self::Remove => Ok(()),
                    Self::Update(control, [p1, p2, p3]) => {
                        type_io::write_marker_control(out, *control)?;
                        out.write_f64(*p1)?;
                        out.write_f64(*p2)?;
                        out.write_f64(*p3)
                    }
                    Self::Text(control, fetch, text) => {
                        type_io::write_marker_control(out, *control)?;
                        out.write_bool(*fetch)?;
                        type_io::write_string(out, text.as_deref())
                    }
                    Self::Texture(value) => value_io::write_object(out, value.as_ref(), &position),
                }
            })?;
            match target {
                Some(connection) => services.net.send_rpc_to(connection, &packet)?,
                None => services.net.send_rpc(&packet)?,
            }
        }
        Ok(())
    }
}
