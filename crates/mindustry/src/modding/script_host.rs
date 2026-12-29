//! The ECMAScript host boundary for mod scripts.
//!
//! Boa values never contain a pointer to the application.  A script-visible
//! object is a canonical handle (`HostHandle`) and every field or method
//! access is resolved against the current application scope. This keeps the
//! realm alive across map reloads while preventing stale `World`/`Settings`
//! borrows from escaping the frame in which a script runs.

mod event_objects;
mod game_events;
mod game_objects;
mod global_vars;
mod logic_packets;
mod menu_result;
mod network_host;
mod renderer;
pub mod settings;
pub(super) mod packets;

use self::event_objects::EventObject;
use self::game_events::GameEvent;
pub use self::game_events::register_simulation_events;
use super::scripts::call_global;
use crate::{
    ContentId,
    arc::settings::{SettingValue, Settings},
    content::{ContentRegistry, Planets},
    core::{Logic, logic::LogicEvent},
    ctype::{ContentType, RuntimeUnlockContext, UnlockableContent},
    entities::{UnitRef, entity_pool::EntityHandle},
    net::Net,
    ui::Bundle,
    world::{BuildingRef, TileRef, modules::ItemModule},
};
use boa_engine::{
    Context, Finalize, JsData, JsError, JsNativeError, JsObject, JsResult, JsString, JsValue,
    NativeFunction, Trace, object::builtins::JsArray,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    fmt,
    hash::{Hash, Hasher},
    ptr::NonNull,
    rc::Rc,
};

/// Keep references to the original game objects for exactly the lifetime of
/// their JS wrappers. A retained unit or building may change its network ID
/// or move to a payload slot without becoming a different Java object.
#[derive(Clone, Debug)]
enum HostReference {
    GameEvent(Rc<GameEvent>),
    EventObject(EventObject),
    PlayerEvent(Rc<(Option<EntityHandle>, PlayerEvent)>),
    MenuResult(Rc<RefCell<crate::ui::menu_builder::MenuResult>>),
    ServerHost(Rc<RefCell<crate::net::Host>>),
    Gamemode(crate::game::Gamemode),
    Player(EntityHandle),
    Unit(UnitRef),
    Building(BuildingRef),
    Tile(TileRef),
    Items(ItemModule),
    Block(crate::ctype::ContentRef),
    Logic(global_vars::LogicBinding),
    Drawing(renderer::DrawObject),
}

#[derive(Clone, Debug)]
pub struct HostHandle {
    class: String,
    key: String,
    reference: Option<HostReference>,
}

impl PartialEq for HostHandle {
    fn eq(&self, other: &Self) -> bool {
        self.class == other.class && self.key == other.key
    }
}
impl Eq for HostHandle {}
impl Hash for HostHandle {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.class.hash(state);
        self.key.hash(state);
    }
}

impl HostHandle {
    pub fn new(class: impl Into<String>, key: impl Into<String>) -> Self {
        Self {
            class: class.into(),
            key: key.into(),
            reference: None,
        }
    }
    fn retaining(mut self, reference: HostReference) -> HostValue {
        self.reference = Some(reference);
        HostValue::Object(self)
    }
    pub fn class(&self) -> &str {
        &self.class
    }
    pub fn key(&self) -> &str {
        &self.key
    }
}

#[derive(Clone, Debug)]
pub enum HostValue {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Utf16(Vec<u16>),
    Object(HostHandle),
    Array(Vec<HostValue>),
    /// ID of a callback rooted by the Boa realm.  The provider stores only the
    /// ID; the JS function itself never enters application state.
    Callback(u64),
    Dispatch(Box<HostEvent>, Vec<u64>),
}

#[derive(Clone, Debug)]
pub struct HostError(String);
impl HostError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}
impl fmt::Display for HostError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}
impl std::error::Error for HostError {}
impl From<HostError> for JsError {
    fn from(error: HostError) -> Self {
        JsNativeError::error().with_message(error.0).into()
    }
}

#[derive(Clone, Debug)]
pub struct HostEvent {
    pub class: String,
    pub trigger: Option<String>,
    pub payload: HostValue,
}

// Source: core/src/mindustry/game/EventType.java
#[derive(Clone, Debug)]
pub(crate) enum PlayerEvent {
    Connect,
    ConnectionConfirmed,
    Join,
    Leave,
    Chat(String),
    ClientChat(String),
    ClientPreConnect(Rc<RefCell<crate::net::Host>>),
    ClientServerConnect { ip: String, port: i32 },
    TextureStream(String),
    Ban(String),
    Unban(String),
    IpBan(String),
    IpUnban(String),
    MenuChoice {
        menu_id: i32,
        option: i32,
    },
    TextInput {
        text_input_id: i32,
        text: Option<String>,
    },
    MenuBuilderChoice {
        menu_id: i32,
        result: Rc<RefCell<crate::ui::menu_builder::MenuResult>>,
    },
    AdminRequest {
        other: Option<EntityHandle>,
        action: crate::net::packets::AdminAction,
    },
}

impl HostEvent {
    pub(crate) fn player(
        player: impl Into<Option<EntityHandle>>,
        event: PlayerEvent,
    ) -> Self {
        let class = match &event {
            PlayerEvent::Connect => "PlayerConnect",
            PlayerEvent::ConnectionConfirmed => "PlayerConnectionConfirmed",
            PlayerEvent::Join => "PlayerJoin",
            PlayerEvent::Leave => "PlayerLeave",
            PlayerEvent::Chat(_) => "PlayerChatEvent",
            PlayerEvent::ClientChat(_) => "ClientChatEvent",
            PlayerEvent::ClientPreConnect(_) => "ClientPreConnectEvent",
            PlayerEvent::ClientServerConnect { .. } => "ClientServerConnectEvent",
            PlayerEvent::TextureStream(_) => "TextureStreamEvent",
            PlayerEvent::Ban(_) => "PlayerBanEvent",
            PlayerEvent::Unban(_) => "PlayerUnbanEvent",
            PlayerEvent::IpBan(_) => "PlayerIpBanEvent",
            PlayerEvent::IpUnban(_) => "PlayerIpUnbanEvent",
            PlayerEvent::MenuChoice { .. } => "MenuOptionChooseEvent",
            PlayerEvent::TextInput { .. } => "TextInputEvent",
            PlayerEvent::MenuBuilderChoice { .. } => "MenuBuilderOptionChooseEvent",
            PlayerEvent::AdminRequest { .. } => "AdminRequestEvent",
        };
        // Each firing is a separate Event, even for the same player and action.
        let event = Rc::new((player.into(), event));
        let handle = HostHandle::new(
            format!("mindustry.game.EventType.{class}"),
            format!("event:{class}:{:p}", Rc::as_ptr(&event)),
        );
        Self {
            class: class.to_owned(),
            trigger: None,
            payload: handle.retaining(HostReference::PlayerEvent(event)),
        }
    }
}

#[derive(Clone, Debug)]
struct Subscription {
    class: Option<String>,
    trigger: Option<String>,
    callback: u64,
}

/// UI calls made by scripts are consumed in order on the desktop application thread.
pub enum ScriptUiRequest {
    UiHotReload,
    Settings(settings::MenuRequest),
    SettingChanged {
        callback: u64,
        value: SettingValue,
        label: Option<Rc<RefCell<String>>>,
    },
}

/// Shared event registrations for one persistent Scripts realm.  Runtime
/// providers are short-lived, so this hub is the ownership boundary for JS
/// callback IDs and survives every map/runtime borrow.
#[derive(Clone, Default)]
pub struct HostEventHub {
    subscriptions: Rc<RefCell<Vec<Subscription>>>,
    ui_requests: Rc<RefCell<Vec<ScriptUiRequest>>>,
    /// ItemModule.empty is shared by all coreless teams in one realm.
    empty_items: Rc<OnceCell<ItemModule>>,
    graphics: renderer::Graphics,
}
impl HostEventHub {
    pub fn request_ui(&self, request: ScriptUiRequest) {
        self.ui_requests.borrow_mut().push(request);
    }
    pub fn take_ui_requests(&self) -> Vec<ScriptUiRequest> {
        self.ui_requests.take()
    }
    pub fn subscribe(&self, class: Option<String>, trigger: Option<String>, callback: u64) {
        self.subscriptions.borrow_mut().push(Subscription {
            class,
            trigger,
            callback,
        });
    }
    pub fn remove(&self, class: Option<&str>, trigger: Option<&str>, callback: u64) -> bool {
        let mut subscriptions = self.subscriptions.borrow_mut();
        let Some(index) = subscriptions.iter().position(|entry| {
            entry.callback == callback
                && entry.class.as_deref() == class
                && entry.trigger.as_deref() == trigger
        }) else {
            return false;
        };
        subscriptions.remove(index);
        true
    }
    pub fn clear(&self) {
        self.subscriptions.borrow_mut().clear();
    }
    pub fn callbacks_for(&self, event: &HostEvent) -> Vec<u64> {
        self.subscriptions
            .borrow()
            .iter()
            .filter(|entry| {
                entry
                    .class
                    .as_deref()
                    .is_none_or(|class| class == event.class)
                    && entry
                        .trigger
                        .as_deref()
                        .is_none_or(|trigger| event.trigger.as_deref() == Some(trigger))
            })
            .map(|entry| entry.callback)
            .collect()
    }
}

/// Runtime capability used by the Boa native functions.  The application owns
/// the concrete provider and lends it only for one synchronous operation.
pub trait HostRuntime {
    fn root(&mut self, name: &str) -> Result<HostValue, HostError>;
    fn get(&mut self, object: &HostHandle, name: &str) -> Result<HostValue, HostError>;
    fn set(&mut self, object: &HostHandle, name: &str, value: HostValue) -> Result<(), HostError>;
    fn call(
        &mut self,
        object: &HostHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError>;

    fn subscribe(
        &mut self,
        _class: Option<String>,
        _trigger: Option<String>,
        _callback: u64,
    ) -> Result<(), HostError> {
        Err(HostError::new(
            "Events requires an active application event hub",
        ))
    }
    fn remove_subscription(
        &mut self,
        _class: Option<&str>,
        _trigger: Option<&str>,
        _callback: u64,
    ) -> Result<bool, HostError> {
        Err(HostError::new(
            "Events requires an active application event hub",
        ))
    }
    fn clear_subscriptions(&mut self) -> Result<(), HostError> {
        Err(HostError::new(
            "Events requires an active application event hub",
        ))
    }
    fn drain_events(&mut self) -> Result<Vec<HostEvent>, HostError>;
}

struct RuntimeFrame<'a> {
    runtime: &'a mut dyn HostRuntime,
    busy: Cell<bool>,
}
thread_local! {
    static CURRENT: RefCell<Option<NonNull<RuntimeFrame<'static>>>> = const { RefCell::new(None) };
    static ACTIVE_CONTEXT: Cell<Option<NonNull<Context>>> = const { Cell::new(None) };
}
struct RuntimeGuard(Option<NonNull<RuntimeFrame<'static>>>);
impl Drop for RuntimeGuard {
    fn drop(&mut self) {
        CURRENT.with(|slot| *slot.borrow_mut() = self.0);
    }
}
struct BusyGuard<'a>(&'a Cell<bool>);
impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}
struct ContextGuard(Option<NonNull<Context>>);
impl Drop for ContextGuard {
    fn drop(&mut self) {
        ACTIVE_CONTEXT.with(|slot| slot.set(self.0));
    }
}

pub(crate) fn with_runtime<R>(runtime: &mut dyn HostRuntime, action: impl FnOnce() -> R) -> R {
    let mut frame = RuntimeFrame {
        runtime,
        busy: Cell::new(false),
    };
    let pointer = NonNull::from(&mut frame).cast::<RuntimeFrame<'static>>();
    let guard = RuntimeGuard(CURRENT.with(|slot| slot.replace(Some(pointer))));
    let result = action();
    drop(guard);
    result
}

