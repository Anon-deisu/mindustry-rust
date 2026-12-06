// Source: core/src/mindustry/core/Logic.java (SectorCaptureEvent listener)
// Source: core/src/mindustry/type/Planet.java (reloadMeshAsync)
//! The Logic capture listener runs between Universe and Control listeners.
use std::io;

use crate::{
    core::{Logic, World, runtime_context::{RuntimeServices, UnitFrameContext},
        simulation_events::{ActiveGameService, CombatEventScope, SimulationEventBus,
            SimulationEventContext, SimulationEvents}},
    ctype::{ContentRef, ContentType},
    entities::{CombatWorld, UnitCombatAccess},
    game::{event_type::SectorCaptureEvent, team_cleanup},
    maps::generators::PlanetGeneratorRuntime,
};

/// The original desktop Control owns these services together. Headless Logic
/// does not create Control and therefore never calls its UI/save operations.
pub trait CampaignControlHost {
    fn save(&mut self, logic: &mut Logic, services: &mut RuntimeServices<'_>) -> io::Result<()>;
    fn reload_mesh(
        &mut self,
        planet: &crate::type_::Planet,
        state: &crate::game::GameState,
        presets: &[crate::type_::SectorPreset],
        world: &World,
    ) -> io::Result<()>;
    fn show_complete(
        &mut self, planet: crate::ContentId, logic: &mut Logic, services: &mut RuntimeServices<'_>,
    ) -> io::Result<()>;
    fn check_auto_unlocks(
        &mut self, logic: &mut Logic, services: &mut RuntimeServices<'_>,
    ) -> io::Result<()>;
}

pub trait CaptureEventHandler {
    fn handle(&mut self, scope: CaptureEventScope<'_>, event: &SectorCaptureEvent) -> io::Result<()>;
}
impl<F> CaptureEventHandler for F
where
    F: for<'a> FnMut(CaptureEventScope<'a>, &SectorCaptureEvent) -> io::Result<()>,
{
    fn handle(&mut self, scope: CaptureEventScope<'_>, event: &SectorCaptureEvent) -> io::Result<()> {
        self(scope, event)
    }
}

pub struct CaptureEventScope<'a> {
    pub render: Option<crate::core::simulation_events::TileRenderContext<'a>>,
    pub sound: Option<&'a mut dyn crate::audio::playback::SoundPlayback>,
    pub events: &'a SimulationEventBus,
    pub world: &'a mut World,
    pub units: &'a mut crate::entities::UnitWorld,
    pub combat: &'a mut CombatWorld,
    pub state: &'a mut crate::game::GameState,
    pub paths: &'a mut crate::ai::WorldPathfinder,
    pub spawner: &'a mut crate::ai::WaveSpawner,
    pub fog: &'a mut crate::game::FogControl,
    pub players: &'a mut crate::entities::PlayerWorld,
    pub planets: &'a mut [crate::type_::Planet],
    pub presets: &'a [crate::type_::SectorPreset],
    pub net: &'a mut crate::net::Net,
    pub settings: &'a mut crate::arc::settings::Settings,
    pub service: Option<&'a mut ActiveGameService>,
    pub achievement: crate::service::AchievementContext<'a>,
    pub local_player_id: Option<crate::EntityId>,
    pub detached_turrets: Vec<super::runtime_context::BorrowedTurretState<'a>>,
}

pub fn register(events: &SimulationEventBus) {
    events.on(&crate::arc::events::EventListener::<SimulationEvents, SectorCaptureEvent>::new(
        |events, context, event| {
            context.capture.as_deref_mut().unwrap().handle(CaptureEventScope {
                render: context.render.as_mut().map(crate::core::simulation_events::TileRenderContext::reborrow),
                sound: context.sound.as_mut().map(|host| &mut **host as &mut dyn crate::audio::playback::SoundPlayback),
                events,
                world: context.world,
                units: context.units.world,
                combat: context.combat.as_mut().unwrap().combat,
                state: context.state,
                paths: context.paths,
                spawner: context.spawner,
                fog: context.fog,
                players: context.players,
                planets: context.planets,
                presets: context.presets,
                net: context.net,
                settings: context.settings,
                service: context.service.as_deref_mut(),
                achievement: crate::service::AchievementContext {
                    console_shown: context.achievement.console_shown,
                    username: context.achievement.username,
                },
                local_player_id: context.local_player_id,
                detached_turrets: context.detached_turrets.clone(),
            }, event)
        },
    ));
}

