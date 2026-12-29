// Source: core/src/mindustry/core/NetServer.java:init,connectConfirm,onDisconnect
// Source: core/src/mindustry/mod/Mod.java:registerClientCommands
// Source: Arc/arc-core/src/arc/util/CommandHandler.java
use super::{ClientCommandContext, ClientCommandRunner, ClientCommands, LocalCommandMessage, name_of};
use crate::{
    core::Logic,
    entities::comp::player_comp::Player,
    modding::{
        Mods,
        java_mod::{CommandInfo, HostAction, JavaModProvider, PlayerRef, java_log},
    },
    net::Net,
};
use std::{cell::RefCell, io, rc::Rc};

#[derive(Default)]
pub(super) struct JavaCommands {
    provider: Option<JavaModProvider>,
    server_actions: Vec<HostAction>,
}

fn player_ref(player: &Player) -> PlayerRef {
    PlayerRef {
        identity: player.reference.allocation_id(),
        id: player.id,
        name: name_of(player).into(),
        admin: player.admin,
        x: player.x,
        y: player.y,
    }
}

impl ClientCommands {
    /// NetServer.init runs after all six built-ins have been registered. Mods
    /// see this same ordered command list and can replace its handlers.
    pub(crate) fn register_java_commands(&mut self, mods: &Mods) -> Result<Vec<HostAction>, String> {
        self.java.provider = mods.java_provider();
        let commands = self.commands.get_command_list().into_iter().map(|command| CommandInfo {
            text: command.text.clone(),
            param_text: command.param_text.clone(),
            description: command.description.clone(),
        }).collect::<Vec<_>>();
        mods.register_client_commands(&commands)
    }

    pub(crate) fn take_java_server_actions(&mut self) -> Vec<HostAction> {
        std::mem::take(&mut self.java.server_actions)
    }

    pub(crate) fn java_event(
        &mut self,
        name: &str,
        player: Option<&Player>,
    ) -> io::Result<Vec<HostAction>> {
        let Some(provider) = &self.java.provider else {
            return Ok(Vec::new());
        };
        provider.fire_event(name, player.map(player_ref).as_ref()).map_err(io::Error::other)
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
        logic: &Logic,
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
                            let player = player_ref(context.logic.players.player(context.player));
                            let actions = commands.java.provider.as_ref().unwrap()
                                .run_client_command(callback, args, &player)
                                .map_err(io::Error::other)?;
                            commands.apply_java_actions(
                                context.net, context.logic, actions, context.local_message,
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
                HostAction::SendMessage { player: None, text } => {
                    self.broadcast(net, logic, &text, local_message)?;
                }
                HostAction::SendMessage { player: Some(identity), text } => {
                    // PlayerConnect runs before Groups.player.add. Its player
                    // already owns a connection and may receive a private reply.
                    let connection = net.connections.values().find_map(|session| {
                        session.player_handle.as_ref()
                            .filter(|p| p.allocation_id() == identity)
                            .map(|_| session.id)
                    });
                    if let Some(connection) = connection {
                        crate::net::call::send_player_message(net, connection, &text)?;
                    } else if let Some(local) = logic.players.players.values().find(|player| {
                        player.local && player.reference.allocation_id() == identity
                    }) {
                        self.reply(net, logic, local.id, &text, local_message)?;
                    }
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
