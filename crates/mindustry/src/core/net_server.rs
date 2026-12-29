// Source: core/src/mindustry/core/NetServer.java
//! Server admission and asset/world transfer operate on the authoritative Logic.
use crate::{
    EntityId, TeamId,
    arc::{
        graphics::{Color, Colors},
        settings::Settings,
        structs::int_map::IntMap,
        util::strings::strip_colors,
    },
    core::{Logic, Version},
    io::{data::Writes, type_io},
    modding::{
        data_asset_cache::DataAssetCache,
        script_host::{GameHost, HostEvent, HostHandle, HostValue, PlayerEvent},
        scripts::Scripts,
    },
    net::{
        Net,
        administration::{Administration, ChatDecision, TraceInfo},
        arc_net_provider::{ConnectionId, Frame},
        client_commands::LocalCommandMessage,
        net::{
            PACKET_ID_ASSET_REQUIREMENT_STREAM, PACKET_ID_ASSET_STREAM, PACKET_ID_TEXTURE_STREAM,
            PACKET_ID_WORLD_STREAM, now_millis,
        },
        network_io,
        packets::{AdminAction, ConnectPacket, KickReason},
        rpc::RpcPacket,
        rpc_schema::RpcId,
    },
};
use flate2::{Compression, write::ZlibEncoder};
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs,
    io::{self, Write},
    rc::Rc,
};

pub type ServerPacketHandler = Rc<
    dyn for<'a> Fn(
        &mut Logic,
        &mut crate::core::runtime_context::RuntimeServices<'a>,
        &crate::entities::entity_pool::EntityHandle,
        Option<&str>,
    ) -> io::Result<()>,
>;
pub type ServerBinaryPacketHandler = Rc<
    dyn for<'a> Fn(
        &mut Logic,
        &mut crate::core::runtime_context::RuntimeServices<'a>,
        &crate::entities::entity_pool::EntityHandle,
        &Rc<RefCell<Vec<u8>>>,
    ) -> io::Result<()>,
>;
pub type ClientLogicDataHandler = Rc<
    dyn for<'a> Fn(
        &mut Logic,
        &mut crate::core::runtime_context::RuntimeServices<'a>,
        &crate::entities::entity_pool::EntityHandle,
        &Rc<RefCell<type_io::Object>>,
    ) -> io::Result<()>,
>;
pub type ServerPacketHandlers = Rc<RefCell<Vec<ServerPacketHandler>>>;
pub type ServerBinaryPacketHandlers = Rc<RefCell<Vec<ServerBinaryPacketHandler>>>;
pub type ClientLogicDataHandlers = Rc<RefCell<Vec<ClientLogicDataHandler>>>;

pub struct NetServer {
    pub admins: Administration,
    pub client_commands: crate::net::client_commands::ClientCommands,
    pub headless: bool,
    pub snapshot_sync_time: i64,
    local_announcements: Vec<LocalCommandMessage>,
    /// Arc IntSet and IntMap share the same key table/zero-key/iteration rules.
    pub build_health_changed: IntMap<()>,
    last_block_sync: i64,
    last_health_sync: i64,
    last_plan_sync: i64,
    pvp_auto_paused: bool,
    player_limit_cache: i32,
    custom_packet_handlers: HashMap<String, ServerPacketHandlers>,
    custom_binary_packet_handlers: HashMap<String, ServerBinaryPacketHandlers>,
    logic_client_data_handlers: HashMap<String, ClientLogicDataHandlers>,
}
pub enum AdminRequestResult {
    Denied,
    Applied,
    Trace { player: EntityId, info: TraceInfo },
}
pub struct ChatMessage {
    pub formatted: String,
    pub message: String,
    pub sender: EntityId,
}
impl NetServer {
    pub fn new(admins: Administration, headless: bool) -> Self {
        Self {
            admins,
            client_commands: crate::net::client_commands::ClientCommands::new(),
            headless,
            snapshot_sync_time: 0,
            local_announcements: Vec::new(),
            build_health_changed: IntMap::new(),
            last_block_sync: 0,
            last_health_sync: 0,
            last_plan_sync: 0,
            pvp_auto_paused: true,
            player_limit_cache: if headless { 30 } else { 0 },
            custom_packet_handlers: HashMap::new(),
            custom_binary_packet_handlers: HashMap::new(),
            logic_client_data_handlers: HashMap::new(),
        }
    }
    pub fn add_packet_handler(&mut self, packet_type: &str, handler: ServerPacketHandler) {
        self.get_packet_handlers(packet_type)
            .borrow_mut()
            .push(handler);
    }
    pub fn get_packet_handlers(&mut self, packet_type: &str) -> ServerPacketHandlers {
        self.custom_packet_handlers
            .entry(packet_type.into())
            .or_default()
            .clone()
    }
    pub fn add_binary_packet_handler(
        &mut self,
        packet_type: &str,
        handler: ServerBinaryPacketHandler,
    ) {
        self.get_binary_packet_handlers(packet_type)
            .borrow_mut()
            .push(handler);
    }
    pub fn get_binary_packet_handlers(&mut self, packet_type: &str) -> ServerBinaryPacketHandlers {
        self.custom_binary_packet_handlers
            .entry(packet_type.into())
            .or_default()
            .clone()
    }
    pub fn add_logic_data_handler(&mut self, channel: &str, handler: ClientLogicDataHandler) {
        self.logic_client_data_handlers
            .entry(channel.into())
            .or_default()
            .borrow_mut()
            .push(handler);
    }
    /// Reliable and unreliable packets call the same synchronous source handler.
    /// The sender is bound once at delivery, before any listener changes Groups.player.
    pub fn server_packet(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        player: &crate::entities::entity_pool::EntityHandle,
        packet_type: &str,
        contents: Option<&str>,
    ) -> io::Result<()> {
        let handlers = services
            .net_server
            .custom_packet_handlers
            .get(packet_type)
            .cloned();
        if let Some(handlers) = handlers {
            dispatch_packet_handlers(&handlers, |handler| {
                handler(logic, services, player, contents)
            })?;
        }
        Ok(())
    }
    pub fn server_binary_packet(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        player: &crate::entities::entity_pool::EntityHandle,
        packet_type: &str,
        contents: &Rc<RefCell<Vec<u8>>>,
    ) -> io::Result<()> {
        let handlers = services
            .net_server
            .custom_binary_packet_handlers
            .get(packet_type)
            .cloned();
        if let Some(handlers) = handlers {
            dispatch_packet_handlers(&handlers, |handler| {
                handler(logic, services, player, contents)
            })?;
        }
        Ok(())
    }
    pub fn client_logic_data(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        player: &crate::entities::entity_pool::EntityHandle,
        channel: &str,
        value: &Rc<RefCell<type_io::Object>>,
    ) -> io::Result<()> {
        let handlers = services
            .net_server
            .logic_client_data_handlers
            .get(channel)
            .cloned();
        if let Some(handlers) = handlers {
            dispatch_packet_handlers(&handlers, |handler| handler(logic, services, player, value))?;
        }
        Ok(())
    }
    pub fn connected(&mut self, net: &mut Net, connection: ConnectionId) -> io::Result<()> {
        let address = net
            .connections
            .reference(connection)
            .borrow()
            .address
            .clone();
        if (self.player_limit_cache > 0
            && net.provider.connections().count() > self.player_limit_cache as usize)
            || self.admins.is_dos_blacklisted(&address)
        {
            net.provider.disconnect(
                connection,
                crate::net::arc_net_provider::DisconnectReason::Closed,
            )?;
            return Ok(());
        }
        if self.admins.is_ip_banned(&address) || self.admins.is_subnet_banned(&address) {
            self.kick(net, connection, KickReason::Banned)?;
        }
        Ok(())
    }
    /// Dispatches the canonical connection event before admission checks.
    /// Listeners receive a stable reference to the same session body retained
    /// by `Net.connections` and can reject it by setting `kicked`.
    pub fn connection_opened(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        connection: ConnectionId,
    ) -> io::Result<()> {
        let reference = services.net.connections.reference(connection);
        fire_network_event(
            logic,
            services,
            &mut crate::game::event_type::ConnectionEvent::new(reference),
        )?;
        services.net_server.connected(services.net, connection)
    }

