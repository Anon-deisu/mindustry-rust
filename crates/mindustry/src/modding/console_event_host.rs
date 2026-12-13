// Source: Arc/arc-core/src/arc/Events.java
// Source: core/src/mindustry/game/EventType.java
//! The script listeners live in the application's actual SimulationEventBus.
//! Callback IDs root JS functions in their owning Boa realm. No callback owns
//! a World borrow; every dispatch constructs a provider from the current event.
use super::{
    console_host::{
        CanonicalRuntime, HostObject, RuntimeParts, ScriptRuntimeServices, argument, error,
        missing, number, object,
    },
    script_host::{HostError, HostRuntime, HostValue, ScriptEngine},
};
use crate::{
    arc::events::{EventListener, WeakEventListener},
    content::{ContentRegistry, TechTree},
    core::simulation_events::{SimulationEventBus, SimulationEventContext, SimulationEvents},
    game::event_type::{TileFloorChangeEvent, TileOverlayChangeEvent, Trigger},
    ui::bundle::Bundle,
};
use std::{
    cell::{Cell, OnceCell, Ref, RefCell, RefMut},
    collections::VecDeque,
    rc::Rc,
};

/// Dynamic *short* borrowing of the one application TechTree. Save callbacks
/// and script callbacks share the same cell; no Ref guard crosses Events.fire.
pub trait ScriptTechTree {
    fn borrow(&self) -> Ref<'_, TechTree>;
    fn borrow_mut(&self) -> RefMut<'_, TechTree>;
}
impl ScriptTechTree for RefCell<&mut TechTree> {
    fn borrow(&self) -> Ref<'_, TechTree> {
        Ref::map(RefCell::borrow(self), |tree| &**tree)
    }
    fn borrow_mut(&self) -> RefMut<'_, TechTree> {
        RefMut::map(RefCell::borrow_mut(self), |tree| &mut **tree)
    }
}

pub struct ScriptEventScope<'a> {
    pub registry: &'a ContentRegistry,
    pub tech_tree: &'a dyn ScriptTechTree,
    pub bundle: &'a Bundle,
    pub mouse_world: (f32, f32),
    pub headless: bool,
    pub events: ScriptEventRegistry,
}
impl ScriptEventScope<'_> {
    pub fn reborrow(&self) -> ScriptEventScope<'_> {
        ScriptEventScope {
            registry: self.registry,
            tech_tree: self.tech_tree,
            bundle: self.bundle,
            mouse_world: self.mouse_world,
            headless: self.headless,
            events: self.events.clone(),
        }
    }
}

pub(super) struct CallbackLease {
    engine: ScriptEngine,
    callback: u64,
}
impl CallbackLease {
    pub(super) fn dispatch(
        &self,
        payload: HostValue,
        runtime: &mut dyn HostRuntime,
    ) -> Result<(), super::scripts::ScriptError> {
        self.engine.dispatch(self.callback, payload, runtime)
    }
    pub(super) fn dispatch_bool(
        &self,
        payload: HostValue,
        runtime: &mut dyn HostRuntime,
    ) -> Result<bool, super::scripts::ScriptError> {
        self.engine.dispatch_bool(self.callback, payload, runtime)
    }
}
impl Drop for CallbackLease {
    fn drop(&mut self) {
        self.engine.retire_callback(self.callback);
    }
}
enum Subscription {
    Trigger,
    Class(super::console_event_objects::RegisteredListener),
    Floor(WeakEventListener<SimulationEvents, TileFloorChangeEvent>),
    Overlay(WeakEventListener<SimulationEvents, TileOverlayChangeEvent>),
}
struct Registered {
    callback: u64,
    subscription: Subscription,
}
#[derive(Default)]
struct RegistryData {
    engine: OnceCell<ScriptEngine>,
    menus: OnceCell<crate::ui::menus::Menus>,
    time: Cell<crate::arc::util::Time>,
    client_loaded: Cell<bool>,
    ready_post: Rc<RefCell<VecDeque<CallbackLease>>>,
    subscriptions: RefCell<Vec<Registered>>,
}
/// Application-owned registry, shared by every real RuntimeServices reborrow.
/// The engine is bound once, when Mods.getScripts creates the persistent realm.
#[derive(Clone, Default)]
pub struct ScriptEventRegistry(Rc<RegistryData>);
impl ScriptEventRegistry {
    pub fn finish_client_load(&self) {
        self.0.client_loaded.set(true);
    }
    pub(super) fn client_loaded(&self) -> bool {
        self.0.client_loaded.get()
    }
    /// A Runnable takes its position in the application's own task queue.
    /// The backend then lends the live services for that single callback.
    pub(super) fn post(&self, world: &crate::core::World, callback: u64) {
        let ready = Rc::clone(&self.0.ready_post);
        let lease = Cell::new(Some(self.callback_lease(callback)));
        world.app_tasks.post(crate::entities::application_tasks::ApplicationTask::Runnable(
            Rc::new(move || ready.borrow_mut().push_back(lease.take().unwrap())),
        ));
    }

