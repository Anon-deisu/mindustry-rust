// Source: core/src/mindustry/core/Logic.java (campaign update order)
// Source: core/src/mindustry/game/Universe.java
// Source: core/src/mindustry/game/CampaignRules.java
//! Campaign callbacks borrow the same simulation at each original call site.
use std::io;

use crate::{
    TeamId,
    core::{Logic, World, runtime_context::RuntimeServices,
        simulation_events::{CombatEventScope, ScriptEventActions, SimulationEventContext}},
    entities::{UnitCombatAccess, UnitWorld},
    game::{GameState, event_type::{SectorInvasionEvent, TurnEvent},
        universe::{UniverseEvent, UniverseEventScope}},
    service::AchievementContext,
    type_::Planet,
};

pub fn reset_team_controllers(
    world: &mut World,
    units: &mut UnitWorld,
    state: &GameState,
    team: TeamId,
) -> io::Result<()> {
    let group = units.unit_group.clone();
    group.begin_update();
    while let Some(reference) = group.next_update() {
        let unit = units.resolve_ref(world, &reference, None);
        if unit.team == team && !unit.is_player() {
            units.reset_controller_ref(world, &reference, &state.rules.borrow())
                .map_err(io::Error::other)?;
        }
    }
    Ok(())
}

pub fn apply_campaign_rules(
    world: &mut World,
    units: &mut UnitWorld,
    state: &mut GameState,
    planet: &Planet,
) -> io::Result<()> {
    let is_game = state.is_game();
    // resetController reads the updated team rules from this same RulesRef.
    let reset_team = planet.campaign_rules.apply_before_controller_reset(
        planet.show_rts_ai_rule, &mut state.rules.borrow_mut(), is_game,
    );
    if let Some(team) = reset_team {
        reset_team_controllers(world, units, state, team)?;
    }
    planet.campaign_rules.apply_after_controller_reset(&mut state.rules.borrow_mut());
    Ok(())
}

pub fn update(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    delta: f32,
) -> io::Result<()> {
    let Logic { state, world, units, combat, pathfinder, fog, players, spawner, weather,
        effects, physics, .. } = logic;
    let RuntimeServices {
        universe, schematics, schematic_errors, planets, presets, settings, registry, net, events,
        script_events, script_tech_tree, script_mouse_world, logic_text,
        local_player_id, service, achievement, headless, blocks, minimap, regions, effect_viewport, sound,
        net_server, net_client, marker_textures, marker_graphics, announcements, placement,
        announcement_text, fog_renderer, player_units, command_selection, cutscene,
    } = services;
    let network_client = net.client();
    let network_server = net.server();
    universe.update(
        delta, planets, presets, state, world, units, settings, registry,
        network_client, network_server,
        |event, scope| {
            let UniverseEventScope { universe, state, world, units, planets, settings } = scope;
            let mut context = SimulationEventContext {
            game_over_save: None,
                detached_bullets: Vec::new(),
                actions: ScriptEventActions {
                    effects,
                    unit_physics: physics,
                    net_server,
                    net_client: net_client.as_deref_mut(),
                    universe,
                    schematics: schematics.as_deref_mut(),
                    schematic_errors: schematic_errors.as_deref_mut(),
                    logic_text: *logic_text,
                    marker_textures: *marker_textures,
                    marker_graphics: marker_graphics.as_mut().map(|graphics| &mut **graphics as &mut dyn crate::graphics::objective_marker_renderer::MarkerGraphics),
                    announcements: announcements.clone(),
                    placement: placement.clone(),
                    announcement_text: *announcement_text,
                    fog_renderer: fog_renderer.as_deref_mut(),
                    player_units: &mut **player_units,
                    command_selection: command_selection.clone(),
                    cutscene: cutscene.clone(),
                    regions: *regions,
                    effect_viewport: *effect_viewport,
                },
                weather,
                scripts: crate::modding::console_event_host::ScriptEventScope {
                    registry,
                    tech_tree: *script_tech_tree,
                    bundle: logic_text.bundle,
                    mouse_world: *script_mouse_world,
                    headless: *headless,
                    events: script_events.clone(),
                },
                detached_turrets: Vec::new(),
                sound: sound.as_mut().map(|host| &mut **host as &mut dyn crate::audio::playback::SoundPlayback),
                universe_draw: None,
                render: if *headless {
                    None
                } else {
                    Some(crate::core::simulation_events::TileRenderContext {
                        blocks: blocks.as_deref_mut().unwrap(),
                        minimap: minimap.as_deref_mut().unwrap(),
                        regions: regions.unwrap(),
                        viewport: effect_viewport.unwrap(),
                    })
                },
                control: None,
            capture: None,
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
                achievement: AchievementContext {
                    console_shown: achievement.console_shown,
                    username: achievement.username,
                },
                detached_units: Vec::new(),
                detached_buildings: Vec::new(),
            };
            match event {
                UniverseEvent::ResetTeamControllers(team) => {
                    reset_team_controllers(context.world, context.units.world, context.state, team)
                }
                UniverseEvent::RulesChanged => {
                    let detached_buildings: Vec<&crate::world::Building> = context.detached_buildings
                        .iter().map(|building| &**building).collect();
                    let detached_units: Vec<&crate::entities::Unit> = context.detached_units
                        .iter().map(|unit| &**unit).collect();
                    let parts = context.world.building_ref_parts(context.units.world);
                    crate::net::call::set_rules(
                        context.net, &context.state.rules.borrow(), registry, &context.world.blocks,
                        &|reference| parts.resolve(reference, &detached_buildings, &detached_units, &[]).tile,
                    )
                }
                UniverseEvent::SectorInvasion(sector) => {
                    events.fire(&mut context, &mut SectorInvasionEvent::new(sector))
                }
                UniverseEvent::Turn => events.fire(&mut context, &mut TurnEvent::new()),
            }
        },
    )
}
