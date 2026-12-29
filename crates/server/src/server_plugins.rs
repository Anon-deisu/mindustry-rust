// Source: server/src/mindustry/server/ServerControl.java (registerCommands)
// Source: server/src/mindustry/server/ServerLauncher.java (Mod.init, ServerLoadEvent)
// Source: core/src/mindustry/mod/Mod.java
use super::ServerControl;
use crate::commands::Runner;
use mindustry::modding::java_mod::{CallbackId, CommandInfo, HostAction};
use std::io;

impl ServerControl {
    pub(super) fn register_plugin_commands(&mut self) -> io::Result<()> {
        if self.runtime.mods.java_provider().is_none() {
            return Ok(());
        }
        // Vars.netServer and its built-in client commands already exist when
        // ServerControl invokes Mod.registerServerCommands.
        self.runtime.mods.bind_java_client_commands(
            &self.runtime.net_server.java_client_command_metadata(),
        ).map_err(io::Error::other)?;
        let commands = self.handler.get_command_list().into_iter()
            .map(|command| CommandInfo {
                text: command.text.clone(),
                param_text: command.param_text.clone(),
                description: command.description.clone(),
            })
            .collect::<Vec<_>>();
        let actions = self.runtime.mods.with_java_logic(&self.runtime.logic, &self.runtime.network, || {
            self.runtime.mods.register_server_commands(&commands)
        })
            .map_err(io::Error::other)?;
        self.apply_plugin_actions(actions)
    }

    pub(crate) fn init_plugins(&mut self) -> io::Result<()> {
        let actions = self.runtime.mods.with_java_logic(&self.runtime.logic, &self.runtime.network, || {
            self.runtime.mods.init()
        }).map_err(io::Error::other)?;
        self.apply_plugin_actions(actions)
    }

    pub(crate) fn plugins_server_loaded(&mut self) -> io::Result<()> {
        let actions = self.runtime.mods.with_java_logic(&self.runtime.logic, &self.runtime.network, || {
            self.runtime.mods.fire_java_event("ServerLoadEvent", None)
        })
            .map_err(io::Error::other)?;
        self.apply_plugin_actions(actions)
    }

    pub(crate) fn init_net_server(&mut self) -> io::Result<()> {
        // NetServer's constructor registers its built-ins. Its ApplicationListener
        // init follows ServerLauncher.init, after Mod.init and ServerLoadEvent.
        let actions = self.runtime.mods.with_java_logic(&self.runtime.logic, &self.runtime.network, || {
            self.runtime.net_server.register_java_client_commands(&self.runtime.mods)
        })
            .map_err(io::Error::other)?;
        self.apply_plugin_actions(actions)
    }

    pub(super) fn run_plugin_command(
        &mut self,
        callback: CallbackId,
        args: &[&str],
    ) -> io::Result<()> {
        let actions = self.runtime.mods.with_java_logic(&self.runtime.logic, &self.runtime.network, || {
            self.runtime.mods.run_server_command(callback, args)
        })
            .map_err(io::Error::other)?;
        self.apply_plugin_actions(actions)
    }

    fn apply_plugin_actions(&mut self, actions: Vec<HostAction>) -> io::Result<()> {
        self.runtime.net_server.apply_java_actions(
            &mut self.runtime.network,
            &self.runtime.logic,
            actions,
        )?;
        self.take_java_server_commands()?;
        self.flush_logs()
    }

    // NetServer owns the client handler and player-message routing. Pull back
    // mutations to the live server handler after each callback, including those
    // issued by in-game client commands and player join/leave listeners.
    pub(super) fn take_java_server_commands(&mut self) -> io::Result<()> {
        for action in self.runtime.net_server.take_java_server_actions() {
            match action {
                HostAction::Register { client: false, command, callback } => {
                    self.handler.register(
                        command.text,
                        command.param_text,
                        command.description,
                        Runner::Plugin(callback),
                    ).map_err(io::Error::other)?;
                }
                HostAction::Remove { client: false, text } => self.handler.remove_command(&text),
                HostAction::SetPrefix { client: false, prefix } => self.handler.set_prefix(prefix),
                _ => unreachable!("NetServer delivers only server command mutations"),
            }
        }
        Ok(())
    }
}
