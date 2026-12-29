// Source: core/src/mindustry/core/NetClient.java (custom packet handlers)
// Source: core/src/mindustry/core/NetServer.java (custom packet handlers)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use super::{HostAction, callback, enter, string};
use crate::{JavaHost, PlayerRef, vm::Vm};
use jni::{
    JNIEnv, NativeMethod,
    errors::Result as JniResult,
    objects::{GlobalRef, JByteArray, JClass, JObject, JObjectArray, JString},
    sys::{JNI_FALSE, jboolean},
};
use std::{cell::RefCell, collections::HashMap, ffi::c_void, fmt, io, rc::Rc};

enum Bytes {
    Native(Box<[u8]>),
    Java { vm: &'static Vm, array: GlobalRef },
}

/// The first JVM listener transfers the backing storage into a real byte[].
/// Retained Rust and script handles then read and write that exact array.
#[derive(Clone)]
pub struct PacketBytes {
    storage: Rc<RefCell<Bytes>>,
    len: usize,
}

impl fmt::Debug for PacketBytes {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("PacketBytes").field("len", &self.len).finish()
    }
}

impl PacketBytes {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self {
            len: bytes.len(),
            storage: Rc::new(RefCell::new(Bytes::Native(bytes.into_boxed_slice()))),
        }
    }
    pub fn allocation_id(&self) -> usize {
        Rc::as_ptr(&self.storage) as usize
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn get(&self, index: usize) -> io::Result<u8> {
        match &*self.storage.borrow() {
            Bytes::Native(bytes) => Ok(bytes[index]),
            Bytes::Java { vm, array } => vm.call(|env| {
                let mut byte = [0i8];
                env.get_byte_array_region(<&JByteArray>::from(array.as_obj()), index as i32, &mut byte)?;
                Ok(byte[0] as u8)
            }),
        }
    }
    pub fn set(&self, index: usize, value: u8) -> io::Result<()> {
        match &mut *self.storage.borrow_mut() {
            Bytes::Native(bytes) => {
                bytes[index] = value;
                Ok(())
            }
            Bytes::Java { vm, array } => vm.call(|env| {
                env.set_byte_array_region(<&JByteArray>::from(array.as_obj()), index as i32, &[value as i8])
            }),
        }
    }
    pub fn to_vec(&self) -> io::Result<Vec<u8>> {
        match &*self.storage.borrow() {
            Bytes::Native(bytes) => Ok(bytes.to_vec()),
            Bytes::Java { vm, array } => vm.call(|env| {
                env.convert_byte_array(<&JByteArray>::from(array.as_obj()))
            }),
        }
    }
    fn java_array(&self, env: &mut JNIEnv, vm: &'static Vm) -> JniResult<GlobalRef> {
        let mut storage = self.storage.borrow_mut();
        match &*storage {
            Bytes::Java { array, .. } => Ok(array.clone()),
            Bytes::Native(bytes) => {
                let array = env.byte_array_from_slice(bytes)?;
                let array = env.new_global_ref(array)?;
                *storage = Bytes::Java { vm, array: array.clone() };
                Ok(array)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub enum ReceivedPacket<'a> {
    Text(Option<&'a str>),
    Binary(&'a PacketBytes),
}

#[derive(Clone, Debug)]
pub enum SendPacket {
    Text(Option<String>),
    Binary(Vec<u8>),
}

#[derive(Clone)]
pub struct JavaPacketHandler {
    owner: u64,
    receiver: GlobalRef,
}

#[derive(Clone)]
pub enum PacketListener {
    Script(u64),
    Java(JavaPacketHandler),
}

#[derive(Default)]
struct List {
    ordered: Vec<PacketListener>,
    java: Option<GlobalRef>,
}

/// A listener is fetched just before each invocation, like Arc SeqIterator.
/// No list borrow survives the callback, which can change the sequence.
#[derive(Clone, Default)]
pub struct PacketList(Rc<RefCell<List>>);

impl PacketList {
    pub fn get(&self, index: usize) -> Option<PacketListener> {
        self.0.borrow().ordered.get(index).cloned()
    }

    // Each language owns the actual closures. Keep their shared invocation
    // order when a Seq is edited, including removals during iteration.
    fn replace(&self, java: bool, replacement: Vec<PacketListener>) {
        let mut list = self.0.borrow_mut();
        let mut next = replacement.into_iter();
        list.ordered.retain_mut(|handler| {
            if matches!(handler, PacketListener::Java(_)) != java {
                return true;
            }
            if let Some(value) = next.next() {
                *handler = value;
                true
            } else {
                false
            }
        });
        list.ordered.extend(next);
    }

    pub fn set_scripts(&self, ids: &[u64]) {
        self.replace(false, ids.iter().copied().map(PacketListener::Script).collect());
    }

    fn set_java(&self, env: &mut JNIEnv, seq: &JObject, owner: u64) -> JniResult<()> {
        let size = env.get_field(seq, "size", "I")?.i()?;
        let items = JObjectArray::from(env.get_field(seq, "items", "[Ljava/lang/Object;")?.l()?);
        let mut handlers = Vec::with_capacity(size as usize);
        let mut list = self.0.borrow_mut();
        if list.java.is_none() {
            list.java = Some(env.new_global_ref(seq)?);
        }
        for i in 0..size {
            let item = env.get_object_array_element(&items, i)?;
            let item = env.auto_local(item);
            let mut handler = None;
            for existing in &list.ordered {
                if let PacketListener::Java(existing) = existing
                    && env.is_same_object(&existing.receiver, &item)?
                {
                    handler = Some(existing.clone());
                    break;
                }
            }
            handlers.push(PacketListener::Java(match handler {
                Some(handler) => handler,
                None => JavaPacketHandler {
                    owner,
                    receiver: env.new_global_ref(&item)?,
                },
            }));
        }
        drop(list);
        self.replace(true, handlers);
        Ok(())
    }

    fn unload(&self, env: &mut JNIEnv, owner: u64) -> JniResult<()> {
        let mut list = self.0.borrow_mut();
        let mut index = 0i32;
        for entry in &list.ordered {
            if let PacketListener::Java(handler) = entry {
                if handler.owner == owner {
                    env.call_method(list.java.as_ref().unwrap(), "removeUnloaded", "(I)V", &[index.into()])?;
                } else {
                    index += 1;
                }
            }
        }
        list.ordered.retain(|entry| !matches!(entry, PacketListener::Java(h) if h.owner == owner));
        Ok(())
    }
}

#[derive(Clone, Default)]
pub struct PacketHandlers {
    channels: Rc<RefCell<[HashMap<String, PacketList>; 4]>>,
}

impl PacketHandlers {
    pub fn list(&self, server: bool, binary: bool, key: &str) -> PacketList {
        self.channels.borrow_mut()[2 * usize::from(server) + usize::from(binary)]
            .entry(key.into()).or_default().clone()
    }
    pub fn registered(&self, server: bool, binary: bool, key: &str) -> Option<PacketList> {
        self.channels.borrow()[2 * usize::from(server) + usize::from(binary)].get(key).cloned()
    }
    pub(crate) fn unload(&self, env: &mut JNIEnv, owner: u64) -> JniResult<()> {
        for channels in self.channels.borrow().iter() {
            for list in channels.values() {
                list.unload(env, owner)?;
            }
        }
        Ok(())
    }
}

impl JavaHost {
    pub fn packet_handlers(&self) -> PacketHandlers {
        self.registry.borrow().packets.clone()
    }

    pub fn call_packet(
        &self,
        handler: &JavaPacketHandler,
        player: Option<&PlayerRef>,
        packet: ReceivedPacket<'_>,
    ) -> io::Result<Vec<HostAction>> {
        self.vm.call(|env| {
            let player = player.map(|player| self.player(env, player)).transpose()?;
            let body = match packet {
                ReceivedPacket::Text(Some(text)) => env.new_string(text)?.into(),
                ReceivedPacket::Text(None) => JObject::null(),
                ReceivedPacket::Binary(bytes) => {
                    let array = bytes.java_array(env, self.vm)?;
                    env.new_local_ref(array)?
                }
            };
            let (_, actions, _) = enter(&self.registry, handler.owner, || {
                if let Some(player) = player {
                    env.call_method(
                        &handler.receiver,
                        "get",
                        "(Ljava/lang/Object;Ljava/lang/Object;)V",
                        &[player.as_obj().into(), (&body).into()],
                    )?.v()
                } else {
                    env.call_method(&handler.receiver, "get", "(Ljava/lang/Object;)V", &[(&body).into()])?.v()
                }
            })?;
            Ok(actions)
        })
    }
}

extern "system" fn changed(
    mut env: JNIEnv,
    _: JClass,
    server: jboolean,
    binary: jboolean,
    key: JString,
    seq: JObject,
) {
    callback(&mut env, |env, scope| {
        let key = string(env, &key)?;
        let handlers = scope.registry.borrow().packets.list(server != JNI_FALSE, binary != JNI_FALSE, &key);
        handlers.set_java(env, &seq, scope.owner.get())
    });
}

extern "system" fn send(
    mut env: JNIEnv,
    _: JClass,
    receiver: JObject,
    server: jboolean,
    reliable: jboolean,
    key: JString,
    text: JString,
    bytes: JByteArray,
) {
    callback(&mut env, |env, scope| {
        let target = if server != JNI_FALSE {
            None
        } else {
            let Some(target) = scope.registry.borrow().message_target(env, &receiver)? else {
                return Ok(());
            };
            Some(target)
        };
        let data = if bytes.is_null() {
            SendPacket::Text((!text.is_null()).then(|| string(env, &text)).transpose()?)
        } else {
            SendPacket::Binary(env.convert_byte_array(&bytes)?)
        };
        scope.emit(HostAction::CustomPacket {
            target,
            reliable: reliable != JNI_FALSE,
            key: (!key.is_null()).then(|| string(env, &key)).transpose()?,
            data,
        });
        Ok(())
    });
}

pub(super) fn bind(env: &mut JNIEnv, class: &GlobalRef) -> JniResult<()> {
    let methods = [
        ("packetChanged", "(ZZLjava/lang/String;Larc/struct/Seq;)V", changed as *mut c_void),
        ("packet", "(Lmindustry/net/NetConnection;ZZLjava/lang/String;Ljava/lang/String;[B)V", send as *mut c_void),
    ].map(|(name, sig, fn_ptr)| NativeMethod {
        name: name.into(),
        sig: sig.into(),
        fn_ptr,
    });
    env.register_native_methods(class, &methods)
}