fn with_current<R>(
    action: impl FnOnce(&mut dyn HostRuntime) -> Result<R, HostError>,
) -> Result<R, HostError> {
    let pointer = CURRENT
        .with(|slot| *slot.borrow())
        .ok_or_else(|| HostError::new("Host access requires an active application runtime"))?;
    let busy = unsafe { &(*pointer.as_ptr()).busy };
    if busy.replace(true) {
        return Err(HostError::new(
            "A native host callback cannot re-enter the same runtime borrow",
        ));
    }
    let guard = BusyGuard(busy);
    let result = action(unsafe { &mut *(*pointer.as_ptr()).runtime });
    drop(guard);
    result
}

fn native_context<R>(
    context: &mut Context,
    action: impl FnOnce() -> Result<R, HostError>,
) -> JsResult<R> {
    let pointer = NonNull::from(context);
    let guard = ContextGuard(ACTIVE_CONTEXT.with(|slot| slot.replace(Some(pointer))));
    let result = action();
    drop(guard);
    result.map_err(Into::into)
}

#[derive(Clone, Debug)]
struct NativeReceiver(HostHandle);
impl Finalize for NativeReceiver {}
// SAFETY: HostReference contains only game-side handles, never Boa GC values.
unsafe impl Trace for NativeReceiver {
    boa_engine::gc::empty_trace!();
}
impl JsData for NativeReceiver {}

fn argument(args: &[JsValue], index: usize) -> JsResult<&JsValue> {
    args.get(index).ok_or_else(|| {
        JsNativeError::typ()
            .with_message(format!("Missing host argument {}", index + 1))
            .into()
    })
}
fn member(value: &JsValue) -> JsResult<String> {
    value
        .as_string()
        .map(JsString::to_std_string_escaped)
        .ok_or_else(|| {
            JsNativeError::typ()
                .with_message("Host member name must be a string")
                .into()
        })
}
fn receiver(value: &JsValue, context: &mut Context) -> JsResult<HostHandle> {
    let object = value
        .as_object()
        .ok_or_else(|| JsNativeError::typ().with_message("Expected a canonical host receiver"))?;
    if let Some(native) = object.downcast_ref::<NativeReceiver>() {
        return Ok(native.0.clone());
    }
    let native = call_global(context, "__unwrapNativeReceiver", &[object.clone().into()])?;
    native
        .as_object()
        .and_then(|object| object.downcast_ref::<NativeReceiver>())
        .map(|receiver| receiver.0.clone())
        .ok_or_else(|| {
            JsNativeError::typ()
                .with_message("Expected a canonical host receiver")
                .into()
        })
}

pub(crate) fn into_js(value: HostValue, context: &mut Context) -> JsResult<JsValue> {
    Ok(match value {
        HostValue::Undefined => JsValue::undefined(),
        HostValue::Null => JsValue::null(),
        HostValue::Bool(value) => value.into(),
        HostValue::Number(value) => value.into(),
        HostValue::String(value) => JsString::from(value).into(),
        HostValue::Utf16(value) => JsString::from(value.as_slice()).into(),
        HostValue::Callback(value) => (value as f64).into(),
        HostValue::Dispatch(_, _) => {
            return Err(JsNativeError::typ()
                .with_message("Event dispatch is valid only as a native call result")
                .into());
        }
        HostValue::Array(values) => JsArray::from_iter(
            values
                .into_iter()
                .map(|value| into_js(value, context))
                .collect::<JsResult<Vec<_>>>()?,
            context,
        )
        .into(),
        HostValue::Object(handle) => {
            let native = JsObject::from_proto_and_data(None, NativeReceiver(handle.clone()));
            call_global(
                context,
                "__wrapNativeReceiver",
                &[
                    native.into(),
                    JsString::from(handle.key()).into(),
                    JsString::from(handle.class()).into(),
                ],
            )?
        }
    })
}

fn from_js(value: &JsValue, context: &mut Context) -> JsResult<HostValue> {
    if value.is_undefined() {
        return Ok(HostValue::Undefined);
    }
    if value.is_null() {
        return Ok(HostValue::Null);
    }
    if let Some(value) = value.as_boolean() {
        return Ok(HostValue::Bool(value));
    }
    if let Some(value) = value.as_number() {
        return Ok(HostValue::Number(value));
    }
    if let Some(value) = value.as_string() {
        return Ok(match value.to_std_string() {
            Ok(text) => HostValue::String(text),
            Err(_) => HostValue::Utf16(value.iter().collect()),
        });
    }
    let object = value
        .as_object()
        .ok_or_else(|| JsNativeError::typ().with_message("Unsupported native argument type"))?;
    if object.is_callable() {
        let callback = call_global(
            context,
            "__registerHostCallback",
            &[object.clone().into(), JsString::from("call").into()],
        )?;
        return Ok(HostValue::Callback(callback.as_number().ok_or_else(|| {
            JsNativeError::typ().with_message("Host callback registry returned a non-numeric ID")
        })? as u64));
    }
    if object.is_array() {
        let array = JsArray::from_object(object.clone())?;
        let mut values = Vec::new();
        for index in 0..array.length(context)? {
            values.push(from_js(&array.at(index as i64, context)?, context)?);
        }
        return Ok(HostValue::Array(values));
    }
    let native = call_global(context, "__unwrapNativeReceiver", &[value.clone()])?;
    native
        .as_object()
        .and_then(|object| object.downcast_ref::<NativeReceiver>())
        .map(|receiver| HostValue::Object(receiver.0.clone()))
        .ok_or_else(|| {
            JsNativeError::typ()
                .with_message("Unsupported native object")
                .into()
        })
}

fn root(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let name = member(argument(args, 0)?)?;
    let value = native_context(context, || with_current(|runtime| runtime.root(&name)))?;
    into_js(value, context)
}
fn get(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let object = receiver(argument(args, 0)?, context)?;
    let name = member(argument(args, 1)?)?;
    let value = native_context(context, || {
        with_current(|runtime| runtime.get(&object, &name))
    })?;
    into_js(value, context)
}
fn set(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let object = receiver(argument(args, 0)?, context)?;
    let name = member(argument(args, 1)?)?;
    let value = from_js(argument(args, 2)?, context)?;
    native_context(context, || {
        with_current(|runtime| runtime.set(&object, &name, value))
    })?;
    Ok(JsValue::undefined())
}
fn call(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let object = receiver(argument(args, 0)?, context)?;
    let name = member(argument(args, 1)?)?;
    let values = args[2..]
        .iter()
        .map(|value| from_js(value, context))
        .collect::<JsResult<Vec<_>>>()?;
    let value = native_context(context, || {
        with_current(|runtime| runtime.call(&object, &name, &values))
    })?;
    match value {
        HostValue::Dispatch(event, callbacks) => {
            for callback in callbacks {
                let payload = into_js(event.payload.clone(), context)?;
                call_global(
                    context,
                    "__dispatchHostEvent",
                    &[JsValue::from(callback as f64), payload],
                )?;
            }
            Ok(JsValue::undefined())
        }
        value => into_js(value, context),
    }
}

fn subscribe(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let object = receiver(argument(args, 0)?, context)?;
    let class = member(argument(args, 1)?)?;
    let callback = from_js(argument(args, 2)?, context)?;
    let callback = match callback {
        HostValue::Callback(callback) => callback,
        HostValue::Number(callback) if callback.is_finite() && callback >= 0.0 => callback as u64,
        _ => {
            return Err(JsNativeError::typ()
                .with_message("Events callback must be callable")
                .into());
        }
    };
    native_context(context, || {
        with_current(|runtime| match object.class() {
            "arc.Events" if class.starts_with("trigger:") => {
                runtime.subscribe(None, Some(class[8..].to_owned()), callback)
            }
            "arc.Events" => runtime.subscribe(Some(class), None, callback),
            _ => Err(HostError::new(
                "Event subscription target is not arc.Events",
            )),
        })
    })?;
    Ok(JsValue::from(callback as f64))
}

pub(crate) fn functions() -> [(&'static str, usize, NativeFunction); 5] {
    [
        ("__hostRoot", 1, NativeFunction::from_fn_ptr(root)),
        ("__hostGet", 2, NativeFunction::from_fn_ptr(get)),
        ("__hostSet", 3, NativeFunction::from_fn_ptr(set)),
        ("__hostCall", 2, NativeFunction::from_fn_ptr(call)),
        ("__hostSubscribe", 3, NativeFunction::from_fn_ptr(subscribe)),
    ]
}

/// One synchronous host scope over the canonical game objects.
pub struct GameHost<'a> {
    pub logic: &'a mut Logic,
    pub registry: &'a ContentRegistry,
    pub settings: &'a mut Settings,
    pub bundle: &'a Bundle,
    pub net: Option<&'a mut Net>,
    pub local_player: Option<crate::EntityId>,
    pub mouse_world: Option<(f32, f32)>,
    render_frame: Option<renderer::Frame<'a>>,
    pub headless: bool,
    pub event_hub: HostEventHub,
    pub event_cursor: &'a mut usize,
    pub event_connection: Option<crate::net::net_connection::NetConnectionRef>,
    pub connect_packet: Option<crate::net::packets::ConnectPacketRef>,
}

impl<'a> GameHost<'a> {
    pub fn new(
        logic: &'a mut Logic,
        registry: &'a ContentRegistry,
        settings: &'a mut Settings,
        bundle: &'a Bundle,
        net: Option<&'a mut Net>,
        local_player: Option<crate::EntityId>,
        headless: bool,
        event_hub: HostEventHub,
        event_cursor: &'a mut usize,
    ) -> Self {
        let mouse_world = logic.script_mouse_world;
        Self {
            logic,
            registry,
            settings,
            bundle,
            net,
            local_player,
            mouse_world,
            render_frame: None,
            headless,
            event_hub,
            event_cursor,
            event_connection: None,
            connect_packet: None,
        }
    }

    pub fn with_network_event(
        &mut self,
        connection: crate::net::net_connection::NetConnectionRef,
        packet: Option<crate::net::packets::ConnectPacketRef>,
    ) {
        self.event_connection = Some(connection);
        self.connect_packet = packet;
    }

    fn connection(
        &self,
        key: &str,
    ) -> Result<crate::net::net_connection::NetConnectionRef, HostError> {
        let parts = key.split(':').collect::<Vec<_>>();
        let id = parts
            .get(1)
            .and_then(|value| value.parse::<i32>().ok())
            .ok_or_else(|| HostError::new("Malformed connection handle"))?;
        let allocation = parts
            .get(2)
            .and_then(|value| value.parse::<usize>().ok())
            .ok_or_else(|| HostError::new("Malformed connection handle identity"))?;
        let store = &self.net
            .as_deref()
            .ok_or_else(|| HostError::new("Network is not available in this application scope"))?
            .connections;
        if store.get(&id).is_none() {
            return Err(HostError::new("Connection handle refers to a retired session"));
        }
        let connection = store.reference(id);
        if connection.allocation_id() != allocation {
            return Err(HostError::new(
                "Connection handle refers to a retired session",
            ));
        }
        Ok(connection)
    }
    fn packet(&self, key: &str) -> Result<crate::net::packets::ConnectPacketRef, HostError> {
        let allocation = key
            .strip_prefix("connectpacket:")
            .and_then(|value| value.parse::<usize>().ok())
            .ok_or_else(|| HostError::new("Malformed ConnectPacket handle"))?;
        let packet = self.connect_packet.as_ref().ok_or_else(|| {
            HostError::new("ConnectPacket is outside its synchronous event scope")
        })?;
        if packet.allocation_id() != allocation {
            return Err(HostError::new(
                "ConnectPacket handle escaped its event scope",
            ));
        }
        Ok(packet.clone())
    }

