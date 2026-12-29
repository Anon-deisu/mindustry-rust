// Source: server/src/mindustry/server/ServerLauncher.java
// Source: server/src/mindustry/server/ServerControl.java
// Source: core/src/mindustry/net/NetworkIO.java (writeServerData)
// Source: core/src/mindustry/net/ArcNetProvider.java (server NetListener.received)
// Source: core/src/mindustry/Vars.java (loadSettings)
use crate::{
    config,
    maps::{Maps, ShuffleMode},
};
use mindustry::{
    arc::{settings::{SettingValue, Settings}, util::log},
    content::{ContentRegistry, Planets, SectorPresets},
    core::{ContentLoader, Logic, Version},
    game::{Gamemode, Waves},
    maps::{Map, MapException},
    modding::{
        data::{Asset, ContentAsset, DataAssetType},
        data_asset_cache::DataAssetCache,
    },
    net::{
        Host, Net, NetEvent, administration::Administration,
        arc_net_provider::{ArcNetProvider, ConnectionId}, packets::ConnectPacketRef,
    },
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    rc::Rc,
};

pub struct ServerRuntime {
    pub logic: Logic,
    pub content: ContentRegistry,
    pub planets: Planets,
    pub sector_presets: SectorPresets,
    pub settings: Settings,
    pub net_server: mindustry::core::net_server::NetServer,
    pub network: Net,
    pub maps: Maps,
    pub waves: Waves,
    pub version: Version,
    pub data_directory: PathBuf,
    pub asset_cache: DataAssetCache,
    pub data_assets: mindustry::modding::script_host::AssetOverrides,
    pub tree: mindustry::content::TechTree,
    pub custom_chunks: mindustry::io::save_runtime::CustomChunks,
    pub events: mindustry::arc::events::Events<crate::save_hooks::ServerSaveEventContext>,
    pub rules_load: Vec<crate::save_hooks::RulesLoadListener>,
    pub data_patch_load: Vec<crate::save_hooks::DataPatchLoadListener>,
    pub mods: mindustry::modding::mods::Mods,
    pub scripts: mindustry::modding::scripts::Scripts,
    pub script_bundle: mindustry::ui::Bundle,
    pub file_tree: mindustry::core::FileTree,
    pub initial_messages: Vec<String>,
    pub universe: mindustry::game::Universe,
    pub simulation_events: mindustry::core::simulation_events::SimulationEventBus,
    pub menus: mindustry::ui::menus::Menus,
    pub username: String,
    pub player_units: mindustry::core::runtime_context::RuntimePlayerUnitResolver,
    pub graphics: Rc<mindustry::arc::mock_graphics::MockGraphics>,
    pub auto_paused: bool,
    pub icons: mindustry::ui::fonts::ContentIcons,
    pub autosave_count: mindustry::arc::util::Interval,
}
impl ServerRuntime {
    pub fn initialize(
        data_directory: PathBuf,
        assets: PathBuf,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut crash = mindustry::net::crash_handler::CrashHandler::new(data_directory.clone(), true);
        let mut runtime = Self::initialize_for_launch(data_directory, assets, &mut crash)?;
        runtime.server_defaults();
        let messages = runtime.reload_assets()?;
        runtime.initial_messages.extend(messages);
        runtime.data_assets.register(&runtime.scripts.event_hub());
        Ok(runtime)
    }
    pub(crate) fn initialize_for_launch(
        data_directory: PathBuf,
        assets: PathBuf,
        crash: &mut mindustry::net::crash_handler::CrashHandler,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::initialize_inner(data_directory, assets, crash, None, None)
    }
    pub fn initialize_for_tools(
        data_directory: PathBuf,
        assets: PathBuf,
        bundle: mindustry::ui::Bundle,
        builtin_files: Option<Vec<PathBuf>>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut crash = mindustry::net::crash_handler::CrashHandler::new(data_directory.clone(), true);
        Self::initialize_inner(data_directory, assets, &mut crash, Some(bundle), builtin_files)
    }
    fn initialize_inner(
        data_directory: PathBuf,
        assets: PathBuf,
        crash: &mut mindustry::net::crash_handler::CrashHandler,
        tool_bundle: Option<mindustry::ui::Bundle>,
        builtin_files: Option<Vec<PathBuf>>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let graphics = Rc::new(mindustry::arc::mock_graphics::MockGraphics::default());
        let tools = tool_bundle.is_some();
        for folder in ["maps", "saves", "logs", "mods", "asset-cache"] {
            fs::create_dir_all(data_directory.join(folder))?;
        }
        let mut settings = Settings::new();
        settings.set_data_directory(&data_directory);
        settings.set_app_name("Mindustry");
        settings.set_autosave(false);
        config::install(&mut settings);
        settings.defaults("locale", SettingValue::String("default".into()));
        settings.defaults("playerlimit", SettingValue::Int(30));
        settings.defaults("blocksync", SettingValue::Bool(true));
        // HeadlessSetup calls Vars.init directly, without Vars.loadSettings.
        // Its MapEditor resets must not persist a server settings file.
        if !tools {
            settings.load()?;
            if settings.get_int("uiscale") == 5 {
                settings.put("uiscale", SettingValue::Int(100));
            }
        }
        let version = Version::load(&assets)?;
        crash.version = version.clone();
        let mut mods = mindustry::modding::mods::Mods::new(
            data_directory.join("mods"),
            data_directory.join("mods-cache"),
        );
        let mut initial_messages = report_mod_load(mods.load(
            &mut settings,
            &mindustry::modding::mods::ModLoadOptions {
                version: &version,
                headless: true,
                failed_to_launch: false,
                skip_mod_code: false,
                workshop_files: &[],
            },
        )?);
        crash.record_mods(&mods, &settings);
        let mut file_tree = mindustry::core::FileTree::new(Some(assets.clone()));
        mods.build_files(&mut file_tree)?;
        // ServerLauncher disables loadLocales: Core.bundle starts empty and
        // Mods adds only the mods' root locale entries before content creation.
        let mut script_bundle = tool_bundle.unwrap_or_default();
        script_bundle.set_default_locale(&mindustry::ui::bundle::system_locale());
        initial_messages.extend(report_mod_load(mods.load_bundles(&mut script_bundle)));
        let mut maps = Maps {
            all: Vec::new(),
            rotation: Default::default(),
            builtin_files: builtin_files.unwrap_or_else(|| {
                mindustry::maps::maps::default_map_files(&assets.join("maps/default"))
            }),
            custom_directory: data_directory.join("maps"),
        };
        // HeadlessSetup calls Vars.init (including Maps.load) before createBaseContent.
        if tools {
            initial_messages.extend(maps.reload(version.build, &mods)?);
        }
        mindustry::ui::Ui::load_colors();
        let icons = mindustry::ui::fonts::ContentIcons::load_headless(&fs::read_to_string(
            file_tree.get("icons/icons.properties"),
        )?)
        .map_err(io::Error::other)?;
        for team in mindustry::game::Team::base_teams() {
            team.set_emoji(icons.unicode_str(&team.name).to_owned());
        }
        let admins = Administration::load(&settings)?;
        // ServerLauncher.main installs Net before loadScripts. NetServer is
        // only added after content.init and the content error check.
        let mut network = Net::new(ArcNetProvider::new());
        let mut loader = ContentLoader::new();
        let base = loader.create_base_content()?;
        let mut planets = base.planets;
        let mut sector_presets = SectorPresets::load(
            &mut loader.registry,
            &mut planets.all,
            Some(&file_tree),
            version.build,
            Some(&script_bundle),
        )?;
        let mut logic = Logic::new(
            base.world,
            base.statuses,
            loader.registry.count(mindustry::ctype::ContentType::Unit),
        );
        logic.units.headless = true;
        logic.weather.definitions = loader.weather_defs;
        logic.combat = base.combat;
        logic.units.unit_types = base.unit_types;
        mindustry::content::Fx::load(&mut logic.effects);
        logic.world.processors.globals.logic_fx = logic.effects.logic_fx.clone();
        mindustry::content::UnitTypes::load_effects(&mut logic.effects);
        mindustry::content::Blocks::load_effects(&mut logic.effects, &logic.world.liquids);
        // Base research costs and Erekir damage are fixed before scripts and mod declarations.
        let loadouts = base.loadouts;
        let mut tree = mindustry::content::runtime_context::load_tech_tree(
            &mut logic,
            &mut planets,
            &mut sector_presets,
            &mut settings,
            Some(&script_bundle),
            &base.serpulo_items,
        );
        let mut scripts = mindustry::modding::scripts::Scripts::with_arc_logger()?;
        scripts.event_hub().bind_mock_graphics(&graphics);
        let mut script_event_cursor = 0;
        {
            let mut host = mindustry::modding::script_host::GameHost::new(
                &mut logic,
                &loader.registry,
                &mut planets.all,
                &mut settings,
                &script_bundle,
                Some(&mut network),
                None,
                true,
                scripts.event_hub(),
                &mut script_event_cursor,
            );
            scripts.load_global(&assets, &mut host)?;
            initial_messages.extend(report_mod_load(
                scripts.load_mods_with_runtime(&mods, &mut host)?,
            ));
        }
        let mut waves = Waves::default();
        initial_messages.extend(report_mod_load(
            mods.prepare_content_with_bundle_and_campaign(
                &mut logic.world,
                Some(&mut logic.units),
                &mut loader.registry,
                Some(&mut script_bundle),
                Some(
                    &mut mindustry::modding::content_parser::CampaignContentOwners {
                        planets: &mut planets,
                        presets: &mut sector_presets,
                        loadouts: &loadouts,
                        waves: &mut waves,
                        settings: &settings,
                        assets: Some(&assets),
                        file_tree: Some(&file_tree),
                        build: version.build,
                    },
                ),
                Some(&mut logic.combat),
                &mut logic.weather,
            )?,
        ));
        logic.effects.sync_inline_effects(&loader.registry)?;
        {
            let mut context = mindustry::content::runtime_context::RuntimeTechContext {
                world: &mut logic.world,
                units: &mut logic.units,
                weathers: &mut logic.weather.definitions,
                planets: &mut planets,
                presets: &mut sector_presets,
                settings: &mut settings,
                bundle: Some(&script_bundle),
            };
            initial_messages.extend(report_mod_load(mods.finish_research(
                &mut tree,
                &mut context,
                &loader.registry,
            )));
        }
        scripts.dispatch_load_event(
            "ModContentLoadEvent", &mut logic, &loader.registry, &mut planets.all, &mut settings,
            &script_bundle, &mut network, None, None, true, &mut script_event_cursor,
        )?;
        initial_messages.extend(report_mod_load(mods.initialize_content(
            &mut logic.world,
            Some(&mut logic.units),
            &mut loader.registry,
            Some(&logic.combat),
        )?));
        mindustry::content::runtime_context::initialize_progression(
            &mut logic,
            &loader.registry,
            &mut planets,
            &mut sector_presets,
            &mut settings,
            Some(&script_bundle),
            &tree,
        )?;
        logic.world.processors.globals.init_logic_ids(
            &assets,
            &loader.registry,
            &logic.world.blocks,
            &logic.world.items,
            &logic.world.liquids,
        );
        mods.fire_java_load_event("ContentInitEvent")?;
        scripts.dispatch_load_event(
            "ContentInitEvent", &mut logic, &loader.registry, &mut planets.all, &mut settings,
            &script_bundle, &mut network, None, None, true, &mut script_event_cursor,
        )?;
        let mut patch_context = mindustry::modding::data_patcher::PatchContext::from_logic(
            &mut logic,
            &mut loader.registry,
            (&mut planets, &mut sector_presets),
            true,
        );
        initial_messages.extend(report_mod_load(mods.load_mod_patches(&mut patch_context)));
        if mods.has_content_errors() || scripts.has_errored() {
            for message in initial_messages {
                crate::server_log::message(&message);
            }
            log::error!("Error occurred loading mod content:");
            for loaded in mods.mods.iter().filter(|loaded| loaded.has_content_errors()) {
                log::error!("| &ly[{}]", loaded.name);
                for error in &loaded.errored_content {
                    log::error!(
                        "| | &y{}: &c{}",
                        error.file.file_name().unwrap().to_string_lossy(),
                        error.message.replace('\n', " ")
                    );
                }
            }
            if tools {
                return Err("Error occurred loading mod content".into());
            }
            log::error!("The server will now exit.");
            // ServerLauncher exits here; a mod declaration error is not an engine crash.
            std::process::exit(1);
        }
        if !tools {
            logic.load_ai_bases(&assets, &loader.registry, &planets, &sector_presets)?;
            initial_messages.extend(maps.reload(version.build, &mods)?);
        }
        let mut asset_cache = DataAssetCache::new(data_directory.join("asset-cache"));
        asset_cache.load()?;
        let universe = mindustry::game::Universe::new(&settings, logic.world.items.len());
        let simulation_events = mindustry::core::simulation_events::SimulationEventBus::new();
        mindustry::world::blocks::campaign::landing_runtime::register_reset_listener(
            &simulation_events,
        );
        mindustry::core::simulation_events::register_logic_play(&simulation_events);
        mindustry::core::simulation_events::register_logic_building_events(&simulation_events);
        mindustry::modding::script_host::register_simulation_events(
            &simulation_events,
            scripts.event_hub(),
        );
        mindustry::core::simulation_events::register_logic_unlock(&simulation_events);
        mindustry::core::simulation_events::register_logic_world_loaded(&simulation_events);
        mindustry::core::simulation_events::register_logic_unit_destroyed(&simulation_events);
        mindustry::core::simulation_events::register_logic_unit_created(&simulation_events);
        mindustry::ai::RtsAI::register_build_damage(&simulation_events);
        mindustry::core::simulation_events::register_logic_campaign_stats(&simulation_events);
        let username = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" })?;
        Ok(Self {
            logic,
            content: loader.registry,
            planets,
            sector_presets,
            settings,
            net_server: mindustry::core::net_server::NetServer::new(admins, true),
            network,
            maps,
            waves,
            version,
            data_directory,
            asset_cache,
            data_assets: Default::default(),
            tree,
            custom_chunks: Default::default(),
            events: crate::save_hooks::event_bus(),
            rules_load: Vec::new(),
            data_patch_load: Vec::new(),
            mods,
            scripts,
            script_bundle,
            file_tree,
            initial_messages,
            universe,
            simulation_events,
            menus: mindustry::ui::menus::Menus::default(),
            username,
            player_units: mindustry::core::runtime_context::RuntimePlayerUnitResolver,
            graphics,
            auto_paused: false,
            icons,
            autosave_count: mindustry::arc::util::Interval::default(),
        })
    }
    pub(crate) fn server_defaults(&mut self) {
        for (key, value) in [("bans", ""), ("admins", ""), ("shufflemode", "custom")] {
            self.settings.defaults(key, SettingValue::String(value.into()));
        }
        self.maps.rotation.shuffle = ShuffleMode::parse(self.settings.get_string("shufflemode").unwrap())
            .unwrap_or(ShuffleMode::All);
    }
    pub fn server_loaded(&mut self) -> io::Result<()> {
        let mut cursor = 0;
        self.scripts.dispatch_load_event(
            "ServerLoadEvent",
            &mut self.logic,
            &self.content,
            &mut self.planets.all,
            &mut self.settings,
            &self.script_bundle,
            &mut self.network,
            Some(&mut self.net_server),
            None,
            true,
            &mut cursor,
        ).map_err(io::Error::other)?;
        self.events.fire(
            &mut crate::save_hooks::ServerSaveEventState {
                logic: &mut self.logic,
                registry: &self.content,
                planets: &mut self.planets,
                presets: &mut self.sector_presets,
                settings: &mut self.settings,
                auto_paused: &mut self.auto_paused,
                autosave_count: &mut self.autosave_count,
            },
            &mut mindustry::game::event_type::ServerLoadEvent,
        )
    }
    pub fn host_descriptor(&self) -> Host {
        let description = self.settings.get_string("desc").unwrap();
        Host {
            name: self.settings.get_string("servername").unwrap().into(),
            address: String::new(),
            map_name: self.logic.state.map.name().into(),
            description: if description == "off" {
                String::new()
            } else {
                description.to_owned()
            },
            wave: self.logic.state.wave,
            players: self
                .settings
                .get_int_or("totalPlayers", self.logic.players.player_group.size() as i32),
            player_limit: Administration::get_player_limit(&self.settings, true),
            version: self.version.build,
            version_type: self.version.kind.clone(),
            mode: self.logic.state.rules.mode(),
            mode_name: self.logic.state.rules.mode_name.clone(),
            ping: 0,
            port: self.settings.get_int("port"),
        }
    }
    pub fn open_server(&mut self) -> io::Result<()> {
        let port = u16::try_from(self.settings.get_int("port")).map_err(io::Error::other)?;
        self.network
            .host(([0, 0, 0, 0], port).into(), self.host_descriptor())?;
        Ok(())
    }
    pub fn update_network(&mut self) -> io::Result<()> {
        self.net_server
            .update_transport_settings(&mut self.network, &self.settings);
        while let Some(event) = self.network.poll_next(&self.net_server.admins)? {
            match event {
                NetEvent::Connected {
                    connection: id,
                    address: _,
                    ..
                } => {
                    self.with_runtime_services(|logic, services| {
                        mindustry::core::net_server::NetServer::connection_opened(
                            logic, services, id,
                        )
                    })?;
                }
                NetEvent::ConnectPacket { connection, packet } => {
                    if let Err(error) = self.receive_connect_packet(connection, packet) {
                        self.network.handle_server_error(connection, &error)?;
                    }
                }
                NetEvent::ProtocolError { error, .. } => log::error!("{error}"),
                NetEvent::DosBlacklisted {
                    connection,
                    addresses,
                } => {
                    self.net_server.blacklist_packet_spam(&addresses);
                    log::warn!("Connection {connection} exceeded packetSpamLimit; blacklisted addresses: {}", addresses.join(", "));
                }
                NetEvent::Disconnected { connection, reason, .. } => {
                    self.with_runtime_services(|logic, services| {
                        mindustry::core::net_server::NetServer::disconnected(
                            logic, services, connection, reason.as_str(),
                        )
                    })?;
                }
                NetEvent::Rpc { connection, packet } => {
                    let connection = connection.expect("Server packet has a connection");
                    if let Err(error) = self.handle_rpc(connection, &packet) {
                        self.network.handle_server_error(connection, &error)?;
                    }
                }
                NetEvent::StreamBegin { .. }
                | NetEvent::StreamProgress { .. }
                | NetEvent::Stream(_)
                | NetEvent::ConnectFailed { .. } => {
                    return Err(io::Error::other(
                        "Client-only stream event reached dedicated server",
                    ));
                }
            }
        }
        Ok(())
    }
    fn receive_connect_packet(
        &mut self,
        connection: ConnectionId,
        packet: ConnectPacketRef,
    ) -> io::Result<()> {
        let version = self.version.clone();
        let mods = self.mods.mod_strings();
        let player = self.with_runtime_services(|logic, services| {
            mindustry::core::net_server::NetServer::receive_connect_packet(
                logic, services, connection, packet, &version, &mods,
            )
        })?;
        if let Some(player) = player {
            self.with_world_writer(|server, net, logic, _, writer| {
                server.send_world_and_assets(net, logic, connection, writer)
            })?;
            self.with_runtime_services(|logic, services| {
                mindustry::core::net_server::NetServer::player_connect(logic, services, player)
            })?;
        }
        Ok(())
    }
    // Net::poll_next admits generated server handlers only after connect_packet
    // has installed the Player. Keep that object even if its entity ID changes.
    pub(crate) fn rpc_player(&self, connection: ConnectionId) -> mindustry::entities::entity_pool::EntityHandle {
        self.network.connections.get(&connection).unwrap()
            .player_handle.clone().unwrap()
    }
    fn handle_rpc(
        &mut self,
        connection: i32,
        packet: &mindustry::net::rpc::RpcPacket,
    ) -> io::Result<()> {
        use mindustry::net::rpc_schema::RpcId;
        match packet.id {
            id if mindustry::net::custom_packet_calls::handles_server(id) => self
                .with_runtime_services(|logic, services| {
                    mindustry::net::custom_packet_calls::read_server_packet(
                        logic, services, connection, packet,
                    )
                }),
            RpcId::ConnectConfirm => {
                packet.read(|_| Ok(()))?;
                self.with_runtime_services(|logic, services| {
                    mindustry::core::net_server::NetServer::connect_confirm(
                        logic, services, connection,
                    )
                })
            }
            RpcId::RequestBlockSnapshot => {
                let position = packet.read(|input| input.read_i32())?;
                self.net_server.request_block_snapshot(
                    &mut self.network,
                    &self.logic,
                    connection,
                    position,
                    &self.content,
                )
            }
            RpcId::RequestWorld => {
                packet.read(|_| Ok(()))?;
                self.with_world_writer(|server, net, logic, _, writer| {
                    server.request_world(net, logic, connection, writer)
                })
            }
            RpcId::RequestAssets => {
                let ids = packet.read(|input| mindustry::io::type_io::read_shorts(input))?;
                self.with_world_writer(|server, net, logic, cache, writer| {
                    server.request_assets(net, logic, connection, &ids, cache, writer)
                })
            }
            RpcId::Ping => {
                let time = packet.read(|input| input.read_i64())?;
                self.net_server.ping(&mut self.network, connection, time)
            }
            RpcId::SendChatMessage => {
                let message = packet.read(|input| mindustry::io::type_io::read_string(input))?;
                self.receive_chat(connection, message.as_deref())
            }
            RpcId::MenuChoose => {
                let (menu_id, option) =
                    packet.read(|input| Ok((input.read_i32()?, input.read_i32()?)))?;
                let handle = self.rpc_player(connection);
                let mut event = mindustry::game::event_type::MenuOptionChooseEvent {
                    player: handle.clone(),
                    menu_id,
                    option,
                };
                self.with_runtime_services(|logic, services| {
                    mindustry::core::net_server::fire_network_event(logic, services, &mut event)
                })?;
                self.menus
                    .menu_choose(self.logic.players.resolve_handle_mut(&handle), menu_id, option);
                Ok(())
            }
            RpcId::TextInputResult => {
                let (text_input_id, text) = packet.read(|input| {
                    Ok((
                        input.read_i32()?,
                        mindustry::io::type_io::read_string(input)?,
                    ))
                })?;
                let handle = self.rpc_player(connection);
                let mut event = mindustry::game::event_type::TextInputEvent {
                    player: handle.clone(),
                    text_input_id,
                    text: text.clone(),
                };
                self.with_runtime_services(|logic, services| {
                    mindustry::core::net_server::fire_network_event(logic, services, &mut event)
                })?;
                self.menus.text_input_result(
                    self.logic.players.resolve_handle_mut(&handle),
                    text_input_id,
                    text.as_deref(),
                );
                Ok(())
            }
            RpcId::MenuBuilderChoose => {
                let (menu_id, result) = packet.read(|input| {
                    Ok((
                        input.read_i32()?,
                        mindustry::ui::menu_builder::MenuResult::read(input)?,
                    ))
                })?;
                let handle = self.rpc_player(connection);
                let mut event = mindustry::game::event_type::MenuBuilderOptionChooseEvent {
                    player: handle.clone(),
                    menu_id,
                    result: std::rc::Rc::new(std::cell::RefCell::new(result)),
                };
                self.with_runtime_services(|logic, services| {
                    mindustry::core::net_server::fire_network_event(logic, services, &mut event)
                })?;
                self.menus.menu_builder_choose(
                    self.logic.players.resolve_handle_mut(&handle),
                    menu_id,
                    &mut event.result.borrow_mut(),
                );
                Ok(())
            }
            RpcId::ClientPlanSnapshot => self.net_server.client_plan_snapshot(
                &self.network,
                &mut self.logic,
                connection,
                packet,
                &self.content,
            ),
            RpcId::ClientSnapshot => self.with_runtime_services(|logic, services| {
                let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                    state: &mut logic.state,
                    paths: &mut logic.pathfinder,
                    fog: &mut logic.fog,
                    players: &mut logic.players,
                    effects: &mut logic.effects,
                    spawner: &mut logic.spawner,
                    unit_physics: &mut logic.physics,
                    services,
                };
                mindustry::net::client_snapshot::read_client_snapshot(
                    &mut frame,
                    &mut logic.world,
                    &mut logic.units,
                    &logic.weather.definitions,
                    connection,
                    packet,
                )
            }),
            RpcId::BuildingControlSelect => self.with_runtime_services(|logic, services| {
                let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                    state: &mut logic.state,
                    paths: &mut logic.pathfinder,
                    fog: &mut logic.fog,
                    players: &mut logic.players,
                    effects: &mut logic.effects,
                    spawner: &mut logic.spawner,
                    unit_physics: &mut logic.physics,
                    services,
                };
                mindustry::net::building_control_calls::read_call(
                    &mut frame,
                    &mut logic.world,
                    &mut logic.units,
                    &mut logic.combat,
                    Some(connection),
                    packet,
                    None,
                )
            }),
            id if mindustry::net::payload_calls::handles(id) => {
                self.with_runtime_services(|logic, services| {
                    let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        effects: &mut logic.effects,
                        spawner: &mut logic.spawner,
                        unit_physics: &mut logic.physics,
                        services,
                    };
                    mindustry::net::payload_calls::read_call(
                        &mut frame,
                        &mut logic.world,
                        &mut logic.units,
                        &mut logic.combat,
                        Some(connection),
                        packet,
                    )
                })
            }
            id if mindustry::net::input_calls::handles(id) => {
                self.with_runtime_services(|logic, services| {
                    let weathers = &logic.weather.definitions;
                    let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        effects: &mut logic.effects,
                        spawner: &mut logic.spawner,
                        unit_physics: &mut logic.physics,
                        services,
                    };
                    // The generated reader resolves the connection's actual player,
                    // executes the original body, and performs its one forward.
                    mindustry::net::input_calls::read_input_call(
                        &mut frame,
                        &mut logic.world,
                        &mut logic.units,
                        &mut logic.combat,
                        Some(connection),
                        packet,
                        &|key, world, units, frame| {
                            use mindustry::ctype::ContentType;
                            let content = match key.content_type {
                                ContentType::Block => &world.block(key.id).content,
                                ContentType::Item => &world.items[key.id as usize].unlockable,
                                ContentType::Liquid => &world.liquids[key.id as usize].unlockable,
                                ContentType::Unit => &units.unit_type(key.id).unlockable,
                                ContentType::Status => {
                                    &units.status_effects[key.id as usize].unlockable
                                }
                                ContentType::Weather => &weathers[key.id as usize].unlockable,
                                ContentType::Planet => {
                                    &frame.services.planets[key.id as usize].unlockable
                                }
                                ContentType::Sector => {
                                    &frame.services.presets[key.id as usize].unlockable
                                }
                                ContentType::Team => {
                                    return Ok(frame
                                        .services
                                        .registry
                                        .team_entry(key.id)
                                        .ok_or_else(|| {
                                            io::Error::new(
                                                io::ErrorKind::InvalidData,
                                                "Missing TeamEntry owner",
                                            )
                                        })?
                                        .tech_node
                                        .is_some());
                                }
                                _ => unreachable!(
                                    "TypeIO validates UnlockableContent before tech-node lookup"
                                ),
                            };
                            Ok(content.tech_node.is_some())
                        },
                    )
                })
            }
            RpcId::AdminRequest => {
                let (target, action, params) =
                    mindustry::core::net_server::NetServer::read_admin_request(
                        packet,
                        &self.logic,
                        &self.content,
                        &self.planets,
                        &self.sector_presets,
                    )?;
                let actor = self.rpc_player(connection);
                self.with_runtime_services(|logic, services| {
                    mindustry::core::net_server::NetServer::admin_request(
                        logic, services, actor, target, action, &params,
                    )
                })?;
                Ok(())
            }
            RpcId::PingLocation => {
                let (x, y, text) = packet.read(|input| {
                    Ok((
                        input.read_f32()?,
                        input.read_f32()?,
                        mindustry::io::type_io::read_string(input)?,
                    ))
                })?;
                let actor = self.rpc_player(connection);
                self.net_server.ping_location(
                    &mut self.network,
                    &mut self.logic,
                    Some(&actor),
                    None,
                    x,
                    y,
                    text.as_deref(),
                    &self.settings,
                )?;
                let packet = mindustry::net::rpc::RpcPacket::new(RpcId::PingLocation, |output| {
                    output.write_i32(actor.id())?;
                    output.write_f32(x)?;
                    output.write_f32(y)?;
                    mindustry::io::type_io::write_string(output, text.as_deref())
                })?;
                self.network.forward_rpc(connection, &packet)
            }
            RpcId::SetPlayerTeamEditor => {
                let team = packet.read(|input| input.read_u8())?;
                let player = self.rpc_player(connection);
                if self.logic.state.is_editor() {
                    self.logic.players.resolve_handle_mut(&player).set_team(
                        team,
                        &mut self.logic.world,
                        &mut self.logic.units,
                    );
                }
                self.network.forward_rpc(
                    connection,
                    &mindustry::net::rpc::RpcPacket::new(RpcId::SetPlayerTeamEditor, |out| {
                        out.write_i32(player.id())?;
                        out.write_u8(team)
                    })?,
                )
            }
            _ => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "Server canonical RPC body is not connected: {}",
                    packet.schema().signature
                ),
            )),
        }
    }
    fn with_world_writer<T>(
        &mut self,
        run: impl FnOnce(
            &mut mindustry::core::net_server::NetServer,
            &mut Net,
            &mut Logic,
            &DataAssetCache,
            &mut dyn FnMut(&mut Logic, mindustry::entities::entity_pool::EntityHandle, &mut dyn io::Write) -> io::Result<()>,
        ) -> io::Result<T>,
    ) -> io::Result<T> {
        let entity_mapping = std::collections::BTreeMap::new();
        let unlocked = |logic: &Logic, key| {
            mindustry::content::runtime_context::unlocked_with_tech_node_registry(
                logic,
                &self.planets,
                &self.sector_presets,
                &self.content,
                key,
            )
        };
        let mut context = mindustry::io::network_io::NetworkWriteContext {
            registry: &self.content,
            asset_cache: &self.asset_cache,
            custom_chunks: &mut self.custom_chunks,
            entity_mapping: &entity_mapping,
            player_units: &self.player_units,
            unlocked_with_tech_node: &unlocked,
        };
        let mut writer = |logic: &mut Logic, player, output: &mut dyn io::Write| {
            mindustry::io::network_io::write_world(logic, player, output, &mut context)
        };
        run(
            &mut self.net_server,
            &mut self.network,
            &mut self.logic,
            &self.asset_cache,
            &mut writer,
        )
    }
    pub fn update_logic(&mut self, delta: f32) -> io::Result<()> {
        self.with_runtime_services(|logic, services| {
            logic.update_simulation(delta, services, None)?;
            crate::headless_effects::finish_frame(logic);
            Ok(())
        })
    }
    pub fn pump_script_events(&mut self) -> io::Result<()> {
        // Retire only the events consumed by this pump. Script listeners can
        // enqueue additional work while the previous batch is dispatched.
        self.with_runtime_services(|logic, services| logic.flush_script_events(services))
    }
    pub fn run_script_console(&mut self, source: &str) -> String {
        let mut cursor = 0;
        let mut host = mindustry::modding::script_host::GameHost::new(
            &mut self.logic,
            &self.content,
            &mut self.planets.all,
            &mut self.settings,
            &self.script_bundle,
            Some(&mut self.network),
            None,
            true,
            self.scripts.event_hub(),
            &mut cursor,
        ).with_net_server(&mut self.net_server);
        self.scripts.run_console_with_runtime(source, &mut host)
    }
    pub fn set_state(&mut self, state: mindustry::game::State) -> io::Result<()> {
        self.with_runtime_services(|logic, services| logic.set_state(state, services))
    }
    pub fn with_runtime_services<T>(
        &mut self,
        action: impl FnOnce(
            &mut Logic,
            &mut mindustry::core::runtime_context::RuntimeServices<'_>,
        ) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut services = mindustry::core::runtime_context::RuntimeServices {
            announcements: None,
            announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                bundle: &self.script_bundle,
                icons: &self.icons,
            }),
            events: self.simulation_events.clone(),
            script_runtime: Some(&mut self.scripts),
            script_bundle: Some(&self.script_bundle),
            net: &mut self.network,
            net_server: &mut self.net_server,
            net_client: None,
            planets: &mut self.planets.all,
            presets: &self.sector_presets.all,
            universe: &mut self.universe,
            registry: &self.content,
            settings: &mut self.settings,
            service: None,
            achievement: mindustry::service::AchievementContext {
                console_shown: false,
                username: &self.username,
            },
            regions: None,
            blocks: None,
            fog_renderer: None,
            minimap: None,
            player_units: &mut self.player_units,
            local_player_id: None,
            command_selection: None,
            headless: true,
            effect_viewport: None,
        };
        action(&mut self.logic, &mut services)
    }
    pub fn update_snapshots(&mut self) -> io::Result<()> {
        let frames_per_second = self.graphics.frames_per_second();
        self.with_runtime_services(|logic, services| {
            mindustry::core::net_server::NetServer::update_snapshots(
                logic,
                services,
                frames_per_second,
                None,
            )
        })
    }
    pub fn reset_game(&mut self) -> io::Result<()> {
        self.with_save_runtime(false, |runtime| runtime.reset_game())
    }
    pub fn reload_map(&mut self, map: Map, mode: Gamemode) -> io::Result<()> {
        let mut reloader = mindustry::net::world_reloader::WorldReloader::new();
        if self.with_runtime_services(|logic, services| {
            reloader.begin_pre_reset_with_services(logic, services)
        })? {
            self.reset_game()?;
            reloader.begin_post_reset(&mut self.network)?;
        }
        self.load_map_world(&map, mode)?;
        // ServerControl.play uses the Map left by the loader, not necessarily
        // the one selected before WorldReloader.begin().
        let loaded = self.logic.state.map.clone();
        self.play_map(&loaded, mode)?;
        self.with_world_writer(|server, net, logic, _, writer| {
            reloader.end(net, server, logic, writer)
        })
    }
    pub fn send_message(&mut self, message: &str) -> io::Result<()> {
        let packet = mindustry::net::rpc::RpcPacket::new(
            mindustry::net::rpc_schema::RpcId::SendMessage,
            |output| mindustry::io::type_io::write_string(output, Some(message)),
        )?;
        self.network.send_rpc(&packet)
    }
    pub fn send_rules(&mut self) -> io::Result<()> {
        let packet = mindustry::net::rpc::RpcPacket::new(
            mindustry::net::rpc_schema::RpcId::SetRules,
            |output| {
                mindustry::io::type_io::write_rules(
                    output,
                    &self.logic.state.rules,
                    &self.content,
                    &self.logic.world.blocks,
                )
            },
        )?;
        self.network.send_rpc(&packet)
    }
    pub fn load_map(&mut self, map: Map, mode: Gamemode) -> io::Result<()> {
        self.load_map_world(&map, mode)?;
        // The host command always applies the originally selected Map.
        self.play_map(&map, mode)
    }
    // Source: core/src/mindustry/core/World.java (loadMap)
    fn load_map_world(&mut self, map: &Map, mode: Gamemode) -> io::Result<()> {
        // World.loadMap(map, map.applyRules(mode)) evaluates the mode before
        // calling a custom loader, including its writes to the live TeamRules.
        map.apply_rules(mode, &self.content, &mut self.waves, &mut self.logic.state.rules.teams)
            .map_err(io::Error::other)?;
        if let Some(loader) = self.logic.world.map_loader(map) {
            self.with_save_runtime(true, |runtime| loader(runtime))?;
        } else {
            if let Err(error) = self.with_save_runtime(true, |runtime| {
                runtime.load_with_filter(map, &mut apply_map_filters)
            }) {
                // World catches SaveIO failures before assigning state.map. The
                // headless path does not mark these as a coreless map.
                log::error!("{error}");
                self.logic.world.set_generating(false);
                return Ok(());
            }
            self.logic.state.map = map.clone();
            let active = self
                .logic
                .state
                .teams
                .get_active(&self.logic.state.rules)
                .to_vec();
            let invalid = !active
                .into_iter()
                .any(|team| !self.logic.state.teams.cores(team).is_empty());
            self.logic.world.set_invalid_map(invalid);
            if invalid {
                return Err(io::Error::other(MapException::new(map.clone(), "Map has no cores!")));
            }
        }
        Ok(())
    }
    fn play_map(&mut self, map: &Map, mode: Gamemode) -> io::Result<()> {
        self.logic.state.rules = map
            .apply_rules(mode, &self.content, &mut self.waves, &mut self.logic.state.rules.teams)
            .map_err(io::Error::other)?;
        self.logic.state.rules.objectives.bind_texture_buildings(&self.logic.world);
        self.with_save_runtime(true, |runtime| runtime.fire_rules_load(false))?;
        let rules_file = self.data_directory.join("rules.hjson");
        self.with_runtime_services(|logic, services| {
            logic.play_with(services, |logic, services| {
                let applied = crate::rule_file::read(&rules_file)
                    .and_then(|fields| {
                        logic
                            .state
                            .rules
                            .read_json_fields(&fields.into(), services.registry)
                            .map_err(io::Error::other)
                    });
                if let Err(error) = applied {
                    log::error!("Error applying custom rules, proceeding without them. {error}");
                }
                logic.state.rules.objectives.bind_texture_buildings(&logic.world);
                logic.units.rules = logic.state.rules.clone();
                Ok(())
            })
        })
    }
    pub fn save_game(
        &mut self,
        file: &Path,
        options: &mindustry::io::SaveOptions,
    ) -> io::Result<()> {
        self.with_save_runtime(false, |runtime| runtime.save_file(file, options))
    }
    pub fn load_save(&mut self, file: &Path) -> io::Result<()> {
        self.with_save_runtime(false, |runtime| runtime.load_file(file))
    }
    pub fn load_editor_map(&mut self, index: usize) -> io::Result<()> {
        self.with_save_runtime(false, |runtime| {
            let maps = runtime.maps;
            runtime.load_editor_file(&maps[index].file)
        })
    }
    pub fn write_editor_map(&mut self, index: usize) -> io::Result<()> {
        use mindustry::game::saves::SaveBackend;
        self.with_save_runtime(false, |runtime| {
            let maps = runtime.maps;
            let map = &maps[index];
            runtime.write(&map.file, &mindustry::io::SaveOptions {
                embed_assets: true,
                extra_tags: Some(map.tags.iter().map(|(k, v)| (k.clone(), v.clone())).collect()),
            })
        })
    }
    fn with_save_runtime<T>(
        &mut self,
        is_map: bool,
        run: impl FnOnce(
            &mut mindustry::io::save_runtime::SaveRuntime<
                '_,
                crate::save_hooks::ServerSaveHooks<'_>,
            >,
        ) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut hooks = crate::save_hooks::ServerSaveHooks {
            announcement_text: mindustry::ui::announcements::AnnouncementText {
                bundle: &self.script_bundle,
                icons: &self.icons,
            },
            tree: &self.tree,
            planets: &mut self.planets,
            presets: &mut self.sector_presets,
            settings: &mut self.settings,
            scripts: &mut self.scripts,
            bus: &self.events,
            rules_load: &mut self.rules_load,
            data_patch_load: &mut self.data_patch_load,
            auto_paused: &mut self.auto_paused,
            autosave_count: &mut self.autosave_count,
            net: &mut self.network,
            net_server: &mut self.net_server,
            universe: &mut self.universe,
            simulation_events: self.simulation_events.clone(),
            player_units: &mut self.player_units,
            username: &self.username,
        };
        let entity_mapping = std::collections::BTreeMap::new();
        let mods = self.mods.mod_strings();
        let mut runtime = mindustry::io::save_runtime::SaveRuntime {
            logic: &mut self.logic,
            registry: &mut self.content,
            waves: &mut self.waves,
            asset_runtime: None,
            asset_cache: &mut self.asset_cache,
            maps: &self.maps.all,
            custom_map_directory: &self.maps.custom_directory,
            client: None,
            hooks: &mut hooks,
            custom_chunks: &mut self.custom_chunks,
            entity_mapping: &entity_mapping,
            build: self.version.build,
            mods: &mods,
            sector_preset_name: None,
            context_sector: None,
            is_map,
            finish_map_load: true,
        };
        run(&mut runtime)
    }
    pub fn reload_assets(&mut self) -> io::Result<Vec<String>> {
        let mut messages = Vec::new();
        let directory = self.data_directory.join("assets");
        let old = self.data_directory.join("patches");
        if old.exists() {
            messages.push("[W] Note: Patches are now placed in assets/patches. Any files contained in that directory have been automatically moved.".into());
            let destination = directory.join("patches");
            fs::create_dir_all(&destination)?;
            for entry in fs::read_dir(&old)? {
                let entry = entry?;
                let mut target = destination.join(entry.file_name());
                if target.exists() && !target.is_dir() {
                    target = destination.join(format!(
                        "copied_patch_{}",
                        entry.file_name().to_string_lossy()
                    ));
                }
                if entry.file_type()?.is_dir() {
                    copy_directory(&entry.path(), &target)?;
                } else {
                    fs::copy(entry.path(), target)?;
                }
            }
            fs::remove_dir_all(old)?;
        }
        let mut assets = Vec::new();
        for kind in DataAssetType::ALL {
            let folder = directory.join(kind.folder());
            fs::create_dir_all(&folder)?;
            if kind == DataAssetType::Content {
                for content_type in ContentAsset::LOADABLE_CONTENT {
                    let subfolder = folder.join(content_type.folder_name());
                    fs::create_dir_all(&subfolder)?;
                    for file in files_recursive(&subfolder)? {
                        if file
                            .extension()
                            .and_then(|value| value.to_str())
                            .is_some_and(|value| {
                                kind.extensions().contains(&value.to_lowercase().as_str())
                            })
                        {
                            let mut asset = ContentAsset::default();
                            let result = asset.read_override(
                                &format!(
                                    "server-assets/{}",
                                    file.strip_prefix(&subfolder)
                                        .unwrap()
                                        .to_string_lossy()
                                        .replace('\\', "/")
                                ),
                                &file,
                                content_type,
                            );
                            match result {
                                Ok(()) => assets.push(Asset::Content(asset)),
                                Err(error) => messages.push(format!(
                                    "[E] Error loading content asset: {}: {error}", file.display()
                                )),
                            }
                        }
                    }
                }
            } else {
                for file in files_recursive(&folder)? {
                    if file
                        .extension()
                        .and_then(|value| value.to_str())
                        .is_some_and(|value| {
                            kind.extensions().contains(&value.to_lowercase().as_str())
                        })
                    {
                        let path = format!(
                            "server-assets/{}",
                            file.strip_prefix(&folder)
                                .unwrap()
                                .to_string_lossy()
                                .replace('\\', "/")
                        );
                        let mut asset = kind.create();
                        let result = match &mut asset {
                            Asset::Patch(value) => value.read_override(&path, &file),
                            other => other.base_mut().read_override(
                                &path,
                                file.clone(),
                                &mut self.asset_cache,
                            ),
                        };
                        match result {
                            Ok(()) => assets.push(asset),
                            Err(error) => messages.push(format!(
                                "[E] Error loading data asset: {}: {error}", file.display()
                            )),
                        }
                    }
                }
            }
        }
        assets.sort_by(Asset::compare_to);
        if !assets.is_empty() {
            messages.push(format!("Loaded {} data asset files.", assets.len()));
            if assets.iter().filter(|asset| !asset.base().is_always_embedded()).count()
                >= i16::MAX as usize
            {
                messages.push("[E] Warning: You have more than 32k asset files, which is above the maximum limit. Clients will not be able to connect.".into());
            }
        }
        self.data_assets.replace(assets);
        Ok(messages)
    }
}
fn report_mod_load(report: mindustry::modding::mods::ModLoadReport) -> Vec<String> {
    let mut output: Vec<_> = report.warnings.into_iter()
        .map(|warning| format!("[W] {warning}"))
        .collect();
    output.extend(
        report
            .failures
            .into_iter()
            .map(|failure| format!("[E] {}: {}", failure.file.display(), failure.message)),
    );
    output
}
fn copy_directory(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_directory(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
pub fn files_recursive(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            files.extend(files_recursive(&entry.path())?);
        } else {
            files.push(entry.path());
        }
    }
    Ok(files)
}

