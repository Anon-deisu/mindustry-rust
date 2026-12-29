// Source: core/src/mindustry/core/NetClient.java
use crate::{
    EntityId,
    arc::{
        math::Rand,
        settings::{SettingValue, Settings},
        util::{Timekeeper, log, strings::format_byte_count},
    },
    content::ContentRegistry,
    core::{Logic, Version},
    game::State,
    io::{data::Reads, type_io},
    modding::data_asset_cache::DataAssetCache,
    net::{
        Net, NetEvent,
        net::now_millis,
        network_io,
        packets::ConnectPacket,
        rpc::RpcPacket,
        rpc_schema::RpcId,
        streamable::{IncrementalStream, Streamable},
    },
};
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::read::ZlibDecoder;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    io::{self, Read},
    rc::Rc,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

pub const ENTITY_SNAPSHOT_TIMEOUT: i64 = 20_000;
pub const DATA_TIMEOUT: f32 = 60.0 * 30.0;

pub type ClientPacketHandler =
    Rc<dyn Fn(&mut NetClient, &mut Logic, &mut Net, Option<&str>) -> io::Result<()>>;
pub type ClientPacketHandlers = Rc<RefCell<Vec<ClientPacketHandler>>>;
/// All binary listeners receive the same byte array, which they may retain or mutate.
pub type ClientBinaryPacketContents = Rc<RefCell<Vec<u8>>>;
pub type ClientBinaryPacketHandler =
    Rc<dyn Fn(&mut NetClient, &mut Logic, &mut Net, &ClientBinaryPacketContents) -> io::Result<()>>;
pub type ClientBinaryPacketHandlers = Rc<RefCell<Vec<ClientBinaryPacketHandler>>>;