    fn event_field(&self, object: &HostHandle, field: &str) -> Result<HostValue, HostError> {
        if let Some(HostReference::GameEvent(event)) = &object.reference {
            return event.field(field);
        }
        if let Some(HostReference::Unit(unit)) = &object.reference {
            return match field {
                "unit" => Ok(Self::unit_value(unit)),
                _ => Err(HostError::new(format!("Event {} has no field '{field}'", object.class()))),
            };
        }
        if let Some(HostReference::PlayerEvent(event)) = &object.reference {
            let (player, event) = event.as_ref();
            return match (event, field) {
                (PlayerEvent::Chat(message) | PlayerEvent::ClientChat(message), "message") => {
                    Ok(HostValue::String(message.clone()))
                }
                (PlayerEvent::ClientPreConnect(host), "host") => Ok(HostHandle::new(
                    "mindustry.net.Host",
                    format!("server-host:{:p}", Rc::as_ptr(host)),
                ).retaining(HostReference::ServerHost(host.clone()))),
                (PlayerEvent::ClientServerConnect { ip, .. }, "ip") => {
                    Ok(HostValue::String(ip.clone()))
                }
                (PlayerEvent::ClientServerConnect { port, .. }, "port") => {
                    Ok(HostValue::Number(*port as f64))
                }
                (PlayerEvent::TextureStream(name), "name") => Ok(HostValue::String(name.clone())),
                (PlayerEvent::Ban(uuid) | PlayerEvent::Unban(uuid), "uuid") => {
                    Ok(HostValue::String(uuid.clone()))
                }
                (PlayerEvent::IpBan(ip) | PlayerEvent::IpUnban(ip), "ip") => {
                    Ok(HostValue::String(ip.clone()))
                }
                (
                    PlayerEvent::MenuChoice { menu_id, .. }
                    | PlayerEvent::MenuBuilderChoice { menu_id, .. },
                    "menuId",
                ) => Ok(HostValue::Number(*menu_id as f64)),
                (PlayerEvent::MenuChoice { option, .. }, "option") => {
                    Ok(HostValue::Number(*option as f64))
                }
                (PlayerEvent::TextInput { text_input_id, .. }, "textInputId") => {
                    Ok(HostValue::Number(*text_input_id as f64))
                }
                (PlayerEvent::TextInput { text, .. }, "text") => {
                    Ok(text.clone().map_or(HostValue::Null, HostValue::String))
                }
                (PlayerEvent::MenuBuilderChoice { result, .. }, "result") => {
                    Ok(menu_result::result_handle(result))
                }
                (_, "player") if player.is_some()
                    || matches!(event, PlayerEvent::Ban(_) | PlayerEvent::Unban(_)) => {
                    Ok(player.as_ref().map_or(HostValue::Null, Self::player_value))
                }
                (PlayerEvent::AdminRequest { other, .. }, "other") => {
                    Ok(other.as_ref().map_or(HostValue::Null, Self::player_value))
                }
                (PlayerEvent::AdminRequest { action, .. }, "action") => Ok(Self::handle(
                    "mindustry.net.Packets.AdminAction",
                    format!("admin-action:{}", *action as u8),
                )),
                _ => Err(HostError::new(format!(
                    "Event {} has no field '{field}'",
                    object.class()
                ))),
            };
        }
        let key = object.key();
        let parts = key.split(':').collect::<Vec<_>>();
        let class = parts
            .get(1)
            .copied()
            .ok_or_else(|| HostError::new("Malformed Event identity"))?;
        match (class, field) {
            ("ConnectionEvent", "connection") => {
                let id = parts
                    .get(2)
                    .ok_or_else(|| HostError::new("ConnectionEvent lacks ID"))?;
                let allocation = parts
                    .get(3)
                    .ok_or_else(|| HostError::new("ConnectionEvent lacks identity"))?;
                Ok(Self::handle(
                    "mindustry.net.NetConnection",
                    format!("connection:{id}:{allocation}"),
                ))
            }
            ("ConnectPacketEvent", "connection") => {
                let id = parts
                    .get(2)
                    .ok_or_else(|| HostError::new("ConnectPacketEvent lacks ID"))?;
                let allocation = parts.get(3).ok_or_else(|| {
                    HostError::new("ConnectPacketEvent lacks connection identity")
                })?;
                Ok(Self::handle(
                    "mindustry.net.NetConnection",
                    format!("connection:{id}:{allocation}"),
                ))
            }
            ("ConnectPacketEvent", "packet") => {
                let allocation = parts
                    .get(4)
                    .ok_or_else(|| HostError::new("ConnectPacketEvent lacks packet identity"))?;
                Ok(Self::handle(
                    "mindustry.net.Packets.Connect",
                    format!("connectpacket:{allocation}"),
                ))
            }
            _ => event_field(key, field, self.logic),
        }
    }

    fn handle(class: &str, key: impl Into<String>) -> HostValue {
        HostValue::Object(HostHandle::new(class, key))
    }
    fn content_type(kind: ContentType) -> HostValue {
        Self::handle(
            "mindustry.ctype.ContentType",
            format!("content-type:{kind}"),
        )
    }
    fn content(kind: ContentType, id: ContentId) -> HostValue {
        let class = kind.content_class().unwrap().java_name();
        Self::handle(class, format!("content:{kind}:{id}"))
    }
    fn block_value(block: &crate::ctype::ContentRef) -> HostValue {
        HostHandle::new("mindustry.world.Block", format!("content:block:{}", block.object_id()))
            .retaining(HostReference::Block(block.clone()))
    }
    fn parse_content(handle: &HostHandle) -> Result<(ContentType, ContentId), HostError> {
        if let Some(HostReference::Block(block)) = &handle.reference {
            return Ok((ContentType::Block, block.id()));
        }
        let Some(value) = handle.key().strip_prefix("content:") else {
            return Err(HostError::new("Expected a content handle"));
        };
        let (kind, id) = value
            .rsplit_once(':')
            .ok_or_else(|| HostError::new("Malformed content handle"))?;
        let kind = ContentType::ALL
            .into_iter()
            .find(|candidate| candidate.name() == kind)
            .ok_or_else(|| HostError::new(format!("Unknown content type '{kind}'")))?;
        let id = id
            .parse::<ContentId>()
            .map_err(|_| HostError::new("Malformed content ID"))?;
        Ok((kind, id))
    }
    fn setting(value: &SettingValue) -> HostValue {
        match value {
            SettingValue::Bool(value) => HostValue::Bool(*value),
            SettingValue::Int(value) => HostValue::Number(*value as f64),
            SettingValue::Long(value) => HostValue::Number(*value as f64),
            SettingValue::Float(value) => HostValue::Number(*value as f64),
            SettingValue::String(value) => HostValue::String(value.clone()),
            SettingValue::Binary(_) => HostValue::Null,
        }
    }
    fn setting_value(value: HostValue) -> Result<SettingValue, HostError> {
        match value {
            HostValue::Bool(value) => Ok(SettingValue::Bool(value)),
            HostValue::Number(value) if value == value as i32 as f64 => {
                Ok(SettingValue::Int(value as i32))
            }
            HostValue::Number(value) if value.fract() == 0.0 => {
                Ok(SettingValue::Long(value as i64))
            }
            HostValue::Number(value) => Ok(SettingValue::Float(value as f32)),
            HostValue::String(value) => Ok(SettingValue::String(value)),
            _ => Err(HostError::new(
                "Settings value must be boolean, number, or string",
            )),
        }
    }
    fn team(value: HostValue) -> Result<u8, HostError> {
        match value {
            HostValue::Object(handle) if handle.class() == "mindustry.game.Team" => handle
                .key()
                .strip_prefix("team:")
                .ok_or_else(|| HostError::new("Malformed team handle"))?
                .parse()
                .map_err(|_| HostError::new("Malformed team ID")),
            HostValue::Number(id) => Ok(id as u8),
            _ => Err(HostError::new("Expected Team")),
        }
    }
    fn team_value(id: u8) -> HostValue {
        Self::handle("mindustry.game.Team", format!("team:{id}"))
    }
    fn content_value(
        &self,
        kind: ContentType,
        id: ContentId,
        name: &str,
    ) -> Result<HostValue, HostError> {
        if id < 0 || self.registry.name(kind, id).is_none() {
            return Err(HostError::new(format!("Unknown {kind} content '{name}'")));
        }
        Ok(if kind == ContentType::Block {
            Self::block_value(&self.logic.world.block_ref(id))
        } else {
            Self::content(kind, id)
        })
    }
    fn content_name(&self, kind: ContentType, id: ContentId) -> Result<String, HostError> {
        self.registry
            .name(kind, id)
            .map(str::to_owned)
            .ok_or_else(|| HostError::new(format!("Unknown {kind} content ID {id}")))
    }
    fn unlockable(
        logic: &Logic,
        kind: ContentType,
        id: ContentId,
    ) -> Result<&UnlockableContent, HostError> {
        let index = id as usize;
        match kind {
            ContentType::Block => logic.world.blocks.get(index).map(|block| &block.content),
            ContentType::Item => logic.world.items.get(index).map(|item| &item.unlockable),
            ContentType::Liquid => logic
                .world
                .liquids
                .get(index)
                .map(|liquid| &liquid.unlockable),
            ContentType::Status => logic
                .units
                .status_effects
                .get(index)
                .map(|status| &status.unlockable),
            ContentType::Unit => logic.units.unit_types.get(&id).map(|unit| &unit.unlockable),
            ContentType::Weather => logic
                .weather
                .definitions
                .get(index)
                .map(|weather| &weather.unlockable),
            _ => {
                return Err(HostError::new(format!(
                    "Content for {kind} is not runtime-backed"
                )));
            }
        }
        .ok_or_else(|| HostError::new(format!("Unknown {kind} content ID {id}")))
    }
    fn content_field(
        &self,
        kind: ContentType,
        id: ContentId,
        name: &str,
    ) -> Result<HostValue, HostError> {
        let unlock = Self::unlockable(self.logic, kind, id)?;
        Ok(match name {
            "id" => HostValue::Number(id as f64),
            "contentType" => Self::content_type(unlock.content_type),
            "name" => HostValue::String(unlock.name.clone()),
            "localizedName" => HostValue::String(unlock.localized_name.clone()),
            "description" => unlock
                .description
                .clone()
                .map_or(HostValue::Null, HostValue::String),
            "details" => unlock
                .details
                .clone()
                .map_or(HostValue::Null, HostValue::String),
            "alwaysUnlocked" => HostValue::Bool(unlock.always_unlocked),
            "hidden" => HostValue::Bool(match kind {
                ContentType::Item => self.logic.world.items[id as usize].hidden,
                ContentType::Liquid => self.logic.world.liquids[id as usize].hidden,
                _ => unlock.hide_database,
            }),
            "health" => match kind {
                ContentType::Block => HostValue::Number(
                    self.logic
                        .world
                        .resolve_block(&self.logic.world.block_ref(id))
                        .health as f64,
                ),
                _ => {
                    return Err(HostError::new(format!(
                        "Field '{name}' is not available on {kind}"
                    )));
                }
            },
            "speed" => match kind {
                ContentType::Unit => HostValue::Number(self.logic.units.unit_type(id).speed as f64),
                _ => {
                    return Err(HostError::new(format!(
                        "Field '{name}' is not available on {kind}"
                    )));
                }
            },
            "hitSize" => match kind {
                ContentType::Unit => {
                    HostValue::Number(self.logic.units.unit_type(id).hit_size as f64)
                }
                _ => {
                    return Err(HostError::new(format!(
                        "Field '{name}' is not available on {kind}"
                    )));
                }
            },
            "itemCapacity" => match kind {
                ContentType::Block => HostValue::Number(
                    self.logic
                        .world
                        .resolve_block(&self.logic.world.block_ref(id))
                        .item_capacity as f64,
                ),
                _ => {
                    return Err(HostError::new(format!(
                        "Field '{name}' is not available on {kind}"
                    )));
                }
            },
            "size" => match kind {
                ContentType::Block => HostValue::Number(
                    self.logic
                        .world
                        .resolve_block(&self.logic.world.block_ref(id))
                        .size as f64,
                ),
                _ => {
                    return Err(HostError::new(format!(
                        "Field '{name}' is not available on {kind}"
                    )));
                }
            },
            _ => {
                return Err(HostError::new(format!(
                    "Unknown {kind} content field '{name}'"
                )));
            }
        })
    }

