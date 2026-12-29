// Source: core/src/mindustry/core/NetClient.java
// Source: core/src/mindustry/core/NetServer.java
// Source: core/src/mindustry/net/Net.java
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use super::{
    EntityHandle, GameHost, HostError, HostEventHub, HostHandle, HostReference, HostValue,
    ScriptUiRequest, call_global, into_js,
};
use crate::net::{
    Net, call,
    client_commands::LocalCommandMessage,
    custom_packet_calls::{PacketContents, PacketDestination, send_custom_packet},
    rpc_schema::RpcId,
};
use boa_engine::{Context, JsResult, JsValue};
use mindustry_jvm_host::{PacketBytes, ReceivedPacket};

fn byte_index(bytes: &PacketBytes, name: &str) -> Result<usize, HostError> {
    name.parse::<usize>().ok().filter(|&i| i < bytes.len())
        .ok_or_else(|| HostError::new(format!("byte[] index out of bounds: {name}")))
}

pub(super) fn byte_field(bytes: &PacketBytes, name: &str) -> Result<HostValue, HostError> {
    if name == "length" {
        return Ok(HostValue::Number(bytes.len() as f64));
    }
    let value = bytes.get(byte_index(bytes, name)?).map_err(|e| HostError::new(e.to_string()))?;
    Ok(HostValue::Number((value as i8).into()))
}

pub(super) fn set_byte_field(
    bytes: &PacketBytes,
    name: &str,
    value: HostValue,
) -> Result<(), HostError> {
    let value = super::number_value(value)? as i32 as u8;
    bytes.set(byte_index(bytes, name)?, value).map_err(|e| HostError::new(e.to_string()))
}

fn nullable_string(value: &HostValue) -> Result<Option<&str>, HostError> {
    match value {
        HostValue::String(text) => Ok(Some(text)),
        HostValue::Null => Ok(None),
        _ => Err(HostError::new("Expected a string or null")),
    }
}

pub(super) fn bytes(values: &[HostValue]) -> Result<Vec<u8>, HostError> {
    values.iter().map(|value| match value {
        HostValue::Number(value) => Ok(*value as i32 as u8),
        _ => Err(HostError::new("Expected a byte")),
    }).collect()
}

fn sender_id(value: &HostValue) -> Result<Option<crate::EntityId>, HostError> {
    match value {
        HostValue::Object(object) => Ok(Some(object.player()?.id())),
        HostValue::Null => Ok(None),
        _ => Err(HostError::new("Expected a Player or null")),
    }
}

fn local_chat(hub: &HostEventHub, text: &str, play_sound: bool) {
    hub.request_ui(ScriptUiRequest::ChatMessage(LocalCommandMessage {
        formatted: text.to_owned(),
        sender: None,
        message: None,
        play_sound,
    }));
}

