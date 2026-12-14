// Source: core/src/mindustry/ui/fragments/ConsoleFragment.java
//! Native console dispatch uses the same script context as the loaded mods.
use mindustry::{
    core::runtime_context::UnitFrameContext,
    game::event_type::Trigger,
    input::{Binding, BindingValue, Key},
    modding::scripts::Scripts,
    ui::{UiInput, fragments::console_fragment::ConsoleCommand},
};

pub(super) const UI_HOT_RELOAD_RESULT: &str = "__mindustry_ui_hot_reload_requested__";

pub(super) fn install_ui_hot_reload_api(
    scripts: &mut Scripts,
) -> Result<(), mindustry::modding::scripts::ScriptError> {
    scripts.eval(
        "globalThis.UiHotReload = Object.freeze({show: () => '__mindustry_ui_hot_reload_requested__'});",
        "desktop-ui-hot-reload.js",
    )?;
    Ok(())
}

impl super::Application {
    /// Run before native TextField translation so rebound console/history keys
    /// are consumed once, rather than also inserting their printable character.
    pub(super) fn native_console_key(&mut self, key: Key, pressed: bool, repeat: bool) -> bool {
        if !pressed || self.ui.chat.shown {
            return false;
        }
        let owns_focus = self.ui.console.focused_text_field_id().is_some();
        if self.native_text_focus() && !owns_focus {
            return false;
        }
        let matches = |binding| match self.bindings.get(binding) {
            BindingValue::Key(value) => value == key,
            BindingValue::Axis(min, max) => key == min || key == max,
        };
        let enabled = self.ui.settings.settings.get_bool("console");
        let console = matches(Binding::Console) && (enabled || self.ui.console.shown());
        let chat = self.ui.console.shown() && enabled && matches(Binding::Chat);
        let previous = self.ui.console.open() && matches(Binding::ChatHistoryPrev);
        let next = self.ui.console.open() && matches(Binding::ChatHistoryNext);
        let scroll = self.ui.console.shown()
            && match self.bindings.get(Binding::ChatScroll) {
                BindingValue::Key(value) => value != Key::Scroll && value == key,
                BindingValue::Axis(min, max) => key == min || key == max,
            };
        if !console && !chat && !previous && !next && !scroll {
            return false;
        }
        if repeat {
            return true;
        }
        let metrics = self.native.as_ref().unwrap().renderer.font_metrics();
        let commands = if console {
            self.ui.console.toggle_shown(enabled, metrics)
        } else if chat {
            self.ui.console.toggle(metrics)
        } else {
            if previous {
                self.ui.console.history_previous(metrics);
            }
            if next {
                self.ui.console.history_next(metrics);
            }
            Vec::new()
        };
        self.dispatch_native_console(commands);
        self.sync_native_text_focus();
        true
    }

    /// Arc reads a rebound keyboard scroll axis each scene update, including
    /// held keys; native wheel deltas are dispatched once by input_native_console.
    pub(super) fn update_native_console(&mut self) {
        if self.ui.console.shown()
            && self.bindings.get(Binding::ChatScroll) != BindingValue::Key(Key::Scroll)
        {
            self.ui
                .console
                .scroll(self.input.axis(&self.bindings, Binding::ChatScroll));
        }
    }

    /// Called after the user OS overlay, before all game/menu scene inputs.
    pub(super) fn input_native_console(&mut self, event: &UiInput) -> bool {
        if !self.ui.console.shown() {
            return false;
        }
        if matches!(event, UiInput::Scroll { .. })
            && self.bindings.get(Binding::ChatScroll) != BindingValue::Key(Key::Scroll)
        {
            return false;
        }
        let result = self
            .ui
            .console
            .input(event, self.input.pointer, self.native.as_ref().unwrap().renderer.font_metrics());
        self.dispatch_native_console(result.commands);
        result.handled
    }

    fn dispatch_native_console(&mut self, commands: Vec<ConsoleCommand>) {
        for command in commands {
            match command {
                ConsoleCommand::Opened => {
                    let result = self.with_simulation(|logic, services| {
                        let mut frame = UnitFrameContext {
                            event_owners: mindustry::core::simulation_events::EventOwners::default(),
                            detached_turrets: Vec::new(),
                            weather: &mut logic.weather,
                            state: &mut logic.state,
                            paths: &mut logic.pathfinder,
                            fog: &mut logic.fog,
                            players: &mut logic.players,
                            effects: &mut logic.effects,
                            spawner: &mut logic.spawner,
                            unit_physics: &mut logic.physics,
                            services,
                        };
                        frame.fire_trigger(&mut logic.world, &mut logic.units, &mut logic.combat, Trigger::OpenConsole)
                    });
                    if let Err(error) = result {
                        self.ui.console.add_result(&error.to_string());
                    }
                }
                ConsoleCommand::Run(source) => {
                    if self.scripts.is_none() {
                        match Scripts::new() {
                            Ok(mut scripts) => {
                                if !self.ui.menu.platform.mobile
                                    && let Err(error) = install_ui_hot_reload_api(&mut scripts)
                                {
                                    self.ui.console.add_result(&error.to_string());
                                    continue;
                                }
                                self.script_events.bind_engine(scripts.engine());
                                self.scripts = Some(scripts);
                            }
                            Err(error) => {
                                self.ui.console.add_result(&error.to_string());
                                continue;
                            }
                        }
                    }
                    let mut scripts = self.scripts.take().unwrap();
                    let result = self.with_console_runtime(|runtime| {
                        Ok(scripts.run_console_with_runtime(&source, runtime))
                    });
                    self.scripts = Some(scripts);
                    match result {
                        Ok(result) if result == UI_HOT_RELOAD_RESULT => {
                            self.ui.menus.request_ui_hot_reload();
                        }
                        Ok(result) => self.ui.console.add_result(&result),
                        Err(error) => self.ui.console.add_result(&error.to_string()),
                    }
                }
                ConsoleCommand::TextField(command) => {
                    match self.handle_native_text_command(command) {
                        Ok(super::native_text::NativeTextDispatch::Input(event)) => {
                            self.input_native_console(&event);
                        }
                        Ok(super::native_text::NativeTextDispatch::Consumed) => {}
                        Ok(
                            super::native_text::NativeTextDispatch::TraverseFocus { .. }
                            | super::native_text::NativeTextDispatch::Typed(_),
                        ) => {
                            unreachable!("Console owns TextField listeners and focus traversal")
                        }
                        Err(error) => self.ui.console.add_result(&error.to_string()),
                    }
                }
            }
        }
    }
}
