// Source: core/src/mindustry/mod/Mod.java
// Source: core/src/mindustry/mod/Plugin.java
// Source: core/src/mindustry/mod/Mods.java
//! Mod bytecode shares a process with the Rust game, never a second game state.
//! An instance number denotes a Java object, not its mod's display name.

mod callbacks;
mod game_view;
mod java_content;
mod java_player;
mod simulation;
mod java_sprites;
mod vm;
#[cfg(target_os = "android")]
pub use vm::{android_locale, android_time_zone, bind_android};

pub use java_content::{ContentDeclaration, FieldValue};
pub use game_view::{GameField, GameView, WorldQuery};
pub use callbacks::{ChatMessage, MenuCall, MessageTarget};
pub use callbacks::java_packets::{
    JavaPacketHandler, PacketBytes, PacketHandlers, PacketList, PacketListener, ReceivedPacket, SendPacket,
};
pub use java_player::PlayerConnection;
pub use simulation::{BlockRef, BuildingRef, ConfigValue, PendingEvent, SimulationEvent, TeamRef, TileRef, UnitRef};
pub use java_sprites::{SpriteImage, SpritePacker, SpriteRegion};
use jni::{
    JNIEnv,
    errors::Result as JniResult,
    objects::{GlobalRef, JObject, JValue},
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    io,
    path::Path,
    rc::Rc,
};

use callbacks::{Registry, enter};
use vm::{Vm, strings};

pub type CallbackId = u64;

#[derive(Clone, Debug)]
pub struct CommandInfo {
    pub text: String,
    pub param_text: String,
    pub description: String,
}

#[derive(Clone, Debug)]
pub struct PlayerRef {
    pub identity: usize,
    pub id: i32,
    pub team: i32,
    pub unit: Option<UnitRef>,
    pub connection: Option<PlayerConnection>,
    pub dead: bool,
    pub builder: bool,
    pub display_ammo: bool,
    pub name: String,
    pub plain_name: String,
    pub colored_name: String,
    pub locale: String,
    pub last_text: String,
    pub text_fade_time: f32,
    pub death_timer: f32,
    pub ping_text: Option<String>,
    pub ping_time: f32,
    pub ping_x: f32,
    pub ping_y: f32,
    pub color: [f32; 4],
    pub admin: bool,
    pub local: bool,
    pub added: bool,
    pub typing: bool,
    pub shooting: bool,
    pub boosting: bool,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub selected_rotation: i32,
    pub x: f32,
    pub y: f32,
}

enum Payload<'a> {
    Marker,
    Atlas,
    Trigger,
    Player(&'a PlayerRef),
    PlayerChat(&'a PlayerRef, &'a str),
    SaveLoad(bool),
}

#[derive(Clone, Debug)]
pub enum HostAction {
    Register {
        client: bool,
        command: CommandInfo,
        callback: CallbackId,
    },
    Remove {
        client: bool,
        text: String,
    },
    SetPrefix {
        client: bool,
        prefix: String,
    },
    Log {
        level: String,
        text: String,
    },
    SendMessage {
        text: String,
    },
    CustomPacket {
        target: Option<MessageTarget>,
        reliable: bool,
        key: Option<String>,
        data: SendPacket,
    },
    Chat {
        target: MessageTarget,
        sender: Option<usize>,
        message: ChatMessage,
    },
    Menu {
        target: MessageTarget,
        call: MenuCall,
    },
}

#[derive(Debug)]
pub struct LoadedJavaMod {
    pub instance: u64,
    pub plugin: bool,
    pub actions: Vec<HostAction>,
}

/// One game-owned loader chain. Global JNI references never escape the
/// host and a loaded mod cannot accidentally be copied by cloning metadata.
pub struct JavaHost {
    vm: &'static Vm,
    bridge: GlobalRef,
    handlers: [GlobalRef; 2],
    packer: GlobalRef,
    next_instance: Cell<u64>,
    mods: RefCell<HashMap<u64, GlobalRef>>,
    registry: Rc<RefCell<Registry>>,
    content_refs: RefCell<java_content::Refs>,
    entities: RefCell<simulation::Entities>,
}

