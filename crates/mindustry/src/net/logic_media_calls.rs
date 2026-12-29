// Source: core/src/mindustry/logic/LExecutor.java
// Source: core/src/mindustry/core/NetServer.java:clientLogicDataReliable,clientLogicDataUnreliable
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
//! Generated logic media RPCs.  The packet body is deliberately kept here so
//! processors use the same TypeIO object codec as the rest of the network.
use crate::{
    content::runtime_context::unlockable_content_slices,
    core::{Logic, runtime_context::RuntimeServices},
    ctype::ContentType,
    entities::unit_world::UnitWorld,
    io::{data::{Reads, Writes}, type_io},
    logic::{LMarkerControl, value_io},
    net::{Net, rpc::RpcPacket, rpc_schema::RpcId},
    world::{
        BuildingRef,
        blocks::logic::{
            building_state,
            runtime::{self, LogicState},
        },
    },
};
use std::io;

/// CallGenerator uses the same TypeIO.readObjectSafe binding on both ends.
/// The packet owns live references before the receiver's method is invoked.
pub(super) fn read_object(
    input: &mut Reads<&[u8]>,
    logic: &Logic,
    services: &RuntimeServices<'_>,
) -> io::Result<type_io::Object> {
    type_io::read_object_net(input, &logic.world, &logic.units, services.registry, &|key| {
        if key.content_type == ContentType::Team {
            let entry = services.registry.team_entry(key.id).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "Missing TeamEntry owner")
            })?;
            return Ok(entry.tech_node.is_some());
        }
        Ok(unlockable_content_slices(
            &logic.world,
            &logic.units,
            &logic.weather.definitions,
            services.planets,
            services.presets,
            key,
        )
        .tech_node
        .is_some())
    })
}

/// SyncI calls the generated server-to-client method.  The generated wire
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
    send_logic_data(net, reliable, |output| {
        type_io::write_string_utf16(output, Some(channel))?;
        value_io::write_value(output, value, &|reference| {
            world.resolve_building_ref(units, reference, None).tile
        })
    })
}

/// Mod calls pass a Java Object directly, without LVar's numeric conversion.
pub fn send_client_logic_data(
    world: &crate::core::World,
    units: &UnitWorld,
    net: &mut Net,
    channel: Option<&str>,
    value: &type_io::Object,
    reliable: bool,
) -> io::Result<()> {
    send_logic_data(net, reliable, |output| {
        type_io::write_string(output, channel)?;
        type_io::write_object(output, value, &|reference| {
            world.resolve_building_ref(units, reference, None).tile
        })
    })
}

fn send_logic_data(
    net: &mut Net,
    reliable: bool,
    write: impl FnOnce(&mut Writes<Vec<u8>>) -> io::Result<()>,
) -> io::Result<()> {
    let id = if reliable {
        RpcId::ClientLogicDataReliable
    } else {
        RpcId::ClientLogicDataUnreliable
    };
    if !net.transmits(id) {
        return Ok(());
    }
    net.send_rpc(&RpcPacket::new(id, write)?)
}

