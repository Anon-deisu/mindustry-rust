// Source: core/src/mindustry/core/Control.java
use mindustry::{
    core::{
        runtime_context::{RuntimeServices, UnitFrameContext},
        simulation_events::{
            CombatEventScope, ControlEventHandler, ControlEventScope, SimulationEventContext, TileRenderContext,
        },
    },
    entities::UnitCombatAccess,
    game::event_type::{HostEvent, Trigger},
};
use std::io;

pub(super) struct NativeControlHost<'a> {
    camera: &'a mut crate::camera::Camera,
    launch: &'a mut crate::launch_render::NativeLaunchState,
    ui_scale: f32,
    landing: &'a mindustry::core::control_landing::LandingBuildings,
    viewport: mindustry::graphics::Viewport,
}
impl ControlEventHandler for NativeControlHost<'_> {
    fn handle(&mut self, mut scope: ControlEventScope<'_>, hosting: bool) -> io::Result<()> {
        let mut services = RuntimeServices {
            script_events: scope.scripts.events.clone(),
            script_tech_tree: scope.scripts.tech_tree,
            script_mouse_world: scope.scripts.mouse_world,
            sound: scope.sound.map(|host| &mut *host as &mut (dyn mindustry::audio::playback::SoundPlayback + '_)),
            logic_text: scope.actions.logic_text,
            marker_textures: scope.actions.marker_textures,
            marker_graphics: scope.actions.marker_graphics,
            announcements: scope.actions.announcements.clone(),
            placement: scope.actions.placement.clone(),
            announcement_text: scope.actions.announcement_text,
            events: scope.events.clone(),
            net: scope.net,
            net_server: scope.actions.net_server,
            net_client: scope.actions.net_client,
            planets: scope.planets,
            presets: scope.presets,
            universe: scope.actions.universe,
            schematics: scope.actions.schematics,
            schematic_errors: scope.actions.schematic_errors,
            registry: scope.scripts.registry,
            settings: scope.settings,
            service: scope.service,
            achievement: scope.achievement,
            regions: scope.actions.regions,
            blocks: Some(scope.render.blocks),
            fog_renderer: scope.actions.fog_renderer,
            minimap: Some(scope.render.minimap),
            player_units: scope.actions.player_units,
            local_player_id: Some(scope.local_player_id),
            command_selection: scope.actions.command_selection.clone(),
            cutscene: scope.actions.cutscene.clone(),
            headless: false,
            effect_viewport: Some(self.viewport),
        };
        let mut frame = UnitFrameContext {
            event_owners: scope.event_owners.reborrow(),
            weather: scope.weather,
            detached_turrets: scope.detached_turrets.clone(),
            state: scope.state,
            paths: scope.paths,
            fog: scope.fog,
            players: scope.players,
            effects: scope.actions.effects,
            spawner: scope.spawner,
            unit_physics: scope.actions.unit_physics,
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
        frame.services.effect_viewport = Some(mindustry::graphics::Viewport {
            x: self.camera.x,
            y: self.camera.y,
            ..self.viewport
        });
        let player = frame.players.player_mut(scope.local_player_id);
        player.x = building.x;
        player.y = building.y;
        let mut core_delay = 0.0;
        if !frame.services.settings.get_bool("skipcoreanimation") && !frame.state.rules.borrow().pvp {
            let config = mindustry::graphics::launch_renderer::core_definition(
                scope.world,
                scope.units,
                &core,
            );
            core_delay = config.land_duration;
            player.death_timer =
                mindustry::entities::comp::player_comp::Player::DEATH_DELAY - core_delay;
            if frame.services.settings.get_int("musicvol") > 0 {
                if let Some(music) = config.land_music {
                    use mindustry::world::blocks::storage::core_block::LandingMusic;
                    let id = match music {
                        LandingMusic::Land => scope.world.declared_sounds.generated_music("land"),
                        LandingMusic::Bound(id) => id,
                    };
                    frame.services.play_music(
                        id,
                        frame.services.settings.get_int("musicvol") as f32 / 100.0,
                        true,
                    );
                }
            }
            drop(config);
            self.launch.show_core_landing(
                scope.world,
                scope.units,
                &mut frame,
                &core,
                self.camera,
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
impl crate::Application {
    pub(super) fn fire_native_control(&mut self, hosting: bool) -> io::Result<()> {
        let script_mouse_world = self.script_mouse_world();
        let script_tech_tree = std::cell::RefCell::new(&mut self.tech_tree);
        let size = self.native.as_ref().unwrap().surface.inner_size();
        let viewport = self.camera.view(size.width, size.height);
        self.native.as_mut().unwrap().renderer.with_marker_resources(|resources| {
        let declared_sounds = self.logic.declared_sounds.clone();
        let mut sound = crate::native_audio_host::NativeSoundHost::new(
            &mut self.audio, &mut self.sound, &declared_sounds, &self.disabled_music,
        );
        let mut control = NativeControlHost {
            camera: &mut self.camera,
            launch: &mut self.native_launch,
            ui_scale: self.ui_scale,
            landing: &self.landing_buildings,
            viewport,
        };
        let events = self.simulation_events.clone();
        let mut context = SimulationEventContext {
            game_over_save: None,
            detached_bullets: Vec::new(),
            actions: mindustry::core::simulation_events::ScriptEventActions {
                effects: &mut self.logic.effects,
                unit_physics: &mut self.logic.physics,
                net_server: &mut self.net_server,
                net_client: Some(&mut self.net_client),
                universe: &mut self.universe,
                schematics: Some(&mut self.schematics),
                schematic_errors: Some(&mut self.ui.error_message),
                logic_text: mindustry::logic::message_runtime::LogicText {
                    bundle: &self.ui.bundle, icons: resources.icons,
                    system_language: self.ui.system_locale.split('_').next().unwrap(),
                    mobile: self.ui.menu.platform.mobile,
                },
                marker_textures: resources.marker_textures,
                marker_graphics: Some(resources.marker_graphics),
                announcements: Some(self.ui.announcements.clone()),
                placement: Some(self.ui.placement.categories_handle()),
                announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                    bundle: &self.ui.bundle, layout: resources.layout, icons: resources.icons,
                }),
                fog_renderer: Some(&mut self.fog_renderer),
                player_units: &mut self.player_units,
                command_selection: Some(self.input_controller.handler().command_units.clone()),
                cutscene: Some(self.input_controller.handler().cutscene.clone()),
                regions: Some(resources.regions),
                effect_viewport: Some(viewport),
            },
            weather: &mut self.logic.weather,
            scripts: mindustry::modding::console_event_host::ScriptEventScope {
                registry: &self.content,
                tech_tree: &script_tech_tree,
                bundle: &self.ui.bundle,
                mouse_world: script_mouse_world,
                headless: false,
                events: self.script_events.clone(),
            },
            detached_turrets: Vec::new(),
            universe_draw: None,
            render: Some(TileRenderContext {
                blocks: &mut self.blocks, minimap: resources.minimap, regions: resources.regions, viewport,
            }),
            sound: Some(&mut sound),
            control: Some(&mut control),
            capture: None,
            world: &mut self.logic.world,
            units: UnitCombatAccess::new(&mut self.logic.units),
            combat: Some(CombatEventScope {
                combat: &mut self.logic.combat,
                detached_bullet: None,
            }),
            state: &mut self.logic.state,
            paths: &mut self.logic.pathfinder,
            spawner: &mut self.logic.spawner,
            fog: &mut self.logic.fog,
            players: &mut self.logic.players,
            local_player_id: Some(self.local_player_id),
            planets: &mut self.planets.all,
            presets: &self.sector_presets.all,
            net: &mut self.net,
            settings: &mut self.ui.settings.settings,
            service: self.service.as_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: self.ui.console.shown(),
                username: &self.os_username,
            },
            detached_units: Vec::new(),
            detached_buildings: Vec::new(),
        };
        if hosting {
            events.fire(&mut context, &mut HostEvent::new())
        } else {
            events.fire_trigger(&mut context, Trigger::NewGame)
        }
        })
    }
}
