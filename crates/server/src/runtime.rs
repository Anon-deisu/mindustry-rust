// Source: server/src/mindustry/server/ServerLauncher.java
// Source: server/src/mindustry/server/ServerControl.java
use crate::{
    config,
    maps::{Maps, ShuffleMode},
};
use mindustry::{
    arc::settings::{SettingValue, Settings},
    content::{ContentRegistry, Planets, SectorPresets},
    core::{ContentLoader, Logic, Version},
    game::{Gamemode, Rules, Waves},
    maps::Map,
    modding::{
        data::{Asset, AssetRef, AssetSeq, ContentAsset, DataAssetType},
        data_asset_cache::DataAssetCache,
    },
    net::{
        Host, Net, NetEvent,
        administration::Administration,
        arc_net_provider::{ArcNetProvider, DisconnectReason},
    },
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

pub struct ServerRuntime {
    pub logic: Logic,
    pub content: ContentRegistry,
    pub planets: Planets,
    pub sector_presets: SectorPresets,
    pub settings: Settings,
    pub net_server: mindustry::core::net_server::NetServer,
    pub network: Net,
    pub menus: mindustry::ui::menus::Menus,
    pub maps: Maps,
    pub waves: Waves,
    pub version: Version,
    pub data_directory: PathBuf,
    pub asset_cache: DataAssetCache,
    pub data_assets: AssetSeq,
    pub tree: mindustry::content::TechTree,
    pub custom_chunks: mindustry::io::save_runtime::CustomChunks,
    pub events: mindustry::arc::events::Events<crate::save_hooks::ServerSaveEventContext>,
    pub mods: mindustry::modding::mods::Mods,
    pub scripts: mindustry::modding::scripts::Scripts,
    pub script_events: mindustry::modding::console_event_host::ScriptEventRegistry,
    pub file_tree: mindustry::core::FileTree,
    pub initial_messages: Vec<String>,
    pub map_random: mindustry::arc::math::Rand,
    pub universe: mindustry::game::Universe,
    pub simulation_events: mindustry::core::simulation_events::SimulationEventBus,
    pub username: String,
    pub player_units: mindustry::core::runtime_context::RuntimePlayerUnitResolver,
    pub frames_per_second: i32,
    pub network_messages: Vec<String>,
    pub auto_paused: bool,
    pub icons: mindustry::ui::fonts::ContentIcons,
    pub bundle: mindustry::ui::Bundle,
    pub system_locale: String,
    pub autosave_count: mindustry::arc::util::Interval,
}
impl ServerRuntime {
    pub fn initialize(
        data_directory: PathBuf,
        assets: PathBuf,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        for folder in ["maps", "saves", "logs", "mods", "assets", "asset-cache"] {
            fs::create_dir_all(data_directory.join(folder))?;
        }
        let mut settings = Settings::new();
        settings.set_data_directory(&data_directory);
        config::install(&mut settings);
        for (key, value) in [
            ("bans", ""),
            ("admins", ""),
            ("shufflemode", "custom"),
            ("lastServerMode", "survival"),
        ] {
            settings.defaults(key, SettingValue::String(value.into()));
        }
        settings.defaults("playerlimit", SettingValue::Int(30));
        settings.defaults("locale", SettingValue::String("default".into()));
        settings.load()?;
        let version = Version::current();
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
        let mut file_tree = mindustry::core::FileTree::new(Some(assets.clone()));
        mods.build_files(&mut file_tree)?;
        mindustry::ui::Ui::load_colors();
        let icons = mindustry::ui::fonts::ContentIcons::load_headless(&fs::read_to_string(
            file_tree.get("icons/icons.properties"),
        )?)
        .map_err(io::Error::other)?;
        for team in mindustry::game::Team::base_teams() {
            team.set_emoji(icons.unicode_str(&team.name).to_owned());
        }
        let admins = Administration::load(&settings)?;
        let mut loader = ContentLoader::new();
        let base = loader.create_base_content()?;
        let mut planets = base.planets;
        let mut sector_presets = SectorPresets::load(
            &mut loader.registry,
            &mut planets.all,
            Some(&assets),
            version.build,
            None,
        )?;
        let mut logic = Logic::new(
            base.world,
            base.statuses,
            base.unit_types,
            base.combat,
            loader.registry.count(mindustry::ctype::ContentType::Unit),
            &loader.registry,
        );
        logic.units.headless = true;
        logic.weather.definitions = loader.weather_defs;
        mindustry::content::Blocks::load_turrets(
            &mut logic.world,
            &mut logic.combat,
            &mut logic.units,
            &mut loader.registry,
        )?;
        mindustry::content::Fx::load(&mut logic.effects);
        mindustry::world::blocks::power::VariableReactor::register_effect(&mut logic.effects);
        logic.world.processors.globals.logic_fx = logic.effects.logic_fx.clone();
        mindustry::content::UnitTypes::load_effects(&mut logic.effects);
        mindustry::content::Blocks::load_effects(&mut logic.effects, &logic.world.liquids);
        let mut tree = mindustry::content::runtime_context::load_tech_tree(
            &mut logic,
            &mut planets,
            &mut sector_presets,
            &mut settings,
            None,
            &base.serpulo_items,
        );
        let mut universe = mindustry::game::Universe::new(&settings, logic.world.items.len());
        let simulation_events = mindustry::core::simulation_events::SimulationEventBus::new();
        mindustry::core::simulation_events::register_tile_lifecycle(&simulation_events);
        mindustry::core::simulation_events::register_universe_sector_capture(&simulation_events);
        mindustry::world::blocks::campaign::landing_runtime::register_reset_listener(&simulation_events);
        mindustry::core::simulation_events::register_logic_play(&simulation_events);
        mindustry::core::simulation_events::register_logic_block_destroyed_ghost(&simulation_events);
        mindustry::core::simulation_events::register_logic_block_built(&simulation_events);
        mindustry::core::simulation_events::register_logic_world_loaded(&simulation_events);
        mindustry::core::simulation_events::register_logic_unlock(&simulation_events);
        mindustry::core::simulation_events::register_logic_wave(&simulation_events);
        mindustry::core::simulation_events::register_logic_game_over(&simulation_events);
        mindustry::core::campaign_capture::register(&simulation_events);
        mindustry::game::team_cleanup_events::register(&simulation_events);
        mindustry::core::simulation_events::register_logic_block_destroyed_stats(&simulation_events);
        mindustry::core::simulation_events::register_logic_unit_destroyed(&simulation_events);
        mindustry::core::simulation_events::register_logic_unit_created(&simulation_events);
        let username = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" })?;
        let mut net_server = mindustry::core::net_server::NetServer::new(admins, true);
        let mut network = Net::new(ArcNetProvider::new());
        let mut player_units = mindustry::core::runtime_context::RuntimePlayerUnitResolver;
        let bundle = mindustry::ui::Bundle::default();
        let system_locale = mindustry::core::system_locale::system_locale();
        let mut scripts = mindustry::modding::scripts::Scripts::new()?;
        let menus = mindustry::ui::menus::Menus::default();
        let script_events = mindustry::modding::console_event_host::ScriptEventRegistry::default();
        script_events.bind_engine(scripts.engine());
        script_events.bind_menus(menus.clone());
        {
            let script_tree = std::cell::RefCell::new(&mut tree);
            let declared_sounds = logic.declared_sounds.clone();
            let mut sound = mindustry::audio::playback::SilentSoundPlayback::new(&declared_sounds, true);
            let mut services = mindustry::core::runtime_context::RuntimeServices {
                script_events: script_events.clone(),
                script_tech_tree: &script_tree,
                script_mouse_world: (0.0, 0.0),
                sound: Some(&mut sound),
                marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Headless,
                marker_graphics: None,
                logic_text: mindustry::logic::message_runtime::LogicText {
                    bundle: &bundle, icons: &icons,
                    system_language: system_locale.split('_').next().unwrap(), mobile: false,
                },
                announcements: None,
                placement: None,
                announcement_text: None,
                events: simulation_events.clone(),
                net: &mut network,
                net_server: &mut net_server,
                net_client: None,
                planets: &mut planets.all,
                presets: &sector_presets.all,
                universe: &mut universe,
                schematics: None,
                schematic_errors: None,
                registry: &loader.registry,
                settings: &mut settings,
                service: None,
                achievement: mindustry::service::AchievementContext {
                    console_shown: false, username: &username,
                },
                regions: None,
                blocks: None,
                fog_renderer: None,
                minimap: None,
                player_units: &mut player_units,
                local_player_id: None,
                command_selection: None,
                cutscene: None,
                headless: true,
                effect_viewport: None,
            };
            let mut host = mindustry::modding::console_host::ConsoleRuntime {
                logic: &mut logic, services: &mut services, mouse_world: (0.0, 0.0),
            };
            initial_messages.extend(report_mod_load(scripts.load_mods_with_runtime(&mods, &mut host)?));
        }
        let mut waves = Waves::default();
        let mut campaign = mindustry::modding::planet_content::ModCampaignContent {
            planets: &mut planets,
            presets: &mut sector_presets,
            tree: &file_tree,
            build: version.build,
        };
        let mut content_report = mods.prepare_campaign_content_with_bundle(
            &mut logic.world,
            Some(&mut logic.units),
            &mut logic.weather,
            Some(&mut campaign),
            &mut waves,
            &mut loader.registry,
            None,
            &mut logic.combat,
            &mut logic.effects,
            &logic.declared_sounds,
            true,
        )?;
        let initialized = mods.initialize_content(&mut logic.world, Some(&mut logic.units), &mut loader.registry)?;
        content_report.failures.extend(initialized.failures);
        content_report.warnings.extend(initialized.warnings);
        initial_messages.extend(report_mod_load(content_report));
        if mods.has_content_errors() {
            return Err(format!(
                "Error loading mod content:\n{}\nThe server will now exit.",
                initial_messages.join("\n")
            )
            .into());
        }
        for log in scripts.take_logs()? {
            initial_messages.push(format!("[{}] {}: {}", log.level, log.source, log.message));
        }
        {
            let mut context = mindustry::content::runtime_context::RuntimeTechContext {
                world: &mut logic.world,
                units: &mut logic.units,
                weathers: &mut logic.weather.definitions,
                planets: &mut planets,
                presets: &mut sector_presets,
                settings: &mut settings,
                bundle: None,
            };
            initial_messages.extend(report_mod_load(mods.finish_research(
                &mut tree,
                &mut context,
                &loader.registry,
            )));
        }
        if mods.has_content_errors() {
            return Err(format!(
                "Error loading mod research:\n{}\nThe server will now exit.",
                initial_messages.join("\n")
            )
            .into());
        }
        mindustry::content::runtime_context::initialize_progression(
            &mut logic,
            &loader.registry,
            &mut planets,
            &mut sector_presets,
            &mut settings,
            None,
            &tree,
        )?;
        let logic_ids = assets.join("logicids.dat");
        if logic_ids.exists() {
            if let Err(error) = fs::File::open(&logic_ids).and_then(|reader| {
                logic.world.processors.globals.load_logic_ids(
                    reader, &loader.registry, &logic.world.blocks,
                )
            }) {
                initial_messages.push(format!("[E] Error reading logic ID mapping: {error}"));
            }
        }
        let mut maps = Maps {
            all: Vec::new(),
            shuffle: ShuffleMode::parse(settings.get_string("shufflemode").unwrap())
                .unwrap_or(ShuffleMode::All),
            next_override: None,
            modded: Default::default(),
            builtin_directory: assets.join("maps/default"),
            custom_directory: data_directory.join("maps"),
        };
        initial_messages.extend(maps.reload(version.build, &mods)?);
        let mut asset_cache = DataAssetCache::new(data_directory.join("asset-cache"));
        asset_cache.load()?;
        let mut runtime = Self {
            logic,
            content: loader.registry,
            planets,
            sector_presets,
            settings,
            net_server,
            network,
            menus,
            maps,
            waves,
            version,
            data_directory,
            asset_cache,
            data_assets: AssetSeq::new(Vec::new()),
            tree,
            custom_chunks: Default::default(),
            events: crate::save_hooks::event_bus(),
            mods,
            scripts,
            script_events,
            file_tree,
            initial_messages,
            map_random: mindustry::arc::math::Rand::new(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos() as i64,
            ),
            universe,
            simulation_events,
            username,
            player_units,
            frames_per_second: 0,
            network_messages: Vec::new(),
            auto_paused: false,
            icons,
            bundle,
            system_locale,
            autosave_count: mindustry::arc::util::Interval::default(),
        };
        register_data_patch_listener(&runtime.simulation_events, runtime.data_assets.clone());
        runtime.reload_assets()?;
        Ok(runtime)
    }
    pub fn server_loaded(&mut self) -> io::Result<()> {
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
            &mut mindustry::game::event_type::ServerLoadEvent::new(),
        )
    }
    pub fn host_descriptor(&self) -> Host {
        Host {
            name: self.settings.get_string("servername").unwrap().into(),
            address: String::new(),
            map_name: self.logic.state.map.name().into(),
            description: self.settings.get_string("desc").unwrap().into(),
            wave: self.logic.state.wave,
            players: self.settings.get_int_or(
                "totalPlayers",
                self.logic.players.player_group.size() as i32,
            ),
            player_limit: self.settings.get_int("playerlimit"),
            version: self.version.build,
            version_type: self.version.kind.clone(),
            mode: self.logic.state.rules.borrow().mode(),
            mode_name: self.logic.state.rules.borrow().mode_name.clone(),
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
    pub fn update_network(&mut self) -> io::Result<Vec<String>> {
        let mut messages = Vec::new();
        self.net_server
            .update_transport_settings(&mut self.network, &self.settings);
        // Arc's headless TaskQueue runs one batch before Logic and NetServer.
        let mut next = self.network.poll_next()?;
        while let Some(event) = next {
            match event {
                NetEvent::Connected {
                    connection: id,
                    address,
                    ..
                } => {
                    if self
                        .net_server
                        .admins
                        .is_dos_blacklisted(&address.ip().to_string())
                    {
                        self.network
                            .provider
                            .disconnect(id, DisconnectReason::Closed)?;
                    } else {
                        self.with_runtime_services(|logic, services| {
                            mindustry::core::net_server::NetServer::connection_opened(logic, services, id)
                        })?;
                    }
                }
                NetEvent::ConnectPacket {
                    connection: id,
                    packet,
                } => {
                    let version = self.version.clone();
                    let mods = self.mods.mod_strings();
                    if let Some(player) = self.with_runtime_services(|logic, services| {
                        mindustry::core::net_server::NetServer::receive_connect_packet(logic, services, id,
                            packet, &version, &mods)
                    })?
                    {
                        let player = self.logic.players.player(player).reference.clone();
                        self.with_world_writer(|server, net, logic, _, writer| {
                            server.send_world_and_assets(net, logic, id, writer)
                        })?;
                        self.with_runtime_services(|logic, services| {
                            mindustry::core::net_server::NetServer::player_connected(
                                logic, services, &player,
                            )
                        })?;
                    }
                }
                NetEvent::ProtocolError { error, .. } => messages.push(error.to_string()),
                NetEvent::DosBlacklisted {
                    connection,
                    addresses,
                } => {
                    self.net_server.blacklist_packet_spam(&addresses);
                    messages.push(format!("Connection {connection} exceeded packetSpamLimit; blacklisted addresses: {}", addresses.join(", ")));
                }
                NetEvent::Disconnected { connection, reason, .. } => {
                    let session = self.network.connections.reference(connection);
                    let leaving = {
                        let session = session.borrow();
                        session.player.filter(|_| !session.has_disconnected)
                    };
                    if let Some(id) = leaving {
                        // NetServer.onDisconnect fires PlayerLeave before removal, even while paused.
                        if session.borrow().has_connected {
                            let player = self.logic.players.player(id).reference.clone();
                            self.fire_round_event(&mut mindustry::game::event_type::PlayerLeave::new(player))?;
                        }
                        if self.settings.get_bool("showConnectMessages") {
                            self.network_messages.push(format!(
                                "{} has disconnected. [{}] ({})",
                                self.logic.players.player(id).plain_name(),
                                session.borrow().uuid,
                                reason.as_str()
                            ));
                        }
                    }
                    self.with_runtime_services(|logic, services| {
                        mindustry::core::net_server::NetServer::disconnected(logic, services, connection)
                    })?;
                }
                NetEvent::Rpc { connection, packet } => {
                    let connection = connection.expect("Server packet has a connection");
                    if let Err(error) = self.handle_rpc(connection, &packet) {
                        self.network.handle_server_error(connection, &error)?;
                        messages.push(error.to_string());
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
            next = self.network.poll_server_pending()?;
        }
        messages.append(&mut self.network_messages);
        Ok(messages)
    }
    fn handle_rpc(
        &mut self,
        connection: i32,
        packet: &mindustry::net::rpc::RpcPacket,
    ) -> io::Result<()> {
        use mindustry::net::rpc_schema::RpcId;
        match packet.id {
            id if mindustry::net::custom_packet_calls::handles_server(id) => {
                self.with_runtime_services(|logic, services| {
                    mindustry::net::custom_packet_calls::read_server_packet(
                        logic, services, connection, packet,
                    )
                })
            }
            RpcId::ConnectConfirm => {
                packet.read(|_| Ok(()))?;
                let mut messages = std::mem::take(&mut self.network_messages);
                let result = self.with_runtime_services(|logic, services| {
                    mindustry::core::net_server::NetServer::connect_confirm_with_log(
                        logic, services, connection, Some(&mut messages),
                    )
                });
                self.network_messages = messages;
                result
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
            RpcId::RequestBlockSnapshot => self.net_server.request_block_snapshot(
                &mut self.network,
                &self.logic,
                connection,
                packet,
                &self.content,
            ),
            RpcId::ClientPlanSnapshot => self.net_server.client_plan_snapshot(
                &self.network,
                &mut self.logic,
                connection,
                packet,
                &self.content,
            ),
            RpcId::ClientSnapshot => self.with_runtime_services(|logic, services| {
                let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                    event_owners: mindustry::core::simulation_events::EventOwners::default(),
                    detached_turrets: Vec::new(),
                    weather: &mut logic.weather,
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
                    &mut logic.combat,
                    connection,
                    packet,
                )
            }),
            RpcId::BuildingControlSelect => self.with_runtime_services(|logic, services| {
                let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                    event_owners: mindustry::core::simulation_events::EventOwners::default(),
                    detached_turrets: Vec::new(),
                    weather: &mut logic.weather,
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
                    &mut frame, &mut logic.world, &mut logic.units, &mut logic.combat,
                    Some(connection), packet, None,
                )
            }),
            id if mindustry::net::input_calls::handles(id) => {
                self.with_runtime_services(|logic, services| {
                    let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                        event_owners: mindustry::core::simulation_events::EventOwners::default(),
                        detached_turrets: Vec::new(),
                        weather: &mut logic.weather,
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
                            mindustry::content::runtime_context::read_tech_node(
                                world, units, &frame.weather.definitions, frame.services.planets, frame.services.presets, key,
                            )
                        },
                    )
                })
            }
            RpcId::MenuChoose => {
                let (id, option) =
                    packet.read(|input| Ok((input.read_i32()?, input.read_i32()?)))?;
                let actor = self.network.connections.get(&connection).unwrap().player;
                let Some(actor) = actor else { return Ok(()); };
                let player = self.logic.players.player(actor).reference.clone();
                let mut event = mindustry::game::event_type::MenuOptionChooseEvent::new(
                    player.clone(), id, option,
                );
                let listeners = self.menus.listeners();
                self.fire_menu_event_then(&mut event, |world, units, combat, frame| {
                    mindustry::modding::console_menu_host::dispatch_menu(
                        &listeners, world, units, combat, frame, &player, id, option,
                    )
                })
            }
            RpcId::TextInputResult => {
                let (id, text) = packet.read(|input| {
                    Ok((input.read_i32()?, mindustry::io::type_io::read_string(input)?))
                })?;
                let actor = self.network.connections.get(&connection).unwrap().player;
                let Some(actor) = actor else { return Ok(()); };
                let player = self.logic.players.player(actor).reference.clone();
                let mut event = mindustry::game::event_type::TextInputEvent::new(
                    player.clone(), id, text.clone(),
                );
                let listeners = self.menus.listeners();
                self.fire_menu_event_then(&mut event, |world, units, combat, frame| {
                    mindustry::modding::console_menu_host::dispatch_text(
                        &listeners, world, units, combat, frame, &player, id, text.as_deref(),
                    )
                })
            }
            RpcId::MenuBuilderChoose => {
                let (id, result) = packet.read(|input| {
                    Ok((input.read_i32()?, mindustry::ui::menu_builder::MenuResult::read(input)?))
                })?;
                let actor = self.network.connections.get(&connection).unwrap().player;
                let Some(actor) = actor else { return Ok(()); };
                let player = self.logic.players.player(actor).reference.clone();
                let mut event = mindustry::game::event_type::MenuBuilderOptionChooseEvent::new(
                    player.clone(), id, result.clone(),
                );
                let listeners = self.menus.listeners();
                self.fire_menu_event_then(&mut event, |world, units, combat, frame| {
                    mindustry::modding::console_menu_host::dispatch_builder(
                        &listeners, world, units, combat, frame, &player, id, &result,
                    )
                })
            }
            RpcId::AdminRequest => {
                let (target, action, params) = packet.read(|input| {
                    let target = input.read_i32()?;
                    let action = *mindustry::net::packets::AdminAction::ALL
                        .get(input.read_u8()? as usize)
                        .ok_or_else(|| {
                            io::Error::new(
                                io::ErrorKind::InvalidData,
                                "Unknown AdminAction ordinal",
                            )
                        })?;
                    let params = mindustry::io::type_io::read_object_bound(
                        input,
                        &|key| mindustry::content::runtime_context::read_tech_node(
                            &self.logic.world, &self.logic.units, &self.logic.weather.definitions,
                            &self.planets.all, &self.sector_presets.all, key,
                        ),
                    )?;
                    Ok((target, action, params))
                })?;
                let mut params = params.resolve_blocks(&self.logic.world.blocks, Some);
                mindustry::io::type_io::bind_team_entries(&mut params, &self.logic.world.team_entries)?;
                let params = mindustry::io::type_io::resolve_object_entities(
                    params,
                    &|position| self.logic.world.build_at(position).map(mindustry::world::Building::object_ref),
                    &|id| self.logic.units.unit_ref(id),
                );
                let actor = self.network.connections.get(&connection).unwrap().player.unwrap();
                let target = self
                    .logic
                    .players
                    .players
                    .get(&target)
                    .filter(|player| player.added)
                    .map(|player| player.id);
                self.net_server.admin_request(
                    &mut self.network,
                    &mut self.logic,
                    actor,
                    target,
                    action,
                    &params,
                    |server, net, logic| {
                        let script_tree = std::cell::RefCell::new(&mut self.tree);
                        let declared_sounds = logic.declared_sounds.clone();
                        let mut sound = mindustry::audio::playback::SilentSoundPlayback::new(
                            &declared_sounds, true,
                        );
                        let mut services = mindustry::core::runtime_context::RuntimeServices {
                            sound: Some(&mut sound),
            marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Headless,
            marker_graphics: None,
            logic_text: mindustry::logic::message_runtime::LogicText {
                bundle: &self.bundle, icons: &self.icons,
                system_language: self.system_locale.split('_').next().unwrap(), mobile: false,
            },
            announcements: None,
            placement: None,
            announcement_text: None,
                            events: self.simulation_events.clone(),
                            script_events: self.script_events.clone(),
                            script_tech_tree: &script_tree,
                            script_mouse_world: (0.0, 0.0),
                            net,
                            net_server: server,
                            net_client: None,
                            planets: &mut self.planets.all,
                            presets: &self.sector_presets.all,
                            universe: &mut self.universe,
                            schematics: None,
                            schematic_errors: None,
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
                            cutscene: None,
                            headless: true,
                            effect_viewport: None,
                        };
                        logic.skip_wave(&mut services)
                    },
                )?;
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
                let actor = self.network.connections.get(&connection).unwrap().player.unwrap();
                self.net_server.ping_location(
                    &mut self.network,
                    &mut self.logic,
                    Some(actor),
                    None,
                    x,
                    y,
                    text.as_deref(),
                    &self.settings,
                )?;
                let packet = mindustry::net::rpc::RpcPacket::new(RpcId::PingLocation, |output| {
                    output.write_i32(actor)?;
                    output.write_f32(x)?;
                    output.write_f32(y)?;
                    mindustry::io::type_io::write_string(output, text.as_deref())
                })?;
                self.network.forward_rpc(connection, &packet)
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
    // Menus fires the real simulation event before looking up its callback.
    // The callback uses this same live frame and the retained original Player.
    fn fire_menu_event_then<E: 'static>(
        &mut self,
        event: &mut E,
        callback: impl FnOnce(
            &mut mindustry::core::World,
            &mut mindustry::entities::UnitWorld,
            &mut mindustry::entities::CombatWorld,
            &mut mindustry::core::runtime_context::UnitFrameContext<'_, '_>,
        ) -> io::Result<()>,
    ) -> io::Result<()> {
        self.with_runtime_services(|logic, services| {
            let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                detached_turrets: Vec::new(),
                weather: &mut logic.weather,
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
                &mut logic.world, &mut logic.units, &mut logic.combat,
                event, None, None, None,
            )?;
            callback(&mut logic.world, &mut logic.units, &mut logic.combat, &mut frame)
        })
    }
    fn with_world_writer<T>(
        &mut self,
        run: impl FnOnce(
            &mut mindustry::core::net_server::NetServer,
            &mut Net,
            &mut Logic,
            &DataAssetCache,
            &mut dyn FnMut(&mut Logic, mindustry::EntityId, &mut dyn io::Write) -> io::Result<()>,
        ) -> io::Result<T>,
    ) -> io::Result<T> {
        let entity_mapping = std::collections::BTreeMap::new();
        let unlocked = |logic: &Logic, key| {
            mindustry::content::runtime_context::unlocked_with_tech_node(
                logic,
                &self.planets,
                &self.sector_presets,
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
        self.with_runtime_services_and_tree(|logic, services, tree, _scripts| {
            logic.update(delta, services, None, |logic| logic.collect_retained(&mut tree.borrow_mut()))
        })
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
        self.with_runtime_services_and_tree(|logic, services, _tree, _scripts| action(logic, services))
    }
    fn with_runtime_services_and_tree<T>(
        &mut self,
        action: impl FnOnce(
            &mut Logic,
            &mut mindustry::core::runtime_context::RuntimeServices<'_>,
            &dyn mindustry::modding::console_event_host::ScriptTechTree,
            &mut mindustry::modding::scripts::Scripts,
        ) -> io::Result<T>,
    ) -> io::Result<T> {
        let script_tree = std::cell::RefCell::new(&mut self.tree);
        let declared_sounds = self.logic.declared_sounds.clone();
        let mut sound = mindustry::audio::playback::SilentSoundPlayback::new(
            &declared_sounds, true,
        );
        let mut services = mindustry::core::runtime_context::RuntimeServices {
            sound: Some(&mut sound),
            marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Headless,
            marker_graphics: None,
            logic_text: mindustry::logic::message_runtime::LogicText {
                bundle: &self.bundle, icons: &self.icons,
                system_language: self.system_locale.split('_').next().unwrap(), mobile: false,
            },
            announcements: None,
            placement: None,
            announcement_text: None,
            events: self.simulation_events.clone(),
            script_events: self.script_events.clone(),
            script_tech_tree: &script_tree,
            script_mouse_world: (0.0, 0.0),
            net: &mut self.network,
            net_server: &mut self.net_server,
            net_client: None,
            planets: &mut self.planets.all,
            presets: &self.sector_presets.all,
            universe: &mut self.universe,
            schematics: None,
            schematic_errors: None,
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
            cutscene: None,
            headless: true,
            effect_viewport: None,
        };
        action(&mut self.logic, &mut services, &script_tree, &mut self.scripts)
    }
    /// ServerControl's `js` command evaluates raw source, without the desktop
    /// ConsoleFragment's local-player/cursor injection.
    pub fn run_script_console(&mut self, text: &str) -> io::Result<String> {
        self.with_runtime_services_and_tree(|logic, services, _tree, scripts| {
            let mouse_world = services.script_mouse_world;
            let mut runtime = mindustry::modding::console_host::ConsoleRuntime {
                logic, services, mouse_world,
            };
            Ok(scripts.run_console_source_with_runtime(text, &mut runtime))
        })
    }
    pub fn update_snapshots(&mut self) -> io::Result<()> {
        let frames_per_second = self.frames_per_second;
        self.with_runtime_services(|logic, services| {
            mindustry::core::net_server::NetServer::update_snapshots(
                logic,
                services,
                frames_per_second,
                None,
            )
        })
    }
    pub fn fire_round_event<E: 'static>(&mut self, event: &mut E) -> io::Result<()> {
        self.with_runtime_services(|logic, services| {
            mindustry::core::runtime_context::UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                detached_turrets: Vec::new(),
                weather: &mut logic.weather,
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            }.fire_event(
                &mut logic.world, &mut logic.units, &mut logic.combat, event, None, None,
            )
        })
    }
    pub fn reset_game(&mut self) -> io::Result<()> {
        self.with_save_runtime(false, |runtime| runtime.reset_game())
    }
    pub fn reload_map(&mut self, map: Map, mode: Gamemode) -> io::Result<()> {
        let mut reloader = mindustry::net::world_reloader::WorldReloader::new();
        if reloader.begin_pre_reset(&mut self.network, &mut self.logic)? {
            self.reset_game()?;
            reloader.begin_post_reset(&mut self.network)?;
        }
        self.load_map(map, mode)?;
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
                    &self.logic.state.rules.borrow(),
                    &self.content,
                    &self.logic.world.blocks,
                    &|reference| self.logic.world.resolve_building_ref(&self.logic.units, reference, None).tile,
                )
            },
        )?;
        self.network.send_rpc(&packet)
    }
    pub fn load_map(&mut self, map: Map, mode: Gamemode) -> io::Result<()> {
        self.with_save_runtime(true, |runtime| {
            runtime
                .load_with_filter(&map.file, &mut apply_map_filters)
                .map(|_| ())
        })?;
        self.logic.state.map = map;
        let active = self
            .logic
            .state
            .teams
            .get_active(&self.logic.state.rules.borrow())
            .to_vec();
        let invalid = !active
            .into_iter()
            .any(|team| !self.logic.state.teams.cores(team).is_empty());
        self.logic.world.set_invalid_map(invalid);
        if invalid {
            return Err(io::Error::other(format!(
                "{}: Map has no cores!",
                self.logic.state.map.plain_name()
            )));
        }
        // ServerControl.host and play resolve the final rules after loadMap,
        // once this map's embedded content names are in the live registry.
        let rules = self.logic.state.map.apply_rules(
            mode,
            &self.content,
            &mut self.waves,
            &mindustry::io::json_io::JsonReadContext {
                building: &|position| self.logic.world.current_build_ref(position),
                marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Headless,
                unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal,
            },
        ).map_err(io::Error::other)?;
        self.logic.state.rules = mindustry::game::RulesRef::new(rules);
        self.logic.units.rules = self.logic.state.rules.clone();
        self.logic.world.processors.rules = self.logic.state.rules.clone();
        self.with_save_runtime(true, |runtime| {
            use mindustry::io::save_runtime::SaveRuntimeHooks;
            runtime.asset_runtime.with_map_resources(&mut |resources| {
                runtime.hooks.rules_load_event(runtime.logic, runtime.registry, false, resources)
            })
        })?;
        self.with_runtime_services(|logic, services| logic.play(services))?;
        Ok(())
    }
    pub fn save_game(
        &mut self,
        file: &Path,
        options: &mindustry::io::SaveOptions,
    ) -> io::Result<()> {
        use mindustry::game::saves::SaveBackend;
        self.with_save_runtime(false, |runtime| runtime.save(file, options).map(|_| ()))
    }
    pub fn load_save(&mut self, file: &Path) -> io::Result<()> {
        use mindustry::game::saves::SaveBackend;
        self.with_save_runtime(false, |runtime| runtime.load(file).map(|_| ()))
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
        let script_tree = std::cell::RefCell::new(&mut self.tree);
        let mut hooks = crate::save_hooks::ServerSaveHooks {
            logic_text: mindustry::logic::message_runtime::LogicText {
                bundle: &self.bundle, icons: &self.icons,
                system_language: self.system_locale.split('_').next().unwrap(), mobile: false,
            },
            tree: &script_tree,
            planets: &mut self.planets,
            presets: &mut self.sector_presets,
            settings: &mut self.settings,
            bus: &self.events,
            auto_paused: &mut self.auto_paused,
            autosave_count: &mut self.autosave_count,
            net: &mut self.network,
            net_server: &mut self.net_server,
            universe: &mut self.universe,
            simulation_events: self.simulation_events.clone(),
            script_events: self.script_events.clone(),
            player_units: &mut self.player_units,
            username: &self.username,
        };
        let entity_mapping = std::collections::BTreeMap::new();
        let mods = self.mods.mod_strings();
        let mut runtime = mindustry::io::save_runtime::SaveRuntime {
            logic: &mut self.logic,
            registry: &mut self.content,
            waves: &mut self.waves,
            asset_runtime: mindustry::io::save_runtime::MapRuntimeAssets::Headless(hooks.logic_text),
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
    pub fn reload_assets(&mut self) -> io::Result<()> {
        let directory = self.data_directory.join("assets");
        let old = self.data_directory.join("patches");
        if old.exists() {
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
                            asset.read_override(
                                &format!(
                                    "server-assets/{}",
                                    file.strip_prefix(&subfolder)
                                        .unwrap()
                                        .to_string_lossy()
                                        .replace('\\', "/")
                                ),
                                &file,
                                content_type,
                            )?;
                            assets.push(Asset::Content(asset));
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
                        match &mut asset {
                            Asset::Patch(value) => value.read_override(&path, &file)?,
                            other => other.base_mut().read_override(
                                &path,
                                file,
                                &mut self.asset_cache,
                            )?,
                        }
                        assets.push(asset);
                    }
                }
            }
        }
        assets.sort_by(Asset::compare_to);
        *self.data_assets.borrow_mut() = assets.into_iter().map(AssetRef::new).collect();
        Ok(())
    }
}
/// ServerControl keeps its configured data assets alive independently of each
/// map's input sequence. The listener installs those same objects into the event.
fn register_data_patch_listener(
    events: &mindustry::core::simulation_events::SimulationEventBus,
    server_assets: AssetSeq,
) {
    use mindustry::{
        arc::events::EventListener,
        core::simulation_events::SimulationEvents,
        game::event_type::DataPatchLoadEvent,
    };
    events.on(&EventListener::<SimulationEvents, DataPatchLoadEvent>::new(
        move |_, _, event| {
            let input = event.assets();
            let mut assets = input.borrow_mut();
            for asset in server_assets.borrow().iter() {
                let index = assets.iter().position(|value| {
                    let value = value.base();
                    let source = asset.base();
                    value.asset_type == source.asset_type
                        && value.path.eq_ignore_ascii_case(&source.path)
                });
                match index {
                    Some(index) => assets[index] = asset.clone(),
                    None => assets.push(asset.clone()),
                }
            }
            Ok(())
        },
    ));
}

fn report_mod_load(report: mindustry::modding::mods::ModLoadReport) -> Vec<String> {
    let mut output = report.warnings;
    output.extend(
        report
            .failures
            .into_iter()
            .map(|failure| format!("{}: {}", failure.file.display(), failure.message)),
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
        let default_team = logic.state.rules.borrow().default_team;
        let wave_team = logic.state.rules.borrow().wave_team;
        let mut frame = mindustry::core::runtime_context::UnitFrameContext {
            event_owners: mindustry::core::simulation_events::EventOwners::default(),
            detached_turrets: Vec::new(),
            weather: &mut logic.weather,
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
