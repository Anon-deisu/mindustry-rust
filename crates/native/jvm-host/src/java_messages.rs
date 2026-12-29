// Source: core/src/mindustry/entities/comp/PlayerComp.java
// Source: core/src/mindustry/core/NetClient.java
// Source: core/src/mindustry/ui/Menus.java
use super::{HostAction, Registry, callback, string};
use jni::{
    JNIEnv, NativeMethod,
    errors::Result as JniResult,
    objects::{GlobalRef, JClass, JObject, JString},
    sys::{JNI_FALSE, jboolean, jfloat, jint},
};
use std::ffi::c_void;

#[derive(Clone, Copy, Debug)]
pub enum MessageTarget {
    Broadcast,
    Player(usize),
    Connection { player: usize, identity: usize },
}

#[derive(Clone, Debug)]
pub enum ChatMessage {
    Formatted { text: String, raw: Option<String> },
    Unformatted(String),
}

#[derive(Clone, Debug)]
pub enum MenuCall {
    Announce(Option<String>),
    InfoMessage(Option<String>),
    InfoToast {
        text: Option<String>,
        duration: f32,
    },
    WarningToast {
        unicode: i32,
        text: Option<String>,
    },
    InfoPopup {
        text: Option<String>,
        id: Option<String>,
        with_id: bool,
        reliable: bool,
        duration: f32,
        align: i32,
        padding: [i32; 4],
    },
    HudText {
        text: Option<String>,
        reliable: bool,
    },
    HideHudText,
}

impl Registry {
    /// Both the receiver and the optional sender are checked against the same
    /// live JNI references. A retained disconnected object is not a broadcast.
    pub(super) fn message_target(&self, env: &JNIEnv, object: &JObject) -> JniResult<Option<MessageTarget>> {
        if object.is_null() {
            return Ok(Some(MessageTarget::Broadcast));
        }
        for (&player, receiver) in &self.players {
            if env.is_same_object(&receiver.object, object)? {
                return Ok(Some(MessageTarget::Player(player)));
            }
            if let Some((identity, con)) = &receiver.connection
                && env.is_same_object(con, object)?
            {
                return Ok(Some(MessageTarget::Connection {
                    player,
                    identity: *identity,
                }));
            }
        }
        Ok(None)
    }
}

fn optional(env: &mut JNIEnv, text: &JString) -> JniResult<Option<String>> {
    (!text.is_null()).then(|| string(env, text)).transpose()
}

extern "system" fn send(mut env: JNIEnv, _: JClass, text: JString) {
    callback(&mut env, |env, scope| {
        scope.emit(HostAction::SendMessage {
            text: string(env, &text)?,
        });
        Ok(())
    });
}

extern "system" fn chat(
    mut env: JNIEnv,
    _: JClass,
    target: JObject,
    from: JObject,
    text: JString,
    raw: JString,
    format: jboolean,
) {
    callback(&mut env, |env, scope| {
        let registry = scope.registry.borrow();
        let Some(target) = registry.message_target(env, &target)? else {
            return Ok(());
        };
        let sender = if from.is_null() {
            None
        } else {
            let Some(MessageTarget::Player(identity)) = registry.message_target(env, &from)? else {
                return Ok(());
            };
            Some(identity)
        };
        let text = string(env, &text)?;
        let message = if format != JNI_FALSE {
            ChatMessage::Unformatted(text)
        } else {
            ChatMessage::Formatted {
                text,
                raw: optional(env, &raw)?,
            }
        };
        scope.emit(HostAction::Chat {
            target,
            sender,
            message,
        });
        Ok(())
    });
}

fn menu(
    env: &mut JNIEnv,
    receiver: &JObject,
    body: impl FnOnce(&mut JNIEnv) -> JniResult<MenuCall>,
) {
    callback(env, |env, scope| {
        if let Some(target) = scope.registry.borrow().message_target(env, receiver)? {
            scope.emit(HostAction::Menu {
                target,
                call: body(env)?,
            });
        }
        Ok(())
    });
}