    /// Dispatches `ConnectPacketEvent` with the decoded packet body itself,
    /// then runs the ordinary admission checks on the listener-mutated packet.
    pub fn receive_connect_packet(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        connection: ConnectionId,
        packet: crate::net::packets::ConnectPacketRef,
        version: &Version,
        required_mods: &[String],
    ) -> io::Result<Option<EntityId>> {
        let reference = services.net.connections.reference(connection);
        if reference.borrow().kicked {
            return Ok(None);
        }
        // Steam transports authenticate through the transport address.  Java
        // replaces the packet UUID before ConnectPacketEvent is fired, so
        // listeners and all later admission checks observe the same identity.
        let address = reference.borrow().address.clone();
        if let Some(uuid) = address.strip_prefix("steam:") {
            packet.borrow_mut().uuid = uuid.to_owned();
        }
        fire_network_event(
            logic,
            services,
            &mut crate::game::event_type::ConnectPacketEvent::new(
                reference.clone(),
                packet.clone(),
            ),
        )?;
        reference.borrow_mut().connect_time = now_millis();
        if reference.borrow().kicked || services.net.provider.connection_info(connection).is_none()
        {
            return Ok(None);
        }
        let mut packet = packet.borrow_mut();
        services.net_server.connect_packet(
            services.net,
            logic,
            connection,
            &mut packet,
            services.settings,
            version,
            required_mods,
        )
    }
    pub fn update_transport_settings(&mut self, net: &mut Net, settings: &Settings) {
        self.player_limit_cache =
            settings.get_int_or("playerlimit", if self.headless { 30 } else { 0 });
        net.packet_spam_limit = settings.get_int_or("packetSpamLimit", 300);
    }
    pub fn blacklist_packet_spam(&mut self, addresses: &[String]) {
        for address in addresses {
            self.admins.blacklist_dos(address);
        }
    }
    pub fn handle_client_command(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        player: EntityId,
        message: &str,
        settings: &Settings,
        sync_world: impl FnMut(&mut Net, &mut Logic, ConnectionId) -> io::Result<()>,
        mut local_message: impl FnMut(LocalCommandMessage),
    ) -> io::Result<bool> {
        self.local_announcements.drain(..).for_each(&mut local_message);
        self.client_commands.execute(
            &mut self.admins,
            net,
            logic,
            player,
            message,
            settings,
            sync_world,
            local_message,
        )
    }
    pub fn update_client_commands(
        &mut self,
        net: &mut Net,
        logic: &Logic,
        mut local_message: impl FnMut(LocalCommandMessage),
    ) -> io::Result<()> {
        self.local_announcements.drain(..).for_each(&mut local_message);
        self.client_commands
            .update(&mut self.admins, net, logic, local_message)
    }
    /// Call.sendMessage also runs on the graphical host. Use the same chat and
    /// uiChat sink as command broadcasts, before the next chat or frame update.
    fn announce_connection(&mut self, net: &mut Net, message: &str) -> io::Result<()> {
        crate::net::call::send_message(net, message, || {
            if !self.headless {
                self.local_announcements.push(LocalCommandMessage {
                    formatted: message.to_owned(),
                    message: None,
                    sender: None,
                    play_sound: true,
                });
            }
            Ok(())
        })
    }
    pub fn kick(
        &mut self,
        net: &mut Net,
        connection: ConnectionId,
        reason: KickReason,
    ) -> io::Result<()> {
        let session = net.connections.reference(connection);
        let (kicked, uuid, address) = {
            let session = session.borrow();
            (
                session.kicked,
                session.uuid.clone(),
                session.address.clone(),
            )
        };
        if kicked {
            return Ok(());
        }
        if matches!(
            reason,
            KickReason::Kick | KickReason::Banned | KickReason::Vote
        ) {
            self.admins
                .handle_kicked(&uuid, &address, 30_000, now_millis());
        }
        net.kick(connection, reason)?;
        self.admins.save();
        Ok(())
    }
    /// Returns a canonical Player ID only after the original admission checks.
    /// Groups.player membership remains false until connectConfirm arrives.
    pub fn connect_packet(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        connection: ConnectionId,
        packet: &mut ConnectPacket,
        settings: &Settings,
        version: &Version,
        required_mods: &[String],
    ) -> io::Result<Option<EntityId>> {
        let session = net.connections.reference(connection);
        if session.borrow().kicked {
            return Ok(None);
        }
        let address = session.borrow().address.clone();
        let now = now_millis();
        session.borrow_mut().connect_time = now;
        if self.admins.is_ip_banned(&address)
            || self.admins.is_subnet_banned(&address)
            || net.provider.connection_info(connection).is_none()
        {
            return Ok(None);
        }
        if self.admins.check_uuid_changes(
            &address,
            &packet.uuid,
            now,
            settings.get_int_or("uuidChangeLimit", 10),
            settings.get_int_or("uuidChangeTimePeriod", 3),
        ) {
            self.kick(net, connection, KickReason::Banned)?;
            return Ok(None);
        }
        if session.borrow().has_begun_connecting {
            self.kick(net, connection, KickReason::IdInUse)?;
            return Ok(None);
        }
        let banned = self.admins.get_info(&packet.uuid).banned;
        {
            let mut session = session.borrow_mut();
            session.has_begun_connecting = true;
            session.mobile = packet.mobile;
        }
        let (Some(usid), Some(name)) = (packet.usid.as_deref(), packet.name.as_deref()) else {
            self.kick(net, connection, KickReason::IdInUse)?;
            return Ok(None);
        };
        let raw_name = limit_raw_name(name);
        let name = raw_name.as_ref();
        if banned || self.admins.is_name_banned(name)? {
            self.kick(net, connection, KickReason::Banned)?;
            return Ok(None);
        }
        if now_millis() < self.admins.get_kick_time(&packet.uuid, &address) {
            self.kick(net, connection, KickReason::RecentKick)?;
            return Ok(None);
        }
        let admin = self.admins.is_admin(&packet.uuid, usid);
        let limit = settings.get_int_or("playerlimit", if self.headless { 30 } else { 0 });
        if limit > 0 && logic.players.iter_group().count() >= limit as usize && !admin {
            self.kick(net, connection, KickReason::PlayerLimit)?;
            return Ok(None);
        }
        let mut extra = packet
            .mods
            .iter()
            .map(|name| {
                name.as_ref()
                    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Null mod name"))
            })
            .collect::<io::Result<Vec<_>>>()?;
        let mut missing = Vec::new();
        for name in required_mods {
            if let Some(index) = extra.iter().position(|entry| *entry == name) {
                extra.remove(index);
            } else {
                missing.push(name);
            }
        }
        if !extra.is_empty() || !missing.is_empty() {
            let mut message = String::from("[accent]Incompatible mods![]\n\n");
            if !missing.is_empty() {
                message.push_str("Missing:[lightgray]\n> ");
                message.push_str(
                    &missing
                        .iter()
                        .map(|name| name.as_str())
                        .collect::<Vec<_>>()
                        .join("\n> "),
                );
                message.push_str("[]\n");
            }
            if !extra.is_empty() {
                message.push_str("Unnecessary mods:[lightgray]\n> ");
                message.push_str(
                    &extra
                        .iter()
                        .map(|name| name.as_str())
                        .collect::<Vec<_>>()
                        .join("\n> "),
                );
            }
            net.kick_message(connection, &message)?;
            self.admins.save();
            return Ok(None);
        }
        if !self
            .admins
            .is_whitelisted(&packet.uuid, usid, settings.get_bool_or("whitelist", false))
        {
            let info = self.admins.get_info(&packet.uuid);
            info.admin_usid = Some(usid.into());
            info.last_name = name.into();
            info.id = packet.uuid.clone();
            self.admins.save();
            net.send_rpc_to(
                connection,
                &RpcPacket::new(RpcId::InfoMessage, |out| {
                    type_io::write_string(out, Some("You are not whitelisted here."))
                })?,
            )?;
            self.kick(net, connection, KickReason::Whitelist)?;
            return Ok(None);
        }
        if packet.version_type.is_none()
            || ((packet.version == -1
                || packet.version_type.as_deref() != Some(version.kind.as_str()))
                && version.build != -1
                && !settings.get_bool_or("allow-custom", !self.headless))
        {
            self.kick(
                net,
                connection,
                if packet.version_type.as_deref() != Some(version.kind.as_str()) {
                    KickReason::TypeMismatch
                } else {
                    KickReason::CustomClient
                },
            )?;
            return Ok(None);
        }
        if self.headless && settings.get_bool_or("strict", true) {
            let plain = plain_name_for_comparison(name);
            if logic
                .players
                .iter_group()
                .any(|player| plain_name_for_comparison(player.name.as_deref().unwrap()) == plain)
            {
                self.kick(net, connection, KickReason::NameInUse)?;
                return Ok(None);
            }
            // UUIDs must be unique across connections, but USIDs are compared
            // only against Groups.player, not clients still receiving a map.
            let duplicate = net.connections.values().any(|other| {
                let same_usid = other.usid == usid
                    && other
                        .player
                        .is_some_and(|id| logic.players.player_group.contains(id));
                other.id != connection && (other.uuid == packet.uuid || same_usid)
            });
            if duplicate {
                session.borrow_mut().uuid = std::mem::take(&mut packet.uuid);
                self.kick(net, connection, KickReason::IdInUse)?;
                return Ok(None);
            }
        }
        let name = fix_limited_name(name);
        if name.trim_matches(|c: char| (c as u32) <= 32).is_empty() {
            self.kick(net, connection, KickReason::NameEmpty)?;
            return Ok(None);
        }
        self.admins
            .update_player_joined(&packet.uuid, &address, &name);
        if packet.version != version.build && version.build != -1 && packet.version != -1 {
            self.kick(
                net,
                connection,
                if packet.version > version.build {
                    KickReason::ServerOutdated
                } else {
                    KickReason::ClientOutdated
                },
            )?;
            return Ok(None);
        }
        let team = self.assign_team(logic)?;
        let player_id = logic.players.create();
        let player = logic.players.player_mut(player_id);
        player.admin = admin;
        player.name = Some(name);
        player.locale = packet.locale.take().unwrap_or_else(|| "en".into());
        player.color = Color::rgba8888(packet.color as u32);
        player.color.a = 1.0;
        player.team = team;
        let mut session = session.borrow_mut();
        session.player = Some(player_id);
        session.usid = usid.into();
        session.uuid = packet.uuid.clone();
        session.mobile = packet.mobile;
        session.modclient = packet.version == -1;
        let info = self.admins.get_info(&packet.uuid);
        if !admin && !info.admin {
            info.admin_usid = Some(usid.into());
        }
        Ok(Some(player_id))
    }
    /// Fires PlayerConnect after the world/assets transfer has been started.
    ///
    /// NetServer.connect_packet creates the canonical player before the transfer,
    /// while the original server raises PlayerConnect after sendWorldAndAssets.
    /// Callers therefore invoke this immediately after their transfer call.
    pub fn player_connect(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        player: EntityId,
    ) -> io::Result<()> {
        fire_network_event(
            logic,
            services,
            &mut crate::game::event_type::PlayerConnect { player },
        )
    }
    pub fn assign_team(&mut self, logic: &mut Logic) -> io::Result<TeamId> {
        let players = logic
            .players
            .iter_group()
            .map(|player| player.id)
            .collect::<Vec<_>>();
        self.assign_team_with_players(logic, None, &players)
    }
    pub fn assign_team_with_players(
        &mut self,
        logic: &mut Logic,
        current: Option<EntityId>,
        players: &[EntityId],
    ) -> io::Result<TeamId> {
        Self::assign_team_parts(
            &mut logic.world,
            &mut logic.state,
            &logic.players,
            current,
            players,
        )
    }
    pub fn assign_team_parts(
        world: &mut crate::core::World,
        state: &mut crate::game::GameState,
        players: &crate::entities::PlayerWorld,
        current: Option<EntityId>,
        ids: &[EntityId],
    ) -> io::Result<TeamId> {
        if !state.rules.pvp {
            return Ok(state.rules.default_team);
        }
        let active = state.teams.get_active(&state.rules).to_vec();
        let mut best = None;
        let mut score = f32::MAX;
        for team in active {
            let rules = &state.rules;
            let data = state.teams.get(team).unwrap();
            let value = if (team == rules.wave_team && rules.waves)
                || !data.has_core()
                || team == 0
                || !rules.teams.get(team).protect_cores
            {
                i32::MAX as f32
            } else {
                ids.iter()
                    .filter(|&&id| Some(id) != current && players.player(id).team == team)
                    .count() as f32
                    + world.rng.random(-0.1, 0.1)
            };
            if best.is_none() || value < score {
                best = Some(team);
                score = value;
            }
        }
        best.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "PvP team assigner returned null: no active teams",
            )
        })
    }
    pub fn send_world_and_assets(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        connection: ConnectionId,
        write_world: impl FnOnce(&mut Logic, EntityId, &mut dyn Write) -> io::Result<()>,
    ) -> io::Result<()> {
        if logic.state.data.borrow().has_external_assets() {
            {
                let session = net.connections.reference(connection);
                let mut session = session.borrow_mut();
                session.determining_assets = true;
                session.receiving_assets = false;
                session.has_connected = false;
            }
            self.send_asset_requirements(net, logic, connection)
        } else {
            self.send_world_data(net, logic, connection, write_world)
        }
    }
    pub fn send_world_data(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        connection: ConnectionId,
        write_world: impl FnOnce(&mut Logic, EntityId, &mut dyn Write) -> io::Result<()>,
    ) -> io::Result<()> {
        send_world_data(net, logic, connection, write_world)
    }
    pub fn send_asset_requirements(
        &mut self,
        net: &mut Net,
        logic: &Logic,
        connection: ConnectionId,
    ) -> io::Result<()> {
        let data = logic.state.data.borrow();
        let hashes = data
            .get_all_external_assets()
            .map(|asset| {
                asset.base().byte_hash.ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Invalid asset (missing hash): {}", asset.base().path),
                    )
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        let compressed = ZlibEncoder::new(Vec::new(), Compression::default());
        let mut output = Writes::new(compressed);
        network_io::write_required_assets(&mut output, &hashes)?;
        net.provider.send_stream(
            connection,
            PACKET_ID_ASSET_REQUIREMENT_STREAM,
            output.into_inner().finish()?,
        )
    }
    pub fn request_assets(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        connection: ConnectionId,
        ids: &[i16],
        cache: &DataAssetCache,
        write_world: impl FnOnce(&mut Logic, EntityId, &mut dyn Write) -> io::Result<()>,
    ) -> io::Result<()> {
        let session = net.connections.reference(connection);
        {
            let mut session = session.borrow_mut();
            if !session.has_begun_connecting
                || !session.determining_assets
                || session.receiving_assets
                || session.has_connected
            {
                return Ok(());
            }
            session.determining_assets = false;
            session.receiving_assets = true;
        }
        if ids.is_empty() {
            session.borrow_mut().receiving_assets = false;
            return self.send_world_data(net, logic, connection, write_world);
        }
        let data = logic.state.data.borrow();
        let assets = data.get_all_external_assets().collect::<Vec<_>>();
        let mut selected = HashSet::new();
        let mut bytes = Vec::new();
        for &id in ids {
            if id < 0 || id as usize >= assets.len() || !selected.insert(id) {
                continue;
            }
            bytes.push(fs::read(
                assets[id as usize].base().cache_file_required(cache)?,
            )?);
        }
        let mut output = Writes::new(Vec::new());
        network_io::write_assets(&mut output, &bytes)?;
        net.provider
            .send_stream(connection, PACKET_ID_ASSET_STREAM, output.into_inner())
    }
    pub fn request_world(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        connection: ConnectionId,
        write_world: impl FnOnce(&mut Logic, EntityId, &mut dyn Write) -> io::Result<()>,
    ) -> io::Result<()> {
        let session = net.connections.reference(connection);
        {
            let mut session = session.borrow_mut();
            if !session.has_begun_connecting
                || session.determining_assets
                || !session.receiving_assets
                || session.has_connected
            {
                return Ok(());
            }
            session.receiving_assets = false;
        }
        self.send_world_data(net, logic, connection, write_world)
    }
    pub fn connect_confirm(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        connection: ConnectionId,
    ) -> io::Result<()> {
        let session = services.net.connections.reference(connection);
        if session.borrow().kicked {
            return Ok(());
        }
        let player = session.borrow().player.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "connectConfirm has no canonical player",
            )
        })?;
        logic.players.add(player);
        fire_network_event(
            logic,
            services,
            &mut crate::game::event_type::PlayerConnectionConfirmed { player },
        )?;
        if session.borrow().has_connected {
            return Ok(());
        }
        session.borrow_mut().has_connected = true;
        if services.settings.get_bool_or("showConnectMessages", true) {
            let message = format!(
                "[accent]{}[accent] has connected.",
                logic
                    .players
                    .player(player)
                    .name
                    .as_deref()
                    .unwrap_or("null")
            );
            services.net_server.announce_connection(services.net, &message)?;
        }
        let motd = services.settings.get_string_or("motd", "off");
        if !motd.eq_ignore_ascii_case("off") {
            crate::net::call::send_player_message(services.net, connection, motd)?;
        }
        fire_network_event(
            logic,
            services,
            &mut crate::game::event_type::PlayerJoin { player },
        )?;
        if !session.borrow().kicked {
            let handle = logic.players.player(player).reference.clone();
            logic.players.resolve_handle_mut(&handle).death_timer =
                crate::entities::comp::player_comp::Player::DEATH_DELAY;
            let mut frame = crate::core::runtime_context::UnitFrameContext {
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            crate::entities::comp::player_comp::Player::update(
                &mut logic.world,
                &mut logic.units,
                &mut logic.combat,
                &mut frame,
                &handle,
                logic.time.delta,
            )?;
        }
        Ok(())
    }
    pub fn send_texture(
        &mut self,
        net: &mut Net,
        connection: ConnectionId,
        name: &str,
        png_data: &[u8],
    ) -> io::Result<()> {
        let mut output = Writes::new(Vec::new());
        network_io::pack_texture(&mut output, name, png_data)?;
        net.provider
            .send_stream(connection, PACKET_ID_TEXTURE_STREAM, output.into_inner())
    }
    pub fn send_texture_all(
        &mut self,
        net: &mut Net,
        name: &str,
        png_data: &[u8],
    ) -> io::Result<()> {
        let mut output = Writes::new(Vec::new());
        network_io::pack_texture(&mut output, name, png_data)?;
        let bytes = output.into_inner();
        let connections: Vec<_> = net.provider.connections().map(|peer| peer.id).collect();
        for connection in connections {
            net.provider
                .send_stream(connection, PACKET_ID_TEXTURE_STREAM, bytes.clone())?;
        }
        Ok(())
    }
    /// Removals are zero-length images on the same ordered TextureStream queue.
    pub fn remove_texture(
        &mut self,
        net: &mut Net,
        connection: ConnectionId,
        name: &str,
    ) -> io::Result<()> {
        self.send_texture(net, connection, name, &[])
    }
    pub fn remove_texture_all(&mut self, net: &mut Net, name: &str) -> io::Result<()> {
        self.send_texture_all(net, name, &[])
    }
    pub fn ping(&mut self, net: &mut Net, connection: ConnectionId, time: i64) -> io::Result<()> {
        net.send_rpc_to(
            connection,
            &RpcPacket::new(RpcId::PingResponse, |out| out.write_i64(time))?,
        )
    }
    pub fn request_debug_status(
        &mut self,
        net: &mut Net,
        logic: &Logic,
        connection: ConnectionId,
    ) -> io::Result<()> {
        let session = net.connections.reference(connection);
        let (player_id, disconnected, connected, begun, last_snapshot) = {
            let session = session.borrow();
            (
                session.player.unwrap(),
                session.has_disconnected,
                session.has_connected,
                session.has_begun_connecting,
                session.last_received_client_snapshot,
            )
        };
        let player = logic.players.player(player_id);
        let flags = i32::from(disconnected)
            | (i32::from(connected) << 1)
            | (i32::from(player.added) << 2)
            | (i32::from(begun) << 3);
        for id in [RpcId::DebugStatusClient, RpcId::DebugStatusClientUnreliable] {
            net.send_rpc_to(
                connection,
                &RpcPacket::new(id, |output| {
                    output.write_i32(flags)?;
                    output.write_i32(last_snapshot)
                })?,
            )?;
        }
        Ok(())
    }
    pub fn disconnected(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        connection: ConnectionId,
    ) -> io::Result<()> {
        let session = services.net.connections.reference(connection);
        let Some(player_id) = session.borrow().player else {
            services.net.complete_disconnection(connection);
            return Ok(());
        };
        let (has_disconnected, has_connected) = {
            let session = session.borrow();
            (session.has_disconnected, session.has_connected)
        };
        if !has_disconnected && has_connected {
            fire_network_event(
                logic,
                services,
                &mut crate::game::event_type::PlayerLeave { player: player_id },
            )?;
            if services.settings.get_bool_or("showConnectMessages", true) {
                let message = format!(
                    "[accent]{}[accent] has disconnected.",
                    logic
                        .players
                        .player(player_id)
                        .name
                        .as_deref()
                        .unwrap_or("null")
                );
                services.net_server.announce_connection(services.net, &message)?;
            }
            if services.net.transmits(RpcId::PlayerDisconnect) {
                services
                    .net
                    .send_rpc(&RpcPacket::new(RpcId::PlayerDisconnect, |out| {
                        out.write_i32(player_id)
                    })?)?;
            }
        }
        let reference = logic.players.player(player_id).unit.clone();
        if let Some(reference) = reference {
            let unit = logic.units.resolve_ref(&logic.world, &reference, None);
            if unit.spawned_by_core && !unit.dead {
                crate::net::call::unit_despawn(logic, services, Some(&reference))?;
            }
        }
        logic
            .players
            .remove(
                player_id,
                &mut logic.world,
                &mut logic.units,
                &logic.state.rules,
            )
            .map_err(|error| io::Error::other(error.to_string()))?;
        session.borrow_mut().has_disconnected = true;
        services.net.complete_disconnection(connection);
        Ok(())
    }
    pub fn sync_build_health(&mut self, net: &mut Net, logic: &Logic) -> io::Result<()> {
        let mut batch = Vec::with_capacity(202);
        for (position, _) in self.build_health_changed.iter() {
            if let Some(building) = logic.world.build_at(*position) {
                batch.push(*position);
                batch.push(building.health.to_bits() as i32);
            }
            if batch.len() * 4 >= 800 {
                crate::net::call::build_health_update(net, &batch)?;
                batch.clear();
            }
        }
        if !batch.is_empty() {
            crate::net::call::build_health_update(net, &batch)?;
        }
        self.build_health_changed.clear();
        Ok(())
    }
    pub fn build_health_update(&mut self, building: &crate::world::Building) {
        self.build_health_changed.insert(building.pos(), ());
    }
    pub fn write_state_snapshot(
        &mut self,
        net: &mut Net,
        logic: &Logic,
        universe_seconds: i32,
        frames_per_second: i32,
    ) -> io::Result<()> {
        use crate::world::modules::BlockModule;
        let present = logic
            .state
            .teams
            .present
            .iter()
            .copied()
            .filter(|&team| !logic.state.teams.cores(team).is_empty());
        let mut cores = Writes::new(Vec::new());
        cores.write_u8(present.clone().count() as u8)?;
        for team in present {
            cores.write_u8(team)?;
            let core = &logic.state.teams.cores(team)[0];
            logic
                .world
                .resolve_building_ref(&logic.units, core, None)
                .items
                .as_ref()
                .unwrap()
                .write(&mut cores)?;
        }
        let cores = cores.into_inner();
        let random = logic.world.processors.globals.random.borrow();
        let mut output = Writes::new(Vec::with_capacity(40 + cores.len()));
        output.write_f32(logic.state.wavetime)?;
        output.write_i32(logic.state.wave)?;
        output.write_i32(logic.state.enemies)?;
        output.write_bool(logic.state.is_paused())?;
        output.write_bool(logic.state.game_over)?;
        output.write_i32(universe_seconds)?;
        output.write_i8(frames_per_second.min(255) as i8)?;
        output.write_i64(random.seed0)?;
        output.write_i64(random.seed1)?;
        type_io::write_bytes(&mut output, &cores)?;
        net.send(
            &Frame::Packet {
                id: RpcId::StateSnapshot as u8,
                payload: output.into_inner(),
            },
            false,
        )
    }
    pub fn sync_building(
        &mut self,
        net: &mut Net,
        building: &crate::world::Building,
        write_sync: impl FnOnce(&mut Writes<Vec<u8>>) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut data = Writes::new(Vec::with_capacity(1024));
        data.write_i32(building.pos())?;
        data.write_i16(building.block.id())?;
        write_sync(&mut data)?;
        if net.transmits(RpcId::BlockSnapshot) {
            let mut output = Writes::new(Vec::with_capacity(data.get_ref().len() + 4));
            output.write_i16(1)?;
            type_io::write_bytes(&mut output, data.get_ref())?;
            net.send(
                &Frame::Packet {
                    id: RpcId::BlockSnapshot as u8,
                    payload: output.into_inner(),
                },
                false,
            )?;
        }
        Ok(())
    }
    /// Sends one team-authorized building snapshot to the requesting client.
    /// Source: NetServer.requestBlockSnapshot; this is an unreliable, low-priority
    /// request and must never expose another team's building state.
    pub fn request_block_snapshot(
        &mut self,
        net: &mut Net,
        logic: &Logic,
        connection: ConnectionId,
        position: i32,
        registry: &crate::content::ContentRegistry,
    ) -> io::Result<()> {
        let Some(player_id) = net
            .connections
            .get(&connection)
            .and_then(|session| session.player)
        else {
            return Ok(());
        };
        let Some(building) = logic.world.build_at(position) else {
            return Ok(());
        };
        if building.team != logic.players.player(player_id).team {
            return Ok(());
        }
        let writer = crate::io::entity_save::EntityWriter {
            world: &logic.world,
            units: &logic.units,
            registry,
            fog: logic.state.rules.fog,
        };
        let mut data = Writes::new(Vec::with_capacity(1024));
        data.write_i32(building.pos())?;
        data.write_i16(logic.world.resolve_block(&building.block).id)?;
        crate::io::building_sync::write_building_sync(&writer, building, &mut data)?;
        let bytes = data.into_inner();
        net.send_rpc_to(
            connection,
            &RpcPacket::new(RpcId::BlockSnapshot, |output| {
                output.write_i16(1)?;
                type_io::write_bytes(output, &bytes)
            })?,
        )
    }
    pub fn write_block_snapshots(
        &mut self,
        net: &mut Net,
        logic: &Logic,
        registry: &crate::content::ContentRegistry,
    ) -> io::Result<()> {
        let writer = crate::io::entity_save::EntityWriter {
            world: &logic.world,
            units: &logic.units,
            registry,
            fog: logic.state.rules.fog,
        };
        let mut data = Writes::new(Vec::with_capacity(1024));
        let mut sent: i16 = 0;
        for &team in &logic.state.teams.present {
            for &id in logic
                .world
                .block_indexer
                .flagged(team, crate::world::meta::BlockFlag::Synced)
            {
                let building = &logic.world.buildings[&id];
                sent = sent.wrapping_add(1);
                data.write_i32(building.pos())?;
                data.write_i16(logic.world.resolve_block(&building.block).id)?;
                crate::io::building_sync::write_building_sync(&writer, building, &mut data)?;
                if data.get_ref().len() > 800 {
                    let mut output = Writes::new(Vec::with_capacity(data.get_ref().len() + 4));
                    output.write_i16(sent)?;
                    type_io::write_bytes(&mut output, data.get_ref())?;
                    net.send(
                        &Frame::Packet {
                            id: RpcId::BlockSnapshot as u8,
                            payload: output.into_inner(),
                        },
                        false,
                    )?;
                    let mut reused = data.into_inner();
                    reused.clear();
                    data = Writes::new(reused);
                    sent = 0;
                }
            }
        }
        if sent > 0 {
            let mut output = Writes::new(Vec::with_capacity(data.get_ref().len() + 4));
            output.write_i16(sent)?;
            type_io::write_bytes(&mut output, data.get_ref())?;
            net.send(
                &Frame::Packet {
                    id: RpcId::BlockSnapshot as u8,
                    payload: output.into_inner(),
                },
                false,
            )?;
        }
        Ok(())
    }
    pub fn client_plan_snapshot(
        &mut self,
        net: &Net,
        logic: &mut Logic,
        connection: ConnectionId,
        packet: &RpcPacket,
        registry: &crate::content::ContentRegistry,
    ) -> io::Result<()> {
        let (group, plans) = packet.read(|input| {
            Ok((
                input.read_i32()?,
                type_io::read_client_plans(input, &logic.world, registry)?,
            ))
        })?;
        if let Some(player) = net.connections.get(&connection).unwrap().player {
            logic.players.player_mut(player).handle_preview_plans(
                group,
                plans.as_deref(),
                now_millis(),
            );
        }
        Ok(())
    }
    pub fn write_plan_previews(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        local_plans: Option<(EntityId, &[crate::entities::units::BuildPlan])>,
    ) -> io::Result<()> {
        if !self.headless {
            let (player, plans) = local_plans.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Graphical server requires its actual local input preview plans",
                )
            })?;
            let player = logic.players.player_mut(player);
            player.preview_plans_current.clear();
            player
                .preview_plans_current
                .extend(plans.iter().take(1000).cloned());
        }
        let now = now_millis();
        let mut player_ids = Vec::new();
        logic.players.player_group.copy_into(&mut player_ids);
        let mut plans_buffer = Vec::with_capacity(1000);
        let mut targets = Vec::new();
        for id in player_ids {
            let player = logic.players.player_mut(id);
            player.last_preview_plan_group_server =
                player.last_preview_plan_group_server.wrapping_add(1);
            let group = player.last_preview_plan_group_server;
            let team = player.team;
            plans_buffer.clear();
            plans_buffer.extend_from_slice(player.preview_plans(now));
            targets.clear();
            for &other in &logic.state.teams.get(team).unwrap().players {
                if other == id || logic.players.player(other).local {
                    continue;
                }
                if let Some(connection) = net
                    .connections
                    .values()
                    .find(|session| session.player == Some(other))
                    .map(|session| session.id)
                    .filter(|&connection| net.provider.connection_info(connection).is_some())
                {
                    targets.push(connection);
                }
            }
            let mut send = |plans: &[crate::entities::units::BuildPlan]| -> io::Result<()> {
                let mut output = Writes::new(Vec::with_capacity(plans.len() * 20 + 8));
                output.write_i32(id)?;
                output.write_i32(group)?;
                type_io::write_client_plans(&mut output, plans, &logic.world, &|reference| {
                    logic
                        .world
                        .resolve_building_ref(&logic.units, reference, None)
                        .tile
                })?;
                let frame = Frame::Packet {
                    id: RpcId::ClientPlanSnapshotReceived as u8,
                    payload: output.into_inner(),
                };
                net.provider.send_selected(&targets, &frame, false)
            };
            if plans_buffer.is_empty() {
                send(&[])?;
            } else {
                for chunk in plans_buffer.chunks(75) {
                    send(chunk)?;
                }
            }
        }
        Ok(())
    }
    /// Source NetServer.update/sync timers. Native loops call this once per frame;
    /// serializers observe the current authoritative Rules after synchronous events.
    pub fn update_snapshots(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        frames_per_second: i32,
        local_plans: Option<(EntityId, &[crate::entities::units::BuildPlan])>,
    ) -> io::Result<()> {
        if !services.net.server() || !logic.state.is_game() {
            return Ok(());
        }
        if logic.state.rules.pvp && logic.state.rules.pvp_auto_pause {
            let waiting = Self::is_waiting_for_players(logic);
            if waiting != logic.state.is_paused() {
                if waiting {
                    services.net_server.pvp_auto_paused = true;
                    logic.set_state(crate::game::State::Paused, services)?;
                } else if services.net_server.pvp_auto_paused {
                    logic.set_state(crate::game::State::Playing, services)?;
                    services.net_server.pvp_auto_paused = false;
                }
            }
        }
        let mut player_ids = Vec::new();
        logic.players.player_group.copy_into(&mut player_ids);
        for player in player_ids {
            if logic.players.player(player).local {
                continue;
            }
            let connection = services
                .net
                .connections
                .values()
                .find(|session| session.player == Some(player))
                .map(|session| session.id);
            match connection {
                Some(id) if services.net.provider.connection_info(id).is_none() => {
                    Self::disconnected(logic, services, id)?
                }
                None => {
                    logic
                        .players
                        .remove(
                            player,
                            &mut logic.world,
                            &mut logic.units,
                            &logic.state.rules,
                        )
                        .map_err(|error| io::Error::other(error.to_string()))?;
                }
                _ => {}
            }
        }
        let now = now_millis();
        if now - services.net_server.snapshot_sync_time
            >= services.settings.get_int_or("snapshotInterval", 200) as i64
        {
            services.net_server.snapshot_sync_time = now;
            services.net_server.write_state_snapshot(
                services.net,
                logic,
                services.universe.seconds(false),
                frames_per_second,
            )?;
            crate::net::snapshot::write_entity_snapshots(
                services.net,
                logic,
                services.registry,
                services.player_units,
            )?;
        }
        if !logic.players.player_group.is_empty() {
            // Vars.loadSettings enables blocksync by default.
            if services.settings.get_bool_or("blocksync", true)
                && poll_sync(&mut services.net_server.last_block_sync, 6000)
            {
                services.net_server.write_block_snapshots(
                    services.net,
                    logic,
                    services.registry,
                )?;
            }
            if !services.net_server.build_health_changed.is_empty()
                && poll_sync(&mut services.net_server.last_health_sync, 500)
            {
                services.net_server.sync_build_health(services.net, logic)?;
            }
            if poll_sync(&mut services.net_server.last_plan_sync, 500) {
                services
                    .net_server
                    .write_plan_previews(services.net, logic, local_plans)?;
            }
        }
        Ok(())
    }
    pub fn is_waiting_for_players(logic: &mut Logic) -> bool {
        if logic.state.is_menu() || !logic.state.rules.pvp || logic.state.game_over {
            return false;
        }
        let teams = logic.state.teams.get_active(&logic.state.rules).to_vec();
        teams
            .into_iter()
            .filter(|&team| logic.players.iter_group().any(|player| player.team == team))
            .count()
            < 2
    }
    // Source: core/src/mindustry/io/TypeIO.java:readEntity,readObjectSafe
    pub fn read_admin_request(
        packet: &RpcPacket,
        logic: &Logic,
        registry: &crate::content::ContentRegistry,
        planets: &crate::content::Planets,
        presets: &crate::content::SectorPresets,
    ) -> io::Result<(Option<EntityId>, AdminAction, type_io::Object)> {
        packet.read(|input| {
            let target = match logic.world.sync_entities.get_by_id(input.read_i32()?) {
                Some(crate::entities::sync_group::SyncEntity::Player(player)) => Some(player.id()),
                None => None,
                Some(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Groups.sync entity is not a Player",
                    ));
                }
            };
            let action = *AdminAction::ALL.get(input.read_u8()? as usize).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "Unknown AdminAction ordinal")
            })?;
            let params = type_io::read_object_net(
                input,
                &logic.world,
                &logic.units,
                registry,
                &|key| {
                    if key.content_type == crate::ctype::ContentType::Team {
                        return Ok(registry
                            .team_entry(key.id)
                            .ok_or_else(|| {
                                io::Error::new(io::ErrorKind::InvalidData, "Missing TeamEntry owner")
                            })?
                            .tech_node
                            .is_some());
                    }
                    Ok(crate::content::runtime_context::unlockable_content(
                        &logic.world,
                        &logic.units,
                        &logic.weather.definitions,
                        planets,
                        presets,
                        key,
                    )
                    .tech_node
                    .is_some())
                },
            )?;
            Ok((target, action, params))
        })
    }
    pub fn admin_request(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        actor: EntityId,
        other: Option<EntityId>,
        action: AdminAction,
        params: &type_io::Object,
    ) -> io::Result<AdminRequestResult> {
        let player = logic.players.player(actor);
        if !player.admin && !player.local {
            return Ok(AdminRequestResult::Denied);
        }
        let Some(other_id) = other.filter(|id| logic.players.players.contains_key(id)) else {
            return Ok(AdminRequestResult::Denied);
        };
        let other = logic.players.player(other_id);
        if other.admin && !player.local && other_id != actor {
            return Ok(AdminRequestResult::Denied);
        }
        let target = other.reference.clone();
        fire_network_event(
            logic,
            services,
            &mut crate::game::event_type::AdminRequestEvent {
                player: actor,
                other: Some(other_id),
                action,
            },
        )?;
        match action {
            AdminAction::Wave => logic.skip_wave(services)?,
            AdminAction::Kick | AdminAction::Ban => {
                let net = &mut *services.net;
                let (id, uuid, address) = net
                    .connections
                    .values()
                    .find(|connection| connection.player == Some(other_id))
                    .map(|connection| {
                        (
                            connection.id,
                            connection.uuid.clone(),
                            connection.address.clone(),
                        )
                    })
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::NotConnected,
                            "Admin target has no network connection",
                        )
                    })?;
                if action == AdminAction::Ban {
                    services.net_server.admins.ban_player_id(&uuid);
                    services.net_server.admins.ban_player_ip(&address);
                }
                services.net_server.kick(
                    net,
                    id,
                    if action == AdminAction::Ban {
                        KickReason::Banned
                    } else {
                        KickReason::Kick
                    },
                )?;
            }
            AdminAction::SwitchTeam => {
                if let type_io::Object::Team(team) = params {
                    logic.players.resolve_handle_mut(&target).set_team(
                        *team,
                        &mut logic.world,
                        &mut logic.units,
                    );
                }
            }
            AdminAction::Trace => {
                let net = &mut *services.net;
                let (target_uuid, target_address, target_modclient, target_mobile) = net
                    .connections
                    .values()
                    .find(|connection| connection.player == Some(other_id))
                    .map(|connection| {
                        (
                            connection.uuid.clone(),
                            connection.address.clone(),
                            connection.modclient,
                            connection.mobile,
                        )
                    })
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::NotConnected,
                            "Trace target has no network connection",
                        )
                    })?;
                let stats = services.net_server.admins.get_info(&target_uuid);
                let info = TraceInfo {
                    ip: target_address,
                    uuid: target_uuid,
                    locale: logic.players.resolve_handle(&target).locale.clone(),
                    modded: target_modclient,
                    mobile: target_mobile,
                    times_joined: stats.times_joined,
                    times_kicked: stats.times_kicked,
                    ips: stats.ips.clone(),
                    names: stats.names.clone(),
                };
                let trace_connection = {
                    net.connections
                        .values()
                        .find(|connection| connection.player == Some(actor))
                        .map(|connection| connection.id)
                };
                if let Some(id) = trace_connection {
                    net.send_rpc_to(
                        id,
                        &RpcPacket::new(RpcId::TraceInfo, |out| {
                            out.write_i32(other_id)?;
                            type_io::write_string(out, Some(&info.ip))?;
                            type_io::write_string(out, Some(&info.uuid))?;
                            type_io::write_string(out, Some(&info.locale))?;
                            out.write_u8(info.modded as u8)?;
                            out.write_u8(info.mobile as u8)?;
                            out.write_i32(info.times_joined)?;
                            out.write_i32(info.times_kicked)?;
                            type_io::write_strings_limited(
                                out,
                                &info.ips.iter().cloned().map(Some).collect::<Vec<_>>(),
                                12,
                            )?;
                            type_io::write_strings_limited(
                                out,
                                &info.names.iter().cloned().map(Some).collect::<Vec<_>>(),
                                12,
                            )
                        })?,
                    )?;
                } else {
                    return Ok(AdminRequestResult::Trace {
                        player: other_id,
                        info,
                    });
                }
            }
        }
        Ok(AdminRequestResult::Applied)
    }
    // Source: core/src/mindustry/input/InputHandler.java:pingLocation
    pub fn ping_location(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        actor: Option<EntityId>,
        local_player: Option<EntityId>,
        x: f32,
        y: f32,
        text: Option<&str>,
        settings: &Settings,
    ) -> io::Result<()> {
        use crate::net::administration::{ActionType, PlayerAction};
        if net.server() {
            let local = actor.is_none_or(|actor| logic.players.player(actor).local);
            let mut action = PlayerAction::new(actor, ActionType::PingLocation);
            action.ping_text = text;
            action.ping_x = x;
            action.ping_y = y;
            if !self
                .admins
                .allow_player_action(net, local, &action, logic.world.time, settings)?
            {
                return Err(crate::net::validate_exception::ValidateException::io(
                    actor.unwrap(),
                    "Player was not allowed to ping a location.",
                ));
            }
        }
        crate::core::net_client::ping_location(logic, actor, local_player, x, y, text);
        Ok(())
    }
    /// The command handler is the registered server command dispatcher. `true`
    /// means it executed a command (including its error reply); false is noCommand.
    pub fn send_chat_message<C>(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        player_id: EntityId,
        message: Option<&str>,
        settings: &mut Settings,
        context: &mut C,
        chat_received: impl FnOnce(
            &mut Net,
            &mut Logic,
            EntityId,
            &str,
            &mut Settings,
            &mut C,
        ) -> io::Result<()>,
        mut command: impl FnMut(
            &mut Self,
            &mut Net,
            &mut Logic,
            EntityId,
            &str,
            &mut Settings,
            &mut C,
        ) -> io::Result<bool>,
        local_message: impl FnOnce(
            &mut Net,
            &mut Logic,
            &ChatMessage,
            &mut Settings,
            &mut C,
        ) -> io::Result<()>,
    ) -> io::Result<Option<ChatMessage>> {
        let now = now_millis();
        let connection = net
            .connections
            .values()
            .find(|connection| connection.player == Some(player_id))
            .map(|connection| connection.id);
        if let Some(id) = connection {
            let spam_ip = {
                let mut session = net.connections.get_mut(&id).unwrap();
                if net.provider.is_server()
                    && (now - session.connect_time < 500
                        || !session.has_connected
                        || !logic.players.player(player_id).added)
                {
                    return Ok(None);
                }
                (!session
                    .chat_rate
                    .allow(now, 2000, settings.get_int_or("chatSpamLimit", 20)))
                .then(|| session.address.clone())
            };
            if let Some(ip) = spam_ip {
                let udp = net
                    .provider
                    .connections()
                    .find(|peer| peer.id == id)
                    .and_then(|peer| peer.address_udp);
                self.kick(net, id, KickReason::Kick)?;
                self.admins.blacklist_dos(&ip);
                if let Some(address) = udp {
                    self.admins.blacklist_dos(&address.ip().to_string());
                }
                return Ok(None);
            }
        }
        let Some(message) = message else {
            return Ok(None);
        };
        if message.encode_utf16().count() > 150 {
            return Err(crate::net::validate_exception::ValidateException::io(
                player_id,
                "Player has sent a message above the text limit.",
            ));
        }
        let sender = logic.players.player(player_id).reference.clone();
        let message = message.replace('\n', "");
        chat_received(net, logic, player_id, &message, settings, context)?;
        if command(self, net, logic, player_id, &message, settings, context)? {
            return Ok(None);
        }
        let player = logic.players.resolve_handle(&sender);
        let uuid = connection
            .map(|id| net.connections.get(&id).unwrap().uuid.clone())
            .unwrap_or_else(|| "[LOCAL]".into());
        let decision = self.admins.filter_message_for_player(
            player_id,
            &uuid,
            &message,
            player.local,
            player.admin,
            now,
            settings,
        );
        let message = match decision {
            ChatDecision::Allowed(message) => message,
            ChatDecision::Filtered => return Ok(None),
            ChatDecision::Suppressed { message, kick } => {
                if let Some(id) = connection {
                    crate::net::call::send_player_message(net, id, &message)?;
                    if let Some((reason, duration)) = kick {
                        let (uuid, address) = {
                            let session = net.connections.get(&id).unwrap();
                            (session.uuid.clone(), session.address.clone())
                        };
                        self.admins.handle_kicked(&uuid, &address, duration, now);
                        net.kick_message(id, &reason)?;
                    }
                }
                return Ok(None);
            }
        };
        let mut chat = ChatMessage {
            formatted: (self.client_commands.chat_formatter)(Some(player), &message),
            message,
            sender: player_id,
        };
        if !self.headless {
            local_message(net, logic, &chat, settings, context)?;
            // The host's PlayerChatEvent can change the sender before the
            // server formats the remote message with the same Player object.
            chat.formatted = (self.client_commands.chat_formatter)(
                Some(logic.players.resolve_handle(&sender)),
                &chat.message,
            );
            chat.sender = sender.id();
        }
        if net.transmits(RpcId::SendMessage2) {
            net.send_rpc(&RpcPacket::new(RpcId::SendMessage2, |out| {
                type_io::write_string(out, Some(&chat.formatted))?;
                type_io::write_string(out, Some(&chat.message))?;
                out.write_i32(chat.sender)
            })?)?;
        }
        Ok(Some(chat))
    }
}