    // Content.java and UnlockableContent.java: fields and methods share the
    // same live definition, including its local unlock flag and mod metadata.
    fn content_method(
        &mut self,
        kind: ContentType,
        id: ContentId,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let content = Self::unlockable(self.logic, kind, id)?;
        let mut unlocks = RuntimeUnlockContext {
            state: &self.logic.state,
            network_client: self.net.as_deref().is_some_and(Net::client),
            settings: self.settings,
            // quietUnlock and clearUnlock both change settings without firing UnlockEvent.
            unlocked_event: drop,
        };
        Ok(match (name, args) {
            ("getContentType", []) => Self::content_type(content.content_type),
            ("getLogicId", []) => HostValue::Number(
                self.logic
                    .world
                    .processors
                    .globals
                    .lookup_logic_id(kind as u8, id) as f64,
            ),
            ("compareTo", [HostValue::Object(other)]) => {
                let (kind, id) = Self::parse_content(other)?;
                let other = Self::unlockable(self.logic, kind, id)?;
                HostValue::Number(content.compare_to(other) as i8 as f64)
            }
            ("isVanilla", []) => HostValue::Bool(content.is_vanilla()),
            ("isModded", []) => HostValue::Bool(content.is_modded()),
            ("isPatchContent", []) => HostValue::Bool(content.is_patch_content()),
            ("hasErrored", []) => HostValue::Bool(content.has_errored()),
            ("isBanned", []) => HostValue::Bool(match kind {
                ContentType::Block => self
                    .logic
                    .world
                    .block(id)
                    .is_banned(&self.logic.state.rules),
                ContentType::Unit => self.logic.state.rules.is_unit_banned(id),
                _ => false,
            }),
            ("showUnlock", []) => HostValue::Bool(
                kind != ContentType::Status
                    || self.logic.units.status_effects[id as usize].show_unlock(),
            ),
            ("logicVisible", []) if kind == ContentType::Block => {
                HostValue::Bool(self.logic.world.block(id).logic_visible())
            }
            ("isHidden" | "logicVisible", []) => {
                let index = id as usize;
                let hidden = match kind {
                    ContentType::Item => self.logic.world.items[index].is_hidden(),
                    ContentType::Liquid => self.logic.world.liquids[index].is_hidden(),
                    ContentType::Status => self.logic.units.status_effects[index].is_hidden(),
                    ContentType::Unit => self.logic.units.unit_type(id).is_hidden(),
                    ContentType::Weather => self.logic.weather.definitions[index].is_hidden(),
                    ContentType::Block => {
                        use crate::world::meta::BuildVisibility;
                        let block = self.logic.world.block(id);
                        // Only predicates that consume world state need to scan the tile grid.
                        let visibility = match block.build_visibility {
                            BuildVisibility::Hidden
                            | BuildVisibility::Shown
                            | BuildVisibility::DebugOnly => None,
                            _ => Some(self.logic.build_visibility()),
                        };
                        let advanced = matches!(
                            block.build_visibility,
                            BuildVisibility::LegacyLaunchPadOnly | BuildVisibility::Custom(_)
                        ) && self
                            .logic
                            .world
                            .block(crate::content::Blocks::ADVANCED_LAUNCH_PAD)
                            .unlocked(&unlocks);
                        block.is_hidden(&self.logic.state.rules, visibility.as_ref(), advanced)
                    }
                    _ => unreachable!(),
                };
                HostValue::Bool(if name == "logicVisible" {
                    !hidden
                } else {
                    hidden
                })
            }
            ("toString", []) => HostValue::String(match kind {
                ContentType::Item | ContentType::Liquid | ContentType::Status => {
                    content.localized_name.clone()
                }
                _ => content.name.clone(),
            }),
            ("displayDescription", []) => content
                .display_description(|name| self.bundle.format("mod.display", &[name]))
                .map_or(HostValue::Null, HostValue::String),
            ("isOnPlanet", [planet]) => {
                let planet = match planet {
                    HostValue::Null => None,
                    HostValue::Object(handle) if handle.class() == "mindustry.type.Planet" => {
                        Some(Self::parse_content(handle)?.1)
                    }
                    _ => return Err(HostError::new("isOnPlanet expects a Planet or null")),
                };
                HostValue::Bool(if kind == ContentType::Item {
                    self.logic.world.items[id as usize].is_on_planet(planet, Planets::SUN)
                } else {
                    content.is_on_planet(planet, Planets::SUN)
                })
            }
            ("unlocked", []) => HostValue::Bool(content.unlocked(&unlocks)),
            ("locked", []) => HostValue::Bool(content.locked(&unlocks)),
            ("unlockedNow", []) => HostValue::Bool(content.unlocked_now(&unlocks)),
            ("unlockedHost", []) => HostValue::Bool(content.unlocked_host(&unlocks)),
            ("unlockedNowHost", []) => HostValue::Bool(content.unlocked_now_host(&unlocks)),
            ("quietUnlock", []) => {
                content.quiet_unlock(&mut unlocks);
                HostValue::Undefined
            }
            ("clearUnlock", []) => {
                content.clear_unlock(&mut unlocks);
                HostValue::Undefined
            }
            _ => {
                return Err(HostError::new(format!(
                    "No matching {kind} method '{name}'"
                )));
            }
        })
    }
}

// The generated global.js exports the nested classes of EventType even when
// a particular event isn't fired in the current (headless or client) scope.
#[rustfmt::skip]
const EVENT_CLASSES: &[&str] = &[
    "AdminRequestEvent", "PlayerIpUnbanEvent", "PlayerIpBanEvent", "PlayerUnbanEvent",
    "PlayerBanEvent", "PlayerLeave", "PlayerConnect", "PlayerJoin",
    "PlayerConnectionConfirmed", "ConnectPacketEvent", "ConnectionEvent",
    "UnitChangeEvent", "UnitUnloadEvent", "UnitSpawnEvent", "UnitCreateEvent",
    "UnitDrownEvent", "UnitDamageEvent", "UnitBulletDestroyEvent", "UnitDestroyEvent",
    "BuildingBulletDestroyEvent", "GeneratorPressureExplodeEvent", "BlockDestroyEvent",
    "BuildSelectEvent", "BuildRotateEvent", "BlockBuildEndEvent", "BlockBuildBeginEvent",
    "RulesLoadEvent", "ResearchEvent", "UnlockEvent", "StateChangeEvent",
    "CoreChangeEvent", "BuildTeamChangeEvent", "TileOverlayChangeEvent",
    "TileFloorChangeEvent", "TileChangeEvent", "TilePreChangeEvent", "BulletCreateEvent",
    "BuildDamageEvent", "GameOverEvent", "BuildingCommandEvent", "UnitControlEvent",
    "PayloadDropEvent", "PickupEvent", "TapEvent", "ConfigEvent", "DepositEvent",
    "WithdrawEvent", "SectorCaptureEvent", "ClientChatEvent", "PlayerChatEvent",
    "TextInputEvent", "MenuBuilderOptionChooseEvent", "MenuOptionChooseEvent",
    "ClientServerConnectEvent", "ClientPreConnectEvent", "SchematicCreateEvent",
    "SectorLaunchLoadoutEvent", "SectorLaunchEvent", "LaunchItemEvent",
    "SectorInvasionEvent", "SectorLoseEvent", "SaveLoadEvent", "TextureStreamEvent",
    "DataPatchLoadEvent", "WorldLoadEndEvent", "WorldLoadBeginEvent", "WorldLoadEvent",
    "FileTreeInitEvent", "MusicRegisterEvent", "ClientLoadEvent", "ModContentLoadEvent",
    "AtlasPackEvent", "ContentInitEvent", "BlockInfoEvent", "LineConfirmEvent",
    "TurnEvent", "WaveEvent", "HostEvent", "ResetEvent", "PlayEvent", "DisposeEvent",
    "ServerLoadEvent", "ClientCreateEvent", "SaveWriteEvent", "MapPublishEvent",
    "MapMakeEvent", "ResizeEvent", "LoseEvent", "WinEvent",
];

