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
    logic_text: mindustry::logic::message_runtime::LogicText<'a>,
    marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures<'a>,
    marker_graphics: &'a mut dyn mindustry::graphics::objective_marker_renderer::MarkerGraphics,
    camera: &'a mut crate::camera::Camera,
    launch: &'a mut crate::launch_render::NativeLaunchState,
    ui_scale: f32,
    landing: &'a mindustry::core::control_landing::LandingBuildings,
    effects: &'a mut mindustry::entities::effect::EffectSystem,
    physics: &'a mut mindustry::asyncs::PhysicsProcess,
    net_server: &'a mut mindustry::core::net_server::NetServer,
    net_client: &'a mut mindustry::core::net_client::NetClient,
    presets: &'a [mindustry::type_::SectorPreset],
    universe: &'a mut mindustry::game::Universe,
    registry: &'a mindustry::content::ContentRegistry,
    regions: &'a dyn mindustry::graphics::draw::RegionSource,
    fog_renderer: &'a mut mindustry::graphics::fog_renderer::FogRenderer,
    player_units: &'a mut dyn mindustry::io::player_serialization::PlayerUnitResolver,
    command_selection: mindustry::input::CommandSelection,
    cutscene: mindustry::input::LogicCutscene,
    announcements: mindustry::ui::announcements::Announcements,
    placement: mindustry::ui::fragments::placement_fragment::PlacementCategories,
    announcement_text: mindustry::ui::announcements::AnnouncementText<'a>,
    viewport: mindustry::graphics::Viewport,
}
impl ControlEventHandler for NativeControlHost<'_> {
    fn handle(&mut self, scope: ControlEventScope<'_>, hosting: bool) -> io::Result<()> {
        let mut services = RuntimeServices {
            sound: scope.sound.map(|host| &mut *host as &mut (dyn mindustry::audio::playback::SoundPlayback + '_)),
            logic_text: self.logic_text,
            marker_textures: self.marker_textures,
            marker_graphics: Some(&mut *self.marker_graphics),
            announcements: Some(self.announcements.clone()),
            placement: Some(self.placement.clone()),
            announcement_text: Some(self.announcement_text),
            events: scope.events.clone(),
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
            blocks: Some(scope.render.blocks),
            fog_renderer: Some(self.fog_renderer),
            minimap: Some(scope.render.minimap),
            player_units: self.player_units,
            local_player_id: Some(scope.local_player_id),
            command_selection: Some(self.command_selection.clone()),
            cutscene: Some(self.cutscene.clone()),
            headless: false,
            effect_viewport: Some(self.viewport),
        };
        let mut frame = UnitFrameContext {
            detached_turrets: scope.detached_turrets.clone(),
            state: scope.state,
            paths: scope.paths,
            fog: scope.fog,
            players: scope.players,
            effects: self.effects,
            spawner: scope.spawner,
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
        frame.services.effect_viewport = Some(mindustry::graphics::Viewport {
            x: self.camera.x,
            y: self.camera.y,
            ..self.viewport
        });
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
            if frame.services.settings.get_int("musicvol") > 0 {
                if let Some(name) = &config.land_music {
                    frame.services.play_music(
                        name,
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
        let size = self.native.as_ref().unwrap().window.inner_size();
        let viewport = self.camera.view(size.width, size.height);
        self.native.as_mut().unwrap().renderer.with_marker_resources(|resources| {
        let declared_sounds = self.logic.declared_sounds.clone();
        let mut sound = crate::native_audio_host::NativeSoundHost::new(
            &mut self.audio, &mut self.sound, &declared_sounds, &self.disabled_music,
        );
        let mut control = NativeControlHost {
            marker_textures: resources.marker_textures,
            marker_graphics: resources.marker_graphics,
            logic_text: mindustry::logic::message_runtime::LogicText {
                bundle: &self.ui.bundle, icons: resources.icons,
                system_language: self.ui.system_locale.split('_').next().unwrap(),
                mobile: self.ui.menu.platform.mobile,
            },
            camera: &mut self.camera,
            launch: &mut self.native_launch,
            ui_scale: self.ui_scale,
            landing: &self.landing_buildings,
            effects: &mut self.logic.effects,
            physics: &mut self.logic.physics,
            net_server: &mut self.net_server,
            net_client: &mut self.net_client,
            presets: &self.sector_presets.all,
            universe: &mut self.universe,
            registry: &self.content,
            regions: resources.regions,
            fog_renderer: &mut self.fog_renderer,
            player_units: &mut self.player_units,
            command_selection: self.desktop_input.handler.command_units.clone(),
            cutscene: self.desktop_input.handler.cutscene.clone(),
            announcements: self.ui.announcements.clone(),
            placement: self.ui.placement.categories_handle(),
            announcement_text: mindustry::ui::announcements::AnnouncementText {
                bundle: &self.ui.bundle,
                layout: resources.layout, icons: resources.icons,
            },
            viewport,
        };
        let events = self.simulation_events.clone();
        let mut context = SimulationEventContext {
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
                console_shown: false,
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
        })
    }
}
