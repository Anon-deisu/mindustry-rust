// Source: core/src/mindustry/core/NetServer.java:init,connectConfirm,onDisconnect
// Source: core/src/mindustry/mod/Mod.java:registerClientCommands
// Source: core/src/mindustry/game/EventType.java
// Source: Arc/arc-core/src/arc/Events.java
// Source: Arc/arc-core/src/arc/util/CommandHandler.java
mod messages;
use super::{ClientCommandContext, ClientCommandRunner, ClientCommands, LocalCommandMessage, name_of};
use crate::{
    core::Logic,
    entities::{PlayerWorld, comp::player_comp::Player},
    game::event_type::Trigger,
    modding::{
        Mods,
        java_mod::{CommandInfo, HostAction, JavaModProvider, PlayerConnection, PlayerRef, java_log},
    },
    net::Net,
};
use std::{cell::RefCell, io, rc::Rc};

#[derive(Default)]
pub(super) struct JavaCommands {
    provider: Option<JavaModProvider>,
    server_actions: Vec<HostAction>,
}

/// Keep each source event's arguments borrowed until a Java listener host
/// exists. Triggers are enum keys in Events.run, not event class names.
pub(crate) enum JavaEvent<'a> {
    Simple(&'a str),
    Player(&'a str, &'a Player, &'a Logic),
    PlayerChat(&'a Player, &'a str, &'a Logic),
    SaveLoad(bool),
    Trigger(Trigger),
    Simulation(&'a mindustry_jvm_host::PendingEvent, bool),
}

fn player_ref(player: &Player, logic: &Logic, net: &Net) -> PlayerRef {
    let unit = player.unit(&logic.world, &logic.units);
    PlayerRef {
        identity: player.reference.allocation_id(),
        id: player.id,
        team: player.team.into(),
        unit: unit.map(|unit| crate::modding::java_mod::simulation::unit_ref(
            unit, logic.units.unit_type(unit.type_id),
        )),
        dead: unit.is_none_or(|unit| !unit.is_valid()),
        builder: player.is_builder(&logic.world, &logic.units),
        display_ammo: player.display_ammo(&logic.world, &logic.units),
        connection: player.con.as_ref().map(|connection| {
            let con = connection.borrow();
            PlayerConnection {
                identity: connection.allocation_id(),
                connected: connection.is_connected(net),
                address: con.address.clone(),
                uuid: con.uuid.clone(),
                usid: con.usid.clone(),
                mobile: con.mobile,
                modclient: con.modclient,
                kicked: con.kicked,
                connect_time: con.connect_time,
                last_received_client_snapshot: con.last_received_client_snapshot,
                last_received_client_time: con.last_received_client_time,
                has_connected: con.has_connected,
                has_begun_connecting: con.has_begun_connecting,
                determining_assets: con.determining_assets,
                receiving_assets: con.receiving_assets,
                has_disconnected: con.has_disconnected,
                view_width: con.view_width,
                view_height: con.view_height,
                view_x: con.view_x,
                view_y: con.view_y,
            }
        }),
        name: name_of(player).into(),
        plain_name: player.plain_name(),
        colored_name: player.colored_name(),
        locale: player.locale.clone(),
        last_text: player.last_text.clone(),
        text_fade_time: player.text_fade_time,
        death_timer: player.death_timer,
        ping_text: player.ping_text.clone(),
        ping_time: player.ping_time,
        ping_x: player.ping_x,
        ping_y: player.ping_y,
        color: [player.color.r, player.color.g, player.color.b, player.color.a],
        admin: player.admin,
        local: player.local,
        added: player.added,
        typing: player.typing,
        shooting: player.shooting,
        boosting: player.boosting,
        mouse_x: player.mouse_x,
        mouse_y: player.mouse_y,
        selected_rotation: player.selected_rotation,
        x: player.x,
        y: player.y,
    }
}

impl ClientCommands {
    pub(crate) fn prepare_java_simulation(
        &self,
        context: &crate::core::simulation_events::SimulationEventContext<'_>,
        event: &dyn std::any::Any,
    ) -> io::Result<Option<mindustry_jvm_host::PendingEvent>> {
        match &self.java.provider {
            Some(provider) => provider.prepare_simulation(context, event),
            None => Ok(None),
        }
    }

    pub(crate) fn java_command_metadata(&self) -> Vec<CommandInfo> {
        self.commands.get_command_list().into_iter().map(|command| CommandInfo {
            text: command.text.clone(),
            param_text: command.param_text.clone(),
            description: command.description.clone(),
        }).collect()
    }

    /// NetServer.init runs after all six built-ins have been registered. Mods
    /// see this same ordered command list and can replace its handlers.
    pub(crate) fn register_java_commands(&mut self, mods: &Mods) -> Result<Vec<HostAction>, String> {
        self.java.provider = mods.java_provider();
        mods.register_client_commands(&self.java_command_metadata())
    }

    pub(crate) fn take_java_server_actions(&mut self) -> Vec<HostAction> {
        std::mem::take(&mut self.java.server_actions)
    }

    pub(crate) fn java_event(&self, event: JavaEvent<'_>, net: &Net) -> io::Result<Vec<HostAction>> {
        let Some(provider) = &self.java.provider else {
            return Ok(Vec::new());
        };
        match event {
            JavaEvent::Simple(name) => provider.fire_event(name, None),
            JavaEvent::Player(name, player, logic) => {
                provider.fire_event(name, Some(&player_ref(player, logic, net)))
            }
            JavaEvent::PlayerChat(player, message, logic) => {
                provider.fire_player_chat(&player_ref(player, logic, net), message)
            }
            JavaEvent::SaveLoad(is_map) => provider.fire_save_load(is_map),
            JavaEvent::Trigger(trigger) => provider.fire_trigger(trigger.name()),
            JavaEvent::Simulation(event, before) => provider.fire_simulation(event, before),
        }
        .map_err(io::Error::other)
    }

    pub(crate) fn release_java_player(&self, identity: usize) -> io::Result<()> {
        if let Some(provider) = &self.java.provider {
            provider.release_player(identity).map_err(io::Error::other)?;
        }
        Ok(())
    }

    /// Apply JVM actions in callback order. The existing slash-command parser,
    /// local chat sink and remote RPCs remain the only execution paths.
    pub(crate) fn apply_java_actions(
        &mut self,
        net: &mut Net,
        players: &PlayerWorld,
        actions: Vec<HostAction>,
        local_message: &mut dyn FnMut(LocalCommandMessage),
    ) -> io::Result<()> {
        for action in actions {
            match action {
                HostAction::Register { client: true, command, callback } => {
                    let runner: ClientCommandRunner = Rc::new(RefCell::new(
                        move |commands: &mut ClientCommands,
                              context: &mut ClientCommandContext<'_>,
                              args: &[&str]| {
                            let player = player_ref(
                                context.logic.players.resolve_handle(context.player), context.logic, context.net,
                            );
                            let actions = commands.java.provider.as_ref().unwrap()
                                .run_client_command(callback, args, &player)
                                .map_err(io::Error::other)?;
                            commands.apply_java_actions(
                                context.net, &context.logic.players, actions, context.local_message,
                            )
                        },
                    ));
                    self.commands.register(
                        command.text, command.param_text, command.description, runner,
                    ).map_err(io::Error::other)?;
                }
                HostAction::Remove { client: true, text } => self.commands.remove_command(&text),
                HostAction::SetPrefix { client: true, prefix } => self.commands.set_prefix(prefix),
                HostAction::Log { level, text } => java_log(&level, &text),
                HostAction::SendMessage { text } => {
                    self.broadcast(net, &text, local_message)?;
                }
                HostAction::Chat { target, sender, message } => {
                    self.java_chat(net, players, target, sender, message, local_message)?;
                }
                HostAction::Menu { target, call } => {
                    messages::menu(net, players, target, call)?;
                }
                action @ (HostAction::Register { client: false, .. }
                    | HostAction::Remove { client: false, .. }
                    | HostAction::SetPrefix { client: false, .. }) => {
                    self.java.server_actions.push(action);
                }
            }
        }
        Ok(())
    }
}
