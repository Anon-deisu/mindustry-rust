// Source: core/src/mindustry/core/Control.java
use mindustry::{
    core::{
        State,
        runtime_context::{RuntimeServices, UnitFrameContext},
        simulation_events::{
            CombatEventScope, ControlEventHandler, ControlEventScope, SimulationEventContext,
        },
    },
    entities::UnitCombatAccess,
    game::event_type::{HostEvent, Trigger},
    input::{Binding, BindingValue},
};
use std::io;

pub(super) struct NativeControlHost<'a> {
    camera: &'a mut crate::camera::Camera,
    audio: &'a mut Option<crate::audio_backend::NativeAudio>,
    launch: &'a mut crate::launch_render::NativeLaunchState,
    ui_scale: f32,
    landing: &'a mindustry::core::control_landing::LandingBuildings,
    effects: &'a mut mindustry::entities::effect::EffectSystem,
    spawner: &'a mut mindustry::ai::WaveSpawner,
    physics: &'a mut mindustry::asyncs::PhysicsProcess,
    net_server: &'a mut mindustry::core::net_server::NetServer,
    net_client: &'a mut mindustry::core::net_client::NetClient,
    presets: &'a [mindustry::type_::SectorPreset],
    universe: &'a mut mindustry::game::Universe,
    registry: &'a mindustry::content::ContentRegistry,
    regions: &'a dyn mindustry::graphics::draw::RegionSource,
    blocks: &'a mut mindustry::graphics::BlockRenderer,
    fog_renderer: &'a mut mindustry::graphics::fog_renderer::FogRenderer,
    minimap: &'a mut mindustry::graphics::minimap_renderer::MinimapRenderer,
    player_units: &'a mut dyn mindustry::io::player_serialization::PlayerUnitResolver,
    command_selection: mindustry::input::CommandSelection,
    announcements: mindustry::ui::announcements::Announcements,
    announcement_text: mindustry::ui::announcements::AnnouncementText<'a>,
    viewport: mindustry::graphics::Viewport,
}
impl ControlEventHandler for NativeControlHost<'_> {
    fn handle(&mut self, scope: ControlEventScope<'_>, hosting: bool) -> io::Result<()> {
        let mut services = RuntimeServices {
            announcements: Some(self.announcements.clone()),
            announcement_text: Some(self.announcement_text),
            events: scope.events.clone(),
            script_runtime: None,
            script_bundle: None,
            net: scope.net,
            net_server: self.net_server,
            net_client: Some(self.net_client),
            planets: scope.planets,
            presets: self.presets,
            universe: self.universe,
            registry: self.registry,
            settings: scope.settings,
            service: scope.service,
            achievement: scope.achievement,
            regions: Some(self.regions),
            blocks: Some(self.blocks),
            fog_renderer: Some(self.fog_renderer),
            minimap: Some(self.minimap),
            player_units: self.player_units,
            local_player_id: Some(scope.local_player_id),
            command_selection: Some(self.command_selection.clone()),
            headless: false,
            effect_viewport: Some(self.viewport),
        };
        let mut frame = UnitFrameContext {
            state: scope.state,
            paths: scope.paths,
            fog: scope.fog,
            players: scope.players,
            effects: self.effects,
            spawner: self.spawner,
            unit_physics: self.physics,
            services: &mut services,
        };
        if hosting {
            return self.landing.force_place_all_parts(
                scope.world,
                scope.units,
                scope.combat,
                &mut frame,
            );
        }
        let Some(core) = frame.players.player(scope.local_player_id).best_core(
            frame.state,
            scope.world,
            scope.units,
        ) else {
            return Ok(());
        };
        let building = scope.world.resolve_building_ref(scope.units, &core, None);
        self.camera.x = building.x;
        self.camera.y = building.y;
        let player = frame.players.player_mut(scope.local_player_id);
        player.x = building.x;
        player.y = building.y;
        let mut core_delay = 0.0;
        if !frame.services.settings.get_bool("skipcoreanimation") && !frame.state.rules.pvp {
            let config = mindustry::graphics::launch_renderer::core_definition(
                scope.world,
                scope.units,
                &core,
            );
            core_delay = config.land_duration;
            player.death_timer =
                mindustry::entities::comp::player_comp::Player::DEATH_DELAY - core_delay;
            let volume = frame.services.settings.get_int("musicvol");
            if volume > 0
                && let Some(name) = &config.land_music
                && let Some(audio) = self.audio.as_mut()
            {
                use mindustry::audio::{MusicBackend, SoundControl};
                let mut audio = audio.borrow_mut();
                if let Some(music) = SoundControl::find_music(Some(name), &mut *audio) {
                    audio.music_stop(music);
                    audio.music_play(music);
                    audio.music_set_volume(music, volume as f32 / 100.0);
                }
            }
            drop(config);
            self.launch.show_core_landing(
                scope.world,
                scope.units,
                &mut frame,
                &core,
                self.camera,
                self.audio,
                self.ui_scale,
            );
        }
        frame.services.effect_viewport = Some(mindustry::graphics::Viewport {
            x: self.camera.x,
            y: self.camera.y,
            ..self.viewport
        });
        self.landing.stage_parts(
            scope.world,
            scope.units,
            scope.combat,
            &mut frame,
            core_delay,
        )
    }
}
// Source: Arc/backends/backend-sdl/src/arc/backend/sdl/SdlApplication.java
// Window focus events invoke Control.pause/resume independently of dialogs.
#[derive(Default)]
pub(super) struct BackgroundPause {
    active: bool,
    was_paused: bool,
}

