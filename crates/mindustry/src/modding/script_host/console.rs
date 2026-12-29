// Source: core/src/mindustry/core/UI.java
// Source: core/src/mindustry/ui/fragments/ConsoleFragment.java
use super::{
    GameHost, HostError, HostEventHub, HostValue, ScriptUiRequest, logic_event, string_arg,
};
use crate::{
    core::logic::LogicEvent,
    game::event_type::Trigger,
    ui::fragments::console_fragment::{ConsoleAction, ConsoleRef},
};

pub(super) struct Binding {
    fragment: ConsoleRef,
    flush: fn(&ConsoleRef),
}

impl HostEventHub {
    pub fn bind_console(&self, fragment: &ConsoleRef, flush: fn(&ConsoleRef)) {
        self.console
            .set(Binding {
                fragment: fragment.clone(),
                flush,
            })
            .ok()
            .unwrap();
    }
}

impl GameHost<'_> {
    pub(super) fn console_method(
        &mut self,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let binding = self.event_hub.console.get().unwrap();
        // Preserve the order of direct fragment writes, clearMessages and
        // application logger output produced earlier in this same callback.
        if matches!(name, "addMessage" | "clearMessages" | "toggle") {
            (binding.flush)(&binding.fragment);
        }
        let mut console = binding.fragment.borrow_mut();
        match name {
            "open" => return Ok(HostValue::Bool(console.open())),
            "shown" => return Ok(HostValue::Bool(console.shown())),
            "injectConsoleVariables" => {
                return Ok(HostValue::String(console.inject_console_variables().into()));
            }
            "addMessage" => console.add_message(string_arg(args, 0)?.into()),
            "clearMessages" => console.clear_messages(),
            "clearChatInput" => console.clear_chat_input(),
            "updateChat" => console.update_chat(),
            "hide" => console.hide(),
            "close" => console.close(),
            "toggleMobile" => console.toggle_mobile(),
            "toggle" => match console
                .toggle()
                .map_err(|error| HostError::new(error.to_string()))?
            {
                ConsoleAction::Open => {
                    self.event_hub.request_ui(ScriptUiRequest::ConsoleOpened);
                    let event = logic_event(&LogicEvent::Trigger(Trigger::OpenConsole));
                    let callbacks = self.event_hub.callbacks_for(&event);
                    return Ok(HostValue::Dispatch(Box::new(event), callbacks));
                }
                ConsoleAction::Submit(text) => {
                    if let Some(code) = console.submit(&text) {
                        return Ok(HostValue::RunConsole(code));
                    }
                }
            },
            _ => {
                return Err(HostError::new(format!(
                    "Unknown ConsoleFragment method '{name}'"
                )));
            }
        }
        Ok(HostValue::Undefined)
    }
}