/// Arc Seq.iterator observes the live size and reads each handler at next().
/// Release its array borrow before calling, so mutation and nested dispatch act
/// on this same handler sequence instead of a copied list of callbacks.
fn dispatch_packet_handlers<H: ?Sized>(
    handlers: &Rc<RefCell<Vec<Rc<H>>>>,
    mut call: impl FnMut(&H) -> io::Result<()>,
) -> io::Result<()> {
    let mut index = 0;
    loop {
        let handler = handlers.borrow().get(index).cloned();
        let Some(handler) = handler else {
            return Ok(());
        };
        index += 1;
        call(handler.as_ref())?;
    }
}

pub fn send_world_data(
    net: &mut Net,
    logic: &mut Logic,
    connection: ConnectionId,
    write_world: impl FnOnce(&mut Logic, EntityId, &mut dyn Write) -> io::Result<()>,
) -> io::Result<()> {
    let player = net
        .connections
        .get(&connection)
        .unwrap()
        .player
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "World transfer has no canonical player",
            )
        })?;
    let mut compressed = ZlibEncoder::new(Vec::new(), Compression::default());
    write_world(logic, player, &mut compressed)?;
    net.provider
        .send_stream(connection, PACKET_ID_WORLD_STREAM, compressed.finish()?)
}

