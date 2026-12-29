// Source: core/src/mindustry/net/Packets.java:KickReason
// Source: core/src/mindustry/net/NetConnection.java
// Source: core/src/mindustry/net/ArcNetProvider.java:ArcConnection
// Source: core/src/mindustry/entities/comp/PlayerComp.java
// Source: core/src/mindustry/core/NetServer.java
use super::{EntityHandle, GameHost, HostError, HostHandle, HostReference, HostValue, number_value};
use crate::{
    core::net_server::{NetServer, check_color, fix_name},
    net::{
        arc_net_provider::DisconnectReason,
        client_commands::ClientCommands,
        net_connection::{Kick, NetConnectionRef},
        packets::KickReason,
    },
};

fn kick_reason(reason: KickReason) -> HostValue {
    HostHandle::new("mindustry.net.Packets.KickReason", format!("kick-reason:{}", reason.name()))
        .retaining(HostReference::KickReason(reason))
}

fn named_reason(name: &str) -> Result<HostValue, HostError> {
    KickReason::ALL.into_iter().find(|reason| reason.name() == name)
        .map(kick_reason)
        .ok_or_else(|| HostError::new(format!("Unknown KickReason '{name}'")))
}

fn reason_arg(object: &HostHandle) -> Result<KickReason, HostError> {
    match &object.reference {
        Some(HostReference::KickReason(reason)) => Ok(*reason),
        _ => Err(HostError::new("Expected KickReason")),
    }
}

pub(super) fn kick_reason_field(object: &HostHandle, name: &str) -> Result<HostValue, HostError> {
    match name {
        "quiet" => Ok(HostValue::Bool(reason_arg(object)?.quiet())),
        "all" => Ok(HostValue::Array(KickReason::ALL.map(kick_reason).into())),
        _ => named_reason(name),
    }
}

fn io_error(error: std::io::Error) -> HostError {
    HostError::new(error.to_string())
}

