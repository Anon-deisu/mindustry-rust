// Source: desktop/src/mindustry/desktop/steam/SNet.java
// Source: desktop/src/mindustry/desktop/DesktopLauncher.java (+connect_lobby)
use super::{
    network_api::*,
    s_net_io::{Incoming, Peer, Peers, ReadThread},
};
use crate::{Application, native_log, steam_stats::Steam};
use mindustry::{
    arc::{events::EventListener, settings::Settings, util::strings::parse_int},
    core::simulation_events::{SimulationEventBus, SimulationEvents},
    game::{
        GameState, Gamemode,
        event_type::{PlayerIpBanEvent, PlayerUnbanEvent, Trigger, WaveEvent},
    },
    net::{
        Host,
        arc_net_provider::{
            ConnectionId, ConnectionInfo, DisconnectReason, Frame, PeerAddress, PlatformTransport,
            TransportEvent,
        },
        host::DEFAULT_PORT,
    },
    ui::UiAction,
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    io,
    rc::Rc,
};

#[derive(Clone, Copy)]
enum JoinSource {
    Dialog,
    Invite,
}

impl JoinSource {
    fn rejected(self, app: &mut Application) -> io::Result<()> {
        // An overlay invitation does not start a Net connection. A rejected
        // invitation must leave the currently hosted or joined game running.
        if matches!(self, Self::Dialog) {
            app.ui.join.connection_cancelled();
            app.net_client.disconnect_quietly(&mut app.net)?;
        }
        Ok(())
    }
}

enum Callback {
    Direct(u64),
    Invite(u64),
    Joined { lobby: u64, response: u32, source: JoinSource },
    JoinFailed(JoinSource),
    Created { result: i32, lobby: u64 },
    Matches { count: Option<u32>, generation: u64 },
    Chat { user: u64, changes: u32 },
    Status { handle: u32, remote: u64, state: i32, previous: i32 },
    Kick { id: ConnectionId, handle: u32 },
    WriteError { id: ConnectionId, error: io::Error },
    BanChanged,
    Unban(String),
}

/// One provider shared by Application, Net and the simulation listeners.
/// SDK callbacks only copy their data; all state transitions run on the app thread.
pub(crate) struct SNet {
    api: NetworkApi,
    me: i32,
    lobby: Cell<Option<u64>>,
    server: Cell<Option<u64>>,
    listen: Cell<Option<u32>>,
    connecting: Cell<Option<u32>>,
    join_call: Cell<Option<(u64, JoinSource)>>,
    create_call: Cell<Option<u64>>,
    discovery: Cell<Option<(u64, u64)>>,
    callbacks: RefCell<VecDeque<Callback>>,
    events: RefCell<Vec<TransportEvent>>,
    peers: Peers,
    reader: RefCell<Option<ReadThread>>,
}
impl SNet {
    pub(crate) fn new(
        steam: &Steam,
        events: &SimulationEventBus,
    ) -> Result<Option<Rc<Self>>, libloading::Error> {
        if !steam.active() {
            return Ok(None);
        }
        let net = Rc::new(Self {
            api: NetworkApi::load(steam)?,
            me: steam.user_id().unwrap() as i32,
            lobby: Cell::new(None),
            server: Cell::new(None),
            listen: Cell::new(None),
            connecting: Cell::new(None),
            join_call: Cell::new(None),
            create_call: Cell::new(None),
            discovery: Cell::new(None),
            callbacks: RefCell::new(VecDeque::new()),
            events: RefCell::new(Vec::new()),
            peers: Peers::default(),
            reader: RefCell::new(None),
        });
        let listener = Rc::clone(&net);
        steam.add_callback(move |steam, id, bytes| listener.callback(steam, id, bytes));
        let listener = Rc::clone(&net);
        events.on(&EventListener::<SimulationEvents, WaveEvent>::new(move |_, ctx, _| {
            if ctx.net.server() {
                listener.update_wave(ctx.state);
            }
            Ok(())
        }));
        let listener = Rc::clone(&net);
        events.run(Trigger::NewGame, move |_, ctx| {
            if ctx.net.server() {
                listener.update_wave(ctx.state);
            }
            Ok(())
        });
        let listener = Rc::clone(&net);
        events.on(&EventListener::<SimulationEvents, PlayerIpBanEvent>::new(move |_, _, event| {
            if event.ip.starts_with("steam:") {
                listener.push(Callback::BanChanged);
            }
            Ok(())
        }));
        let listener = Rc::clone(&net);
        events.on(&EventListener::<SimulationEvents, PlayerUnbanEvent>::new(move |_, _, event| {
            listener.push(Callback::Unban(event.uuid.clone()));
            Ok(())
        }));
        Ok(Some(net))
    }

