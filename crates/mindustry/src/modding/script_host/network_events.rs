// Source: core/src/mindustry/game/EventType.java
// Source: core/src/mindustry/core/NetServer.java
// Source: core/src/mindustry/core/NetClient.java
use super::{
    EntityHandle, GameEvent, GameHost, HostError, HostEvent, HostHandle, HostReference, HostValue,
    menu_result,
};
use crate::{
    game::event_type as events,
    net::{Host, net_connection::NetConnectionRef, packets::ConnectPacketRef},
};
use std::{any::Any, cell::RefCell, rc::Rc};

impl HostHandle {
    pub(super) fn connection(&self) -> Result<&NetConnectionRef, HostError> {
        match &self.reference {
            Some(HostReference::Connection(connection)) => Ok(connection),
            _ => Err(HostError::new("Expected NetConnection")),
        }
    }

    pub(super) fn connect_packet(&self) -> Result<&ConnectPacketRef, HostError> {
        match &self.reference {
            Some(HostReference::ConnectPacket(packet)) => Ok(packet),
            _ => Err(HostError::new("Expected ConnectPacket")),
        }
    }
}

/// Native and script listeners retain the same decoded packet and connection.
/// Neither object is looked up again by an integer session ID.
pub(super) fn connection_value(connection: &NetConnectionRef) -> HostValue {
    HostHandle::new(
        "mindustry.net.NetConnection",
        format!("connection:{}", connection.allocation_id()),
    )
    .retaining(HostReference::Connection(connection.clone()))
}

fn packet_value(packet: &ConnectPacketRef) -> HostValue {
    HostHandle::new(
        "mindustry.net.Packets.ConnectPacket",
        format!("connectpacket:{}", packet.allocation_id()),
    )
    .retaining(HostReference::ConnectPacket(packet.clone()))
}

// Source: core/src/mindustry/net/Packets.java:ConnectPacket
// Source: Arc/arc-core/src/arc/struct/Seq.java
pub(super) fn mods_value(packet: &ConnectPacketRef) -> HostValue {
    HostHandle::new("arc.struct.Seq", format!("connectmods:{}", packet.allocation_id()))
        .retaining(HostReference::ConnectPacket(packet.clone()))
}

pub(super) fn mod_name(value: HostValue) -> Result<Option<String>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        HostValue::String(value) => Ok(Some(value)),
        _ => Err(HostError::new("ConnectPacket.mods entries must be strings or null")),
    }
}

pub(super) fn mods_method(
    object: &HostHandle,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    use HostValue::{Array, Bool, Null, Number, Object, Undefined};
    let mut packet = object.connect_packet()?.borrow_mut();
    let mods = &mut packet.mods;
    let entry = |name: &Option<String>| name.clone().map_or(Null, HostValue::String);
    let index = |value: f64| {
        let i = value as i32;
        if i < 0 || i as usize >= mods.len() {
            return Err(HostError::new(format!("Seq index {i} out of bounds")));
        }
        Ok(i as usize)
    };
    Ok(match (name, args) {
        ("get", [Number(i)]) => entry(&mods[index(*i)?]),
        ("first", []) => entry(mods.first().ok_or_else(|| HostError::new("Seq is empty."))?),
        ("peek", []) => entry(mods.last().ok_or_else(|| HostError::new("Seq is empty."))?),
        ("pop", []) => entry(&mods.pop().ok_or_else(|| HostError::new("Seq is empty."))?),
        ("isEmpty", []) => Bool(mods.is_empty()),
        ("any", []) => Bool(!mods.is_empty()),
        ("toArray", []) => Array(mods.iter().map(entry).collect()),
        ("set", [Number(i), value]) => {
            let i = index(*i)?;
            mods[i] = mod_name(value.clone())?;
            Undefined
        }
        ("set", [Array(values)]) => {
            *mods = values.iter().cloned().map(mod_name).collect::<Result<_, _>>()?;
            Undefined
        }
        ("add" | "addAll", values) => {
            let values = match values {
                [Array(values)] => values.as_slice(),
                _ => values,
            };
            let added = values.iter().cloned().map(mod_name).collect::<Result<Vec<_>, _>>()?;
            mods.extend(added);
            Object(object.clone())
        }
        ("remove", [Number(i)]) => {
            let i = index(*i)?;
            entry(&mods.remove(i))
        }
        ("remove", [value]) => {
            let value = mod_name(value.clone())?;
            let i = mods.iter().position(|v| *v == value);
            if let Some(i) = i {
                mods.remove(i);
            }
            Bool(i.is_some())
        }
        ("clear", []) => {
            mods.clear();
            Object(object.clone())
        }
        _ => return Err(HostError::new(format!("No matching Seq.{name} overload"))),
    })
}