impl HostRuntime for GameHost<'_> {
    fn root(&mut self, name: &str) -> Result<HostValue, HostError> {
        Ok(match name {
            "Vars" => Self::handle("mindustry.Vars", "singleton:Vars"),
            "Call" => Self::handle("mindustry.gen.Call", "singleton:Call"),
            "Core" => Self::handle("arc.Core", "singleton:Core"),
            "Draw" | "Fill" | "Lines" | "Color" | "Time" | "Layer" => renderer::root(name),
            "Units" => Self::handle("mindustry.entities.Units", "singleton:Units"),
            "UiHotReload" => Self::handle("mindustry.ui.builder.UiHotReload", "singleton:UiHotReload"),
            "LAccess" => Self::handle("mindustry.logic.LAccess", "singleton:LAccess"),
            "Gamemode" => Self::handle("mindustry.game.Gamemode", "singleton:Gamemode"),
            "GlobalVars" => Self::handle("mindustry.logic.GlobalVars", "singleton:GlobalVars"),
            "ItemModule" => Self::handle("mindustry.world.modules.ItemModule", "singleton:ItemModule"),
            "Team" => Self::handle("mindustry.game.Team", "singleton:Team"),
            "Groups" => Self::handle("mindustry.gen.Groups", "singleton:Groups"),
            "ContentType" => Self::handle("mindustry.ctype.ContentType", "singleton:ContentType"),
            "Items" => Self::handle("mindustry.content.Items", "content-constants:item"),
            "Blocks" => Self::handle("mindustry.content.Blocks", "content-constants:block"),
            "Liquids" => Self::handle("mindustry.content.Liquids", "content-constants:liquid"),
            "StatusEffects" => Self::handle(
                "mindustry.content.StatusEffects",
                "content-constants:status",
            ),
            "Events" => Self::handle("arc.Events", "singleton:Events"),
            "EventType" => Self::handle("mindustry.game.EventType", "singleton:EventType"),
            "Trigger" => Self::handle("mindustry.game.EventType.Trigger", "singleton:Trigger"),
            _ => return Err(HostError::new(format!("Unknown host root '{name}'"))),
        })
    }

    fn get(&mut self, object: &HostHandle, name: &str) -> Result<HostValue, HostError> {
        if let Some(HostReference::EventObject(event_object)) = &object.reference {
            return event_object.field(self, name);
        }
        if let Some(HostReference::MenuResult(result)) = &object.reference {
            return menu_result::get(result, object.class(), name);
        }
        if let Some(HostReference::ServerHost(host)) = &object.reference {
            return network_host::host_field(&host.borrow(), name);
        }
        if object.class() == "mindustry.game.Gamemode" {
            return network_host::mode_field(object, name);
        }
        Ok(match object.key() {
            "singleton:Vars" => match name {
                "ui" if self.headless => HostValue::Null,
                "ui" => Self::handle("mindustry.core.UI", "singleton:UI"),
                "renderer" if self.headless => HostValue::Null,
                "renderer" => Self::handle("mindustry.core.Renderer", "graphics:Renderer"),
                "mods" => Self::handle("mindustry.mod.Mods", "singleton:Mods"),
                "logicVars" => Self::handle("mindustry.logic.GlobalVars", "singleton:GlobalVars"),
                "player" => self.local_player.map_or(HostValue::Null, |id| {
                    Self::player_value(&self.logic.players.player(id).reference)
                }),
                "world" => Self::handle("mindustry.core.World", "singleton:World"),
                "state" => Self::handle("mindustry.core.GameState", "singleton:State"),
                "content" => Self::handle("mindustry.core.ContentLoader", "singleton:Content"),
                "net" => Self::handle("mindustry.net.Net", "singleton:Net"),
                "netServer" => Self::handle("mindustry.core.NetServer", "singleton:NetServer"),
                "netClient" => Self::handle("mindustry.core.NetClient", "singleton:NetClient"),
                "tilesize" => HostValue::Number(crate::world::TILE_SIZE as f64),
                "headless" => HostValue::Bool(self.headless),
                _ => Err(HostError::new(format!("Unknown Vars field '{name}'")))?,
            },
            key if key.starts_with("graphics:") => self.graphics_field(object, name)?,
            "singleton:GlobalVars" => self.global_field(name)?,
            "singleton:LAccess" => Self::access_field(name)?,
            key if key.starts_with("logic:") => Self::logic_field(object, name)?,
            "singleton:Core" => match name {
                "camera" => Self::handle("arc.graphics.Camera", "graphics:Camera"),
                "atlas" => Self::handle("arc.graphics.g2d.TextureAtlas", "graphics:Atlas"),
                "graphics" => Self::handle("arc.Graphics", "graphics:Graphics"),
                "settings" => Self::handle("arc.Settings", "singleton:Settings"),
                "bundle" => Self::handle("arc.util.I18NBundle", "singleton:Bundle"),
                "input" => Self::handle("arc.Input", "singleton:Input"),
                _ => Err(HostError::new(format!("Unknown Core field '{name}'")))?,
            },
            "singleton:World" => match name {
                "width" => HostValue::Number(self.logic.world.width() as f64),
                "height" => HostValue::Number(self.logic.world.height() as f64),
                "tileSize" => HostValue::Number(crate::world::TILE_SIZE as f64),
                _ => Err(HostError::new(format!("Unknown World field '{name}'")))?,
            },
            "singleton:State" => match name {
                "wave" => HostValue::Number(self.logic.state.wave as f64),
                "wavetime" => HostValue::Number(self.logic.state.wavetime as f64),
                "tick" => HostValue::Number(self.logic.state.tick),
                "gameOver" => HostValue::Bool(self.logic.state.game_over),
                "enemies" => HostValue::Number(self.logic.state.enemies as f64),
                "rules" => Self::handle("mindustry.game.Rules", "singleton:Rules"),
                "state" => HostValue::String(state_name(self.logic.state.get_state()).into()),
                "paused" => HostValue::Bool(self.logic.state.is_paused()),
                "playing" => HostValue::Bool(self.logic.state.is_playing()),
                "menu" => HostValue::Bool(self.logic.state.is_menu()),
                _ => Err(HostError::new(format!("Unknown State field '{name}'")))?,
            },
            "singleton:Rules" => match name {
                "customBackgroundCallback" => self.logic.state.rules.custom_background_callback.clone()
                    .map_or(HostValue::Null, HostValue::String),
                "backgroundTexture" => self.logic.state.rules.background_texture.clone()
                    .map_or(HostValue::Null, HostValue::String),
                "backgroundSpeed" => HostValue::Number(self.logic.state.rules.background_speed as f64),
                "backgroundScl" => HostValue::Number(self.logic.state.rules.background_scl as f64),
                "backgroundOffsetX" => HostValue::Number(self.logic.state.rules.background_offset_x as f64),
                "backgroundOffsetY" => HostValue::Number(self.logic.state.rules.background_offset_y as f64),
                "waves" => HostValue::Bool(self.logic.state.rules.waves),
                "waveTimer" => HostValue::Bool(self.logic.state.rules.wave_timer),
                "attackMode" => HostValue::Bool(self.logic.state.rules.attack_mode),
                "pvp" => HostValue::Bool(self.logic.state.rules.pvp),
                "editor" => HostValue::Bool(self.logic.state.rules.editor),
                "infiniteResources" => HostValue::Bool(self.logic.state.rules.infinite_resources),
                "unitCap" => HostValue::Number(self.logic.state.rules.unit_cap as f64),
                "winWave" => HostValue::Number(self.logic.state.rules.win_wave as f64),
                "waveTeam" => Self::team_value(self.logic.state.rules.wave_team),
                "defaultTeam" => Self::team_value(self.logic.state.rules.default_team),
                "buildCostMultiplier" => {
                    HostValue::Number(self.logic.state.rules.build_cost_multiplier as f64)
                }
                "buildSpeedMultiplier" => {
                    HostValue::Number(self.logic.state.rules.build_speed_multiplier as f64)
                }
                "unitDamageMultiplier" => {
                    HostValue::Number(self.logic.state.rules.unit_damage_multiplier as f64)
                }
                "unitHealthMultiplier" => {
                    HostValue::Number(self.logic.state.rules.unit_health_multiplier as f64)
                }
                "unitBuildSpeedMultiplier" => {
                    HostValue::Number(self.logic.state.rules.unit_build_speed_multiplier as f64)
                }
                "enemyCoreBuildRadius" => {
                    HostValue::Number(self.logic.state.rules.enemy_core_build_radius as f64)
                }
                "dropZoneRadius" => {
                    HostValue::Number(self.logic.state.rules.drop_zone_radius as f64)
                }
                "sector" => self
                    .logic
                    .state
                    .rules
                    .sector
                    .map_or(HostValue::Null, EventObject::sector),
                _ => Err(HostError::new(format!("Unknown Rules field '{name}'")))?,
            },
            "singleton:UI" if name == "settings" => Self::handle(
                "mindustry.ui.dialogs.SettingsMenuDialog",
                "singleton:SettingsMenuDialog",
            ),
            "singleton:Settings" => {
                if name == "modified" {
                    HostValue::Bool(self.settings.modified())
                } else {
                    return Err(HostError::new(format!("Unknown Settings field '{name}'")));
                }
            }
            "singleton:Bundle" => match name {
                "locale" => HostValue::String(self.bundle.locale().to_owned()),
                _ => Err(HostError::new(format!("Unknown Bundle field '{name}'")))?,
            },
            "singleton:Content" => match name {
                "size" => HostValue::Number(
                    ContentType::ALL
                        .iter()
                        .map(|kind| self.registry.count(*kind))
                        .sum::<usize>() as f64,
                ),
                _ => Err(HostError::new(format!(
                    "Unknown ContentLoader field '{name}'"
                )))?,
            },
            "singleton:ContentType" => {
                let kind = ContentType::ALL
                    .into_iter()
                    .find(|kind| kind.name() == name)
                    .ok_or_else(|| HostError::new(format!("Unknown ContentType '{name}'")))?;
                Self::content_type(kind)
            }
            "singleton:Team" => match name {
                "all" => HostValue::Array((0..=u8::MAX).map(Self::team_value).collect()),
                "baseTeams" => HostValue::Array(
                    crate::game::Team::base_teams().iter().map(|team| Self::team_value(team.id)).collect(),
                ),
                team_name => crate::game::Team::all()
                    .iter()
                    .find(|team| team.name == team_name)
                    .map(|team| Self::team_value(team.id))
                    .ok_or_else(|| HostError::new(format!("Unknown Team '{team_name}'")))?,
            },
            "singleton:Groups" => match name {
                "unit" => Self::handle("mindustry.entities.EntityGroup", "group:unit"),
                "player" => Self::handle("mindustry.entities.EntityGroup", "group:player"),
                _ => return Err(HostError::new(format!("Unknown Groups field '{name}'"))),
            },
            key if key.starts_with("group:") => {
                let group = key.strip_prefix("group:").unwrap();
                match name {
                    "size" | "count" => HostValue::Number(match group {
                        "unit" => self.logic.units.unit_group.size(),
                        "player" => self.logic.players.player_group.size(),
                        _ => return Err(HostError::new(format!("Unknown entity group '{group}'"))),
                    } as f64),
                    "isEmpty" => HostValue::Bool(match group {
                        "unit" => self.logic.units.unit_group.is_empty(),
                        "player" => self.logic.players.player_group.is_empty(),
                        _ => return Err(HostError::new(format!("Unknown entity group '{group}'"))),
                    }),
                    _ => {
                        return Err(HostError::new(format!(
                            "Unknown EntityGroup field '{name}'"
                        )));
                    }
                }
            }
            "singleton:EventType" if name == "Trigger" => {
                Self::handle("mindustry.game.EventType.Trigger", "singleton:Trigger")
            }
            "singleton:EventType" if EVENT_CLASSES.contains(&name) => Self::handle(
                &format!("mindustry.game.EventType.{name}"),
                format!("event-class:{name}"),
            ),
            key if key.starts_with("event-class:") && name == "class" => {
                HostValue::Object(object.clone())
            }
            "singleton:Trigger" => {
                let trigger = crate::game::event_type::Trigger::ALL
                    .into_iter()
                    .find(|trigger| trigger.name() == name)
                    .ok_or_else(|| HostError::new(format!("Unknown Trigger '{name}'")))?;
                Self::handle(
                    "mindustry.game.EventType.Trigger",
                    format!("trigger:{}", trigger.name()),
                )
            }
            key if key.starts_with("trigger:") => match name {
                "name" => HostValue::String(key.strip_prefix("trigger:").unwrap().to_owned()),
                "ordinal" => HostValue::Number(
                    crate::game::event_type::Trigger::ALL
                        .iter()
                        .position(|trigger| trigger.name() == key.strip_prefix("trigger:").unwrap())
                        .ok_or_else(|| HostError::new("Unknown Trigger"))?
                        as f64,
                ),
                _ => return Err(HostError::new(format!("Unknown Trigger field '{name}'"))),
            },
            key if key.starts_with("event:") => self.event_field(object, name)?,
            key if key.starts_with("connection:") => {
                let connection = self.connection(key)?;
                let connection = connection.borrow();
                match name {
                    "id" => HostValue::Number(connection.id as f64),
                    "address" => HostValue::String(connection.address.clone()),
                    "uuid" => HostValue::String(connection.uuid.clone()),
                    "usid" => HostValue::String(connection.usid.clone()),
                    "mobile" => HostValue::Bool(connection.mobile),
                    "modclient" => HostValue::Bool(connection.modclient),
                    "player" => connection.player.map_or(HostValue::Null, |id| {
                        Self::player_value(&self.logic.players.player(id).reference)
                    }),
                    "kicked" => HostValue::Bool(connection.kicked),
                    "connectTime" => HostValue::Number(connection.connect_time as f64),
                    "hasConnected" => HostValue::Bool(connection.has_connected),
                    "hasBegunConnecting" => HostValue::Bool(connection.has_begun_connecting),
                    "hasDisconnected" => HostValue::Bool(connection.has_disconnected),
                    _ => return Err(HostError::new(format!("Unknown Connection field '{name}'"))),
                }
            }
            key if key.starts_with("connectpacket:") => {
                let packet = self.packet(key)?;
                let packet = packet.borrow();
                match name {
                    "version" => HostValue::Number(packet.version as f64),
                    "versionType" => packet
                        .version_type
                        .clone()
                        .map_or(HostValue::Null, HostValue::String),
                    "mods" => HostValue::Array(
                        packet
                            .mods
                            .iter()
                            .map(|name| name.clone().map_or(HostValue::Null, HostValue::String))
                            .collect(),
                    ),
                    "name" => packet
                        .name
                        .clone()
                        .map_or(HostValue::Null, HostValue::String),
                    "locale" => packet
                        .locale
                        .clone()
                        .map_or(HostValue::Null, HostValue::String),
                    "uuid" => HostValue::String(packet.uuid.clone()),
                    "usid" => packet
                        .usid
                        .clone()
                        .map_or(HostValue::Null, HostValue::String),
                    "mobile" => HostValue::Bool(packet.mobile),
                    "color" => HostValue::Number(packet.color as f64),
                    _ => {
                        return Err(HostError::new(format!(
                            "Unknown ConnectPacket field '{name}'"
                        )));
                    }
                }
            }
            key if key.starts_with("content-constants:") => {
                let kind = key
                    .strip_prefix("content-constants:")
                    .and_then(|name| {
                        ContentType::ALL
                            .into_iter()
                            .find(|kind| kind.name() == name)
                    })
                    .ok_or_else(|| HostError::new("Malformed content constants handle"))?;
                let id = self
                    .registry
                    .id(kind, name)
                    .ok_or_else(|| HostError::new(format!("Unknown {kind} content '{name}'")))?;
                self.content_value(kind, id, name)?
            }
            key if key.starts_with("content:") => {
                let (kind, id) = Self::parse_content(object)?;
                self.content_field(kind, id, name)?
            }
            key if key.starts_with("content-type:") => HostValue::String(
                object
                    .key()
                    .strip_prefix("content-type:")
                    .unwrap()
                    .to_owned(),
            ),
            "singleton:ItemModule" if name == "empty" => Self::items_value(self.empty_items()),
            key if key.starts_with("team:") => {
                let team = object.team()?;
                match name {
                    "id" => HostValue::Number(team.id.into()),
                    "name" => HostValue::String(team.name.clone()),
                    "emoji" => HostValue::String(team.emoji().clone()),
                    "ignoreUnitCap" => HostValue::Bool(team.ignore_unit_cap),
                    "hasPalette" => HostValue::Bool(team.has_palette),
                    "palettei" => HostValue::Array(team.palettei.into_iter()
                        .map(|color| HostValue::Number(color.into())).collect()),
                    _ => return Err(HostError::new(format!("Unknown Team field '{name}'"))),
                }
            }
            key if key.starts_with("player:") => {
                let player = self.logic.players.resolve_handle(object.player()?);
                match name {
                    "id" => HostValue::Number(player.id as f64),
                    "con" => self.player_connection(&player.reference),
                    "x" => HostValue::Number(player.x as f64),
                    "y" => HostValue::Number(player.y as f64),
                    "name" => player
                        .name
                        .clone()
                        .map_or(HostValue::Null, HostValue::String),
                    "admin" => HostValue::Bool(player.admin),
                    "typing" => HostValue::Bool(player.typing),
                    "shooting" => HostValue::Bool(player.shooting),
                    "boosting" => HostValue::Bool(player.boosting),
                    "mouseX" => HostValue::Number(player.mouse_x as f64),
                    "mouseY" => HostValue::Number(player.mouse_y as f64),
                    _ => Err(HostError::new(format!("Unknown Player field '{name}'")))?,
                }
            }
            key if key.starts_with("unit:") => {
                let unit = self.logic.units.resolve_ref(&self.logic.world, object.unit()?, None);
                let id = unit.id;
                match name {
                    "id" => HostValue::Number(id as f64),
                    "x" => HostValue::Number(unit.x as f64),
                    "y" => HostValue::Number(unit.y as f64),
                    "rotation" => HostValue::Number(unit.rotation as f64),
                    "health" => HostValue::Number(unit.health_comp.health as f64),
                    "maxHealth" => HostValue::Number(unit.max_health.into()),
                    "shield" => HostValue::Number(unit.shield_comp.shield as f64),
                    "dead" => HostValue::Bool(unit.dead),
                    "team" => Self::team_value(unit.team),
                    "type" => Self::content(ContentType::Unit, unit.type_id),
                    "ammo" => HostValue::Number(unit.ammo as f64),
                    "elevation" => HostValue::Number(unit.elevation as f64),
                    "hitSize" => HostValue::Number(unit.hit_size.into()),
                    "flag" => HostValue::Number(unit.flag as f64),
                    "stack" => HostHandle::new(
                        "mindustry.type.ItemStack", format!("itemstack:{}", unit.object_id),
                    ).retaining(HostReference::Unit(unit.unit_ref())),
                    _ => return Err(HostError::new(format!("Unknown Unit field '{name}'"))),
                }
            }
            key if key.starts_with("building:") => {
                let building = self.logic.world.resolve_building_ref(
                    &self.logic.units, object.building()?, None,
                );
                match name {
                    "id" => HostValue::Number(building.id as f64),
                    "x" => HostValue::Number(building.x as f64),
                    "y" => HostValue::Number(building.y as f64),
                    "health" => HostValue::Number(building.health as f64),
                    "maxHealth" => HostValue::Number(building.max_health as f64),
                    "dead" => HostValue::Bool(building.dead),
                    "team" => Self::team_value(building.team),
                    "block" => Self::block_value(&building.block),
                    "tile" => building.tile_ref_opt().map_or(HostValue::Null, |tile| {
                        Self::tile_value(tile.clone())
                    }),
                    "items" => building.items.as_ref().map_or(HostValue::Null, Self::items_value),
                    "enabled" => HostValue::Bool(building.enabled),
                    "efficiency" => HostValue::Number(building.efficiency as f64),
                    "rotation" => HostValue::Number(building.rotation as f64),
                    _ => return Err(HostError::new(format!("Unknown Building field '{name}'"))),
                }
            }
            key if key.starts_with("tile:") => {
                let object_id = object.tile()?.object_id();
                let tile = self.logic.world.tile_object(object_id).ok_or_else(|| {
                    HostError::new(format!(
                        "Tile object {object_id} is no longer retained by the current World"
                    ))
                })?;
                match name {
                    "x" => HostValue::Number(tile.x as f64),
                    "y" => HostValue::Number(tile.y as f64),
                    "data" => HostValue::Number(tile.data as f64),
                    "build" => tile.build.as_ref().map_or(HostValue::Null, Self::building_value),
                    "block" => Self::block_value(&tile.block),
                    "floor" => Self::block_value(&tile.floor),
                    "overlay" => Self::block_value(&tile.overlay),
                    _ => return Err(HostError::new(format!("Unknown Tile field '{name}'"))),
                }
            }
            key if key.starts_with("items:") => {
                let module = object.items()?;
                match name {
                    "total" => HostValue::Number(module.total() as f64),
                    "length" => HostValue::Number(module.length() as f64),
                    _ => return Err(HostError::new(format!("Unknown ItemModule field '{name}'"))),
                }
            }
            key if key.starts_with("itemstack:") => {
                let unit = self.logic.units.resolve_ref(&self.logic.world, object.unit()?, None);
                match name {
                    "item" => Self::content(ContentType::Item, unit.stack.item),
                    "amount" => HostValue::Number(unit.stack.amount as f64),
                    _ => return Err(HostError::new(format!("Unknown ItemStack field '{name}'"))),
                }
            }
            _ => {
                return Err(HostError::new(format!(
                    "Unknown host object '{}' field '{name}'",
                    object.class()
                )));
            }
        })
    }

    fn set(&mut self, object: &HostHandle, name: &str, value: HostValue) -> Result<(), HostError> {
        if let Some(HostReference::EventObject(event_object)) = &object.reference {
            return event_object.set(self, name, value);
        }
        if let Some(HostReference::MenuResult(result)) = &object.reference
            && object.class() == "mindustry.ui.builder.MenuResult"
        {
            return menu_result::set(result, name, value);
        }
        if let Some(HostReference::ServerHost(host)) = &object.reference {
            match name {
                "ping" => host.borrow_mut().ping = number_value(value)? as i32,
                "port" => host.borrow_mut().port = number_value(value)? as i32,
                _ => return Err(HostError::new(format!("Host field '{name}' is read-only"))),
            }
            return Ok(());
        }
        match object.key() {
            key if key.starts_with("graphics:") => self.set_graphics_field(object, name, value),
            key if key.starts_with("logic:") => self.set_logic_field(object, name, value),
            "singleton:Settings" => {
                self.settings
                    .put(name.to_owned(), Self::setting_value(value)?);
                Ok(())
            }
            "singleton:State" => {
                match name {
                    "wave" => self.logic.state.wave = number_value(value)? as i32,
                    "wavetime" => self.logic.state.wavetime = number_value(value)? as f32,
                    "tick" => self.logic.state.tick = number_value(value)?,
                    "gameOver" => self.logic.state.game_over = bool_value(value)?,
                    _ => return Err(HostError::new(format!("Unknown GameState field '{name}'"))),
                }
                Ok(())
            }
            "singleton:Rules" => {
                let rules = &mut self.logic.state.rules;
                match name {
                    "customBackgroundCallback" => rules.custom_background_callback = renderer::nullable_string(value)?,
                    "backgroundTexture" => rules.background_texture = renderer::nullable_string(value)?,
                    "backgroundSpeed" => rules.background_speed = number_value(value)? as f32,
                    "backgroundScl" => rules.background_scl = number_value(value)? as f32,
                    "backgroundOffsetX" => rules.background_offset_x = number_value(value)? as f32,
                    "backgroundOffsetY" => rules.background_offset_y = number_value(value)? as f32,
                    "waves" => rules.waves = bool_value(value)?,
                    "waveTimer" => rules.wave_timer = bool_value(value)?,
                    "attackMode" => rules.attack_mode = bool_value(value)?,
                    "pvp" => rules.pvp = bool_value(value)?,
                    "editor" => rules.editor = bool_value(value)?,
                    "infiniteResources" => rules.infinite_resources = bool_value(value)?,
                    "unitCap" => rules.unit_cap = number_value(value)? as i32,
                    "winWave" => rules.win_wave = number_value(value)? as i32,
                    "waveTeam" => rules.wave_team = Self::team(value)?,
                    "defaultTeam" => rules.default_team = Self::team(value)?,
                    "buildCostMultiplier" => {
                        rules.build_cost_multiplier = number_value(value)? as f32
                    }
                    "buildSpeedMultiplier" => {
                        rules.build_speed_multiplier = number_value(value)? as f32
                    }
                    "unitDamageMultiplier" => {
                        rules.unit_damage_multiplier = number_value(value)? as f32
                    }
                    "unitHealthMultiplier" => {
                        rules.unit_health_multiplier = number_value(value)? as f32
                    }
                    "unitBuildSpeedMultiplier" => {
                        rules.unit_build_speed_multiplier = number_value(value)? as f32
                    }
                    "enemyCoreBuildRadius" => {
                        rules.enemy_core_build_radius = number_value(value)? as f32
                    }
                    "dropZoneRadius" => rules.drop_zone_radius = number_value(value)? as f32,
                    _ => return Err(HostError::new(format!("Unknown Rules field '{name}'"))),
                }
                Ok(())
            }
            key if key.starts_with("player:") => {
                let player = self.logic.players.resolve_handle_mut(object.player()?);
                match (name, value) {
                    ("x", HostValue::Number(value)) => player.x = value as f32,
                    ("y", HostValue::Number(value)) => player.y = value as f32,
                    ("typing", HostValue::Bool(value)) => player.typing = value,
                    ("shooting", HostValue::Bool(value)) => player.shooting = value,
                    _ => {
                        return Err(HostError::new(format!(
                            "Unknown or invalid Player field '{name}'"
                        )));
                    }
                }
                Ok(())
            }
            key if key.starts_with("connection:") => {
                let connection = self.connection(key)?;
                let mut connection = connection.borrow_mut();
                match (name, value) {
                    ("kicked", HostValue::Bool(value)) => connection.kicked = value,
                    ("uuid", HostValue::String(value)) => connection.uuid = value,
                    ("usid", HostValue::String(value)) => connection.usid = value,
                    ("mobile", HostValue::Bool(value)) => connection.mobile = value,
                    ("modclient", HostValue::Bool(value)) => connection.modclient = value,
                    _ => {
                        return Err(HostError::new(format!(
                            "Unknown or invalid Connection field '{name}'"
                        )));
                    }
                }
                Ok(())
            }
            key if key.starts_with("connectpacket:") => {
                let packet = self.packet(key)?;
                let mut packet = packet.borrow_mut();
                match (name, value) {
                    ("version", HostValue::Number(value)) => packet.version = value as i32,
                    ("versionType", HostValue::Null) => packet.version_type = None,
                    ("versionType", HostValue::String(value)) => packet.version_type = Some(value),
                    ("mods", HostValue::Array(values)) => {
                        packet.mods = values
                            .into_iter()
                            .map(|value| match value {
                                HostValue::Null => Ok(None),
                                HostValue::String(value) => Ok(Some(value)),
                                _ => Err(HostError::new(
                                    "ConnectPacket.mods entries must be strings or null",
                                )),
                            })
                            .collect::<Result<Vec<_>, _>>()?
                    }
                    ("name", HostValue::Null) => packet.name = None,
                    ("name", HostValue::String(value)) => packet.name = Some(value),
                    ("locale", HostValue::Null) => packet.locale = None,
                    ("locale", HostValue::String(value)) => packet.locale = Some(value),
                    ("uuid", HostValue::String(value)) => packet.uuid = value,
                    ("usid", HostValue::Null) => packet.usid = None,
                    ("usid", HostValue::String(value)) => packet.usid = Some(value),
                    ("mobile", HostValue::Bool(value)) => packet.mobile = value,
                    ("color", HostValue::Number(value)) => packet.color = value as i32,
                    _ => {
                        return Err(HostError::new(format!(
                            "Unknown or invalid ConnectPacket field '{name}'"
                        )));
                    }
                }
                Ok(())
            }
            _ => Err(HostError::new(format!("Host field '{name}' is read-only"))),
        }
    }

    fn call(
        &mut self,
        object: &HostHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        if let Some(HostReference::EventObject(event_object)) = &object.reference {
            return event_object.call(self, name, args);
        }
        if let Some(HostReference::MenuResult(result)) = &object.reference {
            return menu_result::call(result, object.class(), name, args);
        }
        if object.class() == "mindustry.game.Gamemode" {
            return self.gamemode_method(object, name, args);
        }
        match object.key() {
            "singleton:Net" => self.net_method(name),
            "singleton:Call" if matches!(name, "clientLogicDataReliable" | "clientLogicDataUnreliable") => {
                self.send_logic_data(name == "clientLogicDataReliable", args)
            }
            "singleton:Call" if matches!(name,
                "clientPacketReliable" | "clientPacketUnreliable"
                | "clientBinaryPacketReliable" | "clientBinaryPacketUnreliable"
                | "serverPacketReliable" | "serverPacketUnreliable"
                | "serverBinaryPacketReliable" | "serverBinaryPacketUnreliable"
            ) => self.send_packet(name, args),
            "singleton:Call" if name == "sendMessage" => {
                let message = string_arg(args, 0)?;
                let net = self.net.as_deref_mut().ok_or_else(|| {
                    HostError::new("Call.sendMessage requires an active network scope")
                })?;
                // NetClient.sendMessage(String) only updates local UI when present.
                crate::net::call::send_message(net, message, || Ok(()))
                    .map_err(|error| HostError::new(error.to_string()))?;
                Ok(HostValue::Undefined)
            }
            "singleton:World" => match name {
                "tile" => {
                    let (x, y) = match args {
                        [HostValue::Number(pos)] => {
                            let pos = *pos as i32;
                            (pos >> 16, pos as i16 as i32)
                        }
                        _ => (number_arg(args, 0)? as i32, number_arg(args, 1)? as i32),
                    };
                    Ok(self.logic.world.tile(x, y).map_or(HostValue::Null, |tile| {
                        Self::tile_value(tile.object_ref())
                    }))
                }
                "tileWorld" => {
                    let x = number_arg(args, 0)? as f32;
                    let y = number_arg(args, 1)? as f32;
                    Ok(self
                        .logic
                        .world
                        .tile_world(x, y)
                        .map_or(HostValue::Null, |tile| {
                            Self::tile_value(tile.object_ref())
                        }))
                }
                "buildWorld" => {
                    let x = number_arg(args, 0)? as f32;
                    let y = number_arg(args, 1)? as f32;
                    Ok(self
                        .logic
                        .world
                        .build_world(x, y)
                        .map_or(HostValue::Null, |build| {
                            Self::building_value(&build.reference)
                        }))
                }
                _ => Err(HostError::new(format!("Unknown World method '{name}'"))),
            },
            "singleton:Content" => match name {
                "getByName" => {
                    let kind = content_type_arg(args, 0)?;
                    let name = string_arg(args, 1)?;
                    let id = self.registry.id(kind, name).ok_or_else(|| {
                        HostError::new(format!("Unknown {kind} content '{name}'"))
                    })?;
                    self.content_value(kind, id, name)
                }
                "getByID" => {
                    let kind = content_type_arg(args, 0)?;
                    let id = number_arg(args, 1)? as ContentId;
                    let name = self.content_name(kind, id)?;
                    self.content_value(kind, id, &name)
                }
                _ => Err(HostError::new(format!(
                    "Unknown ContentLoader method '{name}'"
                ))),
            },
            "singleton:Team" => match name {
                "get" => Ok(Self::team_value(number_arg(args, 0)? as i32 as u8)),
                "all" | "values" => Ok(HostValue::Array(
                    (0..=u8::MAX).map(|id| Self::team_value(id)).collect(),
                )),
                _ => Err(HostError::new(format!("Unknown Team method '{name}'"))),
            },
            "singleton:Units" => self.units_method(name, args),
            "singleton:UiHotReload" if name == "show" && !self.headless => {
                self.event_hub.request_ui(ScriptUiRequest::UiHotReload);
                Ok(HostValue::Undefined)
            }
            key if key.starts_with("graphics:") => self.graphics_method(object, name, args),
            "singleton:GlobalVars" => self.global_method(name, args),
            "singleton:LAccess" if name == "values" => Self::access_field("all"),
            key if key.starts_with("logic:") => self.logic_method(object, name, args),
            "singleton:ItemModule" if name == "new" => {
                Ok(Self::items_value(&ItemModule::new(self.logic.world.item_count)))
            }
            key if key.starts_with("team:") => self.team_method(object.team()?, name, args),
            key if key.starts_with("items:") => self.items_method(object.items()?.share(), name, args),
            key if key.starts_with("content-type:") => {
                let kind = ContentType::ALL
                    .into_iter()
                    .find(|kind| kind.name() == key.strip_prefix("content-type:").unwrap())
                    .ok_or_else(|| HostError::new("Unknown ContentType"))?;
                match name {
                    "name" => Ok(HostValue::String(kind.name().to_owned())),
                    "ordinal" => Ok(HostValue::Number(kind as u8 as f64)),
                    _ => Err(HostError::new(format!(
                        "Unknown ContentType method '{name}'"
                    ))),
                }
            }
            "singleton:Settings" => self.settings_method(name, args),
            "singleton:SettingsMenuDialog" => self.settings_menu_method(name, args),
            "singleton:Bundle" => match name {
                "get" => Ok(self
                    .bundle
                    .get(string_arg(args, 0)?)
                    .map_or(HostValue::Null, |v| HostValue::String(v.to_owned()))),
                "has" => Ok(HostValue::Bool(
                    self.bundle.get(string_arg(args, 0)?).is_some(),
                )),
                _ => Err(HostError::new(format!("Unknown Bundle method '{name}'"))),
            },
            "singleton:Input" => match name {
                "mouseWorldX" => Ok(HostValue::Number(
                    self.mouse_world
                        .ok_or_else(|| {
                            HostError::new("Input is only available from a desktop input scope")
                        })?
                        .0 as f64,
                )),
                "mouseWorldY" => Ok(HostValue::Number(
                    self.mouse_world
                        .ok_or_else(|| {
                            HostError::new("Input is only available from a desktop input scope")
                        })?
                        .1 as f64,
                )),
                _ => Err(HostError::new(format!("Unknown Input method '{name}'"))),
            },
            "singleton:Events" => match name {
                "fire" | "__fire" => {
                    let target = args.first().ok_or_else(|| {
                        HostError::new("Events.fire requires an event or Trigger")
                    })?;
                    let (class, trigger, payload) = match target {
                        HostValue::Object(handle) if handle.key().starts_with("trigger:") => {
                            let trigger = handle.key().strip_prefix("trigger:").unwrap().to_owned();
                            ("Trigger".to_owned(), Some(trigger), target.clone())
                        }
                        HostValue::Object(handle) if handle.key().starts_with("event:") => {
                            let class = handle.key().split(':').nth(1).unwrap().to_owned();
                            (class, None, target.clone())
                        }
                        _ => {
                            return Err(HostError::new(
                                "Events.fire expects a Trigger or script-host Event object",
                            ));
                        }
                    };
                    let event = HostEvent {
                        class,
                        trigger,
                        payload,
                    };
                    let callbacks = self.event_hub.callbacks_for(&event);
                    Ok(HostValue::Dispatch(Box::new(event), callbacks))
                }
                "on" | "run" => {
                    let callback = callback_arg(args, 1)?;
                    let target = args
                        .first()
                        .ok_or_else(|| HostError::new("Events listener type is required"))?;
                    let target = match target {
                        HostValue::Object(handle) => {
                            handle.key().strip_prefix("trigger:").map_or_else(
                                || handle.key().to_owned(),
                                |trigger| format!("trigger:{trigger}"),
                            )
                        }
                        HostValue::String(value) => value.clone(),
                        _ => {
                            return Err(HostError::new(
                                "Events listener type must be a class or Trigger",
                            ));
                        }
                    };
                    if name == "run" || target.starts_with("trigger:") {
                        self.event_hub.subscribe(
                            None,
                            Some(target.trim_start_matches("trigger:").to_owned()),
                            callback,
                        );
                    } else {
                        let class = target
                            .strip_prefix("event-class:")
                            .unwrap_or(target.as_str())
                            .rsplit('.')
                            .next()
                            .unwrap();
                        self.event_hub
                            .subscribe(Some(class.to_owned()), None, callback);
                    }
                    Ok(HostValue::Undefined)
                }
                "remove" => {
                    let class = string_arg(args, 0)?;
                    let callback = callback_arg(args, 1)?;
                    let (class, trigger) = class
                        .strip_prefix("trigger:")
                        .map_or((Some(class), None), |trigger| (None, Some(trigger)));
                    Ok(HostValue::Bool(
                        self.event_hub.remove(class, trigger, callback),
                    ))
                }
                "__remove" => {
                    let class = string_arg(args, 0)?;
                    let callback = number_arg(args, 1)? as u64;
                    let (class, trigger) = class
                        .strip_prefix("trigger:")
                        .map_or((Some(class), None), |trigger| (None, Some(trigger)));
                    Ok(HostValue::Bool(
                        self.event_hub.remove(class, trigger, callback),
                    ))
                }
                "__clear" => {
                    self.event_hub.clear();
                    Ok(HostValue::Undefined)
                }
                _ => Err(HostError::new(format!("Unknown Events method '{name}'"))),
            },
            key if key.starts_with("trigger:") => match name {
                "name" => Ok(HostValue::String(
                    key.strip_prefix("trigger:").unwrap().to_owned(),
                )),
                "ordinal" => Ok(HostValue::Number(
                    crate::game::event_type::Trigger::ALL
                        .iter()
                        .position(|trigger| trigger.name() == key.strip_prefix("trigger:").unwrap())
                        .ok_or_else(|| HostError::new("Unknown Trigger"))?
                        as f64,
                )),
                _ => Err(HostError::new(format!("Unknown Trigger method '{name}'"))),
            },
            key if key.starts_with("player:") => {
                let player = self.logic.players.resolve_handle(object.player()?);
                match name {
                    "team" => Ok(Self::team_value(player.team)),
                    "unit" => Ok(player.unit.as_ref().map_or(HostValue::Null, Self::unit_value)),
                    "core" => Ok(player
                        .core(&self.logic.state, &self.logic.world, &self.logic.units)
                        .map_or(HostValue::Null, |build| Self::building_value(&build.reference))),
                    "isLocal" => Ok(HostValue::Bool(self.local_player.is_some_and(|id| {
                        self.logic.players.player(id).reference.ptr_eq(&player.reference)
                    }))),
                    _ => Err(HostError::new(format!("Unknown Player method '{name}'"))),
                }
            }
            key if key.starts_with("content:") => {
                let (kind, id) = Self::parse_content(object)?;
                self.content_method(kind, id, name, args)
            }
            _ => Err(HostError::new(format!(
                "Unknown host object '{}' method '{name}'",
                object.class()
            ))),
        }
    }

    fn subscribe(
        &mut self,
        class: Option<String>,
        trigger: Option<String>,
        callback: u64,
    ) -> Result<(), HostError> {
        self.event_hub.subscribe(class, trigger, callback);
        Ok(())
    }
    fn remove_subscription(
        &mut self,
        class: Option<&str>,
        trigger: Option<&str>,
        callback: u64,
    ) -> Result<bool, HostError> {
        Ok(self.event_hub.remove(class, trigger, callback))
    }
    fn clear_subscriptions(&mut self) -> Result<(), HostError> {
        self.event_hub.clear();
        Ok(())
    }
    fn drain_events(&mut self) -> Result<Vec<HostEvent>, HostError> {
        self.logic.events.append(&mut self.logic.world.script_events);
        let cursor = &mut *self.event_cursor;
        let events = &self.logic.events;
        if *cursor > events.len() {
            *cursor = events.len();
        }
        let result = events[*cursor..]
            .iter()
            .map(logic_event)
            .collect::<Vec<_>>();
        *cursor = events.len();
        Ok(result)
    }
}

