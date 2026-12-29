// Source: desktop/src/mindustry/desktop/DesktopLauncher.java (updateRPC)
// Source: core/src/mindustry/core/Control.java (init, StateChangeEvent, update)
// Source: core/src/mindustry/editor/MapEditorDialog.java (shown, hidden)
mod discord;

use crate::Application;
use discord::DiscordRpc;
use mindustry::{
    arc::{
        events::EventListener,
        util::{Interval, Time, strings::capitalize},
    },
    core::simulation_events::SimulationEvents,
    game::{State, StateChangeEvent},
};
use std::io;

pub(crate) struct PlatformPresence {
    discord: Option<DiscordRpc>,
    timer: Interval,
}

impl PlatformPresence {
    pub(crate) fn new(use_discord: bool) -> Self {
        Self {
            discord: use_discord.then(DiscordRpc::connect),
            timer: Interval::default(),
        }
    }
}

impl Application {
    pub(crate) fn initialize_platform_presence(&mut self) {
        self.update_platform_presence();
        let update = self.native_app_tasks.repeating(Self::refresh_presence);
        let on_change = move |world: &mindustry::core::World, event: StateChangeEvent| {
            if (event.from == State::Playing && event.to == State::Menu)
                || (event.from == State::Menu && event.to != State::Menu)
            {
                Time::run_task(&world.app_tasks, 5.0, update.clone());
            }
        };
        // State.set notifies simulation listeners before assigning the new
        // state. Logic.reset replaces the GameState and emits via reset_completed.
        let reset = on_change.clone();
        self.campaign_events.state_changed.push(Box::new(move |logic, event| {
            reset(&logic.world, event);
            Ok(())
        }));
        self.simulation_events.on(&EventListener::<SimulationEvents, StateChangeEvent>::new(
            move |_, context, event| {
                on_change(context.world, *event);
                Ok(())
            },
        ));
    }

    pub(crate) fn update_presence_timer(&mut self) {
        if self.logic.state.is_game()
            && self.platform_presence.timer.get_first(60.0 * 5.0, self.logic.time.time)
        {
            self.update_platform_presence();
        }
    }

    pub(crate) fn editor_presence_shown(&self) {
        self.run_native_after(10.0, Self::refresh_presence);
    }

    pub(crate) fn hide_editor_dialog(&mut self) {
        if self.ui.editor.shown {
            self.ui.editor.hide_completed();
            self.update_platform_presence();
        }
    }

    pub(super) fn refresh_presence(&mut self) -> io::Result<()> {
        self.update_platform_presence();
        Ok(())
    }

    pub(super) fn update_platform_presence(&mut self) {
        let steam = self.ui.menu.platform.steam;
        if self.platform_presence.discord.is_none() && !steam {
            return;
        }
        let game = &self.logic.state;
        let state;
        let mut details = None;
        let mut wave = None;
        if game.is_game() {
            let mut map = capitalize(&game.map.plain_name());
            if game.rules.waves {
                let text = format!("Wave {}", game.wave);
                map.push_str(" | ");
                map.push_str(&text);
                wave = Some(text);
            }
            details = Some(map);
            let mode = if game.rules.pvp {
                "PvP"
            } else if game.rules.attack_mode {
                "Attack"
            } else if game.rules.infinite_resources {
                "Sandbox"
            } else {
                "Survival"
            };
            let players = self.logic.players.iter_group().count();
            state = if self.net.active() && players > 1 {
                format!("{mode} | {players} Players")
            } else {
                mode.to_owned()
            };
        } else {
            state = if self.ui.editor.shown {
                "In Editor"
            } else if self.ui.planet_dialog.shown {
                "In Launch Selection"
            } else {
                "In Menu"
            }
            .to_owned();
        }

        if let Some(discord) = &self.platform_presence.discord
            && !discord.set_activity(&state, details.as_deref(), wave.as_deref())
        {
            self.platform_presence.discord = None;
        }
        if steam {
            self.update_steam_presence(details.as_deref().unwrap_or(&state));
        }
    }
}
