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
        data::{Asset, ContentAsset, DataAssetType},
        data_asset_cache::DataAssetCache,
    },
    net::{Host, Net, NetEvent, administration::Administration, arc_net_provider::ArcNetProvider},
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
    pub maps: Maps,
    pub waves: Waves,
    pub version: Version,
    pub data_directory: PathBuf,
    pub asset_cache: DataAssetCache,
    pub data_assets: Vec<Asset>,
    pub tree: mindustry::content::TechTree,
    pub custom_chunks: mindustry::io::save_runtime::CustomChunks,
    pub events: mindustry::arc::events::Events<crate::save_hooks::ServerSaveEventContext>,
    pub mods: mindustry::modding::mods::Mods,
    pub scripts: mindustry::modding::scripts::Scripts,
    pub script_bundle: mindustry::ui::Bundle,
    pub script_event_cursor: usize,
    pub file_tree: mindustry::core::FileTree,
    pub initial_messages: Vec<String>,
    pub map_random: mindustry::arc::math::Rand,
    pub universe: mindustry::game::Universe,
    pub simulation_events: mindustry::core::simulation_events::SimulationEventBus,
    pub menus: mindustry::ui::menus::Menus,
    pub username: String,
    pub player_units: mindustry::core::runtime_context::RuntimePlayerUnitResolver,
    pub frames_per_second: i32,
    pub network_messages: Vec<String>,
    pub auto_paused: bool,
    pub icons: mindustry::ui::fonts::ContentIcons,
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
        settings.load()?;
        let version = Version::load(&assets)?;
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
        let mut script_bundle = mindustry::ui::Bundle::parse(&fs::read_to_string(
            assets.join("bundles/bundle.properties"),
        )?)
        .map_err(io::Error::other)?;
        // Mods.loadContent.readBundle uses the active Core.bundle before the
        // content parser binds fields. Merge mod bundles first so localized
        // names/descriptions and script host lookups share the same canonical
        // headless bundle on the server.
        initial_messages.extend(report_mod_load(mods.load_bundles(&mut script_bundle)));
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
            loader.registry.count(mindustry::ctype::ContentType::Unit),
        );
        logic.units.headless = true;
        logic.weather.definitions = loader.weather_defs;
        mindustry::content::Bullets::load(&mut logic.combat);
        let units = mindustry::content::UnitTypes::load(
            &loader.registry,
            &mut logic.combat,
            &logic.world.liquids,
        );
        logic.units.unit_types = units
            .all
            .into_iter()
            .map(|unit| (unit.id, Arc::new(unit)))
            .collect();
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
        let mut scripts = mindustry::modding::scripts::Scripts::new()?;
        let mut script_event_cursor = 0;
        {
            let mut host = mindustry::modding::script_host::GameHost::new(
                &mut logic,
                &loader.registry,
                &mut settings,
                &script_bundle,
                None,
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
        initial_messages.extend(report_mod_load(
            mods.load_content_with_bundle_and_campaign(
                &mut logic.world,
                Some(&mut logic.units),
                &mut loader.registry,
                Some(&mut script_bundle),
                Some(
                    &mut mindustry::modding::content_parser::CampaignContentOwners {
                        planets: &mut planets,
                        presets: &mut sector_presets,
                        assets: Some(&assets),
                        file_tree: Some(&file_tree),
                        build: version.build,
                    },
                ),
                Some(&mut logic.combat),
            )?,
        ));
        let base_weather_count = logic.weather.definitions.len();
        logic.weather.definitions.extend(
            loader
                .registry
                .weather_definitions()
                .into_iter()
                .filter(|weather| weather.id as usize >= base_weather_count),
        );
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
        let mut tree = mindustry::content::runtime_context::load_tech_tree(
            &mut logic,
            &mut planets,
            &mut sector_presets,
            &mut settings,
            None,
            &base.serpulo_items,
        );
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
        logic.load_ai_bases(&assets, &loader.registry)?;
        logic.world.processors.globals.init_logic_ids(
            &assets,
            &loader.registry,
            &logic.world.blocks,
        );
        let mut maps = Maps {
            all: Vec::new(),
            shuffle: ShuffleMode::parse(settings.get_string("shufflemode").unwrap())
                .unwrap_or(ShuffleMode::All),
            next_override: None,
            builtin_directory: assets.join("maps/default"),
            custom_directory: data_directory.join("maps"),
        };
        initial_messages.extend(maps.reload(&logic.world, &loader.registry, &mods)?);
        let mut asset_cache = DataAssetCache::new(data_directory.join("asset-cache"));
        asset_cache.load()?;
        let universe = mindustry::game::Universe::new(&settings, logic.world.items.len());
        let simulation_events = mindustry::core::simulation_events::SimulationEventBus::new();
        mindustry::core::simulation_events::register_universe_sector_capture(&simulation_events);
        mindustry::world::blocks::campaign::landing_runtime::register_reset_listener(
            &simulation_events,
        );
        mindustry::core::simulation_events::register_logic_play(&simulation_events);
        mindustry::core::simulation_events::register_logic_block_built(&simulation_events);
        mindustry::core::simulation_events::register_logic_unlock(&simulation_events);
        mindustry::core::simulation_events::register_logic_world_loaded(&simulation_events);
        mindustry::core::simulation_events::register_logic_unit_destroyed(&simulation_events);
        mindustry::core::simulation_events::register_logic_unit_created(&simulation_events);
        mindustry::ai::RtsAI::register_build_damage(&simulation_events);
        mindustry::core::simulation_events::register_logic_campaign_stats(&simulation_events);
        let username = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" })?;
        let mut runtime = Self {
            logic,
            content: loader.registry,
            planets,
            sector_presets,
            settings,
            net_server: mindustry::core::net_server::NetServer::new(admins, true),
            network: Net::new(ArcNetProvider::new()),
            maps,
            waves: Waves::default(),
            version,
            data_directory,
            asset_cache,
            data_assets: Vec::new(),
            tree,
            custom_chunks: Default::default(),
            events: crate::save_hooks::event_bus(),
            mods,
            scripts,
            script_bundle,
            script_event_cursor,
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
            menus: mindustry::ui::menus::Menus::default(),
            username,
            player_units: mindustry::core::runtime_context::RuntimePlayerUnitResolver,
            frames_per_second: 0,
            network_messages: Vec::new(),
            auto_paused: false,
            icons,
            autosave_count: mindustry::arc::util::Interval::default(),
        };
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
            &mut mindustry::game::event_type::ServerLoadEvent,
        )
    }
    pub fn host_descriptor(&self, mode: Gamemode) -> Host {
        Host {
            name: self.settings.get_string("servername").unwrap().into(),
            address: String::new(),
            map_name: self.logic.state.map.name().into(),
            description: self.settings.get_string("desc").unwrap().into(),
            wave: self.logic.state.wave,
            players: self.logic.players.iter_group().count() as i32,
            player_limit: self.settings.get_int("playerlimit"),
            version: self.version.build,
            version_type: self.version.kind.clone(),
            mode,
            mode_name: self.logic.state.rules.mode_name.clone(),
            ping: 0,
            port: self.settings.get_int("port"),
        }
    }
    pub fn open_server(&mut self, mode: Gamemode) -> io::Result<()> {
        let port = u16::try_from(self.settings.get_int("port")).map_err(io::Error::other)?;
        self.network
            .host(([0, 0, 0, 0], port).into(), self.host_descriptor(mode))?;
        Ok(())
    }
    pub fn update_network(&mut self) -> io::Result<Vec<String>> {
        let mut messages = Vec::new();
        self.net_server
            .update_transport_settings(&mut self.network, &self.settings);
        while let Some(event) = self.network.poll_next()? {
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
                NetEvent::ConnectPacket {
                    connection: id,
                    packet,
                } => {
                    let version = self.version.clone();
                    let mods = self.mods.mod_strings();
                    let player = self.with_runtime_services(|logic, services| {
                        mindustry::core::net_server::NetServer::receive_connect_packet(
                            logic, services, id, packet, &version, &mods,
                        )
                    })?;
                    if let Some(player) = player {
                        self.with_world_writer(|server, net, logic, _, writer| {
                            server.send_world_and_assets(net, logic, id, writer)
                        })?;
                        self.with_runtime_services(|logic, services| {
                            mindustry::core::net_server::NetServer::player_connect(
                                logic, services, player,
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
                NetEvent::Disconnected { connection, .. } => {
                    self.with_runtime_services(|logic, services| {
                        mindustry::core::net_server::NetServer::disconnected(
                            logic, services, connection,
                        )
                    })?;
                }
                NetEvent::Rpc { connection, packet } => {
                    let connection = connection.expect("Server packet has a connection");
                    if let Err(error) = self.handle_rpc(connection, &packet) {
                        let validation = Net::is_validation_error(&error);
                        self.network.handle_server_error(connection, &error)?;
                        if !validation {
                            messages.push(error.to_string());
                        }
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
        self.net_server.update_client_commands(
            &mut self.network,
            &self.logic,
            crate::server_network::headless_local_message,
        )?;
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
                let Some(player) = self
                    .network
                    .connections
                    .get(&connection)
                    .unwrap()
                    .player
                    .filter(|id| self.logic.players.player_group.contains(*id))
                else {
                    return Ok(());
                };
                let mut event = mindustry::game::event_type::MenuOptionChooseEvent {
                    player,
                    menu_id,
                    option,
                };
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
                    frame.fire_combat_event(
                        &mut logic.world,
                        &mut logic.units,
                        &mut logic.combat,
                        &mut event,
                        None,
                        None,
                        None,
                    )
                })?;
                self.menus
                    .menu_choose(self.logic.players.player_mut(player), menu_id, option);
                Ok(())
            }
            RpcId::TextInputResult => {
                let (text_input_id, text) = packet.read(|input| {
                    Ok((
                        input.read_i32()?,
                        mindustry::io::type_io::read_string(input)?,
                    ))
                })?;
                let Some(player) = self
                    .network
                    .connections
                    .get(&connection)
                    .unwrap()
                    .player
                    .filter(|id| self.logic.players.player_group.contains(*id))
                else {
                    return Ok(());
                };
                let mut event = mindustry::game::event_type::TextInputEvent {
                    player,
                    text_input_id,
                    text: text.clone(),
                };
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
                    frame.fire_combat_event(
                        &mut logic.world,
                        &mut logic.units,
                        &mut logic.combat,
                        &mut event,
                        None,
                        None,
                        None,
                    )
                })?;
                self.menus.text_input_result(
                    self.logic.players.player_mut(player),
                    text_input_id,
                    text.as_deref(),
                );
                Ok(())
            }
            RpcId::MenuBuilderChoose => {
                let (menu_id, mut result) = packet.read(|input| {
                    Ok((
                        input.read_i32()?,
                        mindustry::ui::menu_builder::MenuResult::read(input)?,
                    ))
                })?;
                let Some(player) = self
                    .network
                    .connections
                    .get(&connection)
                    .unwrap()
                    .player
                    .filter(|id| self.logic.players.player_group.contains(*id))
                else {
                    return Ok(());
                };
                let mut event = mindustry::game::event_type::MenuBuilderOptionChooseEvent {
                    player,
                    menu_id,
                    result: std::mem::take(&mut result),
                };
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
                    frame.fire_combat_event(
                        &mut logic.world,
                        &mut logic.units,
                        &mut logic.combat,
                        &mut event,
                        None,
                        None,
                        None,
                    )
                })?;
                result = event.result;
                self.menus.menu_builder_choose(
                    self.logic.players.player_mut(player),
                    menu_id,
                    &mut result,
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
                    &mut logic.combat,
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
                    Ok((target, action, mindustry::io::type_io::read_object(input)?))
                })?;
                let params = mindustry::io::type_io::resolve_object_entities(
                    params.resolve_blocks(&self.logic.world.blocks, Some),
                    &|position| {
                        self.logic
                            .world
                            .build_at(position)
                            .map(mindustry::world::Building::object_ref)
                    },
                    &|id| self.logic.units.units.contains_key(&id),
                );
                let actor = self
                    .network
                    .connections
                    .get(&connection)
                    .unwrap()
                    .player
                    .unwrap();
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
                        let mut services = mindustry::core::runtime_context::RuntimeServices {
                            announcements: None,
                            announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                                bundle: &self.script_bundle,
                                icons: &self.icons,
                            }),
                            events: self.simulation_events.clone(),
                            script_runtime: Some(&mut self.scripts),
                            script_bundle: Some(&self.script_bundle),
                            net,
                            net_server: server,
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
                let actor = self
                    .network
                    .connections
                    .get(&connection)
                    .unwrap()
                    .player
                    .unwrap();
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
            RpcId::SetPlayerTeamEditor => {
                let team = packet.read(|input| input.read_u8())?;
                let player = self
                    .network
                    .connections
                    .get(&connection)
                    .unwrap()
                    .player
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::NotConnected,
                            "Editor team change has no player",
                        )
                    })?;
                if self.logic.state.is_editor() {
                    self.logic.players.player_mut(player).set_team(
                        team,
                        &mut self.logic.world,
                        &mut self.logic.units,
                    );
                }
                self.network.forward_rpc(
                    connection,
                    &mindustry::net::rpc::RpcPacket::new(RpcId::SetPlayerTeamEditor, |out| {
                        out.write_i32(player)?;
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
            &mut dyn FnMut(&mut Logic, mindustry::EntityId, &mut dyn io::Write) -> io::Result<()>,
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
            let result = logic.update(delta, services, None);
            // Dedicated servers have no block/minimap renderer.  The logic
            // still records newly discovered buildings for graphical clients;
            // consume that render-only queue here so it cannot grow forever.
            logic.fog_discovered_buildings.clear();
            result
        })
    }
    pub fn pump_script_events(&mut self) -> io::Result<()> {
        let mut host = mindustry::modding::script_host::GameHost::new(
            &mut self.logic,
            &self.content,
            &mut self.settings,
            &self.script_bundle,
            Some(&mut self.network),
            None,
            true,
            self.scripts.event_hub(),
            &mut self.script_event_cursor,
        );
        self.scripts
            .pump_events(&mut host)
            .map_err(io::Error::other)
    }
    pub fn run_script_console(&mut self, source: &str) -> String {
        let mut host = mindustry::modding::script_host::GameHost::new(
            &mut self.logic,
            &self.content,
            &mut self.settings,
            &self.script_bundle,
            Some(&mut self.network),
            None,
            true,
            self.scripts.event_hub(),
            &mut self.script_event_cursor,
        );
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
    pub fn reload_map(&mut self, map: Map, mode: Gamemode) -> io::Result<()> {
        let mut reloader = mindustry::net::world_reloader::WorldReloader::new();
        if reloader.begin_pre_reset(&mut self.network, &mut self.logic)? {
            self.with_save_runtime(false, |runtime| runtime.reset_game())?;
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
                    &self.logic.state.rules,
                    &self.content,
                    &self.logic.world.blocks,
                )
            },
        )?;
        self.network.send_rpc(&packet)
    }
    pub fn load_map(&mut self, map: Map, mode: Gamemode) -> io::Result<()> {
        let rules = map
            .apply_rules(mode, &self.content, &mut self.waves)
            .map_err(io::Error::other)?;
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
            .get_active(&self.logic.state.rules)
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
        self.logic.state.rules = rules;
        self.with_save_runtime(true, |runtime| {
            use mindustry::io::save_runtime::SaveRuntimeHooks;
            runtime
                .hooks
                .rules_load_event(runtime.logic, runtime.registry, false)
        })?;
        self.with_runtime_services(|logic, services| logic.play(services))?;
        self.apply_global_rules()?;
        Ok(())
    }
    pub fn apply_global_rules(&mut self) -> io::Result<()> {
        let json = mindustry::io::json_reader::parse_hjson(&fs::read_to_string(
            self.data_directory.join("rules.hjson"),
        )?)
        .map_err(io::Error::other)?;
        self.logic.state.rules =
            Rules::from_json_base(self.logic.state.rules.clone(), &json, &self.content)
                .map_err(io::Error::other)?;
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
        let mut hooks = crate::save_hooks::ServerSaveHooks {
            announcement_text: mindustry::ui::announcements::AnnouncementText {
                bundle: &self.script_bundle,
                icons: &self.icons,
            },
            tree: &self.tree,
            planets: &mut self.planets,
            presets: &mut self.sector_presets,
            settings: &mut self.settings,
            assets: &self.data_assets,
            bus: &self.events,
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
        self.data_assets = assets;
        Ok(())
    }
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
                    &mut logic.weather,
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
