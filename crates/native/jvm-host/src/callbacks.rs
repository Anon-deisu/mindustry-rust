// Source: Arc/arc-core/src/arc/Events.java
// Source: Arc/arc-core/src/arc/util/CommandHandler.java
// Source: Arc/arc-core/src/arc/util/Strings.java
// Source: core/src/mindustry/entities/comp/PlayerComp.java
//! Only a synchronous game-thread entry can access the active host.
use crate::{CallbackId, CommandInfo, HostAction, java_content, vm::string};
use jni::{
    JNIEnv, NativeMethod,
    errors::Result as JniResult,
    objects::{GlobalRef, JClass, JObject, JObjectArray, JString},
    sys::{JNI_FALSE, JNI_TRUE, jboolean},
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::c_void,
    rc::Rc,
};

#[derive(Clone)]
pub(crate) struct Command {
    pub owner: u64,
    pub client: bool,
    pub name: String,
    pub runner: GlobalRef,
}

#[derive(Clone)]
pub(crate) struct Listener {
    pub owner: u64,
    pub key: GlobalRef,
    pub name: Option<String>,
    pub listener: GlobalRef,
}

impl Listener {
    pub fn call(&self, env: &mut JNIEnv, event: &JObject) -> JniResult<()> {
        env.call_method(
            &self.listener,
            "get",
            "(Ljava/lang/Object;)V",
            &[event.into()],
        )?
        .v()
    }
}

#[derive(Default)]
pub(crate) struct Registry {
    sequence: u64,
    pub commands: HashMap<CallbackId, Command>,
    pub players: HashMap<usize, GlobalRef>,
    pub listeners: Vec<Listener>,
}

impl Registry {
    pub fn unload(&mut self, owner: u64) {
        self.commands.retain(|_, cmd| cmd.owner != owner);
        self.listeners.retain(|entry| entry.owner != owner);
    }

    fn remove_command(&mut self, client: bool, name: &str) {
        self.commands
            .retain(|_, entry| entry.client != client || entry.name != name);
    }
}

struct Scope {
    owner: Cell<u64>,
    registry: Rc<RefCell<Registry>>,
    actions: RefCell<Vec<HostAction>>,
    declarations: RefCell<Vec<(i32, GlobalRef)>>,
}

impl Scope {
    fn emit(&self, action: HostAction) {
        self.actions.borrow_mut().push(action);
    }
}

thread_local! {
    static CURRENT: RefCell<Option<Scope>> = const { RefCell::new(None) };
}

pub(crate) fn enter<T>(
    registry: &Rc<RefCell<Registry>>,
    owner: u64,
    body: impl FnOnce() -> JniResult<T>,
) -> JniResult<(T, Vec<HostAction>, Vec<(i32, GlobalRef)>)> {
    let previous = CURRENT.replace(Some(Scope {
        owner: Cell::new(owner),
        registry: registry.clone(),
        actions: RefCell::new(Vec::new()),
        declarations: RefCell::new(Vec::new()),
    }));
    let result = body();
    let scope = CURRENT.replace(previous).unwrap();
    Ok((
        result?,
        scope.actions.into_inner(),
        scope.declarations.into_inner(),
    ))
}

fn callback<T: Default>(
    env: &mut JNIEnv,
    body: impl FnOnce(&mut JNIEnv, &Scope) -> JniResult<T>,
) -> T {
    // A virtual Java getter such as getContentType() can itself invoke Log,
    // Events or another native method. Mutate only the individual queues.
    CURRENT.with_borrow(|context| {
        let Some(scope) = context.as_ref() else {
            let _ = env.throw_new(
                "java/lang/IllegalStateException",
                "This API requires a synchronous Rust game callback",
            );
            return T::default();
        };
        match body(env, scope) {
            Ok(value) => value,
            Err(jni::errors::Error::JavaException) => T::default(),
            Err(error) => {
                let _ = env.throw_new("java/lang/IllegalArgumentException", error.to_string());
                T::default()
            }
        }
    })
}

extern "system" fn register(
    mut env: JNIEnv,
    _: JClass,
    client: jboolean,
    text: JString,
    params: JString,
    description: JString,
    runner: JObject,
) {
    callback(&mut env, |env, scope| {
        let command = CommandInfo {
            text: string(env, &text)?,
            param_text: string(env, &params)?,
            description: string(env, &description)?,
        };
        let client = client != JNI_FALSE;
        let mut registry = scope.registry.borrow_mut();
        registry.remove_command(client, &command.text);
        registry.sequence += 1;
        let callback = registry.sequence;
        registry.commands.insert(
            callback,
            Command {
                owner: scope.owner.get(),
                client,
                name: command.text.clone(),
                runner: env.new_global_ref(runner)?,
            },
        );
        scope.emit(HostAction::Register {
            client,
            command,
            callback,
        });
        Ok(())
    });
}

extern "system" fn remove(mut env: JNIEnv, _: JClass, client: jboolean, text: JString) {
    callback(&mut env, |env, scope| {
        let text = string(env, &text)?;
        let client = client != JNI_FALSE;
        scope.registry.borrow_mut().remove_command(client, &text);
        scope.emit(HostAction::Remove { client, text });
        Ok(())
    });
}