// Source: arc/util/Timekeeper.java:poll
fn poll_sync(last: &mut i64, interval: i64) -> bool {
    let now = now_millis();
    if now - *last <= interval {
        return false;
    }
    *last = now;
    true
}

fn plain_name_for_comparison(name: &str) -> String {
    strip_colors(name)
        .trim_matches(|c: char| (c as u32) <= 32)
        .to_lowercase()
}

// Java String.length / substring count UTF-16 units, not code points or bytes.
fn limit_raw_name(name: &str) -> Cow<'_, str> {
    const MAX_RAW_NAME_LENGTH: usize = 256;
    if name.encode_utf16().nth(MAX_RAW_NAME_LENGTH).is_some() {
        let units = name
            .encode_utf16()
            .take(MAX_RAW_NAME_LENGTH)
            .collect::<Vec<_>>();
        Cow::Owned(String::from_utf16_lossy(&units))
    } else {
        Cow::Borrowed(name)
    }
}

pub fn fix_name(name: &str) -> String {
    fix_limited_name(&limit_raw_name(name))
}

fn fix_limited_name(name: &str) -> String {
    let mut name = name
        .trim_matches(|c: char| (c as u32) <= 32)
        .replace(['\n', '\t'], "");
    if name == "[" || name == "]" {
        return String::new();
    }
    let mut index = 0;
    while index < name.len() {
        let bytes = name.as_bytes();
        if bytes[index] == b'['
            && index + 1 < bytes.len()
            && bytes[index + 1] != b'['
            && (index == 0 || bytes[index - 1] != b'[')
        {
            let result = check_color(&name[index..]);
            name.replace_range(index.., &result);
        }
        index += 1;
    }
    // Java appends a UTF-16 code unit before the next UTF-8 length check.
    let mut utf16 = Vec::new();
    for character in name.encode_utf16() {
        let length = char::decode_utf16(utf16.iter().copied())
            .map(|c| c.map_or(1, char::len_utf8))
            .sum::<usize>();
        if length >= 40 {
            break;
        }
        utf16.push(character);
    }
    String::from_utf16_lossy(&utf16)
}
pub fn check_color(text: &str) -> String {
    for (index, character) in text.char_indices().skip(1) {
        if character != ']' {
            continue;
        }
        let color_name = &text[1..index];
        let color = Colors::get(&color_name.to_lowercase())
            .or_else(|| Colors::get(&color_name.to_uppercase()))
            .or_else(|| Color::from_hex(color_name).ok());
        match color {
            Some(color) if color.a < 1.0 => return text[index + 1..].into(),
            None => return text.into(),
            _ => {}
        }
    }
    text.into()
}