impl BackgroundPause {
    fn focus(&mut self, focused: bool, allowed: bool, state: State) -> Option<State> {
        if focused {
            self.active = false;
            (state == State::Paused && !self.was_paused && allowed).then_some(State::Playing)
        } else if allowed {
            self.active = true;
            self.was_paused = state == State::Paused;
            (state == State::Playing).then_some(State::Paused)
        } else {
            None
        }
    }

    fn during_game(&self, state: State, allowed: bool) -> bool {
        self.active && allowed && state == State::Playing
    }
}

impl crate::Application {
    fn background_pause_allowed(&self) -> bool {
        self.ui
            .settings
            .settings
            .get_bool_or("backgroundpause", true)
            && !self.net.active()
            && !self.logic.state.rules.pause_disabled
    }

    pub(super) fn change_window_focus(&mut self, focused: bool) -> io::Result<()> {
        let allowed = self.background_pause_allowed();
        if let Some(state) =
            self.background_pause
                .focus(focused, allowed, self.logic.state.get_state())
        {
            self.with_simulation(|logic, services| logic.set_state(state, services))?;
        }
        Ok(())
    }

    pub(super) fn update_background_pause(&mut self) -> io::Result<()> {
        // A map can finish loading in the background. Control.update keeps it
        // paused, then lets the launch/landing cutscene advance as in Java.
        if self.background_pause.during_game(
            self.logic.state.get_state(),
            self.background_pause_allowed(),
        ) {
            self.with_simulation(|logic, services| logic.set_state(State::Paused, services))?;
        }
        let cutscene = self.native_launch.renderer.is_cutscene();
        if self.logic.state.is_paused() && cutscene {
            self.with_simulation(|logic, services| logic.set_state(State::Playing, services))?;
        }
        let campaign_over = self.logic.state.is_campaign() && self.logic.state.after_game_over;
        if self.logic.state.is_game()
            && !self.net.client()
            && self.input.tap(&self.bindings, Binding::Pause)
            && !campaign_over
            && !cutscene
            && !self.ui.has_dialog()
            && !self.native_text_focus()
            && !self.ui.config.has_keyboard_focus()
            && !self.ui.chat.shown
            && !self.ui.menu.console_shown()
            && !self.ui.restart.shown
        {
            if self.logic.state.rules.pause_disabled {
                self.ui.hud.show_pause_disabled();
            } else {
                let state = if self.logic.state.is_paused() {
                    State::Playing
                } else {
                    State::Paused
                };
                self.with_simulation(|logic, services| logic.set_state(state, services))?;
            }
        }
        if self.logic.state.is_game() && campaign_over {
            self.with_simulation(|logic, services| logic.set_state(State::Paused, services))?;
        }
        Ok(())
    }

    // Source: core/src/mindustry/ui/fragments/HudFragment.java
    pub(super) fn update_hud_bindings(&mut self) -> io::Result<()> {
        if self.logic.state.is_menu()
            || self.ui.has_dialog()
            || self.native_text_focus()
            || self.ui.config.has_keyboard_focus()
            || self.ui.chat.shown
            || self.ui.menu.console_shown()
        {
            return Ok(());
        }
        if let BindingValue::Key(key) = self.bindings.get(Binding::ToggleMenus) {
            if self.input.tapped(key) {
                if self.ui.settings.settings.get_bool_once("ui-hidden") {
                    let text = self.ui.bundle.format("showui", &[key.display_name(), "11"]);
                    self.ui.announcements.announce(text, 3.0);
                }
                self.ui.hud.toggle_menus();
            }
        }
        if self.input.tap(&self.bindings, Binding::SkipWave)
            && self.ui.hud.can_skip_wave(&self.logic)
        {
            if self.net.client() && self.ui.hud.player_admin {
                self.submit_admin_request(
                    self.local_player_id,
                    mindustry::net::packets::AdminAction::Wave,
                    None,
                )?;
            } else {
                self.with_simulation(|logic, services| logic.skip_wave(services))?;
            }
        }
        Ok(())
    }