    fn push(&self, callback: Callback) {
        self.callbacks.borrow_mut().push_back(callback);
    }

    fn callback(&self, steam: &Steam, id: i32, bytes: &[u8]) {
        // Callback types are fixed by the Steam manual-dispatch ID. Read while
        // the SDK owns the message and before FreeLastCallback releases it.
        unsafe {
            match id {
                GAME_LOBBY_JOIN_REQUESTED => {
                    let [lobby, friend] = bytes.as_ptr().cast::<[u64; 2]>().read_unaligned();
                    native_log::info!("onGameLobbyJoinRequested {lobby} {friend}");
                    self.push(Callback::Invite(lobby));
                }
                LOBBY_INVITE => {
                    let [user, lobby, game] = bytes.as_ptr().cast::<[u64; 3]>().read_unaligned();
                    native_log::info!("onLobbyInvite {lobby} {user} {game}");
                }
                LOBBY_CHAT_UPDATE => {
                    let chat = bytes.as_ptr().cast::<LobbyChatUpdate>().read_unaligned();
                    let (lobby, changer, member, changes) = (chat.lobby, chat.changer, chat.member, chat.changes);
                    native_log::info!("Lobby {lobby}: {changer} changed {member}: {changes}");
                    self.push(Callback::Chat { user: chat.member, changes: chat.changes });
                }
                CONNECTION_STATUS_CHANGED => {
                    let (handle, remote, state, previous) = self.api.status(bytes);
                    self.push(Callback::Status { handle, remote, state, previous });
                }
                CALL_COMPLETED => {
                    let call = bytes.as_ptr().cast::<ApiCallCompleted>().read_unaligned();
                    match call.callback {
                        LOBBY_CREATED if self.create_call.get() == Some(call.call) => {
                            self.create_call.set(None);
                            if let Some(result) = steam.call_result::<LobbyCreated>(call.call, call.callback) {
                                self.push(Callback::Created { result: result.result, lobby: result.lobby });
                            }
                        }
                        LOBBY_ENTER if self.join_call.get().is_some_and(|(pending, _)| pending == call.call) => {
                            let (_, source) = self.join_call.take().unwrap();
                            if let Some(result) = steam.call_result::<LobbyEnter>(call.call, call.callback) {
                                self.push(Callback::Joined { lobby: result.lobby, response: result.response, source });
                            } else {
                                self.push(Callback::JoinFailed(source));
                            }
                        }
                        LOBBY_MATCH_LIST if self.discovery.get().is_some_and(|(pending, _)| pending == call.call) => {
                            let (_, generation) = self.discovery.take().unwrap();
                            let count = steam.call_result::<u32>(call.call, call.callback);
                            self.push(Callback::Matches { generation, count });
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    fn start_reading(&self) -> io::Result<()> {
        self.reader.take();
        self.reader.replace(Some(ReadThread::start(self.api.io.clone(), self.peers.clone())?));
        Ok(())
    }

    pub(crate) fn host(&self, settings: &Settings) -> io::Result<()> {
        let listen = self.api.listen();
        if listen == 0 {
            return Err(io::Error::other("Steam could not create a P2P listen socket"));
        }
        self.listen.set(Some(listen));
        self.create_call.set(Some(self.api.create(
            settings.get_bool("steampublichost2"),
            settings.get_int("playerlimit"),
        )));
        self.start_reading()
    }

    pub(crate) fn discover(&self, generation: u64) {
        self.discovery.set(Some((self.api.request_lobbies(), generation)));
    }

    pub(crate) fn invite_friends(&self) {
        if let Some(lobby) = self.lobby.get() {
            self.api.invite(lobby);
        }
    }

    pub(crate) fn update_lobby(&self, settings: &Settings) {
        if let Some(lobby) = self.lobby.get() {
            self.api.update_lobby(
                lobby,
                settings.get_bool("steampublichost2"),
                settings.get_int("playerlimit"),
            );
        }
    }

    fn update_wave(&self, state: &GameState) {
        if let Some(lobby) = self.lobby.get() {
            self.api.set_data(lobby, c"mapname", state.map.name());
            self.api.set_data(lobby, c"wave", &state.wave.to_string());
            self.api.set_data(lobby, c"gamemode", state.rules.mode().name());
        }
    }

    fn update_bans(&self, ips: &[String]) {
        if let Some(lobby) = self.lobby.get() {
            let mut list = String::new();
            for ip in ips {
                if let Some(account) = ip.strip_prefix("steam:") {
                    list.push_str(account);
                    list.push(',');
                }
            }
            self.api.set_data(lobby, c"banned", &list);
        }
    }

    fn hosts(&self, matches: u32, build: i32) -> Vec<Host> {
        let mut hosts = Vec::new();
        let me = self.me.to_string();
        for index in 0..matches {
            let lobby = self.api.lobby(index as i32);
            if self.api.data(lobby, c"hidden") == "true" {
                continue;
            }
            let mode = self.api.data(lobby, c"gamemode");
            let version = parse_int(&self.api.data(lobby, c"version"), -1);
            if mode.is_empty() || (build != -1 && version != build) {
                continue;
            }
            let Some(mode) = Gamemode::ALL.into_iter().find(|candidate| candidate.name() == mode)
            else {
                native_log::error!("Unknown Steam lobby gamemode: {mode}");
                continue;
            };
            let banned = self.api.data(lobby, c"banned").split(',').any(|id| id == me);
            hosts.push(Host {
                ping: -1,
                name: self.api.data(lobby, c"name"),
                address: format!("steam:{lobby}"),
                port: DEFAULT_PORT,
                map_name: self.api.data(lobby, c"mapname"),
                wave: parse_int(&self.api.data(lobby, c"wave"), -1),
                players: self.api.members(lobby),
                version,
                version_type: self.api.data(lobby, c"versionType"),
                mode,
                player_limit: self.api.limit(lobby),
                description: if banned { "[banned]".into() } else { String::new() },
                mode_name: None,
            });
        }
        hosts.sort_by_key(|host| std::cmp::Reverse(host.players));
        hosts
    }

    fn connect_p2p(&self, lobby: Option<u64>, server: u64) -> io::Result<()> {
        let handle = self.api.connect(server);
        if handle == 0 {
            if let Some(lobby) = lobby {
                self.api.leave(lobby);
            }
            return Err(io::Error::other("Steam could not connect to the P2P server"));
        }
        self.lobby.set(lobby);
        self.server.set(Some(server));
        self.connecting.set(Some(handle));
        Ok(())
    }

    fn close_peer(&self, id: ConnectionId, reason: DisconnectReason) {
        let mut peers = self.peers.lock().unwrap();
        if let Some(index) = peers.iter().position(|peer| peer.id == id) {
            let peer = peers.remove(index);
            self.api.close(peer.handle);
            self.events.borrow_mut().push(TransportEvent::Disconnected {
                id,
                reason,
                server: peer.server_side(),
            });
        }
    }

    fn disconnect_account(&self, account: i32) {
        let id = self.peers.lock().unwrap().iter()
            .find(|peer| peer.account == account)
            .map(|peer| peer.id);
        if let Some(id) = id {
            self.close_peer(id, DisconnectReason::Closed);
        }
    }

    fn client_handle(&self) -> Option<u32> {
        self.connecting.get().or_else(|| {
            self.peers.lock().unwrap().iter()
                .find(|peer| !peer.server_side()).map(|peer| peer.handle)
        })
    }

    fn connected(&self, peer: Peer) {
        self.events.borrow_mut().push(TransportEvent::Connected {
            id: peer.id,
            server: peer.server_side(),
            address: PeerAddress::Steam(peer.account),
        });
        self.peers.lock().unwrap().push(peer);
    }

    fn status_changed(
        &self, app: &mut Application, handle: u32, remote: u64, state: i32, previous: i32,
    ) -> io::Result<()> {
        let account = remote as i32;
        native_log::info!("Connection {handle} (steam {account}) changed: {previous} -> {state}");
        if app.net.server() {
            match state {
                CONNECTING => {
                    let result = self.api.accept(handle);
                    if result != OK {
                        native_log::error!("Failed to accept incoming Steam connection: {result}");
                        self.api.close(handle);
                    }
                }
                CONNECTED if previous != CONNECTED => {
                    let id = app.net.provider.platform_connection_id(handle as i32);
                    let existing = self.peers.lock().unwrap().iter()
                        .find(|peer| peer.account == account)
                        .map(|peer| (peer.id, peer.handle));
                    if let Some((old_id, old_handle)) = existing {
                        native_log::info!(
                            "Duplicate connection from {account} (old={old_handle} new={handle}), closing old.",
                        );
                        // Net owns a session in addition to the transport peer.
                        // Retire it before admission checks the replacement UUID.
                        self.close_peer(old_id, DisconnectReason::Closed);
                    }
                    self.connected(Peer::server(id, account, handle));
                }
                CLOSED_BY_PEER | PROBLEM_DETECTED_LOCALLY => {
                    let id = self.peers.lock().unwrap().iter()
                        .find(|peer| peer.handle == handle).map(|peer| peer.id);
                    if let Some(id) = id {
                        self.close_peer(id, DisconnectReason::Closed);
                    }
                }
                _ => {}
            }
        } else if self.client_handle() == Some(handle) {
            match state {
                CONNECTED if previous != CONNECTED => {
                    self.connecting.set(None);
                    self.connected(Peer::client(account, handle));
                    self.start_reading()?;
                    app.net.set_client_connected();
                }
                CLOSED_BY_PEER | PROBLEM_DETECTED_LOCALLY => {
                    let reason = if state == CLOSED_BY_PEER {
                        "ClosedByPeer"
                    } else {
                        "ProblemDetectedLocally"
                    };
                    app.post_native(move |app| {
                        let provider = app.steam_net.as_ref().unwrap();
                        if provider.client_handle() != Some(handle) {
                            return Ok(());
                        }
                        let pending = provider.connecting.get().is_some();
                        app.ui.loading.hide();
                        app.ui.show_error_message(app.ui.bundle.format("disconnect.reason", &[reason]));
                        if pending {
                            app.ui.join.connection_cancelled();
                            app.net_client.disconnect_quietly(&mut app.net)
                        } else {
                            app.net.disconnect()
                        }
                    });
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn lobby_entered(
        &self, app: &mut Application, lobby: u64, response: u32, source: JoinSource,
    ) -> io::Result<()> {
        if response != 1 {
            let name = match response {
                2 => "DoesntExist",
                3 => "NotAllowed",
                4 => "Full",
                6 => "Banned",
                7 => "Limited",
                8 => "ClanDisabled",
                9 => "CommunityBan",
                10 => "MemberBlockedYou",
                11 => "YouBlockedMember",
                15 => "RatelimitExceeded",
                _ => "Error",
            };
            app.ui.loading.hide();
            app.ui.show_error_message(app.ui.bundle.format("cantconnect", &[name]));
            return source.rejected(app);
        }
        let version = parse_int(&self.api.data(lobby, c"version"), -1);
        if version != app.version.build && self.api.data(lobby, c"hidden") != "true" {
            let reason = if version > app.version.build {
                "@server.kicked.clientOutdated"
            } else {
                "@server.kicked.serverOutdated"
            };
            app.ui.loading.hide();
            app.ui.show_info(format!(
                "[scarlet]{}\n[]{}",
                app.ui.bundle.resolve(reason),
                app.ui.bundle.format(
                    "server.versions",
                    &[&app.version.build.to_string(), &version.to_string()]
                ),
            ));
            self.api.leave(lobby);
            return source.rejected(app);
        }
        app.hide_editor_dialog();
        // Wait one application turn for the editor to finish closing.
        app.post_native(move |app| {
            app.reset_logic()?;
            app.net.close_server()?;
            app.net_client.disconnect_no_reset(&mut app.net)?;
            let provider = app.steam_net.as_ref().unwrap();
            let owner = provider.api.owner(lobby);
            native_log::info!("Connecting to owner {}: {}", owner as i32, provider.api.persona(owner));
            if let Err(error) = provider.connect_p2p(Some(lobby), owner) {
                app.handle_native_network_error(error);
            }
            Ok(())
        });
        Ok(())
    }

    fn process_callbacks(&self, app: &mut Application) -> io::Result<()> {
        let callbacks = self.callbacks.take();
        for callback in callbacks {
            match callback {
                Callback::Direct(server) => {
                    app.post_native(move |app| {
                        let provider = app.steam_net.as_ref().unwrap();
                        if let Err(error) = provider.connect_p2p(None, server) {
                            app.handle_native_network_error(error);
                        } else {
                            app.post_native(|app| {
                                app.show_steam_connecting();
                                Ok(())
                            });
                        }
                        Ok(())
                    });
                }
                Callback::Invite(lobby) => {
                    self.join_call.set(Some((self.api.join(lobby), JoinSource::Invite)));
                    app.show_steam_connecting();
                }
                Callback::Joined { lobby, response, source } => self.lobby_entered(app, lobby, response, source)?,
                Callback::JoinFailed(source) => {
                    app.ui.loading.hide();
                    app.ui.show_error_message(app.ui.bundle.format("cantconnect", &["Error"]));
                    source.rejected(app)?;
                }
                Callback::Created { result, lobby } => {
                    if result == OK && app.net.server() {
                        self.lobby.set(Some(lobby));
                        let name = app.logic.players.player(app.local_player_id).name.as_deref().unwrap();
                        self.api.set_data(lobby, c"name", name);
                        self.api.set_data(lobby, c"version", &app.version.build.to_string());
                        self.api.set_data(lobby, c"versionType", &app.version.kind);
                        self.update_wave(&app.logic.state);
                        self.update_bans(&app.net_server.admins.banned_ips);
                    }
                }
                Callback::Matches { generation, count } => {
                    if let Some(count) = count {
                        for host in self.hosts(count, app.version.build) {
                            app.ui.join.add_local_host(generation, host);
                        }
                    }
                    app.discover_lan(generation)?;
                }
                Callback::Chat { user, changes } => {
                    let account = user as i32;
                    if changes & 1 != 0 && app.net.server()
                        && app.net_server.admins.steam_admin.is_admin(&format!("steam:{account}"))
                    {
                        app.fetch_steam_admin(true)?;
                    }
                    if changes & (2 | 4) != 0 {
                        if app.net.client() {
                            if self.server.get() == Some(user) || self.lobby.get() == Some(user) {
                                app.net.disconnect()?;
                            }
                        } else {
                            self.disconnect_account(account);
                        }
                    }
                }
                Callback::Status { handle, remote, state, previous } => {
                    self.status_changed(app, handle, remote, state, previous)?;
                }
                Callback::Kick { id, handle } => {
                    app.run_native_after(10.0, move |app| {
                        let provider = app.steam_net.as_ref().unwrap();
                        if provider.peers.lock().unwrap().iter().any(|p| p.id == id && p.handle == handle) {
                            provider.close_peer(id, DisconnectReason::Closed);
                        }
                        Ok(())
                    });
                }
                Callback::WriteError { id, error } => {
                    native_log::error!("Error sending packet. Disconnecting invalid client! {error}");
                    self.close_peer(id, DisconnectReason::Error);
                }
                Callback::BanChanged => self.update_bans(&app.net_server.admins.banned_ips),
                Callback::Unban(uuid) => {
                    app.net_server.admins.unban_player_ip(&format!("steam:{uuid}"));
                    self.update_bans(&app.net_server.admins.banned_ips);
                }
            }
        }
        Ok(())
    }
}

impl PlatformTransport for SNet {
    fn connections(&self) -> Vec<ConnectionInfo> {
        self.peers.lock().unwrap().iter()
            .filter(|peer| peer.server_side()).map(Peer::info).collect()
    }
    fn connection_info(&self, id: ConnectionId) -> Option<ConnectionInfo> {
        self.peers.lock().unwrap().iter()
            .find(|peer| peer.server_side() && peer.id == id).map(Peer::info)
    }
    fn client_connection(&self) -> Option<ConnectionInfo> {
        self.peers.lock().unwrap().iter()
            .find(|peer| !peer.server_side()).map(Peer::info)
    }
    fn is_client(&self) -> bool {
        self.server.get().is_some()
    }
    fn connect(&self, address: &str) -> io::Result<()> {
        if let Some(name) = address.strip_prefix("steam:") {
            let lobby = name.parse::<i64>().map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidInput, format!("Invalid Steam ID: {name}"))
            })? as u64;
            self.join_call.set(Some((self.api.join(lobby), JoinSource::Dialog)));
        } else {
            let name = address.strip_prefix("steamserver:").unwrap();
            let server = name.parse::<i64>().map_err(|_| {
                io::Error::new(
                    io::ErrorKind::InvalidInput, format!("Failed to parse server Steam ID: {name}"),
                )
            })? as u64;
            if !valid_id(server) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput, format!("Invalid Steam ID structure: {name}"),
                ));
            }
            self.push(Callback::Direct(server));
        }
        Ok(())
    }
    fn send_to(&self, id: ConnectionId, frame: &Frame, reliable: bool) -> io::Result<()> {
        let peers = self.peers.lock().unwrap();
        let peer = peers.iter().find(|peer| peer.id == id).unwrap();
        if let Err(error) = peer.enqueue(frame, reliable) {
            self.push(Callback::WriteError { id, error });
        }
        Ok(())
    }
    fn send_client(&self, frame: &Frame, reliable: bool) -> io::Result<()> {
        let peers = self.peers.lock().unwrap();
        let Some(peer) = peers.iter().find(|peer| !peer.server_side()) else {
            native_log::info!("Not connected, quitting.");
            return Ok(());
        };
        peer.send_client(&self.api.io, frame, reliable)
    }
    fn disconnect(&self, id: ConnectionId, reason: DisconnectReason) {
        self.close_peer(id, reason);
    }
    fn complete_server_disconnection(&self, id: ConnectionId) {
        self.events.borrow_mut().retain(|event| !matches!(
            event,
            TransportEvent::Disconnected { id: pending, server: true, .. } if *pending == id
        ));
    }
    fn kick_disconnect(&self, id: ConnectionId) {
        let peers = self.peers.lock().unwrap();
        let handle = peers.iter().find(|peer| peer.id == id).unwrap().handle;
        self.push(Callback::Kick { id, handle });
    }
    fn disconnect_client(&self) {
        self.join_call.set(None);
        self.callbacks.borrow_mut().retain(|event| {
            !matches!(event, Callback::Direct(_) | Callback::Joined { .. } | Callback::JoinFailed(_))
        });
        if self.server.take().is_some() {
            self.reader.take();
            if let Some(lobby) = self.lobby.take() {
                self.api.leave(lobby);
            }
            if let Some(handle) = self.connecting.take() {
                self.api.close(handle);
                self.events.borrow_mut().push(TransportEvent::Disconnected {
                    id: handle as ConnectionId,
                    server: false,
                    reason: DisconnectReason::Closed,
                });
            }
            if let Some(peer) = self.client_connection() {
                self.close_peer(peer.id, DisconnectReason::Closed);
            }
        }
    }
    fn close_server(&self) {
        self.reader.take();
        self.create_call.set(None);
        if let Some(lobby) = self.lobby.take() {
            self.api.leave(lobby);
        }
        for peer in self.connections() {
            self.close_peer(peer.id, DisconnectReason::Closed);
        }
        if let Some(listen) = self.listen.take() {
            self.api.close_listener(listen);
        }
    }
    fn drain_events(&self, events: &mut Vec<TransportEvent>) {
        events.append(&mut self.events.borrow_mut());
        let reader = self.reader.borrow();
        let Some(reader) = &*reader else { return };
        for (handle, incoming) in reader.incoming.try_iter() {
            let peers = self.peers.lock().unwrap();
            let Some(peer) = peers.iter().find(|peer| peer.handle == handle) else {
                continue;
            };
            let server = peer.server_side();
            let address = PeerAddress::Steam(peer.account);
            let id = peer.id;
            match incoming {
                Incoming::Packet(frame) => events.push(TransportEvent::Received {
                    id, frame, server, address, reliable: true,
                }),
                Incoming::ReadError(error) => events.push(TransportEvent::ProtocolError {
                    id: Some(id), server, address, error,
                }),
                Incoming::WriteError(error) => self.push(Callback::WriteError { id, error }),
            }
        }
    }
}
impl Drop for SNet {
    fn drop(&mut self) {
        self.disconnect_client();
        self.close_server();
    }
}

impl Application {
    pub(crate) fn poll_steam_network(&mut self) -> io::Result<()> {
        if let Some(provider) = self.steam_net.clone() {
            provider.process_callbacks(self)?;
        }
        Ok(())
    }

    pub(crate) fn update_steam_lobby(&self) {
        if self.net.server() {
            if let Some(provider) = &self.steam_net {
                provider.update_lobby(&self.ui.settings.settings);
            }
        }
    }

    fn show_steam_connecting(&mut self) {
        self.ui.loading.show("@connecting");
        let cancel = self.network_state.cancel_loading.clone();
        self.ui.loading.set_button(move || cancel.set(true));
    }

    pub(crate) fn connect_launch_lobby(&mut self) {
        if let Some(lobby) = self.config.steam_lobby.take() {
            if self.steam.active() {
                self.post_native(move |app| {
                    let lobby = match lobby.parse::<i64>() {
                        Ok(lobby) => lobby,
                        Err(error) => {
                            native_log::error!("Failed to parse steam lobby ID: {error}");
                            return Ok(());
                        }
                    };
                    let player = app.logic.players.player(app.local_player_id);
                    app.ui.join.name = player.name.clone().unwrap();
                    app.ui.join.color = player.color;
                    let commands = app.ui.join.connect_to(
                        format!("steam:{lobby}"), DEFAULT_PORT, &app.ui.bundle,
                    );
                    // Cold starts have no RPC to drain the packet action queue.
                    for command in commands {
                        if let Err(error) = app.handle_native_ui_action(UiAction::JoinCommand(command)) {
                            app.ui.show_error_message(error.to_string());
                        }
                    }
                    Ok(())
                });
            }
        }
    }
}