/// LExecutor's remote methods do not replay instructions. In particular, a
/// CreateMarker packet replaces the supplied ID even at MakeMarkerI's cap.
pub fn read_client(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    match packet.id {
        RpcId::SyncVariable => return read_sync_variable(logic, services, packet),
        RpcId::SetFlag => {
            let (flag, add) =
                packet.read(|input| Ok((type_io::read_string(input)?, input.read_bool()?)))?;
            let flag =
                flag.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Null flag"))?;
            runtime::set_objective_flag(&mut logic.state.rules, &flag, add);
        }
        RpcId::CreateMarker => {
            let (id, mut marker) = packet.read(|input| {
                Ok((
                    input.read_i32()?,
                    type_io::read_objective_marker(input, services.registry)?,
                ))
            })?;
            marker.bind_texture_building(&logic.world);
            logic.state.markers.add(id, marker);
        }
        RpcId::RemoveMarker => {
            logic
                .state
                .markers
                .remove(packet.read(|input| input.read_i32())?);
        }
        RpcId::UpdateMarker => {
            let (id, control, p1, p2, p3) = packet.read(|input| {
                Ok((
                    input.read_i32()?,
                    type_io::read_marker_control(input)?,
                    input.read_f64()?,
                    input.read_f64()?,
                    input.read_f64()?,
                ))
            })?;
            if logic.state.markers.has(id) {
                logic.state.markers.control(id, control, p1, p2, p3);
            }
        }
        RpcId::UpdateMarkerText => {
            let (id, control, fetch, text) = packet.read(|input| {
                Ok((
                    input.read_i32()?,
                    type_io::read_marker_control(input)?,
                    input.read_bool()?,
                    type_io::read_string(input)?,
                ))
            })?;
            if control == LMarkerControl::FlushText {
                runtime::update_marker_text(
                    &mut logic.state,
                    services,
                    &logic.world.processors.globals,
                    id,
                    text.unwrap_or_default(),
                    fetch,
                );
            }
        }
        RpcId::UpdateMarkerTexture => {
            let (id, texture) = packet.read(|input| {
                Ok((input.read_i32()?, read_object(input, logic, services)?))
            })?;
            if let Some(holder) = logic
                .state
                .markers
                .get_mut(id)
                .and_then(|m| m.texture_mut())
            {
                let texture = value_io::logic_object(texture, &logic.world.items, &logic.world.liquids);
                holder.value = runtime::marker_texture(texture.as_ref(), &logic.world);
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

/// Client-side SyncVariable listener.  TypeIO resolves content and entity
/// handles before mutating the canonical processor variable.
fn read_sync_variable(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    let (tile, variable, value) = packet.read(|input| {
        let tile = input.read_i32()?;
        let variable = input.read_i32()?;
        let value = read_object(input, logic, services)?;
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
            value_io::ResolvedValue::from_runtime(value, &logic.world.items, &logic.world.liquids)
                .apply(&mut variable);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::settings::Settings,
        core::{
            World, net_client::NetClient, net_server::NetServer,
            runtime_context::RuntimePlayerUnitResolver,
        },
        game::{MarkerKind, ObjectiveMarker, Universe, objective_markers::TextureReference},
        net::administration::Administration,
        service::AchievementContext,
        world::{Block, BlockClass, BlockStore},
    };

    #[test]
    fn client_objective_calls_apply_live_flags_rules_and_markers() -> io::Result<()> {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut logic = Logic::new(World::new(blocks, 0, 0), Vec::new(), 0);
        let mut settings = Settings::new();
        let mut net = Net::default();
        net.set_client_connected();
        let registry = Default::default();
        let mut services = RuntimeServices {
            announcements: None,
            announcement_text: None,
            events: Default::default(),
            script_runtime: None,
            script_bundle: None,
            net: &mut net,
            net_server: &mut NetServer::new(Administration::load(&settings)?, false),
            net_client: None,
            planets: &mut [],
            presets: &[],
            universe: &mut Universe::new(&settings, 0),
            registry: &registry,
            settings: &mut settings,
            service: None,
            achievement: AchievementContext {
                console_shown: false,
                username: "",
            },
            regions: None,
            blocks: None,
            fog_renderer: None,
            minimap: None,
            player_units: &mut RuntimePlayerUnitResolver::new(),
            local_player_id: None,
            command_selection: None,
            headless: true,
            effect_viewport: None,
        };
        let flag = RpcPacket::new(RpcId::SetFlag, |out| {
            type_io::write_string(out, Some("stage1"))?;
            out.write_bool(true)
        })?;
        read_client(&mut logic, &mut services, &flag)?;
        let mut client = NetClient::new();
        let rule = RpcPacket::new(RpcId::SetRule, |out| {
            type_io::write_string(out, Some("waveSpacing"))?;
            type_io::write_string(out, Some("42.5"))
        })?;
        client.apply_rule(&mut logic, &rule, &registry)?;
        let objectives = RpcPacket::new(RpcId::SetObjectives, |out| {
            let bytes = b"[{class:Flag,flag:stage1},{class:Timer,parents:[0]}]";
            out.write_i32(bytes.len() as i32)?;
            out.write_all(bytes)
        })?;
        client.apply_objectives(&mut logic, &objectives, &registry)?;
        assert!(logic.state.rules.objective_flags.contains("stage1"));
        assert_eq!(logic.state.rules.wave_spacing, 42.5);
        let objectives = logic.state.rules.objectives.all();
        assert!(objectives[1].borrow().parents[0] == objectives[0]);
        drop(objectives);

        logic
            .state
            .map_locales
            .entry("en".into())
            .or_default()
            .insert("hint".into(), "Go!".into());
        let create = RpcPacket::new(RpcId::CreateMarker, |out| {
            out.write_i32(7)?;
            let bytes = b"{class:Text,world:true,minimap:false}";
            out.write_i32(bytes.len() as i32)?;
            out.write_all(bytes)
        })?;
        read_client(&mut logic, &mut services, &create)?;
        let update = RpcPacket::new(RpcId::UpdateMarker, |out| {
            out.write_i32(7)?;
            type_io::write_marker_control(out, LMarkerControl::Minimap)?;
            out.write_f64(1.0)?;
            out.write_f64(f64::NAN)?;
            out.write_f64(f64::NAN)
        })?;
        read_client(&mut logic, &mut services, &update)?;
        assert_eq!(logic.state.markers.map_markers, [7]);
        let text = RpcPacket::new(RpcId::UpdateMarkerText, |out| {
            out.write_i32(7)?;
            type_io::write_marker_control(out, LMarkerControl::FlushText)?;
            out.write_bool(true)?;
            type_io::write_string(out, Some("@hint"))
        })?;
        read_client(&mut logic, &mut services, &text)?;
        let MarkerKind::Text(text) = &logic.state.markers.get(7).unwrap().kind else {
            panic!("expected text marker");
        };
        assert_eq!(text.fetched_text.as_deref(), Some("Go!"));
        let replace = RpcPacket::new(RpcId::CreateMarker, |out| {
            out.write_i32(7)?;
            let marker = ObjectiveMarker::new(MarkerKind::Texture(Default::default()));
            type_io::write_objective_marker(out, &marker, &registry, &logic.world.blocks)
        })?;
        read_client(&mut logic, &mut services, &replace)?;
        assert!(logic.state.markers.map_markers.is_empty());
        let texture = RpcPacket::new(RpcId::UpdateMarkerTexture, |out| {
            out.write_i32(7)?;
            out.write_u8(4)?;
            type_io::write_string(out, Some("logo"))
        })?;
        read_client(&mut logic, &mut services, &texture)?;
        assert!(matches!(
            logic.state.markers.get(7).unwrap().texture(),
            Some(TextureReference::String(name)) if name == "logo"
        ));
        let remove = RpcPacket::new(RpcId::RemoveMarker, |out| out.write_i32(7))?;
        read_client(&mut logic, &mut services, &remove)?;
        read_client(&mut logic, &mut services, &update)?;
        assert_eq!(logic.state.markers.size(), 0);
        Ok(())
    }
}