impl GameHost<'_> {
    pub(super) fn kick_reason_method(
        &self,
        object: &HostHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Null, Number, String};
        match (name, args) {
            ("values", []) => kick_reason_field(object, "all"),
            ("valueOf", [String(name)]) => named_reason(name),
            ("name", []) => Ok(String(reason_arg(object)?.name().into())),
            ("ordinal", []) => Ok(Number((reason_arg(object)? as u8).into())),
            ("toString", []) => {
                let key = reason_arg(object)?.text_key();
                Ok(String(self.bundle.get(&key).map_or_else(|| format!("???{key}???"), str::to_owned)))
            }
            ("extraText", []) => Ok(self.bundle.get(&reason_arg(object)?.extra_text_key())
                .map_or(Null, |text| String(text.to_owned()))),
            _ => Err(HostError::new(format!("No matching KickReason.{name} overload"))),
        }
    }

    pub(super) fn net_server_field(&self, name: &str) -> Result<HostValue, HostError> {
        let server = self.net_server.as_deref().unwrap();
        Ok(HostValue::Number(match name {
            "voteDuration" => server.client_commands.vote_duration.into(),
            "voteCooldown" => server.client_commands.vote_cooldown.into(),
            "kickDuration" => server.client_commands.kick_duration.into(),
            "snapshotSyncTime" => server.snapshot_sync_time as f64,
            _ => return Err(HostError::new(format!("Unknown NetServer field '{name}'"))),
        }))
    }

    pub(super) fn set_net_server_field(
        &mut self,
        name: &str,
        value: HostValue,
    ) -> Result<(), HostError> {
        let server = self.net_server.as_deref_mut().unwrap();
        let value = number_value(value)?;
        match name {
            "voteDuration" => server.client_commands.vote_duration = value as f32,
            "voteCooldown" => server.client_commands.vote_cooldown = value as i32,
            "kickDuration" => server.client_commands.kick_duration = value as i32,
            "snapshotSyncTime" => server.snapshot_sync_time = value as i64,
            _ => return Err(HostError::new(format!("Unknown NetServer field '{name}'"))),
        }
        Ok(())
    }

    pub(super) fn net_server_method(
        &mut self,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Array, Bool, Number, Object, String, Undefined};
        let server = self.net_server.as_deref_mut().unwrap();
        let net = self.net.as_deref_mut().unwrap();
        match (name, args) {
            ("votesRequired", []) => {
                return Ok(Number(ClientCommands::votes_required_parts(&self.logic.players).into()));
            }
            ("isWaitingForPlayers", []) => {
                return Ok(Bool(NetServer::is_waiting_for_players_parts(
                    &mut self.logic.state,
                    &self.logic.players,
                )));
            }
            ("fixName", [String(name)]) => return Ok(String(fix_name(name))),
            ("checkColor", [String(text)]) => return Ok(String(check_color(text))),
            ("kickAll", [Object(reason)]) => server.kick_all(net, reason_arg(reason)?),
            ("assignTeam", [Object(player)]) => {
                let team = server.assign_team_group_parts(
                    &mut self.logic.world,
                    &mut self.logic.state,
                    &mut self.logic.players,
                    player.player()?,
                ).map_err(io_error)?;
                return Ok(Self::team_value(team));
            }
            ("assignTeam", [Object(player), Array(players)]) => {
                let players = players.iter().map(|p| match p {
                    Object(object) => object.player().cloned(),
                    _ => Err(HostError::new("Expected Player")),
                }).collect::<Result<Vec<_>, _>>()?;
                let team = server.assign_team_with_handles_parts(
                    &mut self.logic.world,
                    &mut self.logic.state,
                    &mut self.logic.players,
                    player.player()?,
                    &players,
                ).map_err(io_error)?;
                return Ok(Self::team_value(team));
            }
            ("buildHealthUpdate", [Object(build)]) => {
                let build = self.logic.world.resolve_building_ref(&self.logic.units, build.building()?, None);
                server.build_health_update(build);
                return Ok(Undefined);
            }
            ("writeBlockSnapshots", []) => server.write_block_snapshots_parts(
                net,
                &self.logic.world,
                &self.logic.units,
                &self.logic.state,
                self.registry,
            ),
            ("sendTexture", [String(name), Array(png)]) => {
                server.send_texture_all(net, name, &super::packets::bytes(png)?)
            }
            ("removeTexture", [String(name)]) => server.remove_texture_all(net, name),
            ("sendTexture", [Object(con), String(name), Array(png)]) => {
                let con = con.connection()?;
                if !net.connections.contains_session(con) {
                    return Ok(Undefined);
                }
                server.send_texture(net, con.id(), name, &super::packets::bytes(png)?)
            }
            ("removeTexture", [Object(con), String(name)]) => {
                let con = con.connection()?;
                if !net.connections.contains_session(con) {
                    return Ok(Undefined);
                }
                server.remove_texture(net, con.id(), name)
            }
            _ => return Err(HostError::new(format!("No matching NetServer.{name} overload"))),
        }.map_err(io_error)?;
        Ok(Undefined)
    }

    pub(super) fn connection_method(
        &mut self,
        connection: &NetConnectionRef,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Number, Object, String, Undefined};
        let net = self.net.as_deref_mut().unwrap();
        match (name, args) {
            ("isConnected", []) => return Ok(Bool(connection.is_connected(net))),
            ("close", []) => {
                if net.connections.contains_session(connection) {
                    net.provider.disconnect(connection.id(), DisconnectReason::Closed).map_err(io_error)?;
                }
            }
            ("blacklist", []) => {
                connection.blacklist(&mut self.net_server.as_deref_mut().unwrap().admins);
            }
            ("kick", args) => {
                let (reason, duration) = match args {
                    [] => (Kick::Reason(KickReason::Kick), None),
                    [String(text)] => (Kick::Message(text), None),
                    [String(text), Number(ms)] => (Kick::Message(text), Some(*ms as i64)),
                    [Object(reason)] => (Kick::Reason(reason_arg(reason)?), None),
                    [Object(reason), Number(ms)] => (Kick::Reason(reason_arg(reason)?), Some(*ms as i64)),
                    _ => return Err(HostError::new("No matching NetConnection.kick overload")),
                };
                let server = self.net_server.as_deref_mut().unwrap();
                connection.kick(net, &mut server.admins, reason, duration).map_err(io_error)?;
            }
            _ => return Err(HostError::new(format!("No matching NetConnection.{name} overload"))),
        }
        Ok(Undefined)
    }

    pub(super) fn player_network_method(
        &mut self,
        player: &EntityHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Null, Object, String};
        let receiver = self.logic.players.resolve_handle(player);
        match (name, args) {
            ("ip", []) => Ok(String(receiver.ip())),
            ("uuid", []) => Ok(String(receiver.uuid())),
            ("usid", []) => Ok(String(receiver.usid())),
            ("kick", [_] | [_, _]) => {
                let con = receiver.con.clone().ok_or_else(|| HostError::new("Player.con is null"))?;
                self.connection_method(&con, "kick", args)
            }
            ("sendMessage", _) => self.player_send_message(player, args),
            ("sendUnformatted", [String(raw)] | [_, String(raw)]) => {
                let (from, sender) = match args {
                    [Object(object), _] => (
                        Some(self.logic.players.resolve_handle(object.player()?)),
                        Object(object.clone()),
                    ),
                    [Null, _] | [_] => (None, Null),
                    _ => return Err(HostError::new("Expected a Player or null")),
                };
                let formatter = &self.net_server.as_deref().unwrap().client_commands.chat_formatter;
                let text = formatter(from, raw);
                self.player_send_message(player, &[String(text), sender, String(raw.clone())])
            }
            _ => Err(HostError::new(format!("No matching Player.{name} overload"))),
        }
    }
}