impl HostEvent {
    pub(crate) fn player_chat(player: &EntityHandle, message: &str) -> Self {
        GameEvent::host(
            "PlayerChatEvent",
            [
                ("player", GameHost::player_value(player)),
                ("message", HostValue::String(message.to_owned())),
            ],
        )
    }

    pub(crate) fn client_pre_connect(host: &Rc<RefCell<Host>>) -> Self {
        let host = HostHandle::new(
            "mindustry.net.Host",
            format!("server-host:{:p}", Rc::as_ptr(host)),
        )
        .retaining(HostReference::ServerHost(host.clone()));
        GameEvent::host("ClientPreConnectEvent", [("host", host)])
    }

    /// The dispatcher runs synchronously before admission and before Menus'
    /// registered callbacks; only the event object construction is shared.
    pub(crate) fn network(event: &dyn Any) -> Self {
        macro_rules! event {
            ($kind:ident, $e:ident, { $($field:literal => $value:expr),* $(,)? }) => {
                if let Some($e) = event.downcast_ref::<events::$kind>() {
                    return GameEvent::host(stringify!($kind), [$(($field, $value)),*]);
                }
            };
        }
        event!(ConnectionEvent, e, {
            "connection" => connection_value(&e.connection),
        });
        event!(ConnectPacketEvent, e, {
            "connection" => connection_value(&e.connection),
            "packet" => packet_value(&e.packet),
        });
        event!(PlayerConnect, e, { "player" => GameHost::player_value(&e.player) });
        event!(PlayerConnectionConfirmed, e, { "player" => GameHost::player_value(&e.player) });
        event!(PlayerJoin, e, { "player" => GameHost::player_value(&e.player) });
        event!(PlayerLeave, e, { "player" => GameHost::player_value(&e.player) });
        event!(PlayerBanEvent, e, {
            "player" => e.player.as_ref().map_or(HostValue::Null, GameHost::player_value),
            "uuid" => HostValue::String(e.uuid.clone()),
        });
        event!(PlayerUnbanEvent, e, {
            "player" => e.player.as_ref().map_or(HostValue::Null, GameHost::player_value),
            "uuid" => HostValue::String(e.uuid.clone()),
        });
        event!(PlayerIpBanEvent, e, { "ip" => HostValue::String(e.ip.clone()) });
        event!(PlayerIpUnbanEvent, e, { "ip" => HostValue::String(e.ip.clone()) });
        event!(ClientChatEvent, e, { "message" => HostValue::String(e.message.clone()) });
        event!(ClientServerConnectEvent, e, {
            "ip" => HostValue::String(e.ip.clone()),
            "port" => HostValue::Number(e.port.into()),
        });
        event!(TextureStreamEvent, e, { "name" => HostValue::String(e.name.clone()) });
        event!(MenuOptionChooseEvent, e, {
            "player" => GameHost::player_value(&e.player),
            "menuId" => HostValue::Number(e.menu_id.into()),
            "option" => HostValue::Number(e.option.into()),
        });
        event!(TextInputEvent, e, {
            "player" => GameHost::player_value(&e.player),
            "textInputId" => HostValue::Number(e.text_input_id.into()),
            "text" => e.text.clone().map_or(HostValue::Null, HostValue::String),
        });
        event!(MenuBuilderOptionChooseEvent, e, {
            "player" => GameHost::player_value(&e.player),
            "menuId" => HostValue::Number(e.menu_id.into()),
            "result" => menu_result::result_handle(&e.result),
        });
        event!(AdminRequestEvent, e, {
            "player" => GameHost::player_value(&e.player),
            "other" => e.other.as_ref().map_or(HostValue::Null, GameHost::player_value),
            "action" => GameHost::handle(
                "mindustry.net.Packets.AdminAction",
                format!("admin-action:{}", e.action as u8),
            ),
        });
        unreachable!("Only network events use the server event dispatcher")
    }
}
