//! The ECMAScript host boundary for mod scripts.
//!
//! Boa values never contain a pointer to the application.  A script-visible
//! object is a canonical handle (`HostHandle`) and every field or method
//! access is resolved against the current application scope. This keeps the
//! realm alive across map reloads while preventing stale `World`/`Settings`
//! borrows from escaping the frame in which a script runs.

mod atlas_event;
mod cache_layers;
mod console;
mod audio;
mod content_fields;
mod content_loader;
mod entity_components;
mod event_objects;
mod fx;
mod game_events;
mod game_objects;
mod game_state;
mod global_vars;
mod groups;
mod i18n_bundle;
mod key_bind;
mod log;
mod logic_packets;
mod menu_result;
mod network_calls;
mod network_events;
mod network_host;
mod renderer;
mod rules;
mod save_events;
mod map_data;
mod team_data;
mod ui_notifications;
mod world;
pub mod settings;
pub(super) mod packets;

use self::event_objects::EventObject;
use self::game_events::GameEvent;
pub use self::game_events::register_simulation_events;
pub use self::save_events::AssetOverrides;
use super::scripts::call_global;
use crate::{
    ContentId,
    arc::settings::{SettingValue, Settings},
    content::{ContentRegistry, Planets},
    core::{Logic, logic::{LogicEvent, ScriptLogic}},
    ctype::{ContentRef, ContentType, RuntimeUnlockContext, UnlockableContent},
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
    SaveAssets(save_events::Assets),
    MapData(map_data::MapData),
    DataAsset(save_events::AssetRef),
    GameEvent(Rc<GameEvent>),
    EventObject(EventObject),
    Entity(crate::entities::draw_group::DrawEntity),
    Effect(i32),
    EffectData(crate::entities::effect::EffectData),
    Audio(crate::audio::AudioSource),
    AudioFile { path: std::path::PathBuf, file: std::path::PathBuf },
    SoundLoop(Rc<RefCell<crate::audio::SoundLoop>>),
    MusicContainer(Rc<RefCell<crate::audio::MusicContainer>>),
    Playlist(crate::audio::MusicPlaylist),
    Connection(crate::net::net_connection::NetConnectionRef),
    ConnectPacket(crate::net::packets::ConnectPacketRef),
    PacketBytes(mindustry_jvm_host::PacketBytes),
    KickReason(crate::net::packets::KickReason),
    MenuResult(Rc<RefCell<crate::ui::menu_builder::MenuResult>>),
    ServerHost(Rc<RefCell<crate::net::Host>>),
    Gamemode(crate::game::Gamemode),
    TeamData(team_data::TeamBinding),
    Player(EntityHandle),
    Unit(UnitRef),
    Building(BuildingRef),
    Tile(TileRef),
    Items(ItemModule),
    Block(crate::ctype::ContentRef),
    Resource(ContentRef),
    PlanetGenerator(crate::type_::PlanetGeneratorKind, Option<crate::game::SchematicHandle>),
    Member(Rc<content_fields::Member>),
    Logic(global_vars::LogicBinding),
    Drawing(renderer::DrawObject),
    Pixmap(atlas_event::Pixmap),
    CacheLayer(i32),
    CacheShader(crate::graphics::cache_layer::SurfaceShader),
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
    fn resource(&self) -> Result<&ContentRef, HostError> {
        match &self.reference {
            Some(HostReference::Resource(reference)) => Ok(reference),
            _ => Err(HostError::new("Expected Item, Liquid or Weather")),
        }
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
    /// A value retained in this realm by the JS effect's original data getter.
    EffectValue(u64),
    Dispatch(Box<HostEvent>, Vec<HostCallback>),
    RunConsole(String),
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

#[derive(Clone, Debug)]
pub enum HostCallback {
    Script(u64),
    AssetOverrides(AssetOverrides),
}

#[derive(Clone, Debug)]
struct Subscription {
    class: Option<String>,
    trigger: Option<String>,
    callback: HostCallback,
}

/// UI calls made by scripts are consumed in order on the desktop application thread.
pub enum ScriptUiRequest {
    UiHotReload,
    ConsoleOpened,
    ChatMessage(crate::net::client_commands::LocalCommandMessage),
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
    pub(super) packet_handlers: Rc<RefCell<mindustry_jvm_host::PacketHandlers>>,
    subscriptions: Rc<RefCell<Vec<Subscription>>>,
    ui_requests: Rc<RefCell<Vec<ScriptUiRequest>>>,
    console: Rc<OnceCell<console::Binding>>,
    ui_notifications: Rc<OnceCell<ui_notifications::Binding>>,
    input: Rc<RefCell<key_bind::ScriptInput>>,
    settings_menu: Rc<OnceCell<settings::MenuMetadata>>,
    icon_source: Rc<OnceCell<std::path::PathBuf>>,
    /// ItemModule.empty is shared by all coreless teams in one realm.
    empty_items: Rc<OnceCell<ItemModule>>,
    graphics: renderer::Graphics,
    cache_shader_loader: Rc<RefCell<Option<cache_layers::Loader>>>,
    pixmap_decoder: Rc<OnceCell<atlas_event::PixmapDecoder>>,
    effects: Rc<fx::ScriptEffects>,
    audio: Rc<OnceCell<Rc<crate::audio::ClientAudio>>>,
    headless_audio: Rc<RefCell<audio::Headless>>,
    audio_callbacks: Rc<RefCell<Vec<(u64, bool)>>>,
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
            callback: HostCallback::Script(callback),
        });
    }
    pub fn remove(&self, class: Option<&str>, trigger: Option<&str>, callback: u64) -> bool {
        let mut subscriptions = self.subscriptions.borrow_mut();
        let Some(index) = subscriptions.iter().position(|entry| {
            matches!(entry.callback, HostCallback::Script(id) if id == callback)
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
    pub fn callbacks_for(&self, event: &HostEvent) -> Vec<HostCallback> {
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
            .map(|entry| entry.callback.clone())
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
        HostValue::EffectValue(id) => {
            call_global(context, "__dispatchHostEvent", &[JsValue::from(id as f64)])?
        }
        HostValue::Dispatch(_, _) | HostValue::RunConsole(_) => {
            return Err(JsNativeError::typ()
                .with_message("Script dispatch is valid only as a native call result")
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
        HostValue::RunConsole(code) => {
            // Neither the fragment nor the active GameHost may be borrowed
            // while the submitted command runs in this same Boa realm.
            let output = super::scripts::eval_console(context, &code);
            let result = HostValue::String(output.replace('[', "[["));
            native_context(context, || {
                with_current(|runtime| runtime.call(&object, "addMessage", &[result]))
            })?;
            Ok(JsValue::undefined())
        }
        HostValue::Dispatch(event, callbacks) => {
            dispatch_callbacks(context, *event, callbacks)?;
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

pub(crate) fn functions() -> [(&'static str, usize, NativeFunction); 6] {
    [
        ("__hostRoot", 1, NativeFunction::from_fn_ptr(root)),
        ("__hostGet", 2, NativeFunction::from_fn_ptr(get)),
        ("__hostSet", 3, NativeFunction::from_fn_ptr(set)),
        ("__hostCall", 2, NativeFunction::from_fn_ptr(call)),
        ("__hostSubscribe", 3, NativeFunction::from_fn_ptr(subscribe)),
        ("__hostLog", 1, NativeFunction::from_fn_ptr(log::call)),
    ]
}

/// One synchronous host scope over the canonical game objects.
pub struct GameHost<'a> {
    pub logic: ScriptLogic<'a>,
    pub registry: &'a ContentRegistry,
    pub planets: &'a mut [crate::type_::Planet],
    pub settings: &'a mut Settings,
    pub bundle: &'a Bundle,
    pub net: Option<&'a mut Net>,
    pub net_server: Option<&'a mut crate::core::net_server::NetServer>,
    pub local_player: Option<crate::EntityId>,
    pub mouse_world: Option<(f32, f32)>,
    render_frame: Option<renderer::Frame<'a>>,
    multi_packer: Option<&'a mut dyn crate::graphics::multi_packer::AtlasPacker>,
    pub headless: bool,
    pub event_hub: HostEventHub,
    pub event_cursor: &'a mut usize,
}

impl<'a> GameHost<'a> {
    pub fn new(
        logic: &'a mut Logic,
        registry: &'a ContentRegistry,
        planets: &'a mut [crate::type_::Planet],
        settings: &'a mut Settings,
        bundle: &'a Bundle,
        net: Option<&'a mut Net>,
        local_player: Option<crate::EntityId>,
        headless: bool,
        event_hub: HostEventHub,
        event_cursor: &'a mut usize,
    ) -> Self {
        Self::from_parts(
            ScriptLogic::from(logic), registry, planets, settings, bundle, net,
            local_player, headless, event_hub, event_cursor,
        )
    }

    pub(crate) fn from_parts(
        logic: ScriptLogic<'a>,
        registry: &'a ContentRegistry,
        planets: &'a mut [crate::type_::Planet],
        settings: &'a mut Settings,
        bundle: &'a Bundle,
        net: Option<&'a mut Net>,
        local_player: Option<crate::EntityId>,
        headless: bool,
        event_hub: HostEventHub,
        event_cursor: &'a mut usize,
    ) -> Self {
        let mouse_world = logic.mouse_world;
        Self {
            logic,
            registry,
            planets,
            settings,
            bundle,
            net,
            net_server: None,
            local_player,
            mouse_world,
            render_frame: None,
            multi_packer: None,
            headless,
            event_hub,
            event_cursor,
        }
    }

    pub fn with_net_server(mut self, server: &'a mut crate::core::net_server::NetServer) -> Self {
        self.net_server = Some(server);
        self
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
        event_field(object.key(), field, self.logic.state)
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
    // DataPatcher reuses ordinals, not allocations. The Boa cache and nested
    // member paths must identify the allocation retained by the Java object.
    fn resource_value(reference: ContentRef) -> HostValue {
        let kind = reference.key().content_type;
        HostHandle::new(
            kind.content_class().unwrap().java_name(),
            format!("content:{kind}:{}", reference.object_id()),
        )
        .retaining(HostReference::Resource(reference))
    }
    fn world_content(world: &crate::core::World, kind: ContentType, id: ContentId) -> HostValue {
        match kind {
            ContentType::Block => Self::block_value(&world.block_ref(id)),
            ContentType::Item => Self::resource_value(world.items[id as usize].reference()),
            ContentType::Liquid => Self::resource_value(world.liquids[id as usize].reference()),
            _ => Self::content(kind, id),
        }
    }
    fn parse_content(handle: &HostHandle) -> Result<(ContentType, ContentId), HostError> {
        if let Some(HostReference::Block(reference) | HostReference::Resource(reference)) = &handle.reference {
            return Ok((reference.key().content_type, reference.id()));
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
            SettingValue::Binary(bytes) => HostValue::Array(
                bytes.iter().map(|&byte| HostValue::Number(byte as i8 as f64)).collect(),
            ),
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
            HostValue::Array(values) => {
                let bytes = values.into_iter().map(|value| {
                    number_value(value).map(|value| value as i32 as u8)
                }).collect::<Result<Vec<_>, _>>()?;
                Ok(SettingValue::Binary(bytes))
            }
            _ => Err(HostError::new(
                "Settings value must be boolean, number, string or byte[]",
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
    fn content_name(&self, kind: ContentType, id: ContentId) -> Result<String, HostError> {
        self.registry
            .name(kind, id)
            .map(str::to_owned)
            .ok_or_else(|| HostError::new(format!("Unknown {kind} content ID {id}")))
    }
    fn unlockable<'logic>(
        logic: &'logic ScriptLogic<'_>,
        object: &HostHandle,
        kind: ContentType,
        id: ContentId,
    ) -> Result<&'logic UnlockableContent, HostError> {
        let index = id as usize;
        match kind {
            ContentType::Block => Some(&logic.world.resolve_block(object.block()?).content),
            ContentType::Item => Some(&logic.world.resolve_item(object.resource()?).unlockable),
            ContentType::Liquid => Some(&logic.world.resolve_liquid(object.resource()?).unlockable),
            ContentType::Status => logic
                .units
                .status_effects
                .get(index)
                .map(|status| &status.unlockable),
            ContentType::Unit => logic.units.unit_types.get(&id).map(|unit| &unit.unlockable),
            ContentType::Weather => Some(&logic.weather.resolve_definition(object.resource()?).unlockable),
            _ => {
                return Err(HostError::new(format!(
                    "Content for {kind} is not runtime-backed"
                )));
            }
        }
        .ok_or_else(|| HostError::new(format!("Unknown {kind} content ID {id}")))
    }
    fn content_field(
        &mut self,
        object: &HostHandle,
        kind: ContentType,
        id: ContentId,
        name: &str,
    ) -> Result<HostValue, HostError> {
        let index = id as usize;
        Ok(match (kind, name) {
            (_, "id") => HostValue::Number(id as f64),
            (_, "contentType") => Self::content_type(kind),
            (ContentType::Block, "cacheLayer") => {
                self.cache_layer_handle(self.logic.world.resolve_block(object.block()?).cache_layer)
            }
            (ContentType::Block | ContentType::Item | ContentType::Liquid | ContentType::Weather, "name") => {
                HostValue::String(Self::unlockable(&self.logic, object, kind, id)?.name.clone())
            }
            (_, "name") if kind != ContentType::Bullet => HostValue::String(self.content_name(kind, id)?),
            (ContentType::Team, "team") => Self::team_value(self.registry.team_entry_ref(id).team),
            (ContentType::UnitCommand, "icon") => HostValue::String(self.logic.world.unit_commands[index].icon.clone()),
            (ContentType::UnitCommand, "removed") => HostValue::Bool(self.logic.world.unit_commands[index].removed),
            (ContentType::UnitStance, "removed") => HostValue::Bool(self.logic.world.unit_stances.all[index].removed),
            (ContentType::UnitStance, "item") => {
                let item = self.logic.world.unit_stances.all[index].as_item()
                    .ok_or_else(|| HostError::new("Expected an ItemUnitStance"))?;
                self.catalog_value(ContentType::Item, item.item)
            }
            (ContentType::Unit, "speed") => HostValue::Number(self.logic.units.unit_type(id).speed.into()),
            (ContentType::Unit, "hitSize") => HostValue::Number(self.logic.units.unit_type(id).hit_size.into()),
            (ContentType::Unit, "health") => HostValue::Number(self.logic.units.unit_type(id).health.into()),
            (ContentType::Unit, "flying") => HostValue::Bool(self.logic.units.unit_type(id).flying),
            (ContentType::Unit, "hidden") => HostValue::Bool(self.logic.units.unit_type(id).hidden),
            (_, "removed" | "localizedName" | "description" | "details" | "credit"
                | "alwaysUnlocked" | "inlineDescription" | "hideDetails" | "hideDatabase"
                | "generateIcons" | "selectionSize" | "fullOverride" | "allDatabaseTabs"
                | "databaseCategory" | "databaseTag") if kind != ContentType::Team => {
                let unlock = Self::unlockable(&self.logic, object, kind, id)?;
                match name {
                    "removed" => HostValue::Bool(unlock.removed),
                    "localizedName" => HostValue::String(unlock.localized_name.clone()),
                    "description" => unlock.description.clone().map_or(HostValue::Null, HostValue::String),
                    "details" => unlock.details.clone().map_or(HostValue::Null, HostValue::String),
                    "credit" => unlock.credit.clone().map_or(HostValue::Null, HostValue::String),
                    "alwaysUnlocked" => HostValue::Bool(unlock.always_unlocked),
                    "inlineDescription" => HostValue::Bool(unlock.inline_description),
                    "hideDetails" => HostValue::Bool(unlock.hide_details),
                    "hideDatabase" => HostValue::Bool(unlock.hide_database),
                    "generateIcons" => HostValue::Bool(unlock.generate_icons),
                    "selectionSize" => HostValue::Number(unlock.selection_size.into()),
                    "fullOverride" => HostValue::String(unlock.full_override.clone()),
                    "allDatabaseTabs" => HostValue::Bool(unlock.all_database_tabs),
                    "databaseCategory" => unlock.database_category.clone().map_or(HostValue::Null, HostValue::String),
                    "databaseTag" => unlock.database_tag.clone().map_or(HostValue::Null, HostValue::String),
                    _ => unreachable!(),
                }
            }
            _ => content_fields::Member::root(object, name).get(self)?,
        })
    }

    // Content.java and UnlockableContent.java: fields and methods share the
    // same live definition, including its local unlock flag and mod metadata.
    fn content_method(
        &mut self,
        object: &HostHandle,
        kind: ContentType,
        id: ContentId,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match (name, args) {
            ("getContentType", []) => return Ok(Self::content_type(kind)),
            ("compareTo", [HostValue::Object(other)]) => {
                let other_id = Self::parse_content(other)?.1;
                return Ok(HostValue::Number(id.cmp(&other_id) as i8 as f64));
            }
            ("toString", []) if kind == ContentType::Bullet => {
                return Ok(HostValue::String(format!("{kind}#{id}")));
            }
            ("toString", []) if matches!(kind, ContentType::Planet | ContentType::Sector | ContentType::Team) => {
                return Ok(HostValue::String(self.content_name(kind, id)?));
            }
            _ => {}
        }
        if matches!(kind, ContentType::UnitCommand | ContentType::UnitStance) {
            return self.command_method(kind, id, name, args);
        }
        let content = Self::unlockable(&self.logic, object, kind, id)?;
        let mut unlocks = RuntimeUnlockContext {
            state: &self.logic.state,
            network_client: self.net.as_deref().is_some_and(Net::client),
            settings: self.settings,
            // quietUnlock and clearUnlock both change settings without firing UnlockEvent.
            unlocked_event: drop,
        };
        Ok(match (name, args) {
            ("getLogicId", []) => HostValue::Number(
                self.logic
                    .world
                    .processors
                    .globals
                    .lookup_logic_id(kind as u8, id) as f64,
            ),
            ("isVanilla", []) => HostValue::Bool(content.is_vanilla()),
            ("isModded", []) => HostValue::Bool(content.is_modded()),
            ("isPatchContent", []) => HostValue::Bool(content.is_patch_content()),
            ("hasErrored", []) => HostValue::Bool(content.has_errored()),
            ("isBanned", []) => HostValue::Bool(match kind {
                ContentType::Block => self
                    .logic
                    .world
                    .resolve_block(object.block()?)
                    .is_banned(&self.logic.state.rules),
                ContentType::Unit => self.logic.state.rules.is_unit_banned(id),
                _ => false,
            }),
            ("showUnlock", []) => HostValue::Bool(
                kind != ContentType::Status
                    || self.logic.units.status_effects[id as usize].show_unlock(),
            ),
            ("logicVisible", []) if kind == ContentType::Block => {
                HostValue::Bool(self.logic.world.resolve_block(object.block()?).logic_visible())
            }
            ("isHidden" | "logicVisible", []) => {
                let index = id as usize;
                let hidden = match kind {
                    ContentType::Item => self.logic.world.resolve_item(object.resource()?).is_hidden(),
                    ContentType::Liquid => self.logic.world.resolve_liquid(object.resource()?).is_hidden(),
                    ContentType::Status => self.logic.units.status_effects[index].is_hidden(),
                    ContentType::Unit => self.logic.units.unit_type(id).is_hidden(),
                    ContentType::Weather => self.logic.weather.resolve_definition(object.resource()?).is_hidden(),
                    ContentType::Block => {
                        use crate::world::meta::BuildVisibility;
                        let block = self.logic.world.resolve_block(object.block()?);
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
                    self.logic.world.resolve_item(object.resource()?).is_on_planet(planet, Planets::SUN)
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
            "World" => Self::handle("mindustry.core.World", "singleton:World"),
            "DataAssetType" => Self::handle("mindustry.mod.data.DataAssetType", "singleton:DataAssetType"),
            "Call" => Self::handle("mindustry.gen.Call", "singleton:Call"),
            "Core" => Self::handle("arc.Core", "singleton:Core"),
            "CacheLayer" => Self::handle("mindustry.graphics.CacheLayer", "cache-layer:CacheLayer"),
            "Shaders" => Self::handle("mindustry.graphics.Shaders", "cache-layer:Shaders"),
            "Pixmap" => Self::handle("arc.graphics.Pixmap", "atlas:Pixmap"),
            "__iconCodes" => settings::icon_codes(),
            "__textureIconCodes" => self.event_hub.texture_icon_codes()?,
            "__uiScale" if self.headless => HostValue::Number(1.0),
            "__uiScale" => {
                let scale = self.registry.region_source()
                    .ok_or_else(|| HostError::new("Client UI scale is not initialized"))?.1;
                HostValue::Number(scale as f64)
            }
            "Sounds" => Self::handle("mindustry.gen.Sounds", "audio:Sounds"),
            "Musics" => Self::handle("mindustry.gen.Musics", "audio:Musics"),
            "SoundControl" => Self::handle("mindustry.audio.SoundControl", "audio:SoundControl"),
            "Draw" | "Fill" | "Lines" | "Color" | "Cubemap" | "Time" | "Layer" => renderer::root(name),
            "Units" => Self::handle("mindustry.entities.Units", "singleton:Units"),
            "Fx" => Self::handle("mindustry.content.Fx", "fx:Fx"),
            "Effect" => Self::handle("mindustry.entities.Effect", "fx:Effect"),
            "UiHotReload" => Self::handle("mindustry.ui.builder.UiHotReload", "singleton:UiHotReload"),
            "LAccess" => Self::handle("mindustry.logic.LAccess", "singleton:LAccess"),
            "Senseable" => Self::handle("mindustry.logic.Senseable", "singleton:Senseable"),
            "Gamemode" => Self::handle("mindustry.game.Gamemode", "singleton:Gamemode"),
            "KickReason" => Self::handle("mindustry.net.Packets.KickReason", "singleton:KickReason"),
            "GlobalVars" => Self::handle("mindustry.logic.GlobalVars", "singleton:GlobalVars"),
            "ItemModule" => Self::handle("mindustry.world.modules.ItemModule", "singleton:ItemModule"),
            "Team" => Self::handle("mindustry.game.Team", "singleton:Team"),
            "GameState.State" => Self::handle("mindustry.core.GameState.State", "singleton:GameState.State"),
            "BlockPlan" => Self::handle("mindustry.game.Teams.BlockPlan", "singleton:BlockPlan"),
            "Groups" => Self::handle("mindustry.gen.Groups", "singleton:Groups"),
            "EntityGroup" => Self::handle("mindustry.entities.EntityGroup", "singleton:EntityGroup"),
            "ContentType" => Self::handle("mindustry.ctype.ContentType", "singleton:ContentType"),
            "Items" => Self::handle("mindustry.content.Items", "content-constants:item"),
            "Blocks" => Self::handle("mindustry.content.Blocks", "content-constants:block"),
            "Liquids" => Self::handle("mindustry.content.Liquids", "content-constants:liquid"),
            "UnitTypes" => Self::handle("mindustry.content.UnitTypes", "content-constants:unit"),
            "Bullets" => Self::handle("mindustry.content.Bullets", "content-constants:bullet"),
            "Weathers" => Self::handle("mindustry.content.Weathers", "content-constants:weather"),
            "Planets" => Self::handle("mindustry.content.Planets", "content-constants:planet"),
            "SectorPresets" => Self::handle("mindustry.content.SectorPresets", "content-constants:sector"),
            "UnitCommand" => Self::handle("mindustry.ai.UnitCommand", "content-constants:unitCommand"),
            "UnitStance" => Self::handle("mindustry.ai.UnitStance", "content-constants:unitStance"),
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
        if let Some(HostReference::PacketBytes(bytes)) = &object.reference {
            return packets::byte_field(bytes, name);
        }
        if let Some(HostReference::TeamData(binding)) = &object.reference {
            return binding.get(self, name);
        }
        if object.key().starts_with("cache-layer:") {
            return self.cache_layer_field(object, name);
        }
        if let Some(HostReference::Pixmap(image)) = &object.reference {
            return image.field(self, name);
        }
        if let Some(HostReference::SaveAssets(assets)) = &object.reference {
            return assets.field(name);
        }
        if let Some(HostReference::MapData(data)) = &object.reference {
            return data.member(name, &[]);
        }
        if let Some(HostReference::DataAsset(asset)) = &object.reference {
            return asset.field(name);
        }
        if let Some(HostReference::Entity(entity)) = &object.reference {
            return self.grouped_field(entity, name);
        }
        if let Some(HostReference::Member(member)) = &object.reference {
            return member.field(self, object, name);
        }
        if let Some(HostReference::PlanetGenerator(..)) = &object.reference {
            return content_fields::Member::root(object, name).get(self);
        }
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
        if object.class() == "mindustry.net.Packets.KickReason" {
            return network_calls::kick_reason_field(object, name);
        }
        Ok(match object.key() {
            "singleton:DataAssetType" => save_events::asset_type(name)?,
            key if key.starts_with("dataassettype:") => save_events::type_field(key, name)?,
            "singleton:NetServer" => self.net_server_field(name)?,
            "singleton:Vars" => match name {
                "ui" if self.headless => HostValue::Null,
                "ui" => Self::handle("mindustry.core.UI", "singleton:UI"),
                "control" if self.headless => HostValue::Null,
                "control" => Self::handle("mindustry.core.Control", "audio:Control"),
                "tree" => Self::handle("mindustry.core.FileTree", "audio:tree"),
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
                "netServer" if self.net_server.is_none() => HostValue::Null,
                "netServer" => Self::handle("mindustry.core.NetServer", "singleton:NetServer"),
                "netClient" if self.headless => HostValue::Null,
                "netClient" => Self::handle("mindustry.core.NetClient", "singleton:NetClient"),
                "tilesize" => HostValue::Number(crate::world::TILE_SIZE as f64),
                "headless" => HostValue::Bool(self.headless),
                _ => Err(HostError::new(format!("Unknown Vars field '{name}'")))?,
            },
            key if key.starts_with("audio:") => self.audio_field(object, name)?,
            key if key.starts_with("graphics:") => self.graphics_field(object, name)?,
            key if key.starts_with("fx:") => self.fx_field(object, name)?,
            "singleton:GlobalVars" => self.global_field(name)?,
            "singleton:LAccess" => Self::access_field(name)?,
            "singleton:Senseable" if name == "noSensed" => Self::handle("java.lang.Object", "singleton:noSensed"),
            key if key.starts_with("logic:") => self.logic_field(object, name)?,
            "singleton:Core" => match name {
                "app" => Self::handle("arc.Application", "singleton:Application"),
                "audio" => Self::handle("arc.audio.Audio", "audio:Audio"),
                "camera" | "atlas" | "batch" | "scene" | "assets" | "gl" | "gl20" | "gl30"
                    if self.headless => HostValue::Null,
                "camera" => Self::handle("arc.graphics.Camera", "graphics:Camera"),
                "atlas" => Self::handle("arc.graphics.g2d.TextureAtlas", "graphics:Atlas"),
                "graphics" if self.headless => Self::handle("arc.mock.MockGraphics", "graphics:MockGraphics"),
                "graphics" => Self::handle("arc.Graphics", "graphics:Graphics"),
                "settings" => Self::handle("arc.Settings", "singleton:Settings"),
                "bundle" => Self::handle("arc.util.I18NBundle", "singleton:Bundle"),
                "input" => Self::handle("arc.Input", "singleton:Input"),
                _ => Err(HostError::new(format!("Unknown Core field '{name}'")))?,
            },
            "singleton:World" => self.world_field(name)?,
            "singleton:GameState.State" => game_state::named(name)?,
            "singleton:State" => match name {
                "data" => map_data::MapData::manager(&self.logic.state.data),
                "wave" => HostValue::Number(self.logic.state.wave as f64),
                "wavetime" => HostValue::Number(self.logic.state.wavetime as f64),
                "tick" => HostValue::Number(self.logic.state.tick),
                "updateId" => HostValue::Number(self.logic.state.update_id as f64),
                "gameOver" => HostValue::Bool(self.logic.state.game_over),
                "afterGameOver" => HostValue::Bool(self.logic.state.after_game_over),
                "won" => HostValue::Bool(self.logic.state.won),
                "serverTps" => HostValue::Number(self.logic.state.server_tps.into()),
                "enemies" => HostValue::Number(self.logic.state.enemies as f64),
                "rules" => Self::handle("mindustry.game.Rules", "singleton:Rules"),
                "teams" => self.teams_value(),
                "state" => HostValue::String(state_name(self.logic.state.get_state()).into()),
                "paused" => HostValue::Bool(self.logic.state.is_paused()),
                "playing" => HostValue::Bool(self.logic.state.is_playing()),
                "menu" => HostValue::Bool(self.logic.state.is_menu()),
                _ => Err(HostError::new(format!("Unknown State field '{name}'")))?,
            },
            "singleton:Rules" if name == "teams" => self.team_rules_value(),
            "singleton:Rules" => rules::get(&self.logic.state.rules, name)?,
            "singleton:UI" if name == "consolefrag" => match self.event_hub.console.get() {
                Some(_) => Self::handle("mindustry.ui.fragments.ConsoleFragment", "singleton:ConsoleFragment"),
                None => HostValue::Null,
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
                        .map(|kind| self.catalog_size(*kind))
                        .sum::<usize>() as f64,
                ),
                _ => Err(HostError::new(format!(
                    "Unknown ContentLoader field '{name}'"
                )))?,
            },
            "singleton:ContentType" if name == "all" => {
                HostValue::Array(ContentType::ALL.map(Self::content_type).into())
            }
            "singleton:ContentType" => Self::content_type(content_loader::kind(name)?),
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
            "singleton:Groups" => groups::group(name)?,
            key if key.starts_with("updater:") || key.starts_with("graph:") => {
                self.graph_member(key, name)?
            }
            key if key.starts_with("group-seq:") => {
                self.group_seq_field(key.strip_prefix("group-seq:").unwrap(), name)?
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
                let connection = object.connection()?;
                let connection = connection.borrow();
                match name {
                    "id" => HostValue::Number(connection.id as f64),
                    "address" => HostValue::String(connection.address.clone()),
                    "uuid" => HostValue::String(connection.uuid.clone()),
                    "usid" => HostValue::String(connection.usid.clone()),
                    "mobile" => HostValue::Bool(connection.mobile),
                    "modclient" => HostValue::Bool(connection.modclient),
                    "player" => connection.player_handle.as_ref()
                        .map_or(HostValue::Null, Self::player_value),
                    "kicked" => HostValue::Bool(connection.kicked),
                    "connectTime" => HostValue::Number(connection.connect_time as f64),
                    "lastReceivedClientSnapshot" => HostValue::Number(connection.last_received_client_snapshot.into()),
                    "lastReceivedClientTime" => HostValue::Number(connection.last_received_client_time as f64),
                    "hasConnected" => HostValue::Bool(connection.has_connected),
                    "hasBegunConnecting" => HostValue::Bool(connection.has_begun_connecting),
                    "determiningAssets" => HostValue::Bool(connection.determining_assets),
                    "receivingAssets" => HostValue::Bool(connection.receiving_assets),
                    "hasDisconnected" => HostValue::Bool(connection.has_disconnected),
                    "viewWidth" => HostValue::Number(connection.view_width.into()),
                    "viewHeight" => HostValue::Number(connection.view_height.into()),
                    "viewX" => HostValue::Number(connection.view_x.into()),
                    "viewY" => HostValue::Number(connection.view_y.into()),
                    _ => return Err(HostError::new(format!("Unknown Connection field '{name}'"))),
                }
            }
            key if key.starts_with("connectmods:") => match name {
                "size" => HostValue::Number(object.connect_packet()?.borrow().mods.len() as f64),
                "ordered" => HostValue::Bool(true),
                _ => return Err(HostError::new(format!("Unknown Seq field '{name}'"))),
            },
            key if key.starts_with("connectpacket:") => {
                let packet = object.connect_packet()?;
                if name == "mods" {
                    return Ok(network_events::mods_value(packet));
                }
                let packet = packet.borrow();
                match name {
                    "version" => HostValue::Number(packet.version as f64),
                    "versionType" => packet
                        .version_type
                        .clone()
                        .map_or(HostValue::Null, HostValue::String),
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
                let kind = content_loader::kind(key.strip_prefix("content-constants:").unwrap())?;
                self.catalog_constant(kind, name)?
            }
            key if key.starts_with("content-list:") && name == "size" => {
                let kind = content_loader::kind(key.strip_prefix("content-list:").unwrap())?;
                HostValue::Number(self.catalog_size(kind) as f64)
            }
            key if key.starts_with("content-names:") && name == "size" => {
                let kind = content_loader::kind(key.strip_prefix("content-names:").unwrap())?;
                HostValue::Number(self.registry.names(kind).len() as f64)
            }
            key if key.starts_with("content:") => {
                let (kind, id) = Self::parse_content(object)?;
                self.content_field(object, kind, id, name)?
            }
            key if key.starts_with("content-type:") => {
                let kind = content_loader::kind(key.strip_prefix("content-type:").unwrap())?;
                Self::content_type_field(kind, name)?
            }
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
                    "selectedBlock" => player.selected_block.as_ref().map_or(HostValue::Null, Self::block_value),
                    "selectedRotation" => HostValue::Number(player.selected_rotation.into()),
                    "locale" => HostValue::String(player.locale.clone()),
                    "deathTimer" => HostValue::Number(player.death_timer.into()),
                    "lastText" => HostValue::String(player.last_text.clone()),
                    "textFadeTime" => HostValue::Number(player.text_fade_time.into()),
                    "pingX" => HostValue::Number(player.ping_x.into()),
                    "pingY" => HostValue::Number(player.ping_y.into()),
                    "pingTime" => HostValue::Number(player.ping_time.into()),
                    "pingText" => player.ping_text.clone().map_or(HostValue::Null, HostValue::String),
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
                    "block" | "cblock" => Self::block_value(&tile.block),
                    "floor" => Self::block_value(&tile.floor),
                    "overlay" => Self::block_value(&tile.overlay),
                    "team" => Self::team_value(tile.build.as_ref().map_or(
                        crate::game::team::DERELICT, |reference| {
                            self.logic.world.resolve_building_ref(&self.logic.units, reference, None).team
                        },
                    )),
                    "pos" => HostValue::Number(tile.pos().into()),
                    "array" => HostValue::Number(tile.array(self.logic.world.width()) as f64),
                    "worldx" => HostValue::Number(tile.worldx().into()),
                    "worldy" => HostValue::Number(tile.worldy().into()),
                    "drawx" => HostValue::Number(tile.drawx(self.logic.world.resolve_block(&tile.block)).into()),
                    "drawy" => HostValue::Number(tile.drawy(self.logic.world.resolve_block(&tile.block)).into()),
                    "isCenter" => HostValue::Bool(tile.is_center()),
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
                    "item" => self.catalog_value(ContentType::Item, unit.stack.item),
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
        if let Some(HostReference::PacketBytes(bytes)) = &object.reference {
            return packets::set_byte_field(bytes, name, value);
        }
        if matches!(name, "x" | "y") && object.is_position() {
            let value = number_value(value)? as f32;
            self.edit_position(object, |pos| {
                let mut point = pos.position();
                if name == "x" {
                    point.x = value;
                } else {
                    point.y = value;
                }
                pos.set_position_vec(point);
            });
            return Ok(());
        }
        if let Some(HostReference::TeamData(binding)) = &object.reference {
            return binding.set(self, name, value);
        }
        if object.key().starts_with("cache-layer:") {
            return self.set_cache_layer_field(object, name, value);
        }
        if let Some(HostReference::DataAsset(asset)) = &object.reference {
            return asset.set(name, value);
        }
        if let Some(HostReference::Member(member)) = &object.reference {
            return member.set_child(self, name, value);
        }
        if let Some(HostReference::PlanetGenerator(..)) = &object.reference {
            return content_fields::Member::root(object, name).set(self, value);
        }
        if object.key().starts_with("content:") {
            if name == "cacheLayer" {
                let key = cache_layers::layer_key(&value)?;
                self.logic.world.resolve_block_mut(object.block()?).cache_layer = key;
                self.logic.world.cache_layers.invalidate();
                return Ok(());
            }
            return content_fields::Member::root(object, name).set(self, value);
        }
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
            key if key.starts_with("audio:") => self.set_audio_field(object, name, value),
            key if key.starts_with("graphics:") => self.set_graphics_field(object, name, value),
            key if key.starts_with("fx:") => self.set_fx_field(object, name, value),
            key if key.starts_with("logic:") => self.set_logic_field(object, name, value),
            "singleton:NetServer" => self.set_net_server_field(name, value),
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
                    "updateId" => self.logic.state.update_id = number_value(value)? as i64,
                    "gameOver" => self.logic.state.game_over = bool_value(value)?,
                    "afterGameOver" => self.logic.state.after_game_over = bool_value(value)?,
                    "won" => self.logic.state.won = bool_value(value)?,
                    "serverTps" => self.logic.state.server_tps = number_value(value)? as i32,
                    "enemies" => self.logic.state.enemies = number_value(value)? as i32,
                    _ => return Err(HostError::new(format!("Unknown GameState field '{name}'"))),
                }
                Ok(())
            }
            "singleton:Rules" => rules::set(&mut self.logic.state.rules, name, value),
            key if key.starts_with("unit:") && name == "rotation" => {
                let unit = self.logic.units.resolve_ref_mut(self.logic.world, object.unit()?, None);
                unit.rotation = number_value(value)? as f32;
                Ok(())
            }
            key if key.starts_with("player:") => {
                let player = self.logic.players.resolve_handle_mut(object.player()?);
                match (name, value) {
                    ("typing", HostValue::Bool(value)) => player.typing = value,
                    ("shooting", HostValue::Bool(value)) => player.shooting = value,
                    ("boosting", HostValue::Bool(value)) => player.boosting = value,
                    ("admin", HostValue::Bool(value)) => player.admin = value,
                    ("name", HostValue::String(value)) => player.name = Some(value),
                    ("name", HostValue::Null) => player.name = None,
                    ("locale", HostValue::String(value)) => player.locale = value,
                    ("mouseX", HostValue::Number(value)) => player.mouse_x = value as f32,
                    ("mouseY", HostValue::Number(value)) => player.mouse_y = value as f32,
                    ("selectedBlock", HostValue::Object(block)) => player.selected_block = Some(block.block()?.clone()),
                    ("selectedBlock", HostValue::Null) => player.selected_block = None,
                    ("selectedRotation", HostValue::Number(value)) => player.selected_rotation = value as i32,
                    ("lastText", HostValue::String(value)) => player.last_text = value,
                    ("deathTimer", HostValue::Number(value)) => player.death_timer = value as f32,
                    ("textFadeTime", HostValue::Number(value)) => player.text_fade_time = value as f32,
                    ("pingX", HostValue::Number(value)) => player.ping_x = value as f32,
                    ("pingY", HostValue::Number(value)) => player.ping_y = value as f32,
                    ("pingTime", HostValue::Number(value)) => player.ping_time = value as f32,
                    ("pingText", HostValue::String(value)) => player.ping_text = Some(value),
                    ("pingText", HostValue::Null) => player.ping_text = None,
                    _ => {
                        return Err(HostError::new(format!(
                            "Unknown or invalid Player field '{name}'"
                        )));
                    }
                }
                Ok(())
            }
            key if key.starts_with("connection:") => {
                let connection = object.connection()?;
                let mut connection = connection.borrow_mut();
                match (name, value) {
                    ("kicked", HostValue::Bool(value)) => connection.kicked = value,
                    ("uuid", HostValue::String(value)) => connection.uuid = value,
                    ("usid", HostValue::String(value)) => connection.usid = value,
                    ("mobile", HostValue::Bool(value)) => connection.mobile = value,
                    ("modclient", HostValue::Bool(value)) => connection.modclient = value,
                    ("connectTime", HostValue::Number(value)) => connection.connect_time = value as i64,
                    ("lastReceivedClientSnapshot", HostValue::Number(value)) => connection.last_received_client_snapshot = value as i32,
                    ("lastReceivedClientTime", HostValue::Number(value)) => connection.last_received_client_time = value as i64,
                    ("hasConnected", HostValue::Bool(value)) => connection.has_connected = value,
                    ("hasBegunConnecting", HostValue::Bool(value)) => connection.has_begun_connecting = value,
                    ("determiningAssets", HostValue::Bool(value)) => connection.determining_assets = value,
                    ("receivingAssets", HostValue::Bool(value)) => connection.receiving_assets = value,
                    ("hasDisconnected", HostValue::Bool(value)) => connection.has_disconnected = value,
                    ("viewWidth", HostValue::Number(value)) => connection.view_width = value as f32,
                    ("viewHeight", HostValue::Number(value)) => connection.view_height = value as f32,
                    ("viewX", HostValue::Number(value)) => connection.view_x = value as f32,
                    ("viewY", HostValue::Number(value)) => connection.view_y = value as f32,
                    _ => {
                        return Err(HostError::new(format!(
                            "Unknown or invalid Connection field '{name}'"
                        )));
                    }
                }
                Ok(())
            }
            key if key.starts_with("connectpacket:") => {
                let packet = object.connect_packet()?;
                let mut packet = packet.borrow_mut();
                match (name, value) {
                    ("version", HostValue::Number(value)) => packet.version = value as i32,
                    ("versionType", HostValue::Null) => packet.version_type = None,
                    ("versionType", HostValue::String(value)) => packet.version_type = Some(value),
                    ("mods", HostValue::Array(values)) => {
                        packet.mods = values
                            .into_iter()
                            .map(network_events::mod_name)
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
        if object.is_position() {
            if matches!(name, "getX" | "getY" | "set" | "trns" | "tileX" | "tileY"
                | "tileOn" | "blockOn" | "floorOn" | "buildOn" | "onSolid") {
                return self.position_method(object, name, args);
            }
            if name == "timer" || name.starts_with("__timer") {
                return self.timer_method(object, name, args);
            }
        }
        if object.key().starts_with("cache-layer:") {
            return self.call_cache_layer(object, name, args);
        }
        if name == "__setTextureRegionSlot" && object.key().starts_with("content:") {
            return content_fields::Member::set_region_slot(self, object, args);
        }
        if let Some(HostReference::TeamData(binding)) = &object.reference {
            return binding.call(self, name, args);
        }
        if let Some(HostReference::Pixmap(image)) = &object.reference {
            return image.call(self, name, args);
        }
        if let Some(HostReference::SaveAssets(assets)) = &object.reference {
            return assets.call(object, name, args);
        }
        if let Some(HostReference::MapData(data)) = &object.reference {
            return data.member(name, args);
        }
        if let Some(HostReference::DataAsset(asset)) = &object.reference {
            return asset.call(name, args);
        }
        if let Some(HostReference::Member(member)) = &object.reference {
            return member.call(self, object, name, args);
        }
        if let Some(HostReference::EventObject(event_object)) = &object.reference {
            return event_object.call(self, name, args);
        }
        if let Some(HostReference::MenuResult(result)) = &object.reference {
            return menu_result::call(result, object.class(), name, args);
        }
        if object.class() == "mindustry.game.Gamemode" {
            return self.gamemode_method(object, name, args);
        }
        if object.class() == "mindustry.net.Packets.KickReason" {
            return self.kick_reason_method(object, name, args);
        }
        match object.key() {
            "singleton:Application" if name == "getType" && args.is_empty() => {
                let backend = crate::arc::application::ApplicationType::current(self.headless);
                Ok(HostValue::Number(backend as u8 as f64))
            }
            "singleton:Application" if name == "post" => {
                use crate::entities::application_tasks::ApplicationTask;
                self.logic.world.app_tasks.post(ApplicationTask::Script(callback_arg(args, 0)?));
                Ok(HostValue::Undefined)
            }
            "atlas:Pixmap" => self.pixmap_static(name, args),
            "atlas:packer" => self.packer_call(name, args),
            "graphics:Atlas" if name == "getPixmap" => self.packer_call("get", args),
            "singleton:DataAssetType" => save_events::create_asset(name, args),
            key if key.starts_with("dataassettype:") => save_events::type_method(self, key, name),
            "singleton:Net" => self.net_method(name),
            "singleton:NetClient" | "singleton:NetServer" if name == "__packetHandlers" => {
                self.update_packet_handlers(object.key() == "singleton:NetServer", args)
            }
            "singleton:NetServer" => self.net_server_method(name, args),
            key if key.starts_with("connectmods:") => network_events::mods_method(object, name, args),
            key if key.starts_with("connection:") => {
                self.connection_method(object.connection()?, name, args)
            }
            key if key.starts_with("connectpacket:") && name == "getPriority" => {
                use crate::net::Packet;
                Ok(HostValue::Number(object.connect_packet()?.borrow().priority().into()))
            }
            "singleton:Call" if matches!(name, "clientLogicDataReliable" | "clientLogicDataUnreliable") => {
                self.send_logic_data(name == "clientLogicDataReliable", args)
            }
            "singleton:Call" if matches!(name,
                "clientPacketReliable" | "clientPacketUnreliable"
                | "clientBinaryPacketReliable" | "clientBinaryPacketUnreliable"
                | "serverPacketReliable" | "serverPacketUnreliable"
                | "serverBinaryPacketReliable" | "serverBinaryPacketUnreliable"
            ) => self.send_packet(name, args),
            "singleton:Call" if name == "sendMessage" => self.call_send_message(args),
            "singleton:World" => self.world_method(name, args),
            "singleton:Rules" => self.rules_method(name, args),
            "singleton:State" => self.game_state_method(name, args),
            _ if object.class() == "mindustry.core.GameState.State" => {
                game_state::state_method(object, name, args)
            }
            "singleton:BlockPlan" if name == "new" => team_data::new_plan(args),
            "singleton:Content" => self.loader_method(name, args),
            "singleton:ContentType" if name == "values" => {
                Ok(HostValue::Array(ContentType::ALL.map(Self::content_type).into()))
            }
            "singleton:ContentType" if name == "valueOf" => {
                Ok(Self::content_type(content_loader::kind(string_arg(args, 0)?)?))
            }
            key if key.starts_with("content-list:") => {
                let kind = content_loader::kind(key.strip_prefix("content-list:").unwrap())?;
                self.catalog_list_method(kind, name, args)
            }
            key if key.starts_with("content-names:") => {
                let kind = content_loader::kind(key.strip_prefix("content-names:").unwrap())?;
                self.catalog_names_method(kind, name, args)
            }
            "singleton:Team" => match name {
                "get" => Ok(Self::team_value(number_arg(args, 0)? as i32 as u8)),
                "all" | "values" => Ok(HostValue::Array(
                    (0..=u8::MAX).map(|id| Self::team_value(id)).collect(),
                )),
                _ => Err(HostError::new(format!("Unknown Team method '{name}'"))),
            },
            "singleton:Units" => self.units_method(name, args),
            "singleton:EntityGroup" => groups::static_method(name, args),
            key if key.starts_with("updater:") || key.starts_with("graph:") => {
                self.graph_member(key, name)
            }
            key if key.starts_with("group:") || key.starts_with("group-seq:") => {
                self.group_method(key.split_once(':').unwrap().1, name, args)
            }
            key if key.starts_with("entity:") && name == "isAdded" => self.get(object, name),
            key if key.starts_with("tile:") && args.is_empty() => self.get(object, name),
            key if key.starts_with("unit:") && name == "isAdded" => {
                Ok(HostValue::Bool(self.logic.units.resolve_ref(&self.logic.world, object.unit()?, None).added))
            }
            key if key.starts_with("building:") && name == "isAdded" => {
                Ok(HostValue::Bool(self.logic.world.resolve_building_ref(&self.logic.units, object.building()?, None).added))
            }
            key if key.starts_with("unit:") && name == "toString" => {
                use crate::arc::util::floating_decimal::float_to_java_string;
                let unit = self.logic.units.resolve_ref(&self.logic.world, object.unit()?, None);
                Ok(HostValue::String(format!(
                    "Unit#{}:{} ({}, {})",
                    unit.id, self.logic.units.unit_type(unit.type_id).name,
                    float_to_java_string(unit.x), float_to_java_string(unit.y),
                )))
            }
            key if key.starts_with("building:") && name == "toString" => {
                let build = self.logic.world.resolve_building_ref(&self.logic.units, object.building()?, None);
                Ok(HostValue::String(format!(
                    "Building#{}[{},{}]:{}", build.id, build.tile_x(), build.tile_y(),
                    self.logic.world.resolve_block(&build.block).name
                )))
            }
            "singleton:UI" if !self.headless => self.ui_notification(name, args),
            "singleton:UiHotReload" if name == "show" && !self.headless => {
                self.event_hub.request_ui(ScriptUiRequest::UiHotReload);
                Ok(HostValue::Undefined)
            }
            key if key.starts_with("audio:") => self.audio_call(object, name, args),
            key if key.starts_with("graphics:") => self.graphics_call(object, name, args),
            key if key.starts_with("fx:") => self.fx_method(object, name, args),
            "singleton:GlobalVars" => self.global_method(name, args),
            "singleton:LAccess" if name == "values" => Self::access_field("all"),
            key if key.starts_with("logic:") => self.logic_method(object, name, args),
            "singleton:ItemModule" if name == "new" => {
                Ok(Self::items_value(&ItemModule::new(self.logic.world.item_count)))
            }
            key if key.starts_with("team:") && matches!(name, "data" | "cores" | "rules") => {
                self.team_data_method(object.team()?.id, name, args)
            }
            key if key.starts_with("team:") => self.team_method(object.team()?, name, args),
            key if key.starts_with("items:") => self.items_method(object.items()?.share(), name, args),
            key if key.starts_with("content-type:") => {
                let kind = content_loader::kind(key.strip_prefix("content-type:").unwrap())?;
                match name {
                    "name" | "toString" => Ok(HostValue::String(kind.name().to_owned())),
                    "ordinal" => Ok(HostValue::Number(kind as u8 as f64)),
                    _ => Err(HostError::new(format!(
                        "Unknown ContentType method '{name}'"
                    ))),
                }
            }
            "singleton:Settings" => self.settings_method(name, args),
            "singleton:ConsoleFragment" => self.console_method(name, args),
            "singleton:SettingsMenuDialog" => self.settings_menu_method(name, args),
            "singleton:Bundle" => i18n_bundle::call(self.bundle, name, args),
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
                _ => self.input_method(name, args),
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
            key if key.starts_with("player:") && matches!(name,
                "kick" | "ip" | "uuid" | "usid" | "sendMessage" | "sendUnformatted"
            ) => {
                self.player_network_method(object.player()?, name, args)
            }
            key if key.starts_with("player:") => {
                if let ("team", [team]) = (name, args) {
                    let team = Self::team(team.clone())?;
                    self.logic.players.resolve_handle_mut(object.player()?)
                        .set_team(team, &mut self.logic.world, &mut self.logic.units);
                    return Ok(HostValue::Undefined);
                }
                let player = self.logic.players.resolve_handle(object.player()?);
                let world = &self.logic.world;
                let units = &self.logic.units;
                match name {
                    "isAdded" => Ok(HostValue::Bool(player.added)),
                    "isValidController" => Ok(HostValue::Bool(player.is_valid_controller())),
                    "isLogicControllable" => Ok(HostValue::Bool(player.is_logic_controllable())),
                    "isRemote" => Ok(HostValue::Bool(false)),
                    "isBuilder" => Ok(HostValue::Bool(player.is_builder(world, units))),
                    "dead" => Ok(HostValue::Bool(player.dead(world, units))),
                    "isPinging" => Ok(HostValue::Bool(player.ping_time > 0.0)),
                    "displayAmmo" => Ok(HostValue::Bool(player.display_ammo(world, units))),
                    "clipSize" => Ok(HostValue::Number(player.clip_size().into())),
                    "bestCore" => Ok(player.best_core(&self.logic.state, world, units)
                        .as_ref().map_or(HostValue::Null, Self::building_value)),
                    "closestCore" => Ok(player.closest_core(&self.logic.state, world, units)
                        .map_or(HostValue::Null, |build| Self::building_value(&build.reference))),
                    "plainName" => Ok(HostValue::String(player.plain_name())),
                    "coloredName" => Ok(HostValue::String(player.colored_name())),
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
                self.content_method(object, kind, id, name, args)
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
fn event_field(key: &str, field: &str, state: &crate::game::GameState) -> Result<HostValue, HostError> {
    let parts = key.split(':').collect::<Vec<_>>();
    let class = parts
        .get(1)
        .copied()
        .ok_or_else(|| HostError::new("Malformed Event identity"))?;
    let id = parts
        .get(2)
        .and_then(|value| value.parse::<crate::EntityId>().ok());
    match (class, field) {
        ("GameOverEvent", "winner") => Ok(HostValue::Object(HostHandle::new(
            "mindustry.game.Team",
            format!(
                "team:{}",
                id.ok_or_else(|| HostError::new("GameOverEvent lacks winner"))?
            ),
        ))),
        ("WaveEvent", "wave") => Ok(HostValue::Number(state.wave as f64)),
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
        LogicEvent::StateChanged(event) => GameEvent::host("StateChangeEvent", [
            ("from", game_state::state_value(event.from)),
            ("to", game_state::state_value(event.to)),
        ]),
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
pub fn simple_event(class: &str) -> HostEvent {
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
        dispatch_callbacks(context, event, callbacks)?;
    }
    Ok(())
}

fn dispatch_callbacks(
    context: &mut Context,
    event: HostEvent,
    callbacks: Vec<HostCallback>,
) -> JsResult<()> {
    let mut payload: Option<JsValue> = None;
    for callback in callbacks {
        match callback {
            HostCallback::Script(id) => {
                let value = match &payload {
                    Some(value) => value.clone(),
                    None => payload.insert(into_js(event.payload.clone(), context)?).clone(),
                };
                call_global(
                    context,
                    "__dispatchHostEvent",
                    &[JsValue::from(id as f64), value],
                )?;
            }
            HostCallback::AssetOverrides(overrides) => overrides.apply(&event.payload)?,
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
            &mut [],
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