extern "system" fn prefix(mut env: JNIEnv, _: JClass, client: jboolean, text: JString) {
    callback(&mut env, |env, scope| {
        scope.emit(HostAction::SetPrefix {
            client: client != JNI_FALSE,
            prefix: string(env, &text)?,
        });
        Ok(())
    });
}

extern "system" fn send(mut env: JNIEnv, _: JClass, player: JObject, text: JString) {
    callback(&mut env, |env, scope| {
        let receiver = if player.is_null() {
            None
        } else {
            let mut identity = None;
            for (id, object) in &scope.registry.borrow().players {
                if env.is_same_object(object, &player)? {
                    identity = Some(*id);
                    break;
                }
            }
            // A retained, disconnected Player must never become a broadcast.
            let Some(identity) = identity else {
                return Ok(());
            };
            Some(identity)
        };
        scope.emit(HostAction::SendMessage {
            player: receiver,
            text: string(env, &text)?,
        });
        Ok(())
    });
}

extern "system" fn log(
    mut env: JNIEnv,
    _: JClass,
    level: JString,
    format: JString,
    arguments: JObjectArray,
) {
    callback(&mut env, |env, scope| {
        let format = string(env, &format)?;
        let length = env.get_array_length(&arguments)?;
        let mut index = 0;
        let mut text = String::with_capacity(format.len());
        for ch in format.chars() {
            if ch == '@' && index < length {
                let argument = JString::from(env.get_object_array_element(&arguments, index)?);
                text.push_str(&string(env, &argument)?);
                env.delete_local_ref(argument)?;
                index += 1;
            } else {
                text.push(ch);
            }
        }
        scope.emit(HostAction::Log {
            level: string(env, &level)?,
            text,
        });
        Ok(())
    });
}

extern "system" fn subscribe(
    mut env: JNIEnv,
    _: JClass,
    key: JObject,
    name: JString,
    listener: JObject,
) {
    callback(&mut env, |env, scope| {
        let name = if name.is_null() {
            None
        } else {
            Some(string(env, &name)?)
        };
        scope.registry.borrow_mut().listeners.push(Listener {
            owner: scope.owner.get(),
            name,
            key: env.new_global_ref(key)?,
            listener: env.new_global_ref(listener)?,
        });
        Ok(())
    });
}

extern "system" fn unsubscribe(
    mut env: JNIEnv,
    _: JClass,
    class: JClass,
    listener: JObject,
) -> jboolean {
    callback(&mut env, |env, scope| {
        let mut registry = scope.registry.borrow_mut();
        for (i, entry) in registry.listeners.iter().enumerate() {
            if env.is_same_object(&entry.key, &class)?
                && env.is_same_object(&entry.listener, &listener)?
            {
                registry.listeners.remove(i);
                return Ok(JNI_TRUE);
            }
        }
        Ok(JNI_FALSE)
    })
}

/// A Java mod can fire its own class or enum events synchronously, including
/// inside another listener. Registrations belong to the callee, not the sender.
extern "system" fn fire(mut env: JNIEnv, _: JClass, key: JObject, event: JObject) {
    callback(&mut env, |env, scope| {
        let mut snapshot = Vec::new();
        for listener in &scope.registry.borrow().listeners {
            if env.is_same_object(&listener.key, &key)? {
                snapshot.push(listener.clone());
            }
        }
        for entry in snapshot {
            let sender = scope.owner.replace(entry.owner);
            let result = entry.call(env, &event);
            scope.owner.set(sender);
            result?;
        }
        Ok(())
    });
}

extern "system" fn clear_events(mut env: JNIEnv, _: JClass) {
    callback(&mut env, |_, scope| {
        scope.registry.borrow_mut().listeners.clear();
        Ok(())
    });
}

extern "system" fn declare(mut env: JNIEnv, _: JClass, object: JObject) {
    callback(&mut env, |env, scope| {
        let kind = java_content::declare(env, &object)?;
        let object = env.new_global_ref(object)?;
        scope.declarations.borrow_mut().push((kind, object));
        Ok(())
    });
}

pub fn bind(env: &mut JNIEnv, class: &GlobalRef) -> JniResult<()> {
    let methods = [
        (
            "register",
            "(ZLjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;)V",
            register as *mut c_void,
        ),
        ("remove", "(ZLjava/lang/String;)V", remove as *mut c_void),
        ("prefix", "(ZLjava/lang/String;)V", prefix as *mut c_void),
        (
            "sendMessage",
            "(Lmindustry/gen/Player;Ljava/lang/String;)V",
            send as *mut c_void,
        ),
        (
            "log",
            "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;)V",
            log as *mut c_void,
        ),
        (
            "subscribe",
            "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/Object;)V",
            subscribe as *mut c_void,
        ),
        (
            "unsubscribe",
            "(Ljava/lang/Class;Ljava/lang/Object;)Z",
            unsubscribe as *mut c_void,
        ),
        (
            "fire",
            "(Ljava/lang/Object;Ljava/lang/Object;)V",
            fire as *mut c_void,
        ),
        ("clearEvents", "()V", clear_events as *mut c_void),
        (
            "declareContent",
            "(Ljava/lang/Object;)V",
            declare as *mut c_void,
        ),
    ]
    .map(|(name, sig, fn_ptr)| NativeMethod {
        name: name.into(),
        sig: sig.into(),
        fn_ptr,
    });
    env.register_native_methods(class, &methods)
}