impl JavaHost {
    pub fn new(headless: bool, directory: &Path) -> io::Result<Self> {
        let vm = Vm::get()?;
        let directory = std::path::absolute(directory)?;
        vm.call(|env| {
            #[cfg(not(target_os = "android"))]
            let activity = JObject::null();
            #[cfg(target_os = "android")]
            let activity = vm::activity(env)?;
            let directory = env.new_string(directory.to_string_lossy())?;
            let object = env.new_object(
                &vm.bridge,
                "(ZLjava/lang/String;Lmindustry/rust/Bridge$JarFactory;)V",
                &[headless.into(), (&directory).into(), (&activity).into()],
            )?;
            let bridge = env.new_global_ref(object)?;
            java_sprites::bind(env, &vm.packer)?;
            let packer = env.new_object(&vm.packer, "()V", &[])?;
            let packer = env.new_global_ref(packer)?;
            let mut handler = |prefix: &str| -> JniResult<GlobalRef> {
                let prefix = env.new_string(prefix)?;
                let handler =
                    env.new_object(&vm.handler, "(Ljava/lang/String;)V", &[(&prefix).into()])?;
                env.new_global_ref(handler)
            };
            Ok(Self {
                vm,
                bridge,
                handlers: [handler("")?, handler("/")?],
                packer,
                next_instance: Cell::new(1),
                mods: RefCell::new(HashMap::new()),
                registry: Rc::new(RefCell::new(Registry::default())),
                content_refs: RefCell::new(java_content::Refs::default()),
                entities: RefCell::new(simulation::Entities::default()),
            })
        })
    }

    pub fn java_version(&self) -> io::Result<String> {
        self.vm.call(|env| {
            let key = env.new_string("java.version")?;
            let value = env
                .call_static_method(
                    "java/lang/System",
                    "getProperty",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    &[(&key).into()],
                )?
                .l()?;
            vm::string(env, &value.into())
        })
    }

    pub fn load(
        &self,
        name: &str,
        path: &Path,
        main_class: &str,
        config_folder: &Path,
    ) -> io::Result<LoadedJavaMod> {
        let instance = self.next_instance.get();
        self.next_instance.set(instance + 1);
        let file = std::path::absolute(path)?;
        let result = self.vm.call(|env| {
            let source = env.new_string(file.to_string_lossy())?;
            let main = env.new_string(main_class)?;
            let folder = env.new_string(config_folder.to_string_lossy())?;
            let (object, actions, _) =
                enter(&self.registry, instance, || {
                    env.call_method(&self.bridge, "load",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Lmindustry/mod/Mod;",
                    &[(&source).into(), (&main).into(), (&folder).into()])?.l()
                })?;
            let plugin = env.is_instance_of(&object, &self.vm.plugin)?;
            self.mods
                .borrow_mut()
                .insert(instance, env.new_global_ref(object)?);
            Ok(LoadedJavaMod {
                instance,
                plugin,
                actions,
            })
        });
        result.map_err(|error| {
            self.registry.borrow_mut().unload(instance);
            io::Error::other(format!("Error loading mod {name} ({main_class}): {error}"))
        })
    }