fn apply_map_filters(
    map: &Map,
    logic: &mut Logic,
    registry: &ContentRegistry,
    hooks: &mut crate::save_hooks::ServerSaveHooks<'_>,
    resources: mindustry::io::save_runtime::MapRuntimeResources<'_>,
) -> io::Result<()> {
    use mindustry::io::save_runtime::SaveRuntimeHooks;
    hooks.with_runtime_services(logic, registry, resources, &mut |logic, services| {
        let default_team = logic.state.rules.default_team;
        let wave_team = logic.state.rules.wave_team;
        let mut frame = mindustry::core::runtime_context::UnitFrameContext {
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services,
        };
        map.apply_filters(
            &mut logic.world,
            &mut logic.combat,
            &mut mindustry::entities::UnitCombatAccess::new(&mut logic.units),
            &mut frame,
            registry,
            default_team,
            wave_team,
            |filter, world, combat, access, frame| {
                mindustry::world::blocks::logic::runtime::LogicRuntime::run_map_filter(
                    filter,
                    world,
                    &mut *access.world,
                    combat,
                    mindustry::core::logic::ScriptFrame {
                        weather: &mut logic.weather,
                        time: &logic.time,
                        events: &mut logic.events,
                        mouse_world: logic.script_mouse_world,
                    },
                    frame,
                    1.0,
                )
                .map(|_| ())
                .map_err(|error| error.to_string())
            },
        )
        .map_err(io::Error::other)
    })
}