pub struct NetClient {
    ping: i64,
    connecting: bool,
    quiet: bool,
    quiet_reset: bool,
    timeout_time: f32,
    last_snapshot_timestamp: i64,
    pub last_sent: i32,
    removed: HashSet<EntityId>,
    asset_results: Option<Receiver<io::Result<Option<Vec<u8>>>>>,
    player_sync_time: Timekeeper,
    ping_time: Timekeeper,
    plan_sync_time: Timekeeper,
    custom_packet_handlers: HashMap<String, ClientPacketHandlers>,
    custom_binary_packet_handlers: HashMap<String, ClientBinaryPacketHandlers>,
}
impl Default for NetClient {
    fn default() -> Self {
        Self::new()
    }
}
impl NetClient {
    pub fn new() -> Self {
        Self {
            ping: 0,
            connecting: false,
            quiet: false,
            quiet_reset: false,
            timeout_time: 0.0,
            last_snapshot_timestamp: 0,
            last_sent: 0,
            removed: HashSet::new(),
            asset_results: None,
            player_sync_time: Timekeeper::of_millis(66),
            ping_time: Timekeeper::of_seconds(1.0),
            plan_sync_time: Timekeeper::of_seconds(0.5),
            custom_packet_handlers: HashMap::new(),
            custom_binary_packet_handlers: HashMap::new(),
        }
    }
    pub fn add_packet_handler(&mut self, packet_type: &str, handler: ClientPacketHandler) {
        self.get_packet_handlers(packet_type)
            .borrow_mut()
            .push(handler);
    }
    pub fn get_packet_handlers(&mut self, packet_type: &str) -> ClientPacketHandlers {
        self.custom_packet_handlers
            .entry(packet_type.to_owned())
            .or_default()
            .clone()
    }
    pub fn add_binary_packet_handler(
        &mut self,
        packet_type: &str,
        handler: ClientBinaryPacketHandler,
    ) {
        self.get_binary_packet_handlers(packet_type)
            .borrow_mut()
            .push(handler);
    }
    pub fn get_binary_packet_handlers(&mut self, packet_type: &str) -> ClientBinaryPacketHandlers {
        self.custom_binary_packet_handlers
            .entry(packet_type.to_owned())
            .or_default()
            .clone()
    }
    /// The reliable and unreliable RPCs share NetClient's one handler sequence.
    pub fn client_packet(
        &mut self,
        logic: &mut Logic,
        net: &mut Net,
        packet_type: &str,
        contents: Option<&str>,
    ) -> io::Result<()> {
        let Some(handlers) = self.custom_packet_handlers.get(packet_type).cloned() else {
            return Ok(());
        };
        let mut index = 0;
        loop {
            // SeqIterator reads the current size and items for each next(), not
            // a snapshot. Release the borrow before synchronous listener calls.
            let Some(handler) = handlers.borrow().get(index).cloned() else {
                break;
            };
            index += 1;
            handler(self, logic, net, contents)?;
        }
        Ok(())
    }
    pub fn client_binary_packet(
        &mut self,
        logic: &mut Logic,
        net: &mut Net,
        packet_type: &str,
        contents: Vec<u8>,
    ) -> io::Result<()> {
        self.client_binary_packet_ref(logic, net, packet_type, &Rc::new(RefCell::new(contents)))
    }
    pub fn client_binary_packet_ref(
        &mut self,
        logic: &mut Logic,
        net: &mut Net,
        packet_type: &str,
        contents: &ClientBinaryPacketContents,
    ) -> io::Result<()> {
        let Some(handlers) = self.custom_binary_packet_handlers.get(packet_type).cloned() else {
            return Ok(());
        };
        let mut index = 0;
        loop {
            let Some(handler) = handlers.borrow().get(index).cloned() else {
                break;
            };
            index += 1;
            handler(self, logic, net, contents)?;
        }
        Ok(())
    }
    pub fn is_connecting(&self) -> bool {
        self.connecting
    }
    pub fn get_ping(&self) -> i32 {
        self.ping as i32
    }
    pub fn quiet(&self) -> bool {
        self.quiet
    }
    pub fn quiet_reset(&self) -> bool {
        self.quiet_reset
    }
    pub fn begin_connecting(&mut self) {
        self.connecting = true;
    }
    /// WorldDataBegin clears used IDs after Groups.clear and before ResetEvent.
    pub fn clear_removed_entities(&mut self) {
        self.removed.clear();
    }
    pub fn world_data_begin(&mut self, net: &mut Net) {
        self.connecting = true;
        self.asset_results = None;
        net.set_client_loaded(false);
    }
    pub fn set_quiet(&mut self) {
        self.quiet = true;
    }
    pub fn reset_timeout(&mut self) {
        self.timeout_time = 0.0;
    }
    pub fn add_removed_entity(&mut self, id: EntityId) {
        self.removed.insert(id);
    }
    pub fn clear_removed_entity(&mut self, id: EntityId) {
        self.removed.remove(&id);
    }
    pub fn is_entity_used(&self, id: EntityId) -> bool {
        self.removed.contains(&id)
    }
    pub fn received_snapshot(&mut self) {
        self.last_snapshot_timestamp = now_millis();
    }
    /// The Disconnect listener ends the pending load without changing whether
    /// the caller asked for a quiet disconnect. update() closes Net in the menu.
    pub fn finish_disconnected(&mut self) {
        self.connecting = false;
        self.asset_results = None;
    }
    pub fn disconnect_quietly(&mut self, net: &mut Net) -> io::Result<()> {
        self.quiet = true;
        self.finish_disconnected();
        net.disconnect()
    }
    pub fn disconnect_no_reset(&mut self, net: &mut Net) -> io::Result<()> {
        self.quiet = true;
        self.quiet_reset = true;
        self.asset_results = None;
        net.disconnect()
    }
    pub fn reset(&mut self, net: &mut Net) {
        net.set_client_loaded(false);
        self.clear_removed_entities();
        self.timeout_time = 0.0;
        self.connecting = true;
        self.quiet_reset = false;
        self.quiet = false;
        self.last_sent = 0;
        self.last_snapshot_timestamp = 0;
        self.asset_results = None;
    }
    pub fn connected(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        local_player: EntityId,
        address: &str,
        settings: &mut Settings,
        version: &Version,
        uuid: &str,
        mods: &[String],
        mobile: bool,
        system_locale: &str,
        clear_groups: impl FnOnce(&mut NetClient, &mut Net, &mut Logic, &mut Settings) -> io::Result<()>,
    ) -> io::Result<()> {
        log::info!("Connecting to server: {address}");
        logic.players.player_mut(local_player).admin = false;
        self.reset(net);
        clear_groups(self, net, logic, settings)?;
        if !net.client() {
            log::info!("Connection canceled.");
            return self.disconnect_quietly(net);
        }
        let configured_locale = settings.get_string_or("locale", "default");
        let locale = if configured_locale == "default" {
            system_locale
        } else {
            configured_locale
        }
        .to_owned();
        let usid = get_usid(settings, address);
        let player = logic.players.player(local_player);
        let packet = ConnectPacket {
            version: version.build,
            version_type: Some(version.kind.clone()),
            mods: mods.iter().cloned().map(Some).collect(),
            name: player.name.clone(),
            locale: Some(locale),
            uuid: uuid.into(),
            usid: Some(usid),
            mobile,
            color: player.color.rgba() as i32,
        };
        net.send_connect(&packet, version.build)
    }
    /// The application posts the returned connectConfirm after setClientLoaded
    /// has synchronously delivered every queued RPC.
    pub fn receive_world<C>(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        stream: Streamable,
        context: &mut C,
        load_world: impl FnOnce(
            &mut NetClient,
            &mut Logic,
            &mut Net,
            &mut dyn Read,
            &mut C,
        ) -> io::Result<()>,
        set_playing: impl FnOnce(&mut NetClient, &mut Logic, &mut Net, &mut C) -> io::Result<()>,
        mut deliver_queued: impl FnMut(
            &mut NetClient,
            &mut Logic,
            &mut Net,
            RpcPacket,
            &mut C,
        ) -> io::Result<()>,
    ) -> io::Result<RpcPacket> {
        log::info!(
            "Received world data: {}",
            format_byte_count(stream.stream.get_ref().len() as i64 - stream.stream.position() as i64)
        );
        let mut input = ZlibDecoder::new(stream.stream);
        load_world(self, logic, net, &mut input, context)?;
        for entity in logic.world.all_entities.copy() {
            self.add_removed_entity(entity.id());
        }
        for reference in logic.units.unit_group.copy() {
            self.add_removed_entity(reference.id());
        }
        set_playing(self, logic, net, context)?;
        self.connecting = false;
        for event in net.set_client_loaded(true) {
            match event {
                NetEvent::Rpc { packet, .. } => deliver_queued(self, logic, net, packet, context)?,
                _ => unreachable!("Client loading queue only holds generated RPCs"),
            }
        }
        self.last_snapshot_timestamp = now_millis();
        RpcPacket::new(RpcId::ConnectConfirm, |_| Ok(()))
    }
    pub fn receive_asset_requirements(
        &mut self,
        net: &mut Net,
        cache: &DataAssetCache,
        stream: Streamable,
    ) -> io::Result<()> {
        let hashes =
            network_io::read_required_assets(&mut Reads::new(ZlibDecoder::new(stream.stream)))?;
        let missing = hashes
            .iter()
            .enumerate()
            .filter(|(_, hash)| cache.get_bytes(hash).is_none())
            .map(|(index, _)| index as i16)
            .collect::<Vec<_>>();
        log::info!("Requesting {} asset(s) from the server.", missing.len());
        net.send_rpc(&RpcPacket::new(RpcId::RequestAssets, |out| {
            type_io::write_shorts(out, &missing)
        })?)
    }
    /// The worker only decodes the blocking stream. Main-thread poll_assets writes
    /// into the one canonical asset cache, then returns requestWorld for Core.app.post.
    pub fn begin_asset_stream(&mut self, stream: IncrementalStream) -> io::Result<()> {
        let (sender, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("Receive Mindustry assets".into())
            .spawn(move || {
                let result = network_io::load_assets(&mut Reads::new(stream), |bytes| {
                    sender.send(Ok(Some(bytes))).map_err(|error| {
                        io::Error::new(io::ErrorKind::BrokenPipe, error.to_string())
                    })
                });
                let result = match result {
                    Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
                    result => result,
                };
                let _ = sender.send(result.map(|_| None));
            })?;
        self.asset_results = Some(receiver);
        Ok(())
    }
    pub fn poll_assets(&mut self, cache: &mut DataAssetCache) -> io::Result<Option<RpcPacket>> {
        let Some(receiver) = &self.asset_results else {
            return Ok(None);
        };
        loop {
            match receiver.try_recv() {
                Ok(Ok(Some(bytes))) => {
                    cache.add(&bytes)?;
                }
                Ok(Ok(None)) => {
                    self.asset_results = None;
                    return RpcPacket::new(RpcId::RequestWorld, |_| Ok(())).map(Some);
                }
                Ok(Err(error)) => {
                    self.asset_results = None;
                    return Err(error);
                }
                Err(TryRecvError::Empty) => return Ok(None),
                Err(TryRecvError::Disconnected) => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "Asset decoder ended without completing its stream",
                    ));
                }
            }
        }
    }
    pub fn apply_rules(
        &mut self,
        logic: &mut Logic,
        packet: &RpcPacket,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        logic.state.rules = packet.read(|input| type_io::read_rules(input, registry))?;
        logic.state.rules.objectives.bind_texture_buildings(&logic.world);
        Ok(())
    }
    // NetClient.setRule reads a single field into the live Rules object. A
    // malformed JSON field is logged by the remote method, not a transport error.
    pub fn apply_rule(
        &mut self,
        logic: &mut Logic,
        packet: &RpcPacket,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        let (rule, json) = packet
            .read(|input| Ok((type_io::read_string(input)?, type_io::read_string(input)?)))?;
        let read = || {
            let name = rule.ok_or("Null rule name")?;
            let value = crate::io::json_reader::parse(&json.ok_or("Null rule value")?)
                .map_err(|e| e.to_string())?;
            logic
                .state
                .rules
                .read_named_json_field(&name, &value, registry)?;
            if name == "objectives" {
                logic.state.rules.objectives.bind_texture_buildings(&logic.world);
            }
            Ok::<_, String>(())
        };
        if let Err(error) = read() {
            crate::arc::util::log::error!("Failed to read rule: {error}");
        }
        Ok(())
    }
    pub fn apply_objectives(
        &mut self,
        logic: &mut Logic,
        packet: &RpcPacket,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        logic.state.rules.objectives =
            packet.read(|input| type_io::read_objectives(input, registry))?;
        logic.state.rules.objectives.bind_texture_buildings(&logic.world);
        Ok(())
    }

    // Source: core/src/mindustry/logic/LExecutor.java:checkMapArea
    pub fn set_map_area(
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        packet: &RpcPacket,
    ) -> io::Result<()> {
        let area = packet.read(|input| {
            Ok([
                input.read_i32()?,
                input.read_i32()?,
                input.read_i32()?,
                input.read_i32()?,
            ])
        })?;
        crate::world::blocks::logic::runtime::apply_map_area(world, units, frame, area);
        Ok(())
    }
    pub fn ping_response(&mut self, time: i64) {
        self.ping = now_millis().wrapping_sub(time);
    }
    // Source: core/src/mindustry/core/Logic.java:gameOver
    pub fn game_over(
        &mut self,
        logic: &mut Logic,
        local_player: EntityId,
        winner: crate::TeamId,
        schedule_restart: impl FnOnce(f32, crate::TeamId),
    ) {
        logic.state.stats.waves_lasted = logic.state.wave;
        logic.state.won = logic.players.player(local_player).team == winner;
        schedule_restart(60.0 * 3.0, winner);
        self.set_quiet();
    }
    // Source: core/src/mindustry/core/Logic.java:updateGameOver
    pub fn update_game_over(
        &mut self,
        logic: &mut Logic,
        local_player: Option<EntityId>,
        headless: bool,
        winner: crate::TeamId,
    ) {
        logic.state.game_over = true;
        if !headless {
            logic.state.won = logic
                .players
                .player(local_player.expect("Graphical runtime owns the local Player"))
                .team
                == winner;
        }
    }
    pub fn player_disconnect(&mut self, logic: &mut Logic, id: EntityId) -> io::Result<()> {
        self.add_removed_entity(id);
        if let Some(player) = logic.players.player_group.get_by_id(id) {
            logic
                .players
                .remove_handle(&player, &mut logic.world, &mut logic.units, &logic.state.rules)
                .map_err(|error| io::Error::other(error.to_string()))?;
        }
        Ok(())
    }
    pub fn build_health_update(&mut self, logic: &mut Logic, buildings: &[i32]) -> io::Result<()> {
        let mut pairs = buildings.chunks_exact(2);
        for pair in &mut pairs {
            let Some(id) = logic.world.build_at(pair[0]).map(|building| building.id) else {
                continue;
            };
            let health = f32::from_bits(pair[1] as u32);
            let building = logic.world.buildings.get_mut(&id).unwrap();
            if building.health != health {
                building.health = health;
                logic.world.block_indexer.notify_health_changed(building);
            }
        }
        if !pairs.remainder().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unpaired buildHealthUpdate health",
            ));
        }
        Ok(())
    }
    pub fn block_snapshot(
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        packet: &RpcPacket,
        time: f32,
    ) -> io::Result<()> {
        let (amount, bytes) =
            packet.read(|input| Ok((input.read_i16()?, type_io::read_bytes(input)?)))?;
        let registry = frame.services.registry;
        let header = crate::io::save_runtime::content_header(registry);
        let mut access = crate::entities::UnitCombatAccess::new(units);
        let mut input = Reads::new(bytes.as_slice());
        for _ in 0..amount {
            let position = input.read_i32()?;
            let block = input.read_i16()?;
            // Java logs and breaks on a missing building, discarding the
            // remainder of this unreliable batch while keeping the connection.
            let Some(building) = world.build_at(position) else {
                let tile = world.tile_at(position).map_or_else(
                    || "null".to_owned(),
                    |tile| format!("[{},{}]", tile.x, tile.y),
                );
                log::warn!("Missing entity at {tile}. Skipping block snapshot.");
                break;
            };
            let actual_block_id = world.resolve_block(&building.block).id;
            if actual_block_id != block {
                let tile = world.tile_at(position).unwrap();
                log::warn!(
                    "Block ID mismatch at [{},{}]: {actual_block_id} != {block}. Skipping block snapshot.",
                    tile.x, tile.y,
                );
                break;
            }
            let id = building.id;
            let mut reader = crate::io::entity_save::EntityReader {
                world,
                units: &mut *access.world,
                frame,
                registry,
                header: &header,
                time,
            };
            crate::io::building_sync::read_building_sync(&mut input, &mut reader, id)?;
            world.update_conveyor_after_read(id, combat, &mut access, frame)?;
        }
        Ok(())
    }
    pub fn client_plan_snapshot_received(
        &mut self,
        logic: &mut Logic,
        packet: &RpcPacket,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        let (id, group, plans) = packet.read(|input| {
            Ok((
                input.read_i32()?,
                input.read_i32()?,
                type_io::read_client_plans(input, &logic.world, registry)?,
            ))
        })?;
        if let Some(crate::entities::sync_group::SyncEntity::Player(reference)) =
            logic.world.sync_entities.get_by_id(id)
        {
            logic
                .players
                .resolve_handle_mut(&reference)
                .handle_preview_plans(group, plans.as_deref(), now_millis());
        }
        Ok(())
    }
    // Source: core/src/mindustry/entities/comp/UnitComp.java:handleSyncHidden
    pub fn hidden_snapshot(
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        ids: &[EntityId],
    ) {
        for &id in ids {
            if let Some(crate::entities::sync_group::SyncEntity::Unit(reference)) =
                world.sync_entities.get_by_id(id)
            {
                units.remove_ref_with_frame(world, combat, frame, &reference, None);
                frame
                    .services
                    .net_client
                    .as_mut()
                    .unwrap()
                    .clear_removed_entity(reference.id());
            }
        }
    }

    pub fn send_ping(&mut self, net: &mut Net) -> io::Result<()> {
        net.send_rpc(&RpcPacket::new(RpcId::Ping, |out| {
            out.write_i64(now_millis())
        })?)
    }
    pub fn sync(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        local_player: EntityId,
        input: &crate::input::input_handler::InputHandler,
        preview_plans: &[crate::entities::units::BuildPlan],
        chatting: bool,
        camera: crate::graphics::Viewport,
    ) -> io::Result<()> {
        if !net.client() || !logic.state.is_game() || self.connecting {
            return Ok(());
        }
        if self.player_sync_time.poll() {
            crate::net::client_snapshot::send_client_snapshot(
                net,
                logic,
                local_player,
                input,
                chatting,
                camera,
                &mut self.last_sent,
            )?;
        }
        if self.ping_time.poll() {
            self.send_ping(net)?;
        }
        if self.plan_sync_time.poll() {
            let player = logic.players.player_mut(local_player);
            player.last_preview_plan_group = player.last_preview_plan_group.wrapping_add(1);
            let group = player.last_preview_plan_group;
            let plans = &preview_plans[..preview_plans.len().min(1000)];
            let mut send = |plans: &[crate::entities::units::BuildPlan]| -> io::Result<()> {
                net.send_rpc(&RpcPacket::new(RpcId::ClientPlanSnapshot, |output| {
                    output.write_i32(group)?;
                    type_io::write_client_plans(output, plans, &logic.world, &|reference| {
                        logic
                            .world
                            .resolve_building_ref(&logic.units, reference, None)
                            .tile
                    })
                })?)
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
    pub fn set_position(&mut self, logic: &mut Logic, local_player: EntityId, x: f32, y: f32) {
        let player = logic.players.player_mut(local_player);
        if player.dead(&logic.world, &logic.units) {
            return;
        }
        if let Some(unit) = player.unit_mut(&mut logic.world, &mut logic.units) {
            unit.x = x;
            unit.y = y;
        }
        player.x = x;
        player.y = y;
    }
    /// Returns the original UI localization key on a timeout. The disconnect itself
    /// is performed here, not deferred to a presentation event.
    pub fn update_timeout(
        &mut self,
        net: &mut Net,
        logic: &Logic,
    ) -> io::Result<Option<&'static str>> {
        if !net.client() {
            return Ok(None);
        }
        if logic.state.is_game() {
            if !self.connecting
                && self.last_snapshot_timestamp > 0
                && now_millis() - self.last_snapshot_timestamp > ENTITY_SNAPSHOT_TIMEOUT
            {
                log::error!("Timed out after not received UDP snapshots.");
                self.quiet = true;
                net.disconnect()?;
                self.last_snapshot_timestamp = 0;
                return Ok(Some("@disconnect.snapshottimeout"));
            }
        } else if !self.connecting {
            net.disconnect()?;
        } else {
            self.timeout_time += logic.time.delta;
            if self.timeout_time > DATA_TIMEOUT {
                log::error!("Failed to load data!");
                self.quiet = true;
                net.disconnect()?;
                self.timeout_time = 0.0;
                return Ok(Some("@disconnect.data"));
            }
        }
        Ok(None)
    }
}
pub fn get_usid(settings: &mut Settings, address: &str) -> String {
    let address = address
        .split_once('/')
        .map_or(address, |(_, address)| address);
    let key = format!("usid-{address}");
    if let Some(value) = settings.get_string(&key) {
        return value.to_owned();
    }
    let mut bytes = [0; 8];
    Rand::default().next_bytes(&mut bytes);
    let value = STANDARD.encode(bytes);
    settings.put(&key, SettingValue::String(value.clone()));
    value
}

// Source: core/src/mindustry/core/Platform.java:getUUID
pub fn get_uuid(settings: &mut Settings) -> String {
    // Platform stores eight bytes. ConnectPacket appends the CRC as a long
    // to form the sixteen-byte identifier seen by the server.
    if let Some(value) = settings
        .get_string("uuid")
        .filter(|value| STANDARD.decode(value).is_ok_and(|bytes| bytes.len() == 8))
    {
        return value.to_owned();
    }
    let mut bytes = [0; 8];
    Rand::default().next_bytes(&mut bytes);
    let value = STANDARD.encode(bytes);
    settings.put("uuid", SettingValue::String(value.clone()));
    value
}

// Source: core/src/mindustry/input/InputHandler.java:pingLocation
pub fn ping_location(
    logic: &mut Logic,
    actor: Option<EntityId>,
    local_player: Option<EntityId>,
    x: f32,
    y: f32,
    text: Option<&str>,
) {
    let (Some(actor), Some(local_player)) = (actor, local_player) else {
        return;
    };
    if logic.players.player(actor).team != logic.players.player(local_player).team {
        return;
    }
    let player = logic.players.player_mut(actor);
    player.ping_x = x;
    player.ping_y = y;
    player.ping_time = 1.0;
    player.ping_text = text.filter(|text| !text.is_empty()).map(|text| {
        let units = text.encode_utf16().collect::<Vec<_>>();
        if units.len() > 40 {
            format!("{}...", String::from_utf16_lossy(&units[..40]))
        } else {
            text.into()
        }
    });
}

// Source: core/src/mindustry/entities/Units.java:unitDeath,unitDestroy
pub fn unit_death(
    world: &mut crate::core::World,
    units: &mut crate::entities::UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    id: EntityId,
) -> io::Result<()> {
    frame
        .services
        .net_client
        .as_mut()
        .expect("Client UnitDeath requires canonical NetClient")
        .add_removed_entity(id);
    units.unit_death(world, combat, frame, id, None)
}
pub fn unit_destroy(
    world: &mut crate::core::World,
    units: &mut crate::entities::UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    id: EntityId,
) -> io::Result<()> {
    frame
        .services
        .net_client
        .as_mut()
        .expect("Client UnitDestroy requires canonical NetClient")
        .add_removed_entity(id);
    units.unit_destroy(world, combat, frame, id, None)
}

// Source: core/src/mindustry/entities/Units.java:unitDespawn,unitSafeDeath,unitCapDeath,unitEnvDeath
pub fn unit_lifecycle_rpc(
    world: &mut crate::core::World,
    units: &mut crate::entities::UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    if !matches!(
        packet.id,
        RpcId::UnitDespawn | RpcId::UnitSafeDeath | RpcId::UnitCapDeath | RpcId::UnitEnvDeath
    ) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected Unit reference lifecycle RPC",
        ));
    }
    let reference = packet.read(|input| {
        crate::io::player_serialization::read_unit_reference(
            input,
            world,
            units,
            &frame.state.rules,
            frame.services.player_units,
        )
    })?;
    if let Some(reference) = reference {
        let was_added = units.resolve_ref(world, &reference, None).added;
        match packet.id {
            RpcId::UnitDespawn => units.unit_despawn_ref(world, combat, frame, &reference, None),
            RpcId::UnitSafeDeath => {
                units.unit_safe_death_ref(world, combat, frame, &reference, None)
            }
            RpcId::UnitCapDeath => units.unit_cap_death_ref(world, frame, &reference, None),
            RpcId::UnitEnvDeath => units.unit_env_death_ref(world, frame, &reference, None),
            _ => unreachable!(),
        }
        if was_added
            && matches!(packet.id, RpcId::UnitDespawn | RpcId::UnitSafeDeath)
            && frame.services.net.client()
        {
            frame
                .services
                .net_client
                .as_mut()
                .expect("Client unit removal requires canonical NetClient")
                .add_removed_entity(reference.id());
        }
    }
    Ok(())
}

