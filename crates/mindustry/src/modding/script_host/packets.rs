// Source: core/src/mindustry/core/NetClient.java
// Source: core/src/mindustry/core/NetServer.java
// Source: core/src/mindustry/net/Net.java
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use super::{EntityHandle, GameHost, HostError, HostValue, call_global, into_js};
use crate::net::{
    Net,
    custom_packet_calls::{PacketContents, PacketDestination, send_custom_packet},
};
use boa_engine::{Context, JsResult, JsString, JsValue, object::builtins::JsInt8Array};

fn nullable_string(value: &HostValue) -> Result<Option<&str>, HostError> {
    match value {
        HostValue::String(text) => Ok(Some(text)),
        HostValue::Null => Ok(None),
        _ => Err(HostError::new("Expected a string or null")),
    }
}

impl GameHost<'_> {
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
        let Some(net) = self.net.as_deref() else {
            return HostValue::Null;
        };
        let Some(connection) = net.connections.values().find(|connection| {
            connection.player.is_some_and(|id| {
                self.logic
                    .players
                    .players
                    .get(&id)
                    .is_some_and(|p| p.reference.ptr_eq(player))
            })
        }) else {
            return HostValue::Null;
        };
        let reference = net.connections.reference(connection.id);
        Self::handle(
            "mindustry.net.NetConnection",
            format!("connection:{}:{}", connection.id, reference.allocation_id()),
        )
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
                (
                    Client(self.connection(connection.key())?.id()),
                    packet_type,
                    contents,
                )
            }
            _ => return Err(HostError::new(format!("No matching Call.{name} overload"))),
        };
        let packet_type = nullable_string(packet_type)?;
        let bytes;
        let contents = if name.contains("Binary") {
            let HostValue::Array(values) = contents else {
                return Err(HostError::new("Expected byte[] packet contents"));
            };
            bytes = values
                .iter()
                .map(|value| match value {
                    HostValue::Number(value) => Ok(*value as i32 as u8),
                    _ => Err(HostError::new("Expected a byte")),
                })
                .collect::<Result<Vec<_>, _>>()?;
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
    packet_type: &str,
    contents: PacketContents<'_>,
) -> JsResult<()> {
    let player = match player {
        Some(player) => into_js(GameHost::player_value(player), context)?,
        None => JsValue::null(),
    };
    let value = match contents {
        PacketContents::Text(None) => JsValue::null(),
        PacketContents::Text(Some(text)) => JsString::from(text).into(),
        PacketContents::Binary(bytes) => {
            JsInt8Array::from_iter(bytes.iter().map(|&byte| byte as i8), context)?.into()
        }
    };
    call_global(
        context,
        "__dispatchCustomPacket",
        &[
            player,
            JsString::from(packet_type).into(),
            matches!(contents, PacketContents::Binary(_)).into(),
            value,
        ],
    )?;
    Ok(())
}
