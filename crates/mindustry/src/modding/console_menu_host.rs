// Source: core/src/mindustry/ui/Menus.java (listener registration and result callbacks)
//! The real Menus listener arrays hold the same leases used by the script event
//! bridge. A result is dispatched only after its original event has completed.
use super::{
    console_event_host::{CallbackLease, EventRuntime},
    console_event_objects::EventFieldObject,
    console_host::HostObject,
    script_host::HostValue,
};
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitWorld, entity_pool::EntityHandle},
    ui::{
        menu_builder::MenuResult,
        menus::{MenuBuilderListener, MenuListener, MenuListeners, TextInputListener},
    },
};
use std::{io, rc::Rc};

/// This is one callback in the existing menu registry, not a second ID table.
/// The lease roots the listener in its owning realm and retires it on drop.
#[derive(Clone)]
pub struct ScriptMenuListener(Rc<CallbackLease>);

impl ScriptMenuListener {
    pub(super) fn new(lease: CallbackLease) -> Self {
        Self(Rc::new(lease))
    }

    fn dispatch(
        &self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        player: &EntityHandle,
        value: HostValue,
    ) -> io::Result<()> {
        let payload = HostValue::Array(vec![
            HostValue::Object(HostObject::Player(player.clone())),
            value,
        ]);
        // No player body or listener-store borrow crosses the script callback.
        // This envelope adapts the existing dispatch transport to get(player,
        // value); MenuResult and Player remain their original native references.
        frame.with_script_event_context(world, units, combat, |bus, context| {
            self.0
                .dispatch(payload, &mut EventRuntime { context, bus })
                .map_err(io::Error::other)
        })
    }
}

/// MenuOptionChooseEvent must have completed before calling this function.
/// Selecting now allows that event to register the requested callback itself.
pub fn dispatch_menu(
    listeners: &MenuListeners,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    player: &EntityHandle,
    id: i32,
    option: i32,
) -> io::Result<()> {
    match listeners.menu_listener(id) {
        Some(MenuListener::Native(listener)) => {
            listener(frame.players.resolve_handle_mut(player), option);
            Ok(())
        }
        Some(MenuListener::Script(listener)) => listener.dispatch(
            world,
            units,
            combat,
            frame,
            player,
            HostValue::Number(option as f64),
        ),
        None => Ok(()),
    }
}

/// TextInputEvent must have completed before calling this function.
pub fn dispatch_text(
    listeners: &MenuListeners,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    player: &EntityHandle,
    id: i32,
    text: Option<&str>,
) -> io::Result<()> {
    match listeners.text_listener(id) {
        Some(TextInputListener::Native(listener)) => {
            listener(frame.players.resolve_handle_mut(player), text);
            Ok(())
        }
        Some(TextInputListener::Script(listener)) => listener.dispatch(
            world,
            units,
            combat,
            frame,
            player,
            text.map_or(HostValue::Null, |text| HostValue::String(text.to_owned())),
        ),
        None => Ok(()),
    }
}

/// MenuBuilderOptionChooseEvent must have completed before calling this
/// function. Its result and this callback's argument share one MenuResult body.
pub fn dispatch_builder(
    listeners: &MenuListeners,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    player: &EntityHandle,
    id: i32,
    result: &MenuResult,
) -> io::Result<()> {
    match listeners.builder_listener(id) {
        Some(MenuBuilderListener::Native(listener)) => {
            listener(frame.players.resolve_handle_mut(player), result);
            Ok(())
        }
        Some(MenuBuilderListener::Script(listener)) => listener.dispatch(
            world,
            units,
            combat,
            frame,
            player,
            HostValue::Object(HostObject::EventField(EventFieldObject::MenuResult(result.clone()))),
        ),
        None => Ok(()),
    }
}