    pub(super) fn fire_native_control(&mut self, hosting: bool) -> io::Result<()> {
        // Control uses its own event context instead of UnitFrameContext.
        if !hosting {
            self.net_server.fire_java_trigger(&mut self.net, &self.logic.players, Trigger::NewGame)?;
        }
        let size = self.native.as_ref().unwrap().window.inner_size();
        let viewport = self.camera.view(size.width, size.height);
        let (regions, minimap) = self
            .native
            .as_mut()
            .unwrap()
            .renderer
            .runtime_region_parts();
        let mut control = NativeControlHost {
            camera: &mut self.camera,
            audio: &mut self.audio,
            launch: &mut self.native_launch,
            ui_scale: self.ui_scale,
            landing: &self.landing_buildings,
            effects: &mut self.logic.effects,
            spawner: &mut self.logic.spawner,
            physics: &mut self.logic.physics,
            net_server: &mut self.net_server,
            net_client: &mut self.net_client,
            presets: &self.sector_presets.all,
            universe: &mut self.universe,
            registry: &self.content,
            regions: &regions,
            blocks: &mut self.blocks,
            fog_renderer: &mut self.fog_renderer,
            minimap,
            player_units: &mut self.player_units,
            command_selection: self.desktop_input.handler.command_units.clone(),
            announcements: self.ui.announcements.clone(),
            announcement_text: mindustry::ui::announcements::AnnouncementText {
                bundle: &self.ui.bundle,
                icons: regions.content_icons,
            },
            viewport,
        };
        let events = self.simulation_events.clone();
        let mut context = SimulationEventContext {
            control: Some(&mut control),
            world: &mut self.logic.world,
            units: UnitCombatAccess::new(&mut self.logic.units),
            combat: Some(CombatEventScope {
                combat: &mut self.logic.combat,
                detached_bullet: None,
            }),
            state: &mut self.logic.state,
            paths: &mut self.logic.pathfinder,
            fog: &mut self.logic.fog,
            fog_renderer: None, // NativeControlHost lends it to the frame inside handle().
            players: &mut self.logic.players,
            local_player_id: Some(self.local_player_id),
            planets: &mut self.planets.all,
            presets: &self.sector_presets.all,
            net: &mut self.net,
            settings: &mut self.ui.settings.settings,
            service: self.service.as_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: self.ui.menu.console_shown(),
                username: &self.os_username,
            },
            detached_units: Vec::new(),
            detached_buildings: Vec::new(),
        };
        if hosting {
            events.fire(&mut context, &mut HostEvent)
        } else {
            events.fire_trigger(&mut context, Trigger::NewGame)
        }
    }
}

#[cfg(test)]
mod focus_tests {
    use super::*;

    #[test]
    fn window_focus_resumes_a_running_game_but_preserves_a_manual_pause() {
        let mut pause = BackgroundPause::default();
        assert_eq!(
            pause.focus(false, true, State::Playing),
            Some(State::Paused)
        );
        assert_eq!(pause.focus(true, true, State::Paused), Some(State::Playing));
        assert!(!pause.during_game(State::Playing, true));
        assert_eq!(pause.focus(false, true, State::Paused), None);
        assert_eq!(pause.focus(true, true, State::Paused), None);
    }

    #[test]
    fn window_focus_tracks_background_loads_and_rechecks_pause_permission() {
        let mut pause = BackgroundPause::default();
        assert_eq!(pause.focus(false, false, State::Playing), None);
        assert!(!pause.during_game(State::Playing, true));
        assert_eq!(pause.focus(false, true, State::Menu), None);
        assert!(!pause.during_game(State::Menu, true));
        assert!(pause.during_game(State::Playing, true));
        assert!(!pause.during_game(State::Playing, false));
        assert_eq!(pause.focus(true, false, State::Paused), None);
        assert!(!pause.during_game(State::Playing, true));
    }
}
