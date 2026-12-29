// Source: core/src/mindustry/mod/Mod.java
// Source: core/src/mindustry/mod/Plugin.java
// Source: core/src/mindustry/mod/Mods.java
//! The JNI host owns Java class loaders and global references. Mods owns their
//! game lifetime and the ordered callbacks into the Rust command registries.
mod content;
mod game_view;
pub(crate) mod simulation;

use super::{LoadedMod, Mods};
use crate::{
    arc::{settings::Settings, util::log},
    core::Version,
};
use mindustry_jvm_host::JavaHost;
#[cfg(target_os = "android")]
pub use mindustry_jvm_host::bind_android;
pub use mindustry_jvm_host::{
    CallbackId, CommandInfo, HostAction, PlayerRef, SpriteImage, SpritePacker, SpriteRegion,
};
pub use mindustry_jvm_host::{ChatMessage, MenuCall, MessageTarget, PlayerConnection};
pub use mindustry_jvm_host::UnitRef;
use std::{cell::RefCell, io, path::Path, rc::Rc};

pub fn java_log(level: &str, text: &str) {
    let level = match level {
        "debug" => log::Level::Debug,
        "info" => log::Level::Info,
        "warn" => log::Level::Warn,
        "err" => log::Level::Error,
        _ => log::Level::None,
    };
    log::log(level, format_args!("{text}"));
}

// Before the network module exists, Call.sendMessage has only the local log
// as its recipient. Command registration runs later with a live handler.
fn before_network(actions: Vec<HostAction>) -> io::Result<()> {
    for action in actions {
        match action {
            HostAction::Log { level, text } => java_log(&level, &text),
            HostAction::SendMessage { text } => log::info!("{text}"),
            // These @Remote overloads have no local body and no clients before init.
            HostAction::Chat { .. } | HostAction::Menu { .. } | HostAction::CustomPacket { .. } => continue,
            other => {
                return Err(io::Error::other(format!(
                    "No command or player owner for {other:?}"
                )));
            }
        }
    }
    Ok(())
}

struct Binding {
    owner: u64,
    client: bool,
    text: String,
}

struct Provider {
    host: JavaHost,
    game: RefCell<game_view::Identities>,
    bindings: RefCell<Vec<Binding>>,
}

/// A command runner may keep this handle after registration. It does not
/// keep an individual mod loaded: removal closes that mod's loader.
#[derive(Clone)]
pub struct JavaModProvider(Rc<Provider>);

#[derive(Clone, Debug)]
pub(crate) struct JavaContentView(std::rc::Weak<Provider>);

pub(crate) struct JavaContentMapper(Rc<Provider>);

impl Drop for JavaContentMapper {
    fn drop(&mut self) {
        if let Err(error) = self.0.host.set_content_mapper(None) {
            log::error!("Error clearing temporary content mapper: {error}");
        }
    }
}

impl crate::content::ContentRegistry {
    pub(crate) fn java_mapper(
        &self,
        header: &crate::io::save_version::ContentHeader,
    ) -> io::Result<Option<JavaContentMapper>> {
        let Some(provider) = self.java_content.as_ref().and_then(|view| view.0.upgrade()) else {
            return Ok(None);
        };
        let rows = header.mapped.as_ref().unwrap().iter()
            .map(|(kind, row)| (*kind as i32, row.as_slice()))
            .collect::<Vec<_>>();
        provider.host.set_content_mapper(Some(&rows))?;
        Ok(Some(JavaContentMapper(provider)))
    }
}

impl JavaModProvider {
    fn new(headless: bool, directory: &Path) -> io::Result<Self> {
        let host = JavaHost::new(headless, directory)?;
        host.bind_teams(crate::game::Team::all().iter().map(simulation::team_ref))?;
        Ok(Self(Rc::new(Provider {
            host,
            game: RefCell::default(),
            bindings: RefCell::new(Vec::new()),
        })))
    }

    fn remember(&self, actions: &[HostAction]) {
        for action in actions {
            match action {
                HostAction::Register {
                    client,
                    command,
                    callback,
                } => {
                    let mut bindings = self.0.bindings.borrow_mut();
                    bindings.retain(|b| b.client != *client || b.text != command.text);
                    // One event can run listeners belonging to several mods.
                    // A later listener may already have removed this command.
                    if let Some(owner) = self.0.host.callback_owner(*callback) {
                        bindings.push(Binding {
                            owner,
                            client: *client,
                            text: command.text.clone(),
                        });
                    }
                }
                HostAction::Remove { client, text } => {
                    self.0
                        .bindings
                        .borrow_mut()
                        .retain(|b| b.client != *client || b.text != *text);
                }
                _ => {}
            }
        }
    }

    fn run_command(
        &self,
        callback: CallbackId,
        args: &[&str],
        player: Option<&PlayerRef>,
    ) -> Result<Vec<HostAction>, String> {
        let actions = self
            .0
            .host
            .run_command(callback, args, player)
            .map_err(|e| e.to_string())?;
        self.remember(&actions);
        Ok(actions)
    }

    pub fn java_version(&self) -> io::Result<String> {
        self.0.host.java_version()
    }