    pub fn dispatch_post(
        logic: &mut crate::core::Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    ) -> std::io::Result<()> {
        loop {
            let lease = services.script_events.0.ready_post.borrow_mut().pop_front();
            let Some(lease) = lease else { break };
            let mouse_world = services.script_mouse_world;
            let mut runtime = super::console_host::ConsoleRuntime { logic, services, mouse_world };
            let result = lease.dispatch(HostValue::Undefined, &mut runtime);
            lease.engine.release_callback(lease.callback).map_err(std::io::Error::other)?;
            result.map_err(std::io::Error::other)?;
        }
        Ok(())
    }

    /// Event frames borrow disjoint parts of Logic. Only Logic advances Time.
    pub(crate) fn publish_time(&self, time: crate::arc::util::Time) {
        self.0.time.set(time);
    }

    /// A synchronous native callback uses the same owning realm and retirement
    /// mechanism as a registered event listener, without a second registry.
    pub(super) fn callback_lease(&self, callback: u64) -> CallbackLease {
        CallbackLease { engine: self.engine(), callback }
    }
    /// Retains the same menu object used by native presentation and registration.
    pub fn bind_menus(&self, menus: crate::ui::menus::Menus) {
        assert!(
            self.0.menus.set(menus).is_ok(),
            "The application has one shared Menus object"
        );
    }
    pub fn menus(&self) -> crate::ui::menus::Menus {
        self.0.menus.get()
            .expect("Menus is bound before startup script registration")
            .clone()
    }
    pub fn menu_call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        if !matches!(name, "__registerMenu" | "__registerMenuBuilder" | "__registerTextInput") {
            return Err(missing(&HostObject::Menus, name));
        }
        let [callback] = args else {
            return Err(error(format!("Menus.{name} expects one callback token")));
        };
        let callback = number(callback)? as u64;
        let menus = self.menus().listeners();
        let listener = super::console_menu_host::ScriptMenuListener::new(CallbackLease {
            engine: self.engine(),
            callback,
        });
        let id = match name {
            "__registerMenu" => menus.register_script_menu(listener),
            "__registerMenuBuilder" => menus.register_script_builder(listener),
            "__registerTextInput" => menus.register_script_text(listener),
            _ => unreachable!(),
        };
        Ok(HostValue::Number(id as f64))
    }
    pub fn bind_engine(&self, engine: ScriptEngine) {
        assert!(
            self.0.engine.set(engine).is_ok(),
            "The application has one persistent Scripts realm"
        );
    }
    fn engine(&self) -> ScriptEngine {
        self.0
            .engine
            .get()
            .expect("Scripts is initialized before registering JS listeners")
            .clone()
    }
    pub fn call(
        &self,
        bus: &SimulationEventBus,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match name {
            "__run" => {
                let trigger = trigger_arg(argument(args, 0)?)?;
                let callback = number(argument(args, 1)?)? as u64;
                let lease = CallbackLease {
                    engine: self.engine(),
                    callback,
                };
                bus.run(trigger, move |bus, context| {
                    lease
                        .dispatch(HostValue::Undefined, &mut EventRuntime { context, bus })
                        .map_err(std::io::Error::other)
                });
                self.0.subscriptions.borrow_mut().push(Registered {
                    callback,
                    subscription: Subscription::Trigger,
                });
                Ok(HostValue::Undefined)
            }
            "__on" => {
                let class = class_arg(argument(args, 0)?)?;
                let callback = number(argument(args, 1)?)? as u64;
                let lease = CallbackLease {
                    engine: self.engine(),
                    callback,
                };
                let subscription = match class {
                    "TileFloorChangeEvent" => {
                        let listener = EventListener::<SimulationEvents, TileFloorChangeEvent>::new(
                            move |bus, context, event| {
                                lease
                                    .dispatch(
                                        object(HostObject::FloorChange(event.clone())),
                                        &mut EventRuntime { context, bus },
                                    )
                                    .map_err(std::io::Error::other)
                            },
                        );
                        bus.on(&listener);
                        Subscription::Floor(listener.downgrade())
                    }
                    "TileOverlayChangeEvent" => {
                        let listener =
                            EventListener::<SimulationEvents, TileOverlayChangeEvent>::new(
                                move |bus, context, event| {
                                    lease
                                        .dispatch(
                                            object(HostObject::OverlayChange(event.clone())),
                                            &mut EventRuntime { context, bus },
                                        )
                                        .map_err(std::io::Error::other)
                                },
                            );
                        bus.on(&listener);
                        Subscription::Overlay(listener.downgrade())
                    }
                    _ => Subscription::Class(super::console_event_objects::register_class(
                        bus, class, lease,
                    )?),
                };
                self.0.subscriptions.borrow_mut().push(Registered {
                    callback,
                    subscription,
                });
                Ok(HostValue::Undefined)
            }
            "__remove" => {
                let class = class_arg(argument(args, 0)?)?;
                let callback = number(argument(args, 1)?)? as u64;
                let mut subscriptions = self.0.subscriptions.borrow_mut();
                let Some(index) = subscriptions.iter().position(|entry| {
                    entry.callback == callback
                        && match (&entry.subscription, class) {
                            (Subscription::Floor(_), "TileFloorChangeEvent")
                            | (Subscription::Overlay(_), "TileOverlayChangeEvent") => true,
                            (Subscription::Class(listener), name) => listener.class_name() == name,
                            _ => false,
                        }
                }) else {
                    return Ok(HostValue::Bool(false));
                };
                let registered = subscriptions.remove(index);
                drop(subscriptions);
                let removed = match registered.subscription {
                    Subscription::Floor(listener) => listener
                        .upgrade()
                        .is_some_and(|listener| bus.remove(&listener)),
                    Subscription::Overlay(listener) => listener
                        .upgrade()
                        .is_some_and(|listener| bus.remove(&listener)),
                    Subscription::Class(listener) => listener.remove(bus),
                    Subscription::Trigger => unreachable!(),
                };
                Ok(HostValue::Bool(removed))
            }
            "__clear" => {
                // Arc Events.clear clears the entire shared registry, including
                // native listeners; it is deliberately not script-only clear.
                bus.clear();
                self.0.subscriptions.borrow_mut().clear();
                Ok(HostValue::Undefined)
            }
            _ => Err(missing(&HostObject::Events, name)),
        }
    }
}

