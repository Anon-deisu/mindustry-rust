// Source: core/src/mindustry/mod/Mod.java
// Source: core/src/mindustry/mod/Plugin.java
// Source: core/src/mindustry/mod/Mods.java
//! Mod bytecode shares a process with the Rust game, never a second game state.
//! An instance number denotes a Java object, not its mod's display name.

mod callbacks;
mod java_content;
mod vm;

pub use java_content::{ContentDeclaration, FieldValue};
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
    pub name: String,
    pub admin: bool,
    pub x: f32,
    pub y: f32,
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
        player: Option<usize>,
        text: String,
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
}

impl JavaHost {
    pub fn new() -> io::Result<Self> {
        let vm = Vm::get()?;
        vm.call(|env| {
            let object = env.new_object(&vm.bridge, "()V", &[])?;
            let bridge = env.new_global_ref(object)?;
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
            self.registry.borrow_mut().unload(instance);
            self.mods.borrow_mut().remove(&instance);
            Ok(())
        })
    }

    pub fn init(&self, instance: u64) -> io::Result<Vec<HostAction>> {
        let object = self.instance(instance)?;
        self.vm.call(|env| {
            let (_, actions, _) = enter(&self.registry, instance, || {
                env.call_method(&object, "init", "()V", &[])?.v()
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
            let _scope = java_content::Scope::new(prefix, counts);
            let (_, actions, declarations) = enter(&self.registry, instance, || {
                env.call_method(&object, "loadContent", "()V", &[])?.v()
            })?;
            Ok((actions, java_content::read(env, &declarations)?))
        })
    }

    pub fn pack_sprites(&self, instance: u64) -> io::Result<Vec<HostAction>> {
        let object = self.instance(instance)?;
        self.vm.call(|env| {
            let (_, actions, _) = enter(&self.registry, instance, || {
                env.call_method(
                    &object,
                    "packSprites",
                    "(Lmindustry/graphics/MultiPacker;)V",
                    &[self.packer.as_obj().into()],
                )?
                .v()
            })?;
            Ok(actions)
        })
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
        self.vm.call(|env| {
            let metadata = commands
                .iter()
                .flat_map(|command| [&command.text, &command.param_text, &command.description])
                .collect::<Vec<_>>();
            let metadata = strings(env, &metadata)?;
            env.call_method(
                handler,
                "seed",
                "([Ljava/lang/String;)V",
                &[(&metadata).into()],
            )?;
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
        let mut state = self.registry.borrow_mut();
        let object = match state.players.entry(data.identity) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let object = env.new_object(&self.vm.player, "()V", &[])?;
                entry.insert(env.new_global_ref(object)?)
            }
        };
        let name = env.new_string(&data.name)?;
        env.set_field(object.as_obj(), "id", "I", data.id.into())?;
        env.set_field(
            object.as_obj(),
            "name",
            "Ljava/lang/String;",
            (&name).into(),
        )?;
        env.set_field(object.as_obj(), "admin", "Z", data.admin.into())?;
        env.set_field(object.as_obj(), "x", "F", data.x.into())?;
        env.set_field(object.as_obj(), "y", "F", data.y.into())?;
        Ok(object.clone())
    }

    pub fn release_player(&self, identity: usize) -> io::Result<()> {
        self.registry.borrow_mut().players.remove(&identity);
        Ok(())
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
        let key = format!("mindustry.game.EventType${name}");
        let listeners = self
            .registry
            .borrow()
            .listeners
            .iter()
            .filter(|entry| entry.name == key)
            .cloned()
            .collect::<Vec<_>>();
        let Some(first) = listeners.first() else {
            return Ok(Vec::new());
        };
        self.vm.call(|env| {
            let event = if let Some(data) = player {
                let player = self.player(env, data)?;
                env.new_object(
                    &first.class,
                    "(Lmindustry/gen/Player;)V",
                    &[player.as_obj().into()],
                )?
            } else {
                env.new_object(&first.class, "()V", &[])?
            };
            let mut result = Vec::new();
            for entry in &listeners {
                let (_, actions, _) = enter(&self.registry, entry.owner, || {
                    env.call_method(
                        &entry.listener,
                        "get",
                        "(Ljava/lang/Object;)V",
                        &[(&event).into()],
                    )?
                    .v()
                })?;
                result.extend(actions);
            }
            Ok(result)
        })
    }
}