extern "system" fn announce(mut env: JNIEnv, _: JClass, con: JObject, text: JString) {
    menu(&mut env, &con, |env| {
        Ok(MenuCall::Announce(optional(env, &text)?))
    });
}

extern "system" fn info_message(mut env: JNIEnv, _: JClass, con: JObject, text: JString) {
    menu(&mut env, &con, |env| {
        Ok(MenuCall::InfoMessage(optional(env, &text)?))
    });
}

extern "system" fn info_toast(
    mut env: JNIEnv,
    _: JClass,
    con: JObject,
    text: JString,
    duration: jfloat,
) {
    menu(&mut env, &con, |env| {
        Ok(MenuCall::InfoToast {
            text: optional(env, &text)?,
            duration,
        })
    });
}

extern "system" fn warning_toast(
    mut env: JNIEnv,
    _: JClass,
    con: JObject,
    unicode: jint,
    text: JString,
) {
    menu(&mut env, &con, |env| {
        Ok(MenuCall::WarningToast {
            unicode,
            text: optional(env, &text)?,
        })
    });
}

extern "system" fn info_popup(
    mut env: JNIEnv,
    _: JClass,
    con: JObject,
    reliable: jboolean,
    with_id: jboolean,
    text: JString,
    id: JString,
    duration: jfloat,
    align: jint,
    top: jint,
    left: jint,
    bottom: jint,
    right: jint,
) {
    menu(&mut env, &con, |env| {
        Ok(MenuCall::InfoPopup {
            text: optional(env, &text)?,
            id: optional(env, &id)?,
            with_id: with_id != JNI_FALSE,
            reliable: reliable != JNI_FALSE,
            duration,
            align,
            padding: [top, left, bottom, right],
        })
    });
}

extern "system" fn hud_text(
    mut env: JNIEnv,
    _: JClass,
    con: JObject,
    text: JString,
    reliable: jboolean,
) {
    menu(&mut env, &con, |env| {
        Ok(MenuCall::HudText {
            text: optional(env, &text)?,
            reliable: reliable != JNI_FALSE,
        })
    });
}

extern "system" fn hide_hud_text(mut env: JNIEnv, _: JClass, con: JObject) {
    menu(&mut env, &con, |_| Ok(MenuCall::HideHudText));
}

pub(super) fn bind(env: &mut JNIEnv, class: &GlobalRef) -> JniResult<()> {
    let methods = [
        ("sendMessage", "(Ljava/lang/String;)V", send as *mut c_void),
        (
            "chat",
            "(Ljava/lang/Object;Lmindustry/gen/Player;Ljava/lang/String;Ljava/lang/String;Z)V",
            chat as *mut c_void,
        ),
        (
            "announce",
            "(Lmindustry/net/NetConnection;Ljava/lang/String;)V",
            announce as *mut c_void,
        ),
        (
            "infoMessage",
            "(Lmindustry/net/NetConnection;Ljava/lang/String;)V",
            info_message as *mut c_void,
        ),
        (
            "infoToast",
            "(Lmindustry/net/NetConnection;Ljava/lang/String;F)V",
            info_toast as *mut c_void,
        ),
        (
            "warningToast",
            "(Lmindustry/net/NetConnection;ILjava/lang/String;)V",
            warning_toast as *mut c_void,
        ),
        (
            "infoPopup",
            "(Lmindustry/net/NetConnection;ZZLjava/lang/String;Ljava/lang/String;FIIIII)V",
            info_popup as *mut c_void,
        ),
        (
            "hudText",
            "(Lmindustry/net/NetConnection;Ljava/lang/String;Z)V",
            hud_text as *mut c_void,
        ),
        (
            "hideHudText",
            "(Lmindustry/net/NetConnection;)V",
            hide_hud_text as *mut c_void,
        ),
    ]
    .map(|(name, sig, fn_ptr)| NativeMethod {
        name: name.into(),
        sig: sig.into(),
        fn_ptr,
    });
    env.register_native_methods(class, &methods)
}