fn fire_network_event<E: 'static>(
    logic: &mut Logic,
    services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    event: &mut E,
) -> io::Result<()> {
    let mut dispatcher = RuntimeNetworkEventDispatcher { logic, services };
    dispatch_ordered_network_event(&mut dispatcher, event)
}

/// Arc dispatches every listener from its single registration-ordered `Seq`.
/// The Rust host stores JS and native listeners in separate registries, so run
/// the script registrations first (their load stage precedes native event
/// registration in both application launchers), then the native bus.
trait NetworkEventDispatcher<E> {
    fn dispatch_scripts(&mut self, event: &mut E) -> io::Result<()>;
    fn dispatch_native(&mut self, event: &mut E) -> io::Result<()>;
}

fn dispatch_ordered_network_event<E>(
    dispatcher: &mut impl NetworkEventDispatcher<E>,
    event: &mut E,
) -> io::Result<()> {
    dispatcher.dispatch_scripts(event)?;
    dispatcher.dispatch_native(event)
}

struct RuntimeNetworkEventDispatcher<'a, 'services> {
    logic: &'a mut Logic,
    services: &'a mut crate::core::runtime_context::RuntimeServices<'services>,
}

// Source: core/src/mindustry/core/NetClient.java:sendChatMessage,sendMessage
pub fn dispatch_player_chat_script(
    logic: &mut Logic,
    net: &mut Net,
    settings: &mut Settings,
    scripts: &mut Scripts,
    registry: &crate::content::ContentRegistry,
    bundle: &crate::ui::Bundle,
    local_player: Option<EntityId>,
    event: &crate::game::event_type::PlayerChatEvent,
) -> io::Result<()> {
    let event = HostEvent::player(
        logic.players.player(event.player).reference.clone(),
        PlayerEvent::Chat(event.message.clone()),
    );
    let mut cursor = 0;
    let mut host = GameHost::new(
        logic,
        registry,
        settings,
        bundle,
        Some(net),
        local_player,
        local_player.is_none(),
        scripts.event_hub(),
        &mut cursor,
    );
    scripts.dispatch_host_event(&mut host, event).map_err(io::Error::other)
}

