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
    player_units: &'a dyn PlayerUnitResolver,
    planets: &'a mut Planets,
    presets: &'a SectorPresets,
    events: SimulationEventBus,
    scripts: &'a mut mindustry::modding::scripts::Scripts,
    bundle: &'a mindustry::ui::Bundle,
    username: &'a str,
    logs: &'a mut Vec<String>,
}
impl ChatContext<'_> {
    fn fire_chat(
        &mut self,
        net: &mut Net,
        logic: &mut Logic,
        player: EntityId,
        message: &str,
        settings: &mut Settings,
    ) -> io::Result<()> {
        let mut event = mindustry::game::event_type::PlayerChatEvent {
            player,
            message: message.into(),
        };
        mindustry::core::net_server::dispatch_player_chat_script(
            logic,
            net,
            settings,
            self.scripts,
            self.registry,
            self.bundle,
            None,
            &event,
        )?;
        self.events.fire(
            &mut SimulationEventContext {
                control: None,
                world: &mut logic.world,
                units: mindustry::entities::UnitCombatAccess::new(&mut logic.units),
                combat: Some(CombatEventScope {
                    combat: &mut logic.combat,
                    detached_bullet: None,
                }),
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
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
        let mut context = ChatContext {
            registry: &self.content,
            cache: &self.asset_cache,
            chunks: &mut self.custom_chunks,
            entity_mapping: &entity_mapping,
            player_units: &self.player_units,
            planets: &mut self.planets,
            presets: &self.sector_presets,
            events: self.simulation_events.clone(),
            scripts: &mut self.scripts,
            bundle: &self.script_bundle,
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
            |net, logic, player, message, settings, context| {
                context.fire_chat(net, logic, player, message, settings)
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
                    mindustry::content::runtime_context::unlocked_with_tech_node_registry(
                        logic, planets, presets, registry, key,
                    )
                };
                let mut world = NetworkWriteContext {
                    registry: *registry,
                    asset_cache: *cache,
                    custom_chunks: &mut **chunks,
                    entity_mapping: *entity_mapping,
                    player_units: *player_units,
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
            |_, _, _, _, _| {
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