fn number_arg(args: &[HostValue], index: usize) -> Result<f64, HostError> {
    match args.get(index) {
        Some(HostValue::Number(value)) => Ok(*value),
        _ => Err(HostError::new(format!(
            "Argument {} must be a number",
            index + 1
        ))),
    }
}
fn number_value(value: HostValue) -> Result<f64, HostError> {
    match value {
        HostValue::Number(value) => Ok(value),
        _ => Err(HostError::new("Expected number")),
    }
}
fn bool_value(value: HostValue) -> Result<bool, HostError> {
    match value {
        HostValue::Bool(value) => Ok(value),
        _ => Err(HostError::new("Expected boolean")),
    }
}
fn string_value(value: HostValue) -> Result<String, HostError> {
    match value {
        HostValue::String(value) => Ok(value),
        _ => Err(HostError::new("Expected string")),
    }
}
fn string_arg<'a>(args: &'a [HostValue], index: usize) -> Result<&'a str, HostError> {
    match args.get(index) {
        Some(HostValue::String(value)) => Ok(value),
        _ => Err(HostError::new(format!(
            "Argument {} must be a string",
            index + 1
        ))),
    }
}
fn content_type_arg(args: &[HostValue], index: usize) -> Result<ContentType, HostError> {
    match args.get(index) {
        Some(HostValue::Object(handle)) if handle.key().starts_with("content-type:") => {
            let name = handle.key().strip_prefix("content-type:").unwrap();
            ContentType::ALL
                .into_iter()
                .find(|kind| kind.name() == name)
                .ok_or_else(|| HostError::new(format!("Unknown content type '{name}'")))
        }
        Some(HostValue::String(name)) => ContentType::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .ok_or_else(|| HostError::new(format!("Unknown content type '{name}'"))),
        _ => Err(HostError::new(format!(
            "Argument {} must be ContentType",
            index + 1
        ))),
    }
}
fn callback_arg(args: &[HostValue], index: usize) -> Result<u64, HostError> {
    match args.get(index) {
        Some(HostValue::Callback(value)) => Ok(*value),
        Some(HostValue::Number(value)) if value.is_finite() && *value >= 0.0 => Ok(*value as u64),
        _ => Err(HostError::new(format!(
            "Argument {} must be a callback",
            index + 1
        ))),
    }
}
fn event_field(key: &str, field: &str, logic: &Logic) -> Result<HostValue, HostError> {
    let parts = key.split(':').collect::<Vec<_>>();
    let class = parts
        .get(1)
        .copied()
        .ok_or_else(|| HostError::new("Malformed Event identity"))?;
    let id = parts
        .get(2)
        .and_then(|value| value.parse::<crate::EntityId>().ok());
    match (class, field) {
        ("SaveLoadEvent", "isMap") | ("RulesLoadEvent", "fromSave") => parts[2]
            .parse::<bool>()
            .map(HostValue::Bool)
            .map_err(|error| HostError::new(error.to_string())),
        ("RulesLoadEvent", "rules") => Ok(GameHost::handle("mindustry.game.Rules", "singleton:Rules")),
        ("StateChangeEvent", "from") => Ok(HostValue::String(parts[2].to_owned())),
        ("StateChangeEvent", "to") => Ok(HostValue::String(parts[3].to_owned())),
        ("GameOverEvent", "winner") => Ok(HostValue::Object(HostHandle::new(
            "mindustry.game.Team",
            format!(
                "team:{}",
                id.ok_or_else(|| HostError::new("GameOverEvent lacks winner"))?
            ),
        ))),
        ("WaveEvent", "wave") => Ok(HostValue::Number(logic.state.wave as f64)),
        _ => Err(HostError::new(format!(
            "Event {class} has no field '{field}'"
        ))),
    }
}
pub(super) fn logic_event(event: &LogicEvent) -> HostEvent {
    match event {
        LogicEvent::Trigger(trigger) => HostEvent {
            class: "Trigger".to_owned(),
            trigger: Some(trigger.name().to_owned()),
            payload: HostValue::Object(HostHandle::new(
                "mindustry.game.EventType.Trigger",
                format!("trigger:{}", trigger.name()),
            )),
        },
        LogicEvent::StateChanged(event) => HostEvent {
            class: "StateChangeEvent".to_owned(),
            trigger: None,
            payload: HostValue::Object(HostHandle::new(
                "mindustry.game.EventType.StateChangeEvent",
                format!(
                    "event:StateChangeEvent:{}:{}",
                    state_name(event.from),
                    state_name(event.to)
                ),
            )),
        },
        LogicEvent::Play => simple_event("PlayEvent"),
        LogicEvent::Reset => simple_event("ResetEvent"),
        LogicEvent::Wave => simple_event("WaveEvent"),
        LogicEvent::Simulation(event) => event.clone(),
        LogicEvent::GameOver { winner } => HostEvent {
            class: "GameOverEvent".to_owned(),
            trigger: None,
            payload: HostValue::Object(HostHandle::new(
                "mindustry.game.EventType.GameOverEvent",
                format!("event:GameOverEvent:{winner}"),
            )),
        },
        LogicEvent::SectorCaptured(event) => GameEvent::sector_captured(event),
        LogicEvent::UnitDestroyed { unit, .. } => unit_event("UnitDestroyEvent", unit),
        LogicEvent::UnitSpawn { unit } => unit_event("UnitSpawnEvent", unit),
    }
}
fn unit_event(class: &str, unit: &UnitRef) -> HostEvent {
    HostEvent {
        class: class.to_owned(),
        trigger: None,
        payload: HostHandle::new(
            format!("mindustry.game.EventType.{class}"),
            format!("event:{class}:{}", unit.object_id()),
        ).retaining(HostReference::Unit(unit.clone())),
    }
}
fn state_name(state: crate::game::State) -> &'static str {
    match state {
        crate::game::State::Paused => "paused",
        crate::game::State::Playing => "playing",
        crate::game::State::Menu => "menu",
    }
}
pub(super) fn simple_event(class: &str) -> HostEvent {
    HostEvent {
        class: class.to_owned(),
        trigger: None,
        payload: HostValue::Object(HostHandle::new(
            format!("mindustry.game.EventType.{class}"),
            format!("event:{class}"),
        )),
    }
}