impl GameHost<'_> {
    pub(super) fn update_packet_handlers(
        &self,
        server: bool,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let [HostValue::Bool(binary), HostValue::String(key), HostValue::Array(ids)] = args else {
            return Err(HostError::new("Expected a packet type and its callback IDs"));
        };
        let ids = ids.iter().map(|id| super::number_value(id.clone()).map(|id| id as u64))
            .collect::<Result<Vec<_>, _>>()?;
        let registry = self.net_server.as_deref()
            .and_then(|server| server.client_commands.java_packet_handlers())
            .unwrap_or_else(|| self.event_hub.packet_handlers.borrow().clone());
        registry.list(server, *binary, key).set_scripts(&ids);
        Ok(HostValue::Undefined)
    }

    // Source: core/src/mindustry/core/NetClient.java:sendMessage
    pub(super) fn call_send_message(&mut self, args: &[HostValue]) -> Result<HostValue, HostError> {
        use HostValue::{Object, String};
        match args {
            [String(text)] => {
                let local = || {
                    if !self.headless {
                        local_chat(&self.event_hub, text, true);
                    }
                    Ok(())
                };
                if let Some(net) = self.net.as_deref_mut() {
                    call::send_message(net, text, local)
                } else {
                    local()
                }
            }
            [String(text), raw, from] => {
                let raw = nullable_string(raw)?;
                let sender = sender_id(from)?;
                if let Some(net) = self.net.as_deref_mut().filter(|n| n.transmits(RpcId::SendMessage2)) {
                    call::chat_packet(text, raw, sender).and_then(|packet| net.send_rpc(&packet))
                } else {
                    Ok(())
                }
            }
            [Object(connection), String(text), raw, from] => {
                let connection = connection.connection()?;
                let raw = nullable_string(raw)?;
                let sender = sender_id(from)?;
                if let Some(net) = self.net.as_deref_mut().filter(|n| n.connections.contains_session(connection)) {
                    call::send_player_chat(net, connection.id(), text, raw, sender)
                } else {
                    Ok(())
                }
            }
            _ => return Err(HostError::new("No matching Call.sendMessage overload")),
        }.map_err(|error| HostError::new(error.to_string()))?;
        Ok(HostValue::Undefined)
    }

    // Source: core/src/mindustry/entities/comp/PlayerComp.java:sendMessage
    pub(super) fn player_send_message(
        &mut self,
        player: &EntityHandle,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::String;
        let (text, from, raw) = match args {
            [String(text)] => (text, None, None),
            [String(text), from] => (text, sender_id(from)?, None),
            [String(text), from, raw] => (text, sender_id(from)?, nullable_string(raw)?),
            _ => return Err(HostError::new("No matching Player.sendMessage overload")),
        };
        if self.local_player.is_some_and(|id| self.logic.players.player(id).reference.ptr_eq(player)) {
            if !self.headless {
                local_chat(&self.event_hub, text, false);
            }
        } else if let Some(net) = self.net.as_deref_mut() {
            if let Some(connection) = self.logic.players.resolve_handle(player).con.as_ref()
                .filter(|connection| net.connections.contains_session(connection))
            {
                call::send_player_chat(net, connection.id(), text, raw, from)
                    .map_err(|error| HostError::new(error.to_string()))?;
            }
        }
        Ok(HostValue::Undefined)
    }

    pub(super) fn net_method(&self, name: &str) -> Result<HostValue, HostError> {
        let net = self.net.as_deref();
        Ok(HostValue::Bool(match name {
            "active" => net.is_some_and(Net::active),
            "server" => net.is_some_and(Net::server),
            "client" => net.is_some_and(Net::client),
            _ => return Err(HostError::new(format!("Unknown Net method '{name}'"))),
        }))
    }

    pub(super) fn player_connection(&self, player: &EntityHandle) -> HostValue {
        self.logic.players.resolve_handle(player).con.as_ref()
            .map_or(HostValue::Null, super::network_events::connection_value)
    }

    pub(super) fn send_packet(
        &mut self,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use PacketDestination::{Client, Clients, Server};

        let (destination, packet_type, contents) = match (name.starts_with("server"), args) {
            (true, [packet_type, contents]) => (Server, packet_type, contents),
            (false, [packet_type, contents]) => (Clients, packet_type, contents),
            (false, [HostValue::Object(connection), packet_type, contents])
                if connection.class() == "mindustry.net.NetConnection" =>
            {
                let reference = connection.connection()?;
                if !self.net.as_deref().is_some_and(|net| net.connections.contains_session(reference)) {
                    return Ok(HostValue::Undefined);
                }
                (Client(reference.id()), packet_type, contents)
            }
            _ => return Err(HostError::new(format!("No matching Call.{name} overload"))),
        };
        let packet_type = nullable_string(packet_type)?;
        let bytes;
        let contents = if name.contains("Binary") {
            bytes = match contents {
                HostValue::Array(values) => self::bytes(values)?,
                HostValue::Object(HostHandle { reference: Some(HostReference::PacketBytes(bytes)), .. }) => {
                    bytes.to_vec().map_err(|e| HostError::new(e.to_string()))?
                }
                _ => return Err(HostError::new("Expected byte[] packet contents")),
            };
            PacketContents::Binary(&bytes)
        } else {
            PacketContents::Text(nullable_string(contents)?)
        };

        if let Some(net) = self.net.as_deref_mut() {
            send_custom_packet(
                net,
                destination,
                name.ends_with("Reliable"),
                packet_type,
                contents,
            )
            .map_err(|error| HostError::new(error.to_string()))?;
        }
        Ok(HostValue::Undefined)
    }
}

/// Handlers are JavaScript objects owned by the persistent realm, not
/// callbacks borrowed from a short-lived GameHost or a particular session.
pub(in crate::modding) fn dispatch_packet(
    context: &mut Context,
    player: Option<&EntityHandle>,
    callback: u64,
    contents: ReceivedPacket<'_>,
) -> JsResult<()> {
    let player = match player {
        Some(player) => into_js(GameHost::player_value(player), context)?,
        None => JsValue::null(),
    };
    let value = match contents {
        ReceivedPacket::Text(None) => JsValue::null(),
        ReceivedPacket::Text(Some(text)) => boa_engine::JsString::from(text).into(),
        ReceivedPacket::Binary(bytes) => into_js(
            HostHandle::new("byte[]", format!("packet-bytes:{}", bytes.allocation_id()))
                .retaining(HostReference::PacketBytes(bytes.clone())),
            context,
        )?,
    };
    call_global(
        context,
        "__dispatchCustomPacket",
        &[JsValue::from(callback as f64), player, value],
    )?;
    Ok(())
}