pub fn trigger_arg(value: &HostValue) -> Result<Trigger, HostError> {
    match value {
        HostValue::Object(HostObject::Trigger(trigger)) => Ok(*trigger),
        HostValue::String(name) => Trigger::ALL
            .into_iter()
            .find(|v| v.name() == name)
            .ok_or_else(|| error(format!("Unknown Trigger '{name}'"))),
        _ => Err(error("Expected Trigger")),
    }
}
fn class_arg(value: &HostValue) -> Result<&str, HostError> {
    match value {
        HostValue::Object(HostObject::EventClass(name)) => Ok(name),
        HostValue::String(name) => Ok(name),
        _ => Err(error("Expected event class")),
    }
}
pub(super) fn event_class_type_id(class: &str) -> Result<std::any::TypeId, HostError> {
    match class {
        "TileFloorChangeEvent" => Ok(std::any::TypeId::of::<TileFloorChangeEvent>()),
        "TileOverlayChangeEvent" => Ok(std::any::TypeId::of::<TileOverlayChangeEvent>()),
        class => super::console_event_objects::class_type_id(class),
    }
}
pub(super) fn event_get(receiver: &HostObject, name: &str) -> Result<HostValue, HostError> {
    use HostObject::*;
    Ok(match receiver {
        TriggerClass => object(Trigger(
            crate::game::event_type::Trigger::ALL
                .into_iter()
                .find(|trigger| trigger.name() == name)
                .ok_or_else(|| missing(receiver, name))?,
        )),
        EventTypeClass if name == "Trigger" => object(TriggerClass),
        EventTypeClass => object(EventClass(match name {
            "TileFloorChangeEvent" => "TileFloorChangeEvent",
            "TileOverlayChangeEvent" => "TileOverlayChangeEvent",
            _ => super::console_event_objects::CLASS_NAMES
                .iter()
                .copied()
                .find(|class| *class == name)
                .ok_or_else(|| missing(receiver, name))?,
        })),
        Event(event) => event.get(name)?,
        FloorChange(event) => match name {
            "tile" => event.tile().map_or(HostValue::Null, |v| object(Tile(v))),
            "previous" => event.previous().map_or(HostValue::Null, |v| {
                object(Content(crate::ctype::ContentValue::Block(v)))
            }),
            "floor" => event.floor().map_or(HostValue::Null, |v| {
                object(Content(crate::ctype::ContentValue::Block(v)))
            }),
            _ => return Err(missing(receiver, name)),
        },
        OverlayChange(event) => match name {
            "tile" => event.tile().map_or(HostValue::Null, |v| object(Tile(v))),
            "previous" => event.previous().map_or(HostValue::Null, |v| {
                object(Content(crate::ctype::ContentValue::Block(v)))
            }),
            "overlay" => event.overlay().map_or(HostValue::Null, |v| {
                object(Content(crate::ctype::ContentValue::Block(v)))
            }),
            _ => return Err(missing(receiver, name)),
        },
        _ => return Err(missing(receiver, name)),
    })
}
pub(super) fn event_set(
    receiver: &HostObject,
    name: &str,
    value: HostValue,
) -> Result<(), HostError> {
    let tile = |value: HostValue| match value {
        HostValue::Null => Ok(None),
        HostValue::Object(HostObject::Tile(v)) => Ok(Some(v)),
        _ => Err(error("Expected Tile or null")),
    };
    let block = |value: HostValue| match value {
        HostValue::Null => Ok(None),
        HostValue::Object(HostObject::Content(crate::ctype::ContentValue::Block(v))) => Ok(Some(v)),
        _ => Err(error("Expected Block or null")),
    };
    match receiver {
        HostObject::Event(event) => return event.set(name, value),
        HostObject::FloorChange(event) => match name {
            "tile" => event.set_tile(tile(value)?),
            "previous" => event.set_previous(block(value)?),
            "floor" => event.set_current(block(value)?),
            _ => return Err(missing(receiver, name)),
        },
        HostObject::OverlayChange(event) => match name {
            "tile" => event.set_tile(tile(value)?),
            "previous" => event.set_previous(block(value)?),
            "overlay" => event.set_current(block(value)?),
            _ => return Err(missing(receiver, name)),
        },
        _ => return Err(missing(receiver, name)),
    }
    Ok(())
}
pub(super) fn event_call(
    receiver: &HostObject,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    match (receiver, name) {
        (HostObject::Event(event), _) => event.call(name, args),
        (HostObject::EventClass("TileFloorChangeEvent"), "<init>") => Ok(object(
            HostObject::FloorChange(TileFloorChangeEvent::default()),
        )),
        (HostObject::EventClass("TileOverlayChangeEvent"), "<init>") => Ok(object(
            HostObject::OverlayChange(TileOverlayChangeEvent::default()),
        )),
        (HostObject::EventClass(class), "<init>") => {
            super::console_event_objects::construct(class, args)
                .map(HostObject::Event)
                .map(object)
        }
        (HostObject::Trigger(trigger), "name") => Ok(HostValue::String(trigger.name().into())),
        (HostObject::Trigger(trigger), "ordinal") => Ok(HostValue::Number(*trigger as u8 as f64)),
        _ => Err(missing(receiver, name)),
    }
}