pub fn state_snapshot(
    logic: &mut Logic,
    packet: &RpcPacket,
    services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    item_count: usize,
) -> io::Result<()> {
    use crate::world::modules::{BlockModule, ItemModule};
    let (wave_time, wave, enemies, paused, game_over, time_data, tps, rand0, rand1, core_data) =
        packet.read(|input| {
            Ok((
                input.read_f32()?,
                input.read_i32()?,
                input.read_i32()?,
                input.read_bool()?,
                input.read_bool()?,
                input.read_i32()?,
                input.read_i8()?,
                input.read_i64()?,
                input.read_i64()?,
                type_io::read_bytes(input)?,
            ))
        })?;
    if wave > logic.state.wave {
        logic.state.wave = wave;
        logic.fire_wave_event(services)?;
    }
    logic.state.game_over = game_over;
    logic.state.wavetime = wave_time;
    logic.state.wave = wave;
    logic.state.enemies = enemies;
    if !logic.state.is_menu() {
        logic.set_state(
            if paused {
                State::Paused
            } else {
                State::Playing
            },
            services,
        )?;
    }
    logic.state.server_tps = tps as u8 as i32;
    {
        let mut random = logic.world.processors.globals.random.borrow_mut();
        random.seed0 = rand0;
        random.seed1 = rand1;
    }
    services.universe.update_net_seconds(time_data);
    let mut input = Reads::new(core_data.as_slice());
    let teams = input.read_u8()?;
    for _ in 0..teams {
        let team = input.read_u8()?;
        if let Some(core) = logic.state.teams.get_mut(team).cores.first() {
            logic
                .world
                .resolve_building_ref_mut(&mut logic.units, core, None)
                .items
                .as_mut()
                .unwrap()
                .read(&mut input, false)?;
        } else {
            ItemModule::new(item_count).read(&mut input, false)?;
        }
    }
    Ok(())
}