/// Fire once through the ordinary event bus. The registered Logic listener
/// receives the remaining original frame borrows only for its own callback.
pub fn fire(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    event: &mut SectorCaptureEvent,
    mut control: Option<&mut dyn CampaignControlHost>,
) -> io::Result<()> {
    let Logic {
        world, units, combat, state, pathfinder, fog, players,
        effects, spawner, physics, ..
    } = logic;
    let RuntimeServices {
        logic_text, marker_textures, marker_graphics,
        announcements, placement, announcement_text, events, net, net_server, net_client,
        planets, presets, universe, registry, settings, service, achievement,
        regions, blocks, fog_renderer, minimap, player_units, local_player_id,
        command_selection, cutscene, headless, effect_viewport, sound,
    } = services;
    let mut listener = |mut scope: CaptureEventScope<'_>, event: &SectorCaptureEvent| {
        // Reborrow for this invocation before combining with captured services.
        let render = scope.render.as_mut()
            .map(crate::core::simulation_events::TileRenderContext::reborrow);
        let (render_blocks, render_minimap, render_regions, render_viewport) = match render {
            Some(render) => (Some(render.blocks), Some(render.minimap), Some(render.regions), Some(render.viewport)),
            None => (None, None, None, None),
        };
        let mut services = RuntimeServices {
            logic_text: *logic_text,
            marker_textures: *marker_textures,
            marker_graphics: match &mut *marker_graphics { Some(graphics) => Some(&mut **graphics), None => None },
            announcements: announcements.clone(),
            placement: placement.clone(),
            announcement_text: *announcement_text,
            events: scope.events.clone(),
            net: scope.net,
            net_server,
            net_client: net_client.as_deref_mut(),
            planets: scope.planets,
            presets: scope.presets,
            universe,
            registry,
            settings: scope.settings,
            service: scope.service,
            achievement: scope.achievement,
            regions: render_regions,
            blocks: render_blocks,
            fog_renderer: fog_renderer.as_deref_mut(),
            minimap: render_minimap,
            player_units: &mut **player_units,
            local_player_id: scope.local_player_id,
            command_selection: command_selection.clone(),
            cutscene: cutscene.clone(),
            headless: *headless,
            effect_viewport: render_viewport,
            sound: scope.sound.as_mut().map(|host| &mut **host as &mut (dyn crate::audio::playback::SoundPlayback + '_)),
        };
        let mut frame = UnitFrameContext {
            detached_turrets: scope.detached_turrets.clone(),
            state: scope.state,
            paths: scope.paths,
            fog: scope.fog,
            players: scope.players,
            effects,
            spawner: scope.spawner,
            unit_physics: physics,
            services: &mut services,
        };
        let mut units = UnitCombatAccess::new(scope.units);
        match &mut control {
            Some(control) => captured(scope.world, scope.combat, &mut units, &mut frame, event, Some(&mut **control)),
            None => captured(scope.world, scope.combat, &mut units, &mut frame, event, None),
        }
    };
    let mut context = SimulationEventContext {
        detached_turrets: Vec::new(),
        universe_draw: None,
        render: if *headless { None } else {
            Some(crate::core::simulation_events::TileRenderContext {
                blocks: blocks.as_deref_mut().unwrap(),
                minimap: minimap.as_deref_mut().unwrap(),
                regions: regions.unwrap(),
                viewport: effect_viewport.unwrap(),
            })
        },
        sound: sound.as_mut().map(|host| &mut **host as &mut dyn crate::audio::playback::SoundPlayback),
        control: None,
        capture: Some(&mut listener),
        world,
        units: UnitCombatAccess::new(units),
        combat: Some(CombatEventScope { combat, detached_bullet: None }),
        state,
        paths: pathfinder,
        spawner,
        fog,
        players,
        local_player_id: *local_player_id,
        planets,
        presets,
        net,
        settings,
        service: service.as_deref_mut(),
        achievement: crate::service::AchievementContext {
            console_shown: achievement.console_shown,
            username: achievement.username,
        },
        detached_units: Vec::new(),
        detached_buildings: Vec::new(),
    };
    events.fire(&mut context, event)
}

pub fn captured(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    event: &SectorCaptureEvent,
    mut control: Option<&mut dyn CampaignControlHost>,
) -> io::Result<()> {
    if !frame.services.net.client()
        && frame.state.get_sector() == Some(event.sector)
        && frame.services.planets[event.sector.planet as usize].sectors[event.sector.id as usize]
            .is_being_played(frame.state, frame.services.net.client())
    {
        let team = frame.state.rules.wave_team;
        team_cleanup::destroy_to_derelict(world, combat, units, frame, team)?;
    }

    let planet = &frame.services.planets[event.sector.planet as usize];
    if !planet.sector_capture_replacements.is_empty() {
        let mut replacements: Vec<Option<ContentRef>> =
            vec![None; frame.services.registry.count(ContentType::Block)];
        let mut any = false;
        for (from, to) in &planet.sector_capture_replacements {
            let id = world.resolve_block(from).id;
            if world.block_indexer.is_block_present(id) {
                replacements[id as usize] = Some(world.floor(to).map(|_| to.clone()).unwrap());
                any = true;
            }
        }
        if any {
            for index in 0..world.tiles.array.len() {
                let tile = world.tiles.geti(index);
                let floor_id = world.resolve_block(&tile.floor).id;
                if let Some(floor) = &replacements[floor_id as usize] {
                    let reference = tile.object_ref();
                    world.set_floor_on_tile(&reference, floor.clone(), units, frame, None)?;
                }
            }
        }
    }

    if !frame.services.net.client() {
        let planet = &frame.services.planets[event.sector.planet as usize];
        if let Some(kind) = &planet.generator {
            let sector = &planet.sectors[event.sector.id as usize];
            let mut result = Ok(());
            PlanetGeneratorRuntime::on_sector_captured_kind(kind, sector, |_| {
                // Planet.reloadMeshAsync's original headless branch.
                if !frame.services.headless {
                    result = control.as_deref_mut().unwrap().reload_mesh(
                        planet,
                        frame.state,
                        frame.services.presets,
                        world,
                    );
                }
            });
            result?;
        }
    }

    if frame.state.is_campaign() && !frame.services.net.client() {
        let planet = frame.state.get_planet() as usize;
        let stats = frame.services.planets[planet]
            .stat_parent.map_or(planet, |id| id as usize);
        let stats = &mut frame.services.planets[stats].campaign_stats;
        stats.sectors_captured = stats.sectors_captured.wrapping_add(1);
    }
    Ok(())
}