pub struct EventRuntime<'scope, 'world> {
    pub context: &'scope mut SimulationEventContext<'world>,
    pub bus: &'scope SimulationEventBus,
}

/// Fire a class event through the same bus and live runtime used by scripts.
/// Startup lifecycle events use this path so callback failures retain their
/// normal synchronous propagation instead of being recorded as diagnostics.
pub fn fire_simulation_event<E: 'static>(
    logic: &mut crate::core::Logic,
    services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    event: &mut E,
) -> std::io::Result<()> {
    let mut frame = crate::core::runtime_context::UnitFrameContext {
        event_owners: crate::core::simulation_events::EventOwners::default(),
        weather: &mut logic.weather,
        state: &mut logic.state,
        paths: &mut logic.pathfinder,
        fog: &mut logic.fog,
        players: &mut logic.players,
        effects: &mut logic.effects,
        spawner: &mut logic.spawner,
        unit_physics: &mut logic.physics,
        services,
        detached_turrets: Vec::new(),
    };
    frame.fire_event(
        &mut logic.world,
        &mut logic.units,
        &mut logic.combat,
        event,
        None,
        None,
    )
}

impl EventRuntime<'_, '_> {
    fn with_canonical<T>(&mut self, run: impl FnOnce(&mut CanonicalRuntime<'_>) -> T) -> T {
        let context = &mut *self.context;
        let mut tree = context.scripts.tech_tree.borrow_mut();
        let scope = context.combat.as_mut().unwrap();
        let combat = &mut *scope.combat;
        let detached_bullet = scope.detached_bullet.as_deref_mut();
        let mut canonical = CanonicalRuntime {
            logic: RuntimeParts {
                combat,
                detached_bullets: context
                    .detached_bullets
                    .iter_mut()
                    .map(|body| &mut **body)
                    .chain(detached_bullet)
                    .collect(),
                world: context.world,
                units: context.units.world,
                players: context.players,
                state: context.state,
                time: context.scripts.events.0.time.get(),
                fog: context.fog,
                weather: context.weather,
                detached_units: context
                    .detached_units
                    .iter_mut()
                    .map(|unit| &mut **unit)
                    .collect(),
                detached_buildings: context
                    .detached_buildings
                    .iter_mut()
                    .map(|building| &mut **building)
                    .collect(),
            },
            services: ScriptRuntimeServices {
                registry: context.scripts.registry,
                schematics: context.actions.schematics.as_deref_mut(),
                schematic_errors: context.actions.schematic_errors.as_deref_mut(),
                schematic_preview: context.actions.marker_graphics.as_mut()
                    .map(|graphics| graphics.schematic_previews()),
                planets: context.planets,
                presets: context.presets,
                universe: &*context.actions.universe,
                settings: context.settings,
                net: context.net,
                net_client: context.actions.net_client.as_deref_mut(),
                net_server: context.actions.net_server,
                announcements: context.actions.announcements.clone(),
                announcement_text: context.actions.announcement_text,
                mobile: context.actions.logic_text.mobile,
                script_events: context.scripts.events.clone(),
                bundle: context.scripts.bundle,
                headless: context.scripts.headless,
                local_player_id: context.local_player_id,
            },
            mouse_world: context.scripts.mouse_world,
            tech_tree: &mut tree,
        };
        run(&mut canonical)
    }
}
impl HostRuntime for EventRuntime<'_, '_> {
    fn root(&mut self, name: &str) -> Result<HostValue, HostError> {
        self.with_canonical(|runtime| runtime.root(name))
    }
    fn get(&mut self, receiver: &HostObject, name: &str) -> Result<HostValue, HostError> {
        self.with_canonical(|runtime| runtime.get(receiver, name))
    }
    fn set(
        &mut self,
        receiver: &HostObject,
        name: &str,
        value: HostValue,
    ) -> Result<(), HostError> {
        self.with_canonical(|runtime| runtime.set(receiver, name, value))
    }
    fn call(
        &mut self,
        receiver: &HostObject,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        if let HostObject::Fi(file) = receiver {
            if super::console_fi_callbacks::METHODS.contains(&name) {
                let file = file.clone();
                let events = self.context.scripts.events.clone();
                return super::console_fi_callbacks::call(&file, &events, name, args, self);
            }
        }
        if matches!(receiver, HostObject::Menus) && name != "toString" {
            if super::console_menu_outgoing::METHODS.contains(&name) {
                return super::console_menu_outgoing::local_call(
                    &mut self.context.scripts.events.menus(), self.context.scripts.headless, name, args,
                );
            }
            return self.context.scripts.events.menu_call(name, args);
        }
        if matches!(receiver, HostObject::Events) && name != "toString" {
            if name == "__fire" {
                let event = argument(args, if args.len() == 2 { 1 } else { 0 })?;
                if args.len() == 2 {
                    let class = class_arg(argument(args, 0)?)?;
                    match event {
                        HostValue::Object(HostObject::Event(event)) => {
                            event.fire_as(class, self.bus, self.context)?
                        }
                        HostValue::Object(HostObject::FloorChange(event)) => {
                            let mut event = event.clone();
                            self.bus
                                .fire_erased_class(
                                    event_class_type_id(class)?,
                                    self.context,
                                    &mut event,
                                )
                                .map_err(|e| error(e.to_string()))?;
                        }
                        HostValue::Object(HostObject::OverlayChange(event)) => {
                            let mut event = event.clone();
                            self.bus
                                .fire_erased_class(
                                    event_class_type_id(class)?,
                                    self.context,
                                    &mut event,
                                )
                                .map_err(|e| error(e.to_string()))?;
                        }
                        _ => {
                            return Err(error(
                                "Events.fire(Class, event) requires a native event object",
                            ));
                        }
                    }
                    return Ok(HostValue::Undefined);
                }
                match event {
                    HostValue::Object(HostObject::Event(event)) => {
                        event.fire(self.bus, self.context)?
                    }
                    HostValue::Object(HostObject::FloorChange(event)) => {
                        let mut event = event.clone();
                        self.bus
                            .fire(self.context, &mut event)
                            .map_err(|e| error(e.to_string()))?;
                    }
                    HostValue::Object(HostObject::OverlayChange(event)) => {
                        let mut event = event.clone();
                        self.bus
                            .fire(self.context, &mut event)
                            .map_err(|e| error(e.to_string()))?;
                    }
                    value => self
                        .bus
                        .fire_trigger(self.context, trigger_arg(value)?)
                        .map_err(|e| error(e.to_string()))?,
                }
                return Ok(HostValue::Undefined);
            }
            return self.context.scripts.events.call(self.bus, name, args);
        }
        if let HostObject::Player(reference) = receiver {
            if name == "unit" && !args.is_empty() {
                let next = match argument(args, 0)? {
                    HostValue::Null => None,
                    HostValue::Object(HostObject::Unit(unit)) => Some(unit.clone()),
                    _ => return Err(error("Player.unit expects Unit or null")),
                };
                let context = &mut *self.context;
                let detached = next.as_ref().and_then(|reference| {
                    context.detached_units.iter_mut().find_map(|unit| {
                        crate::entities::unit_ref::find_in_unit_mut(unit, reference)
                    })
                });
                let changed = context
                    .players
                    .resolve_handle_mut(reference)
                    .set_unit_with_detached(
                        next.clone(),
                        context.world,
                        context.units.world,
                        &context.state.rules.borrow(),
                        detached,
                    )
                    .map_err(|e| error(e.to_string()))?;
                if changed {
                    if let Some(unit) = &next {
                        let body = context.unit(unit);
                        if body.is_remote() && !context.net.client() {
                            let class = crate::io::entity_save::EntityWriter {
                                world: context.world,
                                units: context.units.world,
                                registry: context.scripts.registry,
                                fog: context.state.rules.borrow().fog,
                            }
                            .class_id(body)
                            .map_err(|e| error(e.to_string()))?;
                            let detached = context.detached_units.iter_mut().find_map(|body| {
                                crate::entities::unit_ref::find_in_unit_mut(body, unit)
                            });
                            crate::io::entity_sync::snap_unit_interpolation(
                                context
                                    .units
                                    .world
                                    .resolve_ref_mut(context.world, unit, detached),
                                class,
                                crate::arc::util::Time::millis(),
                            )
                            .map_err(|e| error(e.to_string()))?;
                        }
                    }
                    self.bus
                        .fire(
                            context,
                            &mut crate::game::event_type::UnitChangeEvent::new(
                                reference.clone(),
                                next,
                            ),
                        )
                        .map_err(|e| error(e.to_string()))?;
                }
                return Ok(HostValue::Undefined);
            }
        }
        if let HostObject::Unit(reference) = receiver {
            if matches!(name, "remove" | "kill" | "damage") {
                let amount = if name == "damage" {
                    number(argument(args, 0)?)? as f32
                } else {
                    0.0
                };
                return self.context.with_unit_action_frame(
                    self.bus,
                    reference,
                    |world, units, combat, frame, detached| {
                        match name {
                            "remove" => units.world.remove_ref(
                                world,
                                combat,
                                frame.services,
                                reference,
                                detached,
                            ),
                            "kill" => units
                                .kill_ref(world, combat, frame, reference, detached)
                                .map_err(|e| error(e.to_string()))?,
                            "damage" => units
                                .damage_ref_with_effect_frame(
                                    world, combat, frame, reference, amount, true, detached,
                                )
                                .map_err(|e| error(e.to_string()))?,
                            _ => unreachable!(),
                        }
                        Ok(HostValue::Undefined)
                    },
                );
            }
        }
        self.with_canonical(|runtime| runtime.call(receiver, name, args))
    }
}