    pub fn run_client_command(
        &self,
        callback: CallbackId,
        args: &[&str],
        player: &PlayerRef,
    ) -> Result<Vec<HostAction>, String> {
        self.run_command(callback, args, Some(player))
    }

    pub fn fire_event(
        &self,
        name: &str,
        player: Option<&PlayerRef>,
    ) -> Result<Vec<HostAction>, String> {
        let actions = self
            .0
            .host
            .fire_event(name, player)
            .map_err(|e| e.to_string())?;
        self.remember(&actions);
        Ok(actions)
    }

    pub fn fire_player_chat(
        &self,
        player: &PlayerRef,
        message: &str,
    ) -> Result<Vec<HostAction>, String> {
        let actions = self
            .0
            .host
            .fire_player_chat(player, message)
            .map_err(|e| e.to_string())?;
        self.remember(&actions);
        Ok(actions)
    }

    pub fn fire_save_load(&self, is_map: bool) -> Result<Vec<HostAction>, String> {
        let actions = self
            .0
            .host
            .fire_save_load(is_map)
            .map_err(|e| e.to_string())?;
        self.remember(&actions);
        Ok(actions)
    }

    pub fn fire_trigger(&self, name: &str) -> Result<Vec<HostAction>, String> {
        let actions = self.0.host.fire_trigger(name).map_err(|e| e.to_string())?;
        self.remember(&actions);
        Ok(actions)
    }

    pub fn release_player(&self, identity: usize) -> Result<(), String> {
        self.0
            .host
            .release_player(identity)
            .map_err(|e| e.to_string())
    }

    pub(crate) fn packet_handlers(&self) -> mindustry_jvm_host::PacketHandlers {
        self.0.host.packet_handlers()
    }

    pub(crate) fn call_packet(
        &self,
        handler: &mindustry_jvm_host::JavaPacketHandler,
        player: Option<&PlayerRef>,
        packet: mindustry_jvm_host::ReceivedPacket<'_>,
    ) -> Result<Vec<HostAction>, String> {
        let actions = self.0.host.call_packet(handler, player, packet).map_err(|e| e.to_string())?;
        self.remember(&actions);
        Ok(actions)
    }
}

struct Mod {
    name: String,
    instance: u64,
}

pub(super) struct JavaMods {
    version: Version,
    failed_to_launch: bool,
    provider: Option<JavaModProvider>,
    loaded: Vec<Mod>,
    unloaded: Vec<HostAction>,
}

impl JavaMods {
    pub(super) fn new() -> Self {
        Self {
            version: Version::custom(),
            failed_to_launch: false,
            provider: None,
            loaded: Vec::new(),
            unloaded: Vec::new(),
        }
    }

    pub(super) fn begin_load(
        &mut self,
        version: &Version,
        failed_to_launch: bool,
    ) -> io::Result<()> {
        while let Some(last) = self.loaded.last() {
            self.unload(&last.name.clone())?;
        }
        if let Some(provider) = &self.provider {
            provider.0.host.reset_content_catalog()?;
        }
        self.version = version.clone();
        self.failed_to_launch = failed_to_launch;
        Ok(())
    }

    pub(super) fn load(
        &mut self,
        loaded: &mut LoadedMod,
        directory: &Path,
        settings: &Settings,
        headless: bool,
        skip_mod_code: bool,
    ) -> io::Result<()> {
        let Some(main) = loaded.java_entrypoint.take() else {
            return Ok(());
        };
        // loadMod's code gate is intentionally stricter than isSupported:
        // headless bypasses only the minimum Java API major.
        if skip_mod_code
            || (self.failed_to_launch && settings.get_bool_or("modcrashdisable", true))
            || !loaded.should_be_enabled(settings)
            || !self
                .version
                .is_at_least(loaded.meta.min_game_version.as_deref())
            || (!headless && loaded.meta.min_major() < 154 && !loaded.meta.legacy_compatible)
            || loaded.meta.is_blacklisted()
            || !loaded.enabled()
        {
            return Ok(());
        }
        if cfg!(target_os = "ios") {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Java class mods are not supported on iOS.",
            ));
        }
        if self.provider.is_none() {
            self.provider = Some(JavaModProvider::new(headless, directory)?);
        }
        let provider = self.provider.as_ref().unwrap();
        let folder = std::path::absolute(directory.join(loaded.meta.name.as_ref().unwrap()))?;
        let class = provider
            .0
            .host
            .load(&loaded.name, &loaded.file, &main, &folder)?;
        if let Err(error) = before_network(class.actions) {
            provider.0.host.unload(class.instance)?;
            return Err(error);
        }
        // Plugin extends Mod and is always hidden, irrespective of metadata.
        loaded.meta.hidden |= class.plugin;
        loaded.java_entrypoint = Some(main);
        self.loaded.push(Mod {
            name: loaded.name.clone(),
            instance: class.instance,
        });
        Ok(())
    }

    pub(super) fn unload(&mut self, name: &str) -> io::Result<()> {
        let Some(index) = self.loaded.iter().position(|class| class.name == name) else {
            return Ok(());
        };
        let instance = self.loaded[index].instance;
        let provider = self.provider.as_ref().unwrap();
        provider.0.host.unload(instance)?;
        self.loaded.remove(index);
        provider.0.bindings.borrow_mut().retain(|binding| {
            if binding.owner == instance {
                self.unloaded.push(HostAction::Remove {
                    client: binding.client,
                    text: binding.text.clone(),
                });
                false
            } else {
                true
            }
        });
        Ok(())
    }
}

