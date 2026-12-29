// Source: core/src/mindustry/ui/fragments/ConsoleFragment.java
// Source: core/src/mindustry/Vars.java (loadLogger)
// Source: core/src/mindustry/mod/Scripts.java
use super::Application;
use mindustry::{
    core::logic::LogicEvent,
    game::event_type::Trigger,
    input::{Binding, BindingValue, Key},
    modding::{
        script_host::{GameHost, HostEventHub},
        scripts::{ScriptError, ScriptLog, Scripts},
    },
    ui::{
        UiAction, UiInput,
        fragments::console_fragment::{ConsoleAction, ConsoleFragment},
    },
};
use std::{error::Error, io};

pub(super) fn append_script_logs(console: &mut ConsoleFragment, logs: Vec<ScriptLog>) {
    for log in logs {
        eprintln!("[{}] {}: {}", log.level, log.source, log.message);
        let tag = match log.level.as_str() {
            "debug" => "[green][D][]",
            "info" => "[royal][I][]",
            "warn" => "[yellow][W][]",
            "err" => "[scarlet][E][]",
            _ => "",
        };
        console.add_message(format!("{tag} [{}]: {}", log.source, log.message));
    }
}

impl Application {
    fn console_has_other_focus(&self) -> bool {
        self.ui.chat.shown
            || self.ui.config.has_keyboard_focus()
            || self.native_dialog_text_field_id().is_some()
            || self.ui.menus.editing_text()
            || self.ui.loading.captures_input()
            || self.ui.join.shown
            || self.ui.host.shown
            || self.ui.load_dialog.shown
            || self.ui.save_dialog.shown
            || self.ui.schematics.shown
    }

    /// Rebound printable action keys must not also type into the JS source.
    pub(super) fn console_action_key(&self, key: Key) -> bool {
        self.ui.menu.console_shown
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
        if !self.ui.menu.console_shown
            || self.ui.menu.platform.mobile
            || self.console_has_other_focus()
        {
            return None;
        }
        let metrics = self.native.as_ref().unwrap().renderer.font_metrics();
        self.console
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
        let action = self.console.update_bindings(
            &self.input,
            &self.bindings,
            &mut self.ui.menu.console_shown,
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
        if let Some(code) = self.console.submit(text) {
            let output = match self.run_console_script(&code) {
                Ok(output) => output,
                Err(error) => error.to_string(),
            };
            self.console.add_message(output.replace('[', "[["));
        }
    }

    /// Console file submissions run the file as-is: no variable preamble, echo,
    /// command history or implicit printing of the last expression.
    pub(super) fn run_console_script(&mut self, code: &str) -> Result<String, ScriptError> {
        let mut scripts = match self.scripts.take() {
            Some(scripts) => scripts,
            None => {
                let mut scripts = Scripts::new()?;
                let assets = self.config.assets.clone();
                scripts.load_global(&assets, &mut self.script_host(scripts.event_hub()))?;
                scripts
            }
        };
        let output =
            scripts.run_console_with_runtime(code, &mut self.script_host(scripts.event_hub()));
        let logs = scripts.take_logs();
        self.scripts = Some(scripts);
        append_script_logs(&mut self.console, logs?);
        Ok(output)
    }

    pub(super) fn pump_script_events(&mut self) -> io::Result<()> {
        let Some(mut scripts) = self.scripts.take() else {
            // A console created later must not receive events from before it existed.
            self.logic.events.clear();
            return Ok(());
        };
        let result = scripts.pump_events(&mut self.script_host(scripts.event_hub()));
        // Handlers may have appended more events during dispatch. Only retire
        // the prefix that GameHost.drain_events supplied to this pump.
        self.logic.events.drain(..self.script_event_cursor);
        self.script_event_cursor = 0;
        let logs = scripts.take_logs();
        self.scripts = Some(scripts);
        append_script_logs(&mut self.console, logs.map_err(io::Error::other)?);
        result.map_err(io::Error::other)
    }

    fn script_host(&mut self, hub: HostEventHub) -> GameHost<'_> {
        let mut host = GameHost::new(
            &mut self.logic,
            &self.content,
            &mut self.ui.settings.settings,
            &self.ui.bundle,
            Some(&mut self.net),
            Some(self.local_player_id),
            false,
            hub,
            &mut self.script_event_cursor,
        );
        let size = self.native.as_ref().unwrap().window.inner_size();
        let mouse = self
            .camera
            .world_point(self.input.pointer, size.width, size.height);
        host.mouse_world = Some((mouse[0], mouse[1]));
        host
    }
}