    fn instance(&self, id: u64) -> io::Result<GlobalRef> {
        self.mods.borrow().get(&id).cloned().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("Java mod {id} is not loaded"),
            )
        })
    }

    pub fn unload(&self, instance: u64) -> io::Result<()> {
        let object = self.instance(instance)?;
        self.vm.call(|env| {
            env.call_method(
                &self.bridge,
                "unload",
                "(Lmindustry/mod/Mod;)V",
                &[object.as_obj().into()],
            )?;
            self.packet_handlers().unload(env, instance)?;
            self.registry.borrow_mut().unload(instance);
            self.mods.borrow_mut().remove(&instance);
            // Closing a mod's class loader does not remove loaded content;
            // it remains registered until the game reloads its content.
            Ok(())
        })
    }

    pub fn init(&self, instance: u64) -> io::Result<Vec<HostAction>> {
        self.registry.borrow_mut().native_registered = true;
        let object = self.instance(instance)?;
        self.vm.call(|env| {
            let (_, actions, _) = enter(&self.registry, instance, || {
                env.call_method(
                    &self.bridge,
                    "init",
                    "(Lmindustry/mod/Mod;Larc/util/CommandHandler;)V",
                    &[object.as_obj().into(), self.handlers[0].as_obj().into()],
                )?
                .v()
            })?;
            Ok(actions)
        })
    }

    pub fn load_content(
        &self,
        instance: u64,
        prefix: &str,
        counts: [i32; 18],
    ) -> io::Result<(Vec<HostAction>, Vec<ContentDeclaration>)> {
        let object = self.instance(instance)?;
        self.vm.call(|env| {
            let (_, mut actions, declarations) = enter(&self.registry, instance, || {
                java_content::load(env, &self.vm.bridge, object.as_obj(), prefix, counts)
            })?;
            // Extracting UnitType metadata can invoke a mod's constructor
            // supplier. Keep its logging and subscriptions owned by this mod.
            let (content, metadata_actions, _) = enter(&self.registry, instance, || {
                java_content::read(env, &declarations)
            })?;
            actions.extend(metadata_actions);
            self.content_refs.borrow_mut().add(env, instance, &declarations)?;
            Ok((actions, content))
        })
    }

    pub fn pack_sprites(
        &self,
        instance: u64,
        packer: &mut dyn SpritePacker,
    ) -> io::Result<Vec<HostAction>> {
        let object = self.instance(instance)?;
        self.vm.call(|env| {
            let (_, actions, _) = enter(&self.registry, instance, || {
                java_sprites::enter(packer, || {
                    env.call_method(
                        &object,
                        "packSprites",
                        "(Lmindustry/graphics/MultiPacker;)V",
                        &[self.packer.as_obj().into()],
                    )?
                    .v()
                })
            })?;
            Ok(actions)
        })
    }

    pub fn atlas_packed(&self, packer: &mut dyn SpritePacker) -> io::Result<Vec<HostAction>> {
        java_sprites::enter(packer, || self.dispatch("AtlasPackEvent", Payload::Atlas))
    }

    pub fn register_server_commands(
        &self,
        instance: u64,
        commands: &[CommandInfo],
    ) -> io::Result<Vec<HostAction>> {
        self.register(instance, commands, false)
    }

    pub fn register_client_commands(
        &self,
        instance: u64,
        commands: &[CommandInfo],
    ) -> io::Result<Vec<HostAction>> {
        self.register(instance, commands, true)
    }

    /// Dedicated servers construct NetServer before ServerControl, but invoke
    /// Mod.registerClientCommands only after firing ServerLoadEvent.
    pub fn bind_client_commands(&self, commands: &[CommandInfo]) -> io::Result<()> {
        self.registry.borrow_mut().native_registered = true;
        self.vm.call(|env| self.seed(env, commands, true))
    }

    fn seed(&self, env: &mut JNIEnv, commands: &[CommandInfo], client: bool) -> JniResult<()> {
        let metadata = commands
            .iter()
            .flat_map(|command| [&command.text, &command.param_text, &command.description])
            .collect::<Vec<_>>();
        let metadata = strings(env, &metadata)?;
        let handler = &self.handlers[usize::from(client)];
        env.call_method(
            &self.bridge,
            "seed",
            "(Larc/util/CommandHandler;[Ljava/lang/String;Z)V",
            &[handler.as_obj().into(), (&metadata).into(), client.into()],
        )?
        .v()
    }

    fn register(
        &self,
        instance: u64,
        commands: &[CommandInfo],
        client: bool,
    ) -> io::Result<Vec<HostAction>> {
        let object = self.instance(instance)?;
        let handler = &self.handlers[usize::from(client)];
        let method = if client {
            "registerClientCommands"
        } else {
            "registerServerCommands"
        };
        self.registry.borrow_mut().native_registered = true;
        self.vm.call(|env| {
            self.seed(env, commands, client)?;
            let (_, actions, _) = enter(&self.registry, instance, || {
                env.call_method(
                    &object,
                    method,
                    "(Larc/util/CommandHandler;)V",
                    &[handler.as_obj().into()],
                )?
                .v()
            })?;
            Ok(actions)
        })
    }

    /// Keep the same Java Player across requests for the same Rust allocation.
    /// A recycled network ID deliberately does not reuse a player.
    fn player(&self, env: &mut JNIEnv, data: &PlayerRef) -> JniResult<GlobalRef> {
        let team = self.team(env, data.team)?;
        let unit = data.unit.as_ref().map(|unit| self.unit(env, unit)).transpose()?;
        let mut state = self.registry.borrow_mut();
        let receiver = match state.players.entry(data.identity) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let object = env.new_object(&self.vm.player, "()V", &[])?;
                entry.insert(callbacks::PlayerReceiver {
                    object: env.new_global_ref(object)?,
                    connection: None,
                })
            }
        };
        receiver.update_connection(self, env, data.connection.as_ref())?;
        let player = receiver.object.as_obj();
        let null = JObject::null();
        env.set_field(player, "team", "Lmindustry/game/Team;", team.as_obj().into())?;
        env.set_field(player, "unit", "Lmindustry/gen/Unit;",
            unit.as_ref().map_or(&null, GlobalRef::as_obj).into())?;
        let ping = data.ping_text.as_ref().map(|text| env.new_string(text)).transpose()?;
        let ping = ping.as_ref().map_or(&null, |value| value.as_ref());
        env.set_field(player, "pingText", "Ljava/lang/String;", ping.into())?;
        env.set_field(player, "id", "I", data.id.into())?;
        env.set_field(
            player,
            "selectedRotation",
            "I",
            data.selected_rotation.into(),
        )?;
        for (field, value) in [
            ("name", &data.name),
            ("plainName", &data.plain_name),
            ("coloredName", &data.colored_name),
            ("locale", &data.locale),
            ("lastText", &data.last_text),
        ] {
            let text = env.new_string(value)?;
            env.set_field(player, field, "Ljava/lang/String;", (&text).into())?;
        }
        for (field, value) in [
            ("admin", data.admin),
            ("local", data.local),
            ("added", data.added),
            ("dead", data.dead),
            ("builder", data.builder),
            ("displayAmmo", data.display_ammo),
            ("typing", data.typing),
            ("shooting", data.shooting),
            ("boosting", data.boosting),
        ] {
            env.set_field(player, field, "Z", value.into())?;
        }
        for (field, value) in [
            ("x", data.x),
            ("y", data.y),
            ("mouseX", data.mouse_x),
            ("mouseY", data.mouse_y),
            ("deathTimer", data.death_timer),
            ("textFadeTime", data.text_fade_time),
            ("pingTime", data.ping_time),
            ("pingX", data.ping_x),
            ("pingY", data.ping_y),
        ] {
            env.set_field(player, field, "F", value.into())?;
        }
        let color = env
            .get_field(player, "color", "Larc/graphics/Color;")?
            .l()?;
        for (channel, value) in ["r", "g", "b", "a"].into_iter().zip(data.color) {
            env.set_field(&color, channel, "F", value.into())?;
        }
        Ok(receiver.object.clone())
    }

    pub fn release_player(&self, identity: usize) -> io::Result<()> {
        if let Some(receiver) = self.registry.borrow_mut().players.remove(&identity) {
            self.vm.call(|env| receiver.detach(env))?;
        }
        Ok(())
    }

    pub fn callback_owner(&self, callback: CallbackId) -> Option<u64> {
        self.registry
            .borrow()
            .commands
            .get(&callback)
            .map(|command| command.owner)
    }

    pub fn run_command(
        &self,
        callback: CallbackId,
        args: &[&str],
        player: Option<&PlayerRef>,
    ) -> io::Result<Vec<HostAction>> {
        let command = self
            .registry
            .borrow()
            .commands
            .get(&callback)
            .cloned()
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("Java command {callback} is no longer registered"),
                )
            })?;
        self.vm.call(|env| {
            let values = strings(env, args)?;
            let player = player.map(|player| self.player(env, player)).transpose()?;
            let null = JObject::null();
            let parameter = player.as_ref().map_or(&null, |object| object.as_obj());
            let (_, actions, _) = enter(&self.registry, command.owner, || {
                env.call_method(
                    &command.runner,
                    "accept",
                    "([Ljava/lang/String;Ljava/lang/Object;)V",
                    &[(&values).into(), JValue::Object(parameter)],
                )?
                .v()
            })?;
            Ok(actions)
        })
    }

    pub fn fire_event(
        &self,
        name: &str,
        player: Option<&PlayerRef>,
    ) -> io::Result<Vec<HostAction>> {
        let result = self.dispatch(name, player.map_or(Payload::Marker, Payload::Player));
        if name == "ResetEvent" {
            self.entities.borrow_mut().clear();
        }
        result
    }

    pub fn fire_player_chat(
        &self,
        player: &PlayerRef,
        message: &str,
    ) -> io::Result<Vec<HostAction>> {
        self.dispatch("PlayerChatEvent", Payload::PlayerChat(player, message))
    }

    pub fn fire_save_load(&self, is_map: bool) -> io::Result<Vec<HostAction>> {
        self.dispatch("SaveLoadEvent", Payload::SaveLoad(is_map))
    }

    pub fn fire_trigger(&self, name: &str) -> io::Result<Vec<HostAction>> {
        self.dispatch(name, Payload::Trigger)
    }

    pub fn has_trigger(&self, name: &str) -> bool {
        self.registry.borrow().listeners.iter().any(|entry| entry.name.as_deref() == Some(name))
    }

    fn dispatch(&self, name: &str, payload: Payload<'_>) -> io::Result<Vec<HostAction>> {
        let class_name;
        let key = if matches!(payload, Payload::Trigger) {
            name
        } else {
            class_name = format!("mindustry.game.EventType${name}");
            &class_name
        };
        let listeners = self
            .registry
            .borrow()
            .listeners
            .iter()
            .filter(|entry| entry.name.as_deref() == Some(key))
            .cloned()
            .collect::<Vec<_>>();
        let Some(first) = listeners.first() else {
            return Ok(Vec::new());
        };
        self.vm.call(|env| {
            let event = match payload {
                Payload::Marker => env.new_object(&first.key, "()V", &[])?,
                Payload::Trigger => env.new_local_ref(&first.key)?,
                Payload::Atlas => env.new_object(
                    &first.key,
                    "(Lmindustry/graphics/MultiPacker;)V",
                    &[self.packer.as_obj().into()],
                )?,
                Payload::Player(data) => {
                    let player = self.player(env, data)?;
                    env.new_object(
                        &first.key,
                        "(Lmindustry/gen/Player;)V",
                        &[player.as_obj().into()],
                    )?
                }
                Payload::PlayerChat(data, message) => {
                    let player = self.player(env, data)?;
                    let message = env.new_string(message)?;
                    env.new_object(
                        &first.key,
                        "(Lmindustry/gen/Player;Ljava/lang/String;)V",
                        &[player.as_obj().into(), (&message).into()],
                    )?
                }
                Payload::SaveLoad(is_map) => {
                    env.new_object(&first.key, "(Z)V", &[is_map.into()])?
                }
            };
            let mut result = Vec::new();
            for entry in &listeners {
                let (_, actions, _) =
                    enter(&self.registry, entry.owner, || entry.call(env, &event))?;
                result.extend(actions);
            }
            Ok(result)
        })
    }
}