impl<E: 'static> NetworkEventDispatcher<E> for RuntimeNetworkEventDispatcher<'_, '_> {
    fn dispatch_scripts(&mut self, event: &mut E) -> io::Result<()> {
        use crate::game::event_type as events;
        use std::any::Any;
        let logic = &mut *self.logic;
        let services = &mut *self.services;
        let Some(scripts) = services.script_runtime.as_deref_mut() else {
            return Ok(());
        };
        let bundle = services.script_bundle.ok_or_else(|| {
            io::Error::other("Script network event has no application Bundle")
        })?;
        let mut cursor = 0;
        let mut host = GameHost::new(
            logic,
            services.registry,
            &mut *services.settings,
            bundle,
            Some(&mut *services.net),
            services.local_player_id,
            services.headless,
            scripts.event_hub(),
            &mut cursor,
        );
        let event = event as &dyn Any;
        let player = |id| host.logic.players.player(id).reference.clone();
        let network_event = if let Some(e) = event.downcast_ref::<events::ConnectionEvent>() {
            host.with_network_event(e.connection.clone(), None);
            HostEvent {
                class: "ConnectionEvent".into(),
                trigger: None,
                payload: HostValue::Object(HostHandle::new(
                    "mindustry.game.EventType.ConnectionEvent",
                    format!(
                        "event:ConnectionEvent:{}:{}",
                        e.connection.id(),
                        e.connection.allocation_id()
                    ),
                )),
            }
        } else if let Some(e) = event.downcast_ref::<events::ConnectPacketEvent>() {
            host.with_network_event(e.connection.clone(), Some(e.packet.clone()));
            HostEvent {
                class: "ConnectPacketEvent".into(),
                trigger: None,
                payload: HostValue::Object(HostHandle::new(
                    "mindustry.game.EventType.ConnectPacketEvent",
                    format!(
                        "event:ConnectPacketEvent:{}:{}:{}",
                        e.connection.id(),
                        e.connection.allocation_id(),
                        e.packet.allocation_id()
                    ),
                )),
            }
        } else if let Some(e) = event.downcast_ref::<events::PlayerConnect>() {
            HostEvent::player(player(e.player), PlayerEvent::Connect)
        } else if let Some(e) = event.downcast_ref::<events::PlayerConnectionConfirmed>() {
            HostEvent::player(player(e.player), PlayerEvent::ConnectionConfirmed)
        } else if let Some(e) = event.downcast_ref::<events::PlayerJoin>() {
            HostEvent::player(player(e.player), PlayerEvent::Join)
        } else if let Some(e) = event.downcast_ref::<events::PlayerLeave>() {
            HostEvent::player(player(e.player), PlayerEvent::Leave)
        } else if let Some(e) = event.downcast_ref::<events::AdminRequestEvent>() {
            HostEvent::player(
                player(e.player),
                PlayerEvent::AdminRequest {
                    other: e.other.map(player),
                    action: e.action,
                },
            )
        } else {
            unreachable!("Only network events use the server event dispatcher")
        };
        scripts
            .dispatch_host_event(&mut host, network_event)
            .map_err(io::Error::other)
    }

    fn dispatch_native(&mut self, event: &mut E) -> io::Result<()> {
        let logic = &mut *self.logic;
        let mut frame = crate::core::runtime_context::UnitFrameContext {
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services: &mut *self.services,
        };
        frame.fire_combat_event(
            &mut logic.world,
            &mut logic.units,
            &mut logic.combat,
            event,
            None,
            None,
            None,
        )
    }
}