/// Dispatches queued application events for a persistent Scripts realm.
pub(crate) fn dispatch_events(
    context: &mut Context,
    hub: &HostEventHub,
    events: impl IntoIterator<Item = HostEvent>,
) -> JsResult<()> {
    for event in events {
        let callbacks = hub.callbacks_for(&event);
        let payload = into_js(event.payload, context)?;
        for callback in callbacks {
            call_global(
                context,
                "__dispatchHostEvent",
                &[JsValue::from(callback as f64), payload.clone()],
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod content_tests {
    use super::*;
    use crate::{
        content::Items,
        core::World,
        ctype::ModOrigin,
        modding::scripts::Scripts,
        type_::SectorId,
        world::{Block, BlockClass, BlockStore},
    };

    #[test]
    fn content_receivers_read_live_definitions_and_unlock_context() {
        let mut registry = ContentRegistry::new();
        Planets::register_names(&mut registry).unwrap();
        let items = Items::load(&mut registry).unwrap().all;
        let mut blocks = BlockStore::new();
        let air = registry.register(ContentType::Block, "air").unwrap();
        registry.bind_block(blocks.declare(Block::new(air, "air"), BlockClass::AirBlock));
        let mut world = World::new(blocks, items.len(), 0);
        world.items = items;
        world.items[0].localized_name = "Copper Ore".into();
        world.items[1].shown_planets.insert(Planets::SERPULO);
        let mut logic = Logic::new(world, vec![], 0);
        let mut scripts = Scripts::new().unwrap();
        let mut settings = Settings::new();
        let bundle = Bundle::parse("mod.display=Made by {0}").unwrap();
        let mut net = Net::default();
        let mut cursor = 0;
        let mut host = GameHost::new(
            &mut logic,
            &registry,
            &mut settings,
            &bundle,
            Some(&mut net),
            None,
            true,
            scripts.event_hub(),
            &mut cursor,
        );
        assert_eq!(
            scripts.run_console_with_runtime(
                "var lead = Items.lead, copper = Items.copper;
                 [lead.getContentType() === ContentType.item,
                  lead.contentType === lead.getContentType(),
                  lead.isVanilla(), lead.isModded(), lead.isPatchContent(), lead.hasErrored(),
                  copper.compareTo(lead), lead.compareTo(copper), copper.compareTo(Blocks.air),
                  copper, Blocks.air.toString(), lead.displayDescription()]",
                &mut host,
            ),
            "[true, true, true, false, false, false, -1, 1, 0, Copper Ore, air, null]"
        );
        let air = host.logic.world.block_ref(air);
        host.logic.state.rules.banned_blocks.insert(air.clone());
        host.logic.state.rules.revealed_blocks.insert(air);
        assert_eq!(
            scripts.run_console_with_runtime(
                "var hidden = Vars.content.getByName(ContentType.item, 'fissile-matter');
                 [hidden.isHidden(), hidden.logicVisible(), lead.isHidden(), lead.logicVisible(),
                  lead.showUnlock(), lead.getLogicId(), lead.isBanned(), Blocks.air.isBanned(),
                  Blocks.air.isHidden(), Blocks.air.logicVisible()]",
                &mut host,
            ),
            "[true, false, false, true, true, -1, false, true, false, false]"
        );
        let lead = &mut host.logic.world.items[1];
        lead.minfo.origin = Some(ModOrigin::Mod {
            name: "demo".into(),
            display_name: "Demo".into(),
        });
        lead.minfo.error = Some("load error".into());
        lead.description = Some("Ore".into());
        assert_eq!(
            scripts.run_console_with_runtime(
                "var planet = name => Vars.content.getByName(ContentType.planet, name);
                 [lead.isVanilla(), lead.isModded(), lead.hasErrored(), lead.displayDescription(),
                  lead.isOnPlanet(null), lead.isOnPlanet(planet('sun')),
                  lead.isOnPlanet(planet('serpulo')), lead.isOnPlanet(planet('erekir')),
                  Vars.content.getByName(ContentType.item, 'fissile-matter').isOnPlanet(null)]",
                &mut host,
            ),
            "[false, true, true, Ore\nMade by Demo, true, true, true, false, false]"
        );
        host.logic.world.items[1].minfo.origin = Some(ModOrigin::DataPatch);
        assert_eq!(
            scripts.run_console_with_runtime(
                "[lead.isPatchContent(), lead.displayDescription(), lead.locked(),
                  lead.unlockedNow(), lead.unlockedNowHost(), copper.unlocked()]",
                &mut host,
            ),
            "[true, Ore, true, true, true, true]"
        );
        host.logic.state.rules.sector = Some(SectorId {
            planet: Planets::SERPULO,
            id: 0,
        });
        assert_eq!(
            scripts.run_console_with_runtime(
                "var notified = 0; Events.on(EventType.UnlockEvent, () => notified++);
                 [lead.unlockedNow(), lead.unlockedNowHost(), lead.quietUnlock(),
                  lead.unlocked(), lead.unlockedHost(), notified]",
                &mut host,
            ),
            "[false, false, undefined, true, true, 0]"
        );
        assert!(host.settings.get_bool("lead-unlocked"));
        host.net.as_deref_mut().unwrap().set_client_connected();
        assert_eq!(
            scripts.run_console_with_runtime(
                "[lead.unlocked(), lead.unlockedHost(), lead.clearUnlock(), lead.locked()]",
                &mut host,
            ),
            "[true, false, undefined, true]"
        );
        assert!(!host.settings.get_bool("lead-unlocked"));
        host.logic
            .state
            .rules
            .researched
            .insert(host.logic.world.items[1].content_value());
        assert_eq!(
            scripts.run_console_with_runtime(
                "[lead.unlocked(), lead.unlockedHost(), lead.unlockedNowHost(),
                  lead.quietUnlock(), Core.settings.getBool('lead-unlocked'), notified]",
                &mut host,
            ),
            "[true, true, true, undefined, false, 0]"
        );
    }
}
