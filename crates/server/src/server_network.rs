// Source: core/src/mindustry/core/NetClient.java (sendChatMessage)
// Source: core/src/mindustry/core/NetServer.java (clientCommands)
use crate::runtime::ServerRuntime;
use mindustry::{
    EntityId,
    arc::settings::Settings,
    content::{ContentRegistry, Planets, SectorPresets},
    core::{
        Logic,
        simulation_events::{CombatEventScope, SimulationEventBus, SimulationEventContext},
    },
    io::{
        network_io::{self, NetworkWriteContext},
        player_serialization::PlayerUnitResolver,
        save_runtime::CustomChunks,
    },
    modding::data_asset_cache::DataAssetCache,
    net::{Net, client_commands::LocalCommandMessage},
};
use std::{collections::BTreeMap, io};

struct ChatContext<'a> {
    registry: &'a ContentRegistry,
    cache: &'a DataAssetCache,
    chunks: &'a mut CustomChunks,
    entity_mapping: &'a BTreeMap<i16, String>,
    player_units: &'a mut dyn PlayerUnitResolver,
    universe: &'a mut mindustry::game::Universe,
    icons: &'a mindustry::ui::fonts::ContentIcons,
    system_locale: &'a str,
    planets: &'a mut Planets,
    presets: &'a SectorPresets,
    events: SimulationEventBus,
    script_events: mindustry::modding::console_event_host::ScriptEventRegistry,
    tree: &'a dyn mindustry::modding::console_event_host::ScriptTechTree,
    bundle: &'a mindustry::ui::Bundle,
    username: &'a str,
    logs: &'a mut Vec<String>,
}
impl ChatContext<'_> {
    fn fire_chat(
        &mut self,
        server: &mut mindustry::core::net_server::NetServer,
        net: &mut Net,
        logic: &mut Logic,
        player: EntityId,
        message: &str,
        settings: &mut Settings,
    ) -> io::Result<()> {
        let mut event = mindustry::game::event_type::PlayerChatEvent::new(
            logic.players.player(player).reference.clone(), message.into(),
        );
        let declared_sounds = logic.declared_sounds.clone();
        let mut sound = mindustry::audio::playback::SilentSoundPlayback::new(&declared_sounds, true);
        self.events.fire(
            &mut SimulationEventContext {
            game_over_save: None,
                detached_bullets: Vec::new(),
                actions: mindustry::core::simulation_events::ScriptEventActions {
                    effects: &mut logic.effects,
                    unit_physics: &mut logic.physics,
                    net_server: server,
                    net_client: None,
                    universe: &mut *self.universe,
                    schematics: None,
                    schematic_errors: None,
                    logic_text: mindustry::logic::message_runtime::LogicText {
                        bundle: self.bundle, icons: self.icons,
                        system_language: self.system_locale.split('_').next().unwrap(), mobile: false,
                    },
                    marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Headless,
                    marker_graphics: None,
                    announcements: None,
                    placement: None,
                    announcement_text: None,
                    fog_renderer: None,
                    player_units: &mut *self.player_units,
                    command_selection: None,
                    cutscene: None,
                    regions: None,
                    effect_viewport: None,
                },
                detached_turrets: Vec::new(),
                weather: &mut logic.weather,
                scripts: mindustry::modding::console_event_host::ScriptEventScope {
                    registry: self.registry, tech_tree: self.tree, bundle: self.bundle,
                    mouse_world: (0.0, 0.0), headless: true, events: self.script_events.clone(),
                },
                universe_draw: None,
                render: None,
                sound: Some(&mut sound),
                control: None,
                capture: None,
                world: &mut logic.world,
                units: mindustry::entities::UnitCombatAccess::new(&mut logic.units),
                combat: Some(CombatEventScope {
                    combat: &mut logic.combat,
                    detached_bullet: None,
                }),
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                spawner: &mut logic.spawner,
                fog: &mut logic.fog,
                players: &mut logic.players,
                local_player_id: None,
                planets: &mut self.planets.all,
                presets: &self.presets.all,
                net,
                settings,
                service: None,
                achievement: mindustry::service::AchievementContext {
                    console_shown: false,
                    username: self.username,
                },
                detached_units: Vec::new(),
                detached_buildings: Vec::new(),
            },
            &mut event,
        )
    }
}

impl ServerRuntime {
    pub fn receive_chat(&mut self, connection: i32, message: Option<&str>) -> io::Result<()> {
        let player = self.network.connections.get(&connection).unwrap()
            .player
            .expect("Server RPC caller has a canonical Player");
        let entity_mapping = BTreeMap::new();
        let script_tree = std::cell::RefCell::new(&mut self.tree);
        let mut context = ChatContext {
            registry: &self.content,
            cache: &self.asset_cache,
            chunks: &mut self.custom_chunks,
            entity_mapping: &entity_mapping,
            player_units: &mut self.player_units,
            universe: &mut self.universe,
            icons: &self.icons,
            system_locale: &self.system_locale,
            planets: &mut self.planets,
            presets: &self.sector_presets,
            events: self.simulation_events.clone(),
            script_events: self.script_events.clone(),
            tree: &script_tree,
            bundle: &self.bundle,
            username: &self.username,
            logs: &mut self.network_messages,
        };
        let result = self.net_server.send_chat_message(
            &mut self.network,
            &mut self.logic,
            player,
            message,
            &mut self.settings,
            &mut context,
            |server, net, logic, player, message, settings, context| {
                context.fire_chat(server, net, logic, player, message, settings)
            },
            |server, net, logic, player, message, settings, context| {
                if message.starts_with(&server.client_commands.commands.prefix)
                    && settings.get_bool("logCommands")
                {
                    context.logs.push(format!(
                        "<{}: {message}>",
                        logic.players.player(player).plain_name()
                    ));
                }
                let ChatContext {
                    registry,
                    cache,
                    chunks,
                    entity_mapping,
                    player_units,
                    planets,
                    presets,
                    ..
                } = context;
                let unlocked = |logic: &Logic, key| {
                    mindustry::content::runtime_context::unlocked_with_tech_node(
                        logic, planets, presets, key,
                    )
                };
                let mut world = NetworkWriteContext {
                    registry: *registry,
                    asset_cache: *cache,
                    custom_chunks: &mut **chunks,
                    entity_mapping: *entity_mapping,
                    player_units: &**player_units,
                    unlocked_with_tech_node: &unlocked,
                };
                server.handle_client_command(
                    net,
                    logic,
                    player,
                    message,
                    settings,
                    |net, logic, connection| {
                        mindustry::core::net_server::send_world_data(
                            net,
                            logic,
                            connection,
                            |logic, player, output| {
                                network_io::write_world(logic, player, output, &mut world)
                            },
                        )
                    },
                    headless_local_message,
                )
            },
            |_, _, _, _, _, _| {
                unreachable!("NetServer.headless does not execute the graphical local chat body")
            },
        )?;
        if let Some(chat) = result {
            self.network_messages.push(format!(
                "{}: {}",
                self.logic.players.player(chat.sender).plain_name(),
                chat.message
            ));
        }
        Ok(())
    }
}

/// Player.sendMessage/Call.sendMessage have no local UI branch on a headless
/// server. Network sends already happened inside ClientCommands; this is not RPC.
pub fn headless_local_message(_message: LocalCommandMessage) {}
