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
    modding::data_asset_cache::DataAssetCache,
    net::{
        Net,
        administration::{Administration, ChatDecision, TraceInfo},
        arc_net_provider::ConnectionId,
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
        &Option<crate::logic::LogicObject>,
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
    /// Arc IntSet and IntMap share the same key table/zero-key/iteration rules.
    pub build_health_changed: IntMap<()>,
    last_block_sync: i64,
    last_health_sync: i64,
    last_plan_sync: i64,
    pvp_auto_paused: bool,
    player_limit_cache: i32,
    custom_packet_handlers: HashMap<String, ServerPacketHandlers>,
    custom_binary_packet_handlers: HashMap<String, ServerBinaryPacketHandlers>,
    logic_client_data_handlers: HashMap<Vec<u16>, ClientLogicDataHandlers>,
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
        self.get_packet_handlers(packet_type).borrow_mut().push(handler);
    }
    pub fn get_packet_handlers(&mut self, packet_type: &str) -> ServerPacketHandlers {
        self.custom_packet_handlers.entry(packet_type.into()).or_default().clone()
    }
    pub fn add_binary_packet_handler(
        &mut self,
        packet_type: &str,
        handler: ServerBinaryPacketHandler,
    ) {
        self.get_binary_packet_handlers(packet_type).borrow_mut().push(handler);
    }
    pub fn get_binary_packet_handlers(&mut self, packet_type: &str) -> ServerBinaryPacketHandlers {
        self.custom_binary_packet_handlers.entry(packet_type.into()).or_default().clone()
    }
    pub fn add_logic_data_handler(&mut self, channel: &str, handler: ClientLogicDataHandler) {
        self.add_logic_data_handler_utf16(&channel.encode_utf16().collect::<Vec<_>>(), handler);
    }
    pub fn add_logic_data_handler_utf16(&mut self, channel: &[u16], handler: ClientLogicDataHandler) {
        self.logic_client_data_handlers.entry(channel.to_vec()).or_default().borrow_mut().push(handler);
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
        let handlers = services.net_server.custom_packet_handlers.get(packet_type).cloned();
        if let Some(handlers) = handlers {
            dispatch_packet_handlers(&handlers, |handler| handler(logic, services, player, contents))?;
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
        let handlers = services.net_server.custom_binary_packet_handlers.get(packet_type).cloned();
        if let Some(handlers) = handlers {
            dispatch_packet_handlers(&handlers, |handler| handler(logic, services, player, contents))?;
        }
        Ok(())
    }
    pub fn client_logic_data(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        player: &crate::entities::entity_pool::EntityHandle,
        channel: &[u16],
        value: &Option<crate::logic::LogicObject>,
    ) -> io::Result<()> {
        let handlers = services.net_server.logic_client_data_handlers.get(channel).cloned();
        if let Some(handlers) = handlers {
            dispatch_packet_handlers(&handlers, |handler| handler(logic, services, player, value))?;
        }
        Ok(())
    }
    pub fn connection_opened(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        connection: ConnectionId,
    ) -> io::Result<()> {
        let reference = services.net.connections.reference(connection);
        fire_network_event(logic, services,
            &mut crate::game::event_type::ConnectionEvent::new(reference))?;
        services.net_server.connected(services.net, connection)
    }
    pub fn receive_connect_packet(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        connection: ConnectionId,
        packet: ConnectPacket,
        version: &Version,
        required_mods: &[String],
    ) -> io::Result<Option<EntityId>> {
        let reference = services.net.connections.reference(connection);
        if reference.borrow().kicked { return Ok(None); }
        let packet = crate::net::packets::ConnectPacketRef::new(packet);
        fire_network_event(logic, services,
            &mut crate::game::event_type::ConnectPacketEvent::new(reference.clone(), packet.clone()))?;
        reference.borrow_mut().connect_time = now_millis();
        if reference.borrow().kicked || services.net.provider.connection_info(connection).is_none() {
            return Ok(None);
        }
        let mut packet_body = packet.borrow_mut();
        services.net_server.connect_packet(services.net, logic, connection,
            &mut packet_body, services.settings, version, required_mods)
    }
    pub fn connected(&mut self, net: &mut Net, connection: ConnectionId) -> io::Result<()> {
        let address = net.connections.get(&connection).unwrap().address.clone();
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
        mut local_message: impl FnMut(crate::net::client_commands::LocalCommandMessage),
    ) -> io::Result<bool> {
        // Arc posts VoteSession's timer independently of incoming packets.
        // A late ballot or cancellation can arrive before the poll loop ends.
        if self.client_commands.currently_kicking.is_some()
            && matches!(
                self.client_commands.commands.parse(message).run_command,
                Some("vote" | "votekick")
            )
        {
            self.update_client_commands(net, logic, &mut local_message)?;
            // Expiry can pass with a smaller player group and kick this sender.
            if self.client_commands.currently_kicking.is_none()
                && net.connections.values().any(|con| con.player == Some(player) && con.kicked)
            {
                return Ok(true);
            }
        }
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
        local_message: impl FnMut(crate::net::client_commands::LocalCommandMessage),
    ) -> io::Result<()> {
        self.client_commands
            .update(&mut self.admins, net, logic, local_message)
    }
    pub fn kick(
        &mut self,
        net: &mut Net,
        connection: ConnectionId,
        reason: KickReason,
    ) -> io::Result<()> {
        let session = net.connections.get(&connection).unwrap();
        if session.kicked {
            return Ok(());
        }
        if matches!(
            reason,
            KickReason::Kick | KickReason::Banned | KickReason::Vote
        ) {
            self.admins
                .handle_kicked(&session.uuid, &session.address, 30_000, now_millis());
        }
        drop(session);
        net.kick(connection, reason)?;
        self.admins.save();
        Ok(())
    }
    /// Returns a canonical Player ID only after the original admission checks.
    /// Groups.player membership remains false until connectConfirm arrives.
    fn connect_packet(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        connection: ConnectionId,
        packet: &mut ConnectPacket,
        settings: &Settings,
        version: &Version,
        required_mods: &[String],
    ) -> io::Result<Option<EntityId>> {
        let session = net.connections.get(&connection).unwrap();
        if session.kicked {
            return Ok(None);
        }
        let address = session.address.clone();
        drop(session);
        if self.admins.is_ip_banned(&address) || self.admins.is_subnet_banned(&address) {
            return Ok(None);
        }
        let now = net.connections.get(&connection).unwrap().connect_time;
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
        if net.connections.get(&connection).unwrap().has_begun_connecting {
            self.kick(net, connection, KickReason::IdInUse)?;
            return Ok(None);
        }
        self.admins.get_info(&packet.uuid);
        {
            let mut session = net.connections.get_mut(&connection).unwrap();
            session.has_begun_connecting = true;
            session.mobile = packet.mobile;
        }
        let Some(usid) = packet.usid.as_deref() else {
            self.kick(net, connection, KickReason::IdInUse)?;
            return Ok(None);
        };
        let name = packet.name.as_deref().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "ConnectPacket.name is null")
        })?;
        if self.admins.is_id_banned(&packet.uuid) || self.admins.is_name_banned(name)? {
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
            let plain = strip_colors(name).trim().to_lowercase();
            if logic.players.iter_group().any(|player| {
                strip_colors(player.name.as_deref().unwrap())
                    .trim()
                    .to_lowercase()
                    == plain
            }) {
                self.kick(net, connection, KickReason::NameInUse)?;
                return Ok(None);
            }
            let duplicate = net.connections.values().any(|other| {
                other.id != connection
                    && (other.uuid == packet.uuid || (other.has_connected && other.usid == usid))
            });
            if duplicate {
                net.connections.get_mut(&connection).unwrap().uuid = packet.uuid.clone();
                self.kick(net, connection, KickReason::IdInUse)?;
                return Ok(None);
            }
        }
        let name = fix_name(name);
        // ConnectPacketEvent listeners retain this same packet after admission.
        packet.name = Some(name.clone());
        if name.trim_matches(|c| c <= ' ').is_empty() {
            self.kick(net, connection, KickReason::NameEmpty)?;
            return Ok(None);
        }
        let locale = packet.locale.get_or_insert_with(|| "en".into());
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
        let player_id = logic.players.create();
        let player = logic.players.player_mut(player_id);
        player.admin = admin;
        player.name = Some(name);
        player.locale = locale.clone();
        player.color = Color::rgba8888(packet.color as u32);
        player.color.a = 1.0;
        let mut session = net.connections.get_mut(&connection).unwrap();
        session.usid = usid.into();
        session.uuid = packet.uuid.clone();
        session.mobile = packet.mobile;
        if packet.version == -1 {
            session.modclient = true;
        }
        let info = self.admins.get_info(&packet.uuid);
        if !admin && !info.admin {
            info.admin_usid = Some(usid.into());
        }
        session.player = Some(player_id);
        drop(session);
        let players = logic.players.player_group.copy();
        let team = self.assign_team_with_players(logic, Some(player_id), &players)?;
        logic.players.player_mut(player_id).set_team(team, &mut logic.world, &mut logic.units);
        Ok(Some(player_id))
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
        if !state.rules.borrow().pvp {
            return Ok(state.rules.borrow().default_team);
        }
        let active = state.teams.get_active(&state.rules.borrow()).to_vec();
        let mut best = None;
        let mut score = f32::MAX;
        for team in active {
            let rules = &state.rules.borrow();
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
            // Arc Seq.min(Floatf) keeps the last team with the minimum score.
            if value <= score {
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
            let mut session = net.connections.get_mut(&connection).unwrap();
            session.determining_assets = true;
            session.receiving_assets = false;
            session.has_connected = false;
            drop(session);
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
        let mut session = net.connections.get_mut(&connection).unwrap();
        if !session.has_begun_connecting
            || !session.determining_assets
            || session.receiving_assets
            || session.has_connected
        {
            return Ok(());
        }
        session.determining_assets = false;
        session.receiving_assets = true;
        if ids.is_empty() {
            session.receiving_assets = false;
            drop(session);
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
        let mut session = net.connections.get_mut(&connection).unwrap();
        if !session.has_begun_connecting
            || session.determining_assets
            || !session.receiving_assets
            || session.has_connected
        {
            return Ok(());
        }
        session.receiving_assets = false;
        drop(session);
        self.send_world_data(net, logic, connection, write_world)
    }
    /// Called after the initial world/asset send, at NetServer's PlayerConnect site.
    /// The host retains this handle before serialization and invokes the event on
    /// the same Player even when synchronous world writers change group membership.
    pub fn player_connected(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        player: &crate::entities::entity_pool::EntityHandle,
    ) -> io::Result<()> {
        fire_network_event(
            logic,
            services,
            &mut crate::game::event_type::PlayerConnect::new(player.clone()),
        )
    }
    pub fn connect_confirm(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        connection: ConnectionId,
    ) -> io::Result<()> {
        Self::connect_confirm_with_log(logic, services, connection, None)
    }
    pub fn connect_confirm_with_log(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        connection: ConnectionId,
        server_log: Option<&mut Vec<String>>,
    ) -> io::Result<()> {
        if services.net.connections.get(&connection).unwrap().kicked {
            return Ok(());
        }
        let player_id = services.net.connections.get(&connection).unwrap()
            .player
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "connectConfirm has no canonical player",
                )
            })?;
        let player = logic.players.player(player_id).reference.clone();
        logic.players.add_handle(&player);
        fire_network_event(
            logic,
            services,
            &mut crate::game::event_type::PlayerConnectionConfirmed::new(player.clone()),
        )?;
        if services.net.connections.get(&connection).unwrap().has_connected {
            return Ok(());
        }
        services
            .net
            .connections
            .get_mut(&connection)
            .unwrap()
            .has_connected = true;
        let show_messages = services.settings.get_bool_or("showConnectMessages", true);
        if show_messages && services.net.transmits(RpcId::SendMessage) {
            let message = format!(
                "[accent]{}[accent] has connected.",
                logic
                    .players
                    .resolve_handle(&player)
                    .name
                    .as_deref()
                    .unwrap_or("null")
            );
            services
                .net
                .send_rpc(&RpcPacket::new(RpcId::SendMessage, |out| {
                    type_io::write_string(out, Some(&message))
                })?)?;
        }
        if let Some(log) = server_log.filter(|_| show_messages) {
            log.push(format!(
                "{} has connected. [{}]",
                logic.players.resolve_handle(&player).plain_name(),
                services.net.connections.get(&connection).unwrap().uuid
            ));
        }
        let motd = services.settings.get_string_or("motd", "off");
        if !motd.eq_ignore_ascii_case("off") {
            services.net.send_rpc_to(
                connection,
                &RpcPacket::new(RpcId::SendMessage, |out| {
                    type_io::write_string(out, Some(motd))
                })?,
            )?;
        }
        fire_network_event(
            logic,
            services,
            &mut crate::game::event_type::PlayerJoin::new(player.clone()),
        )?;
        if !services.net.connections.get(&connection).unwrap().kicked {
            logic.players.resolve_handle_mut(&player).death_timer =
                crate::entities::comp::player_comp::Player::DEATH_DELAY;
            let mut frame = crate::core::runtime_context::UnitFrameContext {
                event_owners: crate::core::simulation_events::EventOwners::default(),
                weather: &mut logic.weather,
                detached_turrets: Vec::new(),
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
                &player,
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
        let session = net.connections.get(&connection).unwrap();
        let player = logic.players.player(session.player.unwrap());
        let flags = i32::from(session.has_disconnected)
            | (i32::from(session.has_connected) << 1)
            | (i32::from(player.added) << 2)
            | (i32::from(session.has_begun_connecting) << 3);
        let last_snapshot = session.last_received_client_snapshot;
        drop(session);
        for id in [RpcId::DebugStatusClient, RpcId::DebugStatusClientUnreliable] {
            net.send_rpc_to(connection, &RpcPacket::new(id, |output| {
                output.write_i32(flags)?;
                output.write_i32(last_snapshot)
            })?)?;
        }
        Ok(())
    }
    pub fn disconnected(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        connection: ConnectionId,
    ) -> io::Result<()> {
        Self::disconnected_with_log(logic, services, connection, None)
    }
    pub fn disconnected_with_log(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        connection: ConnectionId,
        server_log: Option<(&str, &mut Vec<String>)>,
    ) -> io::Result<()> {
        let session = services.net.connections.reference(connection);
        let player_id = session.borrow().player;
        let Some(player_id) = player_id else {
            services.net.complete_disconnection(connection);
            return Ok(());
        };
        let player = logic.players.player(player_id).reference.clone();
        let leaving = !session.borrow().has_disconnected;
        if leaving && session.borrow().has_connected {
            fire_network_event(
                logic,
                services,
                &mut crate::game::event_type::PlayerLeave::new(player.clone()),
            )?;
            if services.settings.get_bool_or("showConnectMessages", true)
                && services.net.transmits(RpcId::SendMessage)
            {
                let message = format!(
                    "[accent]{}[accent] has disconnected.",
                    logic
                        .players
                        .resolve_handle(&player)
                        .name
                        .as_deref()
                        .unwrap_or("null")
                );
                services.net.send_rpc(&RpcPacket::new(RpcId::SendMessage, |out| {
                    type_io::write_string(out, Some(&message))
                })?)?;
            }
            if services.net.transmits(RpcId::PlayerDisconnect) {
                services.net.send_rpc(&RpcPacket::new(RpcId::PlayerDisconnect, |out| {
                    out.write_i32(player.id())
                })?)?;
            }
        }
        if let Some((reason, log)) = server_log.filter(|_| {
            leaving && services.settings.get_bool_or("showConnectMessages", true)
        }) {
            log.push(format!(
                "{} has disconnected. [{}] ({})",
                logic.players.resolve_handle(&player).plain_name(),
                session.borrow().uuid,
                reason
            ));
        }
        let reference = logic.players.resolve_handle(&player).unit.clone();
        if let Some(reference) = reference {
            let unit = logic.units.resolve_ref(&logic.world, &reference, None);
            if unit.spawned_by_core && !unit.dead {
                crate::net::call::unit_despawn(logic, services, Some(&reference))?;
            }
        }
        logic
            .players
            .remove_handle(
                &player,
                &mut logic.world,
                &mut logic.units,
                &logic.state.rules.borrow(),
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
            .filter(|&team| !logic.state.teams.cores(team).is_empty())
            .collect::<Vec<_>>();
        let mut cores = Writes::new(Vec::new());
        cores.write_u8(present.len() as u8)?;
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
        net.send_rpc(&RpcPacket::new(RpcId::StateSnapshot, |out| {
            out.write_f32(logic.state.wavetime)?;
            out.write_i32(logic.state.wave)?;
            out.write_i32(logic.state.enemies)?;
            out.write_bool(logic.state.is_paused())?;
            out.write_bool(logic.state.game_over)?;
            out.write_i32(universe_seconds)?;
            out.write_i8(frames_per_second.min(255) as i8)?;
            out.write_i64(random.get_state(0))?;
            out.write_i64(random.get_state(1))?;
            type_io::write_bytes(out, &cores)
        })?)
    }
    pub fn sync_building(
        &mut self,
        net: &mut Net,
        building: &crate::world::Building,
        write_sync: impl FnOnce(&mut Writes<Vec<u8>>) -> io::Result<()>,
    ) -> io::Result<()> {
        Self::send_building_snapshot(net, None, building, write_sync)
    }
    pub fn request_block_snapshot(
        &mut self,
        net: &mut Net,
        logic: &Logic,
        connection: ConnectionId,
        packet: &RpcPacket,
        registry: &crate::content::ContentRegistry,
    ) -> io::Result<()> {
        let position = packet.read(|input| input.read_i32())?;
        let Some(building) = logic.world.build_at(position) else {
            return Ok(());
        };
        // The client sends only the position. Net dispatch binds the sender.
        let player = net.connections.get(&connection).unwrap().player.unwrap();
        if building.team != logic.players.player(player).team {
            return Ok(());
        }
        let writer = crate::io::entity_save::EntityWriter {
            world: &logic.world,
            units: &logic.units,
            registry,
            fog: logic.state.rules.borrow().fog,
        };
        Self::send_building_snapshot(net, Some(connection), building, |out| {
            crate::io::building_sync::write_building_sync(&writer, building, out)
        })
    }
    fn send_building_snapshot(
        net: &mut Net,
        recipient: Option<ConnectionId>,
        building: &crate::world::Building,
        write_sync: impl FnOnce(&mut Writes<Vec<u8>>) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut data = Writes::new(Vec::new());
        data.write_i32(building.pos())?;
        data.write_i16(building.block.id())?;
        write_sync(&mut data)?;
        if net.transmits(RpcId::BlockSnapshot) {
            let packet = RpcPacket::new(RpcId::BlockSnapshot, |out| {
                out.write_i16(1)?;
                type_io::write_bytes(out, data.get_ref())
            })?;
            match recipient {
                Some(connection) => net.send_rpc_to(connection, &packet)?,
                None => net.send_rpc(&packet)?,
            }
        }
        Ok(())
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
            fog: logic.state.rules.borrow().fog,
        };
        let mut data = Writes::new(Vec::new());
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
                data.write_i16(logic.world.resolve_block(&building.block).id())?;
                crate::io::building_sync::write_building_sync(&writer, building, &mut data)?;
                if data.get_ref().len() > 800 {
                    net.send_rpc(&RpcPacket::new(RpcId::BlockSnapshot, |out| {
                        out.write_i16(sent)?;
                        type_io::write_bytes(out, data.get_ref())
                    })?)?;
                    data = Writes::new(Vec::new());
                    sent = 0;
                }
            }
        }
        if sent > 0 {
            net.send_rpc(&RpcPacket::new(RpcId::BlockSnapshot, |out| {
                out.write_i16(sent)?;
                type_io::write_bytes(out, data.get_ref())
            })?)?;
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
        logic.players.player_group.begin_update();
        while let Some(handle) = logic.players.player_group.next_update() {
            let id = handle.id();
            let player = logic.players.resolve_handle_mut(&handle);
            player.last_preview_plan_group_server =
                player.last_preview_plan_group_server.wrapping_add(1);
            let group = player.last_preview_plan_group_server;
            let team = player.team;
            let plans = player.preview_plans(now_millis()).to_vec();
            let targets = logic
                .state
                .teams
                .get_mut(team)
                .players
                .iter()
                .copied()
                .filter(|&other| other != id && !logic.players.player(other).local)
                .filter_map(|other| {
                    net.connections
                        .values()
                        .find(|session| session.player == Some(other))
                        .map(|session| session.id)
                })
                .filter(|&connection| net.provider.connection_info(connection).is_some())
                .collect::<Vec<_>>();
            let mut send = |plans: &[crate::entities::units::BuildPlan]| -> io::Result<()> {
                let packet = RpcPacket::new(RpcId::ClientPlanSnapshotReceived, |output| {
                    output.write_i32(id)?;
                    output.write_i32(group)?;
                    type_io::write_client_plans(output, plans, &logic.world, &|reference| {
                        logic.world.resolve_building_ref(&logic.units, reference, None).tile
                    })
                })?;
                net.provider.send_selected(&targets, &packet.frame(), false)
            };
            if plans.is_empty() {
                send(&[])?;
            } else {
                for chunk in plans.chunks(75) {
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
        Self::update_snapshots_with_log(logic, services, frames_per_second, local_plans, None)
    }
    pub fn update_snapshots_with_log(
        logic: &mut Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        frames_per_second: i32,
        local_plans: Option<(EntityId, &[crate::entities::units::BuildPlan])>,
        mut server_log: Option<&mut Vec<String>>,
    ) -> io::Result<()> {
        if !services.net.server() || !logic.state.is_game() {
            return Ok(());
        }
        if logic.state.rules.borrow().pvp && logic.state.rules.borrow().pvp_auto_pause {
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
        let interval = services.settings.get_int_or("snapshotInterval", 200) as i64;
        // EntityGroup.each visits the player swapped into a removed slot next.
        logic.players.player_group.begin_update();
        while let Some(player) = logic.players.player_group.next_update() {
            if logic.players.resolve_handle(&player).local {
                continue;
            }
            let connection = services
                .net
                .connections
                .values()
                .find(|session| session.player == Some(player.id()))
                .map(|session| session.id);
            match connection {
                Some(id) if services.net.provider.connection_info(id).is_none() => {
                    Self::disconnected_with_log(
                        logic,
                        services,
                        id,
                        server_log.as_deref_mut().map(|log| ("disappeared", log)),
                    )?
                }
                None => {
                    logic
                        .players
                        .remove_handle(
                            &player,
                            &mut logic.world,
                            &mut logic.units,
                            &logic.state.rules.borrow(),
                        )
                        .map_err(|error| io::Error::other(error.to_string()))?;
                }
                _ => {}
            }
        }
        if now_millis() - services.net_server.snapshot_sync_time >= interval {
            services.net_server.snapshot_sync_time = now_millis();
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
            // Arc Timekeeper.poll checks strict elapsed time at each call site.
            if services.settings.get_bool_or("blocksync", false)
                && now_millis() - services.net_server.last_block_sync > 6000
            {
                services.net_server.last_block_sync = now_millis();
                services.net_server.write_block_snapshots(
                    services.net,
                    logic,
                    services.registry,
                )?;
            }
            if !services.net_server.build_health_changed.is_empty()
                && now_millis() - services.net_server.last_health_sync > 500
            {
                services.net_server.last_health_sync = now_millis();
                services.net_server.sync_build_health(services.net, logic)?;
            }
            if now_millis() - services.net_server.last_plan_sync > 500 {
                services.net_server.last_plan_sync = now_millis();
                services
                    .net_server
                    .write_plan_previews(services.net, logic, local_plans)?;
            }
        }
        Ok(())
    }
    pub fn is_waiting_for_players(logic: &mut Logic) -> bool {
        if logic.state.is_menu() || !logic.state.rules.borrow().pvp || logic.state.game_over {
            return false;
        }
        let teams = logic.state.teams.get_active(&logic.state.rules.borrow()).to_vec();
        teams
            .into_iter()
            .filter(|&team| logic.players.iter_group().any(|player| player.team == team))
            .count()
            < 2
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
        let player = player.reference.clone();
        let other = other.reference.clone();
        let mut event = crate::game::event_type::AdminRequestEvent::new(
            player, Some(other.clone()), action,
        );
        fire_network_event(logic, services, &mut event)?;
        match action {
            AdminAction::Wave => logic.skip_wave(services)?,
            AdminAction::Kick | AdminAction::Ban => {
                let id = services.net
                    .connections
                    .values()
                    .find(|connection| connection.player == Some(other_id))
                    .map(|connection| connection.id)
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::NotConnected,
                            "Admin target has no network connection",
                        )
                    })?;
                if action == AdminAction::Ban {
                    let connection = services.net.connections.reference(id);
                    let uuid = connection.borrow().uuid.clone();
                    if services.net_server.admins.ban_player_id(&uuid) {
                        let banned = logic.players.iter_group().find(|player| {
                            services.net.connections.values().any(|session| {
                                session.player == Some(player.id) && session.uuid == uuid
                            })
                        }).map(|player| player.reference.clone());
                        fire_network_event(
                            logic, services,
                            &mut crate::game::event_type::PlayerBanEvent::new(banned, uuid),
                        )?;
                    }
                    let ip = connection.borrow().address.clone();
                    if services.net_server.admins.ban_player_ip(&ip) {
                        fire_network_event(
                            logic, services,
                            &mut crate::game::event_type::PlayerIpBanEvent::new(ip),
                        )?;
                    }
                }
                services.net_server.kick(
                    services.net,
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
                    logic.players.resolve_handle_mut(&other).set_team(
                        *team,
                        &mut logic.world,
                        &mut logic.units,
                    );
                }
            }
            AdminAction::Trace => {
                let target = services.net
                    .connections
                    .values()
                    .find(|connection| connection.player == Some(other_id))
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::NotConnected,
                            "Trace target has no network connection",
                        )
                    })?;
                let stats = services.net_server.admins.get_info(&target.uuid);
                let info = TraceInfo {
                    ip: target.address.clone(),
                    uuid: target.uuid.clone(),
                    locale: logic.players.resolve_handle(&other).locale.clone(),
                    modded: target.modclient,
                    mobile: target.mobile,
                    times_joined: stats.times_joined,
                    times_kicked: stats.times_kicked,
                    ips: stats.ips.clone(),
                    names: stats.names.clone(),
                };
                drop(target);
                let actor_connection = services.net
                    .connections
                    .values()
                    .find(|connection| connection.player == Some(actor))
                    .map(|connection| connection.id);
                if let Some(id) = actor_connection {
                    services.net.send_rpc_to(
                        id,
                        &RpcPacket::new(RpcId::TraceInfo, |out| {
                            out.write_i32(other.id())?;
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
                        player: other.id(),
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
        use crate::net::administration::{ActionDecision, ActionType, PlayerAction};
        if net.server() {
            let connection = actor.and_then(|actor| {
                net.connections
                    .values()
                    .find(|session| session.player == Some(actor))
                    .map(|session| session.id)
            });
            let local = actor.is_none_or(|actor| logic.players.player(actor).local);
            let uuid = connection
                .map(|id| net.connections.get(&id).unwrap().uuid.clone())
                .unwrap_or_default();
            let action = PlayerAction {
                player: actor,
                action_type: ActionType::PingLocation,
                tile: None,
                block: None,
                rotation: 0,
                config: None,
                item: None,
                item_amount: 0,
                unit: None,
                payload: None,
                plans: None,
                unit_ids: None,
                unit_command: None,
                building_positions: None,
                ping_text: text,
                ping_x: x,
                ping_y: y,
            };
            if let ActionDecision::Denied { message, kick } = self.admins.allow_action(
                &uuid,
                local,
                &action,
                now_millis(),
                logic.state.tick as f32,
                settings,
            ) {
                if let Some(id) = connection {
                    if let Some(message) = message {
                        net.send_rpc_to(
                            id,
                            &RpcPacket::new(RpcId::SendMessage, |out| {
                                type_io::write_string(out, Some(&message))
                            })?,
                        )?;
                    }
                    if let Some((reason, duration)) = kick {
                        let session = net.connections.get(&id).unwrap();
                        self.admins.handle_kicked(
                            &session.uuid,
                            &session.address,
                            duration,
                            now_millis(),
                        );
                        drop(session);
                        net.kick_message(id, &reason)?;
                    }
                }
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
            &mut Self,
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
            &mut Self,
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
            let mut session = net.connections.get_mut(&id).unwrap();
            if net.provider.is_server()
                && (now - session.connect_time < 500
                    || !session.has_connected
                    || !logic.players.player(player_id).added)
            {
                return Ok(None);
            }
            if !session
                .chat_rate
                .allow(now, 2000, settings.get_int_or("chatSpamLimit", 20))
            {
                let ip = session.address.clone();
                let udp = net
                    .provider
                    .connections()
                    .find(|peer| peer.id == id)
                    .and_then(|peer| peer.address_udp);
                drop(session);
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
        let message = message.replace('\n', "");
        chat_received(self, net, logic, player_id, &message, settings, context)?;
        if command(self, net, logic, player_id, &message, settings, context)? {
            return Ok(None);
        }
        let player = logic.players.player(player_id);
        let uuid = connection
            .map(|id| net.connections.get(&id).unwrap().uuid.clone())
            .unwrap_or_else(|| "AAAAAAAA".to_owned());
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
                    net.send_rpc_to(
                        id,
                        &RpcPacket::new(RpcId::SendMessage, |out| {
                            type_io::write_string(out, Some(&message))
                        })?,
                    )?;
                    if let Some((reason, duration)) = kick {
                        let session = net.connections.get(&id).unwrap();
                        self.admins
                            .handle_kicked(&session.uuid, &session.address, duration, now);
                        drop(session);
                        net.kick_message(id, &reason)?;
                    }
                }
                return Ok(None);
            }
        };
        let formatted = format!(
            "[coral][[{}[coral]]:[white] {}",
            player.colored_name(),
            message
        );
        let chat = ChatMessage {
            formatted,
            message,
            sender: player_id,
        };
        if !self.headless {
            local_message(self, net, logic, &chat, settings, context)?;
        }
        if net.transmits(RpcId::SendMessage2) {
            net.send_rpc(&RpcPacket::new(RpcId::SendMessage2, |out| {
                type_io::write_string(out, Some(&chat.formatted))?;
                type_io::write_string(out, Some(&chat.message))?;
                out.write_i32(player_id)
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
        let Some(handler) = handler else { return Ok(()); };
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
    let player = net.connections.get(&connection).unwrap().player.ok_or_else(|| {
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

pub fn fix_name(name: &str) -> String {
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
    let mut frame = crate::core::runtime_context::UnitFrameContext {
        event_owners: crate::core::simulation_events::EventOwners::default(),
        weather: &mut logic.weather,
        detached_turrets: Vec::new(),
        state: &mut logic.state,
        paths: &mut logic.pathfinder,
        fog: &mut logic.fog,
        players: &mut logic.players,
        effects: &mut logic.effects,
        spawner: &mut logic.spawner,
        unit_physics: &mut logic.physics,
        services,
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