#[cfg(test)]
mod network_event_order_tests {
    use super::*;
    use crate::{
        game::event_type::{ConnectPacketEvent, ConnectionEvent},
        net::{
            arc_net_provider::ConnectionId,
            net_connection::{NetConnection, NetConnectionRef},
            packets::{ConnectPacket, ConnectPacketRef},
        },
    };

    struct RegistrationOrder(Vec<&'static str>);

    impl NetworkEventDispatcher<ConnectionEvent> for RegistrationOrder {
        fn dispatch_scripts(&mut self, event: &mut ConnectionEvent) -> io::Result<()> {
            self.0.push("script");
            event.connection.borrow_mut().kicked = true;
            Ok(())
        }

        fn dispatch_native(&mut self, event: &mut ConnectionEvent) -> io::Result<()> {
            self.0.push(if event.connection.borrow().kicked {
                "native-after-script-mutation"
            } else {
                "native-before-script-mutation"
            });
            Ok(())
        }
    }

    impl NetworkEventDispatcher<ConnectPacketEvent> for RegistrationOrder {
        fn dispatch_scripts(&mut self, event: &mut ConnectPacketEvent) -> io::Result<()> {
            self.0.push("script");
            event.packet.borrow_mut().uuid = "script-mutated-uuid".into();
            Ok(())
        }

        fn dispatch_native(&mut self, event: &mut ConnectPacketEvent) -> io::Result<()> {
            self.0
                .push(if event.packet.borrow().uuid == "script-mutated-uuid" {
                    "native-after-script-mutation"
                } else {
                    "native-before-script-mutation"
                });
            Ok(())
        }
    }

    #[test]
    fn connection_script_mutation_precedes_native_listener_and_admission() {
        let connection = NetConnectionRef::new(NetConnection::new(
            ConnectionId::from(7),
            "127.0.0.1".into(),
            0,
        ));
        let admission_connection = connection.clone();
        let mut event = ConnectionEvent::new(connection);
        let mut order = RegistrationOrder(Vec::new());

        dispatch_ordered_network_event(&mut order, &mut event).unwrap();

        assert_eq!(order.0, ["script", "native-after-script-mutation"]);
        assert!(admission_connection.borrow().kicked);
    }

    #[test]
    fn connect_packet_script_mutation_precedes_native_listener_and_admission() {
        let connection = NetConnectionRef::new(NetConnection::new(
            ConnectionId::from(8),
            "127.0.0.1".into(),
            0,
        ));
        let packet = ConnectPacketRef::new(ConnectPacket::default());
        let admission_packet = packet.clone();
        let mut event = ConnectPacketEvent::new(connection, packet);
        let mut order = RegistrationOrder(Vec::new());

        dispatch_ordered_network_event(&mut order, &mut event).unwrap();

        assert_eq!(order.0, ["script", "native-after-script-mutation"]);
        assert_eq!(admission_packet.borrow().uuid, "script-mutated-uuid");
    }
}
