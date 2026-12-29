// Source: core/src/mindustry/ui/fragments/ConsoleFragment.java
// Source: core/src/mindustry/Vars.java (loadLogger)
// Source: core/src/mindustry/mod/Scripts.java
use super::{Application, native_log};
use mindustry::{
    core::logic::LogicEvent,
    game::event_type::Trigger,
    input::{Binding, BindingValue, Key},
    modding::{
        script_host::{GameHost, HostEventHub},
        scripts::{ScriptError, Scripts},
    },
    ui::{
        UiAction, UiInput,
        fragments::console_fragment::ConsoleAction,
    },
};
use std::{error::Error, io};

impl Application {
    pub(super) fn console_field_contains(&self, point: [f32; 2]) -> bool {
        let console = self.ui.menu.console.borrow();
        console.shown() && console.field_contains(point)
    }

    fn console_has_other_focus(&self) -> bool {
        self.ui.chat.shown
            || self.ui.config.has_keyboard_focus()
            || self.native_dialog_text_field_id().is_some()
            || self.ui.loading.captures_input()
    }

    /// Rebound printable action keys must not also type into the JS source.
    pub(super) fn console_action_key(&self, key: Key) -> bool {
        self.ui.menu.console_shown()
            && !self.ui.menu.platform.mobile
            && !self.console_has_other_focus()
            && [
                Binding::Console,
                Binding::Chat,
                Binding::ChatHistoryPrev,
                Binding::ChatHistoryNext,
            ]
            .iter()
            .any(|&binding| self.bindings.get(binding) == BindingValue::Key(key))
    }

    pub(super) fn input_console(&mut self, event: &UiInput) -> Option<Vec<UiAction>> {
        if !self.ui.menu.console_shown()
            || self.ui.menu.platform.mobile
            || self.console_has_other_focus()
        {
            return None;
        }
        let metrics = self.native.as_ref().unwrap().renderer.font_metrics();
        self.ui.menu.console.borrow_mut()
            .input(event, self.input.pointer, metrics)
            .map(|commands| {
                commands
                    .into_iter()
                    .map(UiAction::TextFieldCommand)
                    .collect()
            })
    }

    pub(super) fn update_console(&mut self) -> Result<(), Box<dyn Error>> {
        if self.ui.menu.platform.mobile {
            return Ok(());
        }
        let other_focus = self.console_has_other_focus();
        let action = self.ui.menu.console.borrow_mut().update_bindings(
            &self.input,
            &self.bindings,
            self.ui.settings.settings.get_bool("console"),
            other_focus,
            self.native.as_ref().unwrap().renderer.font_metrics(),
        )?;
        self.sync_native_text_focus();
        match action {
            Some(ConsoleAction::Open) => {
                self.fire_native_trigger(Trigger::OpenConsole)?;
                if self.scripts.is_some() {
                    self.logic
                        .events
                        .push(LogicEvent::Trigger(Trigger::OpenConsole));
                    self.pump_script_events()?;
                }
            }
            Some(ConsoleAction::Submit(text)) => self.submit_console(&text),
            None => {}
        }
        Ok(())
    }

    pub(super) fn submit_console(&mut self, text: &str) {
        native_log::flush_console(&self.ui.menu.console);
        // A command can call back into Vars.ui.consolefrag, including toggle().
        let code = self.ui.menu.console.borrow_mut().submit(text);
        if let Some(code) = code {
            let output = match self.run_console_script(&code) {
                Ok(output) => output,
                Err(error) => error.to_string(),
            };
            self.ui.menu.console.borrow_mut().add_message(output.replace('[', "[["));
        }
    }

    /// Console file submissions run the file as-is: no variable preamble, echo,
    /// command history or implicit printing of the last expression.
    pub(super) fn run_console_script(&mut self, code: &str) -> Result<String, ScriptError> {
        let mut scripts = match self.scripts.take() {
            Some(scripts) => scripts,
            None => {
                let mut scripts = Scripts::with_arc_logger()?;
                scripts.event_hub().bind_console(&self.ui.menu.console, native_log::flush_console);
                scripts.event_hub().bind_audio(&self.sound);
                scripts.event_hub().set_atlas(self.atlas.clone());
                scripts.event_hub().set_key_bindings(&self.bindings);
                scripts.event_hub().set_settings_menu(&self.ui.settings);
                scripts.event_hub().bind_ui_notifications(&self.ui);
                self.install_console_cubemap_loader(&scripts.event_hub());
                let assets = self.config.assets.clone();
                let mut host = self.script_host(scripts.event_hub());
                scripts.load_global(&assets, &mut host)?;
                scripts.load_ui_icons(&mut host)?;
                mindustry::modding::script_host::register_simulation_events(
                    &self.simulation_events,
                    scripts.event_hub(),
                );
                scripts
            }
        };
        let output =
            scripts.run_console_with_runtime(code, &mut self.script_host(scripts.event_hub()));
        self.scripts = Some(scripts);
        native_log::flush_console(&self.ui.menu.console);
        Ok(output)
    }

    pub(super) fn pump_script_events(&mut self) -> io::Result<()> {
        let Some(mut scripts) = self.scripts.take() else {
            native_log::flush_console(&self.ui.menu.console);
            // A console created later must not receive events from before it existed.
            self.logic.clear_script_events();
            return Ok(());
        };
        let result = scripts.pump_events(&mut self.script_host(scripts.event_hub()));
        // Handlers may have appended more events during dispatch. Only retire
        // the prefix that GameHost.drain_events supplied to this pump.
        self.logic.events.drain(..self.script_event_cursor);
        self.script_event_cursor = 0;
        self.scripts = Some(scripts);
        native_log::flush_console(&self.ui.menu.console);
        result.map_err(io::Error::other)
    }

    pub(super) fn script_host(&mut self, hub: HostEventHub) -> GameHost<'_> {
        hub.set_input_state(&self.input);
        let mut host = GameHost::new(
            &mut self.logic,
            &self.content,
            &mut self.planets.all,
            &mut self.ui.settings.settings,
            &self.ui.bundle,
            Some(&mut self.net),
            Some(self.local_player_id),
            false,
            hub,
            &mut self.script_event_cursor,
        ).with_net_server(&mut self.net_server);
        let size = self.native.as_ref().unwrap().window.inner_size();
        host.event_hub.set_graphics_view(
            self.camera.view(size.width, size.height),
            [size.width, size.height],
        );
        let mouse = self
            .camera
            .world_point(self.input.pointer, size.width, size.height);
        host.mouse_world = Some((mouse[0], mouse[1]));
        host
    }
}