impl Drop for JavaMods {
    fn drop(&mut self) {
        if let Some(provider) = &self.provider {
            for class in self.loaded.iter().rev() {
                if let Err(error) = provider.0.host.unload(class.instance) {
                    log::error!("Error closing mod {}: {error}", class.name);
                }
            }
            if let Err(error) = provider.0.host.reset_content_catalog() {
                log::error!("Error releasing Java mod content: {error}");
            }
        }
    }
}

impl Mods {
    pub fn java_provider(&self) -> Option<JavaModProvider> {
        self.java.provider.clone()
    }

    pub fn take_unloaded_java_actions(&mut self) -> Vec<HostAction> {
        std::mem::take(&mut self.java.unloaded)
    }

    fn each_class(
        &self,
        mut invoke: impl FnMut(&JavaHost, u64, &LoadedMod) -> io::Result<Vec<HostAction>>,
    ) -> Result<Vec<HostAction>, String> {
        let Some(provider) = &self.java.provider else {
            return Ok(Vec::new());
        };
        let mut actions = Vec::new();
        for loaded in self.ordered_mods() {
            let Some(class) = self
                .java
                .loaded
                .iter()
                .find(|class| class.name == loaded.name)
            else {
                continue;
            };
            let result = invoke(&provider.0.host, class.instance, loaded).map_err(|error| {
                format!(
                    "Error loading mod {}: {error}",
                    loaded.meta.name.as_deref().unwrap()
                )
            })?;
            provider.remember(&result);
            actions.extend(result);
        }
        Ok(actions)
    }

    pub fn init(&self) -> Result<Vec<HostAction>, String> {
        self.each_class(|host, instance, _| host.init(instance))
    }

    pub fn pack_java_sprites(
        &self,
        loaded: &LoadedMod,
        packer: &mut dyn SpritePacker,
    ) -> io::Result<()> {
        if let Some(class) = self
            .java
            .loaded
            .iter()
            .find(|class| class.name == loaded.name)
        {
            let host = &self.java.provider.as_ref().unwrap().0.host;
            before_network(host.pack_sprites(class.instance, packer)?)?;
        }
        Ok(())
    }

    pub fn java_atlas_packed(&self, packer: &mut dyn SpritePacker) -> io::Result<()> {
        if let Some(provider) = &self.java.provider {
            before_network(provider.0.host.atlas_packed(packer)?)?;
        }
        Ok(())
    }

    pub fn bind_java_client_commands(&self, commands: &[CommandInfo]) -> Result<(), String> {
        if let Some(provider) = &self.java.provider {
            provider
                .0
                .host
                .bind_client_commands(commands)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    fn register_java_commands(
        &self,
        client: bool,
        commands: &[CommandInfo],
    ) -> Result<Vec<HostAction>, String> {
        let mut commands = commands.to_vec();
        self.each_class(|host, instance, _| {
            let actions = if client {
                host.register_client_commands(instance, &commands)?
            } else {
                host.register_server_commands(instance, &commands)?
            };
            // Each next mod sees the changes made to the same CommandHandler.
            for action in &actions {
                match action {
                    HostAction::Register {
                        client: target,
                        command,
                        ..
                    } if *target == client => {
                        commands.retain(|entry| entry.text != command.text);
                        commands.push(command.clone());
                    }
                    HostAction::Remove {
                        client: target,
                        text,
                    } if *target == client => {
                        commands.retain(|entry| entry.text != *text);
                    }
                    _ => {}
                }
            }
            Ok(actions)
        })
    }

    pub fn register_server_commands(
        &self,
        commands: &[CommandInfo],
    ) -> Result<Vec<HostAction>, String> {
        self.register_java_commands(false, commands)
    }

    pub fn register_client_commands(
        &self,
        commands: &[CommandInfo],
    ) -> Result<Vec<HostAction>, String> {
        self.register_java_commands(true, commands)
    }

    pub fn run_server_command(
        &self,
        callback: CallbackId,
        args: &[&str],
    ) -> Result<Vec<HostAction>, String> {
        self.java
            .provider
            .as_ref()
            .unwrap()
            .run_command(callback, args, None)
    }

    pub fn fire_java_event(
        &self,
        name: &str,
        player: Option<&PlayerRef>,
    ) -> Result<Vec<HostAction>, String> {
        match &self.java.provider {
            Some(provider) => provider.fire_event(name, player),
            None => Ok(Vec::new()),
        }
    }

    pub fn fire_java_load_event(&self, name: &str) -> io::Result<()> {
        before_network(self.fire_java_event(name, None).map_err(io::Error::other)?)
    }
}
