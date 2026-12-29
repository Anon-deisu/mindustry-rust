// Source: core/src/mindustry/core/Renderer.java (Groups.draw.draw)
// Source: core/src/mindustry/entities/EntityGroup.java (draw)
// Source: core/src/mindustry/entities/comp/WorldLabelComp.java
use crate::renderer::Renderer;
use mindustry::{
    arc::{graphics::Color, math::geom::Rect, settings::Settings},
    core::Logic,
    entities::{
        comp::world_label_comp::{WorldLabelDrawContext, WorldLabelParent},
        draw_group::DrawEntity,
        sync_group::SyncEntity,
    },
    graphics::{
        DrawList, FontKind, Lod, UnitRenderer, Viewport,
        draw::{RegionSource, TextureBinding},
        light_renderer::{LightRenderer, Lighting},
        player_renderer::{PlayerDrawContext, PlayerRenderer},
        unit_renderer::UnitDrawContext,
    },
};

/// One source Groups.draw traversal. The shared group owns allocation handles;
/// the body stores are only used to resolve each selected original object.
pub fn draw_entities(
    logic: &mut Logic,
    visual_effects: &mut crate::effects::VisualEffects,
    renderer: &mut Renderer,
    lod: &Lod,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
    view: Viewport,
    settings: &Settings,
    ui_scale: f32,
    display_scale: f32,
    random: &mut mindustry::arc::math::Rand,
    bundle: &mindustry::ui::Bundle,
    screen_size: [u32; 2],
    weather_alpha: f32,
) -> Result<(), String> {
    let viewport = Rect::new(
        view.x - view.width / 2.0,
        view.y - view.height / 2.0,
        view.width,
        view.height,
    );
    let group = logic.world.draw_entities.clone();
    let pixelate = settings.get_bool("pixelate");
    let animate_shields = settings.get_bool("animatedwater");
    let editor = logic.state.is_editor();
    let paused = logic.state.is_paused();
    let time = logic.world.time;
    let delta = logic.time.delta;
    let effects_enabled = settings.get_bool("effects");
    let admin_icon = renderer.icon_region("adminSmall");
    let mut render_result = Ok(());

    draw.begin_part_effects(time, delta, paused);
    group.each(|entity| {
        let (x, y, clip) = entity_clip(logic, &entity, editor);
        if !viewport.overlaps_xy(x - clip / 2.0, y - clip / 2.0, clip, clip) {
            return;
        }
        match entity {
            DrawEntity::Weather(reference) => {
                mindustry::type_::weather::render::defer_weather(
                    &reference,
                    weather_alpha,
                    renderer.weather_enabled(),
                    settings.get_bool("showweather"),
                    draw,
                );
            }
            DrawEntity::Unit(reference) => {
                let definition = logic.units.unit_type_ref(
                    logic
                        .units
                        .resolve_ref(&logic.world, &reference, None)
                        .type_id,
                );
                let rules = &logic.state.rules;
                let game = &logic.state;
                let result = logic.units.with_unit_ref_mut_access(
                    &mut logic.world,
                    &reference,
                    |unit, world, units| {
                        let context = UnitDrawContext {
                            world,
                            rules,
                            fog: &logic.fog,
                            player_team: logic.player_team,
                            campaign: game.is_campaign(),
                            units,
                            lod,
                            editor,
                            time,
                            delta,
                            linear: settings.get_bool("linear"),
                            pixelate,
                            ui_scale,
                            unit_laser_opacity: settings.get_int("unitlaseropacity") as f32 / 100.0,
                            animate_shields,
                        };
                        let result = crate::native_payload_draw::draw_unit_body(
                            unit,
                            &definition,
                            context,
                            game,
                            renderer,
                            random,
                            settings,
                            bundle,
                            screen_size,
                            draw,
                        );
                        UnitRenderer::draw_components(unit, &definition, &context, draw);
                        result
                    },
                );
                let result = result.and_then(|()| {
                    renderer
                        .flush_logic_payloads(&mut logic.world, &mut logic.units, draw, screen_size)
                        .map_err(|error| error.to_string())
                });
                if render_result.is_ok() {
                    render_result = result;
                }
            }
            DrawEntity::Bullet(reference) => {
                logic
                    .combat
                    .draw_ref(&reference, draw, renderer, lod, &logic.world, &logic.units)
            }
            DrawEntity::Effect(reference) => {
                logic.effects.draw_ref(
                    &reference,
                    &logic.world,
                    &logic.units,
                    renderer,
                    draw,
                    lights,
                    lighting,
                    delta,
                    paused,
                    animate_shields,
                );
                let result = crate::native_payload_draw::draw_effect_transfers(
                    logic,
                    renderer,
                    lod,
                    random,
                    settings,
                    bundle,
                    ui_scale,
                    screen_size,
                    draw,
                );
                if render_result.is_ok() {
                    render_result = result;
                }
            }
            DrawEntity::Player(reference) => {
                let context = PlayerDrawContext {
                    world: &logic.world,
                    units: &logic.units,
                    rules: &logic.state.rules,
                    fog: &logic.fog,
                    campaign: logic.state.is_campaign(),
                    player_team: logic.player_team,
                    camera: viewport,
                    settings,
                    show_pings: settings.get_bool_or("showpings", true),
                    ui_scale,
                    display_scale,
                    time,
                    delta,
                    pixelate,
                    admin_icon: &admin_icon,
                };
                PlayerRenderer::draw(
                    logic.players.resolve_handle_mut(&reference),
                    &context,
                    draw,
                    |text, scale, width| measure_player_text(renderer, text, scale, width),
                );
            }
            DrawEntity::Fire(reference) => {
                renderer.prepare_fire_regions();
                logic
                    .world
                    .fires
                    .resolve(&reference)
                    .draw(draw, time, |name| {
                        let region = renderer.region(name);
                        [region.width, region.height]
                    });
            }
            DrawEntity::Puddle(reference) => {
                logic
                    .world
                    .puddles
                    .resolve(&reference)
                    .draw(&logic.world, draw);
            }
            DrawEntity::Decal(reference) => logic.world.decals.resolve(&reference).draw(draw),
            DrawEntity::LaunchPayload(reference) => {
                logic.world.draw_launch_payload(&reference, renderer, draw);
            }
            DrawEntity::WorldLabel(reference) => {
                let label = logic.world.world_labels.resolve(&reference);
                label.draw(
                    draw,
                    WorldLabelDrawContext {
                        ui_scale,
                        camera_scale: display_scale,
                        pixelate,
                    },
                    &mut |font, text, scale| {
                        renderer
                            .font_metrics()
                            .glyph_layout_metrics(font, text, scale)
                    },
                    &mut |parent| label_parent_position(logic, parent),
                );
            }
        }
        // EntityGroup.draw reads the live size, so an effect added by this
        // member participates in this same traversal, not the next frame.
        visual_effects.emit_parts(draw, logic, view, effects_enabled);
    });
    draw.end_part_effects();
    render_result
}

/// Submit the world channel of objective markers after entity drawing. The
/// objective membership is queried through `running()` so dependency state is
/// updated using the same source order as the HUD and minimap paths.
pub fn draw_objective_markers(
    logic: &mut Logic,
    renderer: &Renderer,
    planets: &[mindustry::type_::Planet],
    presets: &[mindustry::type_::SectorPreset],
    draw: &mut DrawList,
    camera_scale: f32,
) {
    let scale_factor = 4.0 / camera_scale;
    let global_time = logic.time.global_time;
    let running = logic.state.rules.objectives.running();
    for index in running {
        let reference = logic.state.rules.objectives.get_ref(index as i32).unwrap();
        let objective = reference.borrow();
        for marker in &objective.markers {
            if marker.common.world != -1 {
                marker.draw_world_with_resolver(
                    draw,
                    objective_marker_scale(marker.common.autoscale, scale_factor),
                    global_time,
                    &mut |texture| {
                        resolve_marker_texture(logic, renderer, planets, presets, texture)
                    },
                );
            }
        }
    }
    let marker_ids = logic.state.markers.world_markers.clone();
    for id in marker_ids {
        let marker = logic.state.markers.get(id).unwrap();
        marker.draw_world_with_resolver(
            draw,
            objective_marker_scale(marker.common.autoscale, scale_factor),
            global_time,
            &mut |texture| resolve_marker_texture(logic, renderer, planets, presets, texture),
        );
    }
    draw.reset();
}

/// Submit the light channel of objective markers. Native light requests are
/// consumed by the regular `LightRenderer` pass after this function returns.
pub fn draw_objective_lights(
    logic: &mut Logic,
    renderer: &Renderer,
    planets: &[mindustry::type_::Planet],
    presets: &[mindustry::type_::SectorPreset],
    lights: &mut LightRenderer,
    lighting: &Lighting,
    camera_scale: f32,
) {
    let scale_factor = 4.0 / camera_scale;
    let global_time = logic.time.global_time;
    // Keep these commands in world coordinates until LightRenderer.take_frame
    // applies its own quarter-resolution camera projection. The main world
    // DrawList has already been projected by the time this pass runs.
    let mut marker_draw = DrawList::new();
    let running = logic.state.rules.objectives.running();
    for index in running {
        let reference = logic.state.rules.objectives.get_ref(index as i32).unwrap();
        let objective = reference.borrow();
        for marker in &objective.markers {
            if marker.common.light != -1 {
                marker.draw_light_with_resolver(
                    &mut marker_draw,
                    objective_marker_scale(marker.common.autoscale, scale_factor),
                    global_time,
                    &mut |texture| {
                        resolve_marker_texture(logic, renderer, planets, presets, texture)
                    },
                );
            }
        }
    }
    let marker_ids = logic.state.markers.light_markers.clone();
    for id in marker_ids {
        let marker = logic.state.markers.get(id).unwrap();
        marker.draw_light_with_resolver(
            &mut marker_draw,
            objective_marker_scale(marker.common.autoscale, scale_factor),
            global_time,
            &mut |texture| resolve_marker_texture(logic, renderer, planets, presets, texture),
        );
    }
    for request in &marker_draw.lights {
        lights.enqueue(lighting, request);
    }
    lights.add_commands(lighting, marker_draw);
}

fn objective_marker_scale(autoscale: bool, scale_factor: f32) -> f32 {
    if autoscale { scale_factor } else { 1.0 }
}

pub(super) fn resolve_marker_texture(
    logic: &Logic,
    renderer: &dyn RegionSource,
    planets: &[mindustry::type_::Planet],
    presets: &[mindustry::type_::SectorPreset],
    texture: &mindustry::game::objective_markers::TextureReference,
) -> TextureBinding {
    use mindustry::game::objective_markers::TextureReference;
    match texture {
        TextureReference::String(name) => {
            if renderer.has_region(name) {
                TextureBinding::Atlas(name.clone())
            } else {
                TextureBinding::Missing(format!("atlas region {name:?} is not loaded"))
            }
        }
        TextureReference::Content(content) => {
            let icon = marker_content_icon_name(logic, planets, presets, content);
            match icon {
                Some(name) if renderer.has_region(&name) => TextureBinding::Atlas(name),
                Some(name) => {
                    TextureBinding::Missing(format!("content icon {name:?} is not loaded"))
                }
                None => {
                    TextureBinding::Missing(format!("content {:?} has no full icon", content.key()))
                }
            }
        }
        TextureReference::Building(position) => {
            let Some(building) = logic.world.build_at(*position) else {
                return TextureBinding::Missing(format!("building {position:?} is absent"));
            };
            let name = match logic.world.processors.states.get(&building.id) {
                Some(mindustry::world::blocks::logic::runtime::LogicState::Canvas(_)) => {
                    Some(format!("canvas-{}", building.id))
                }
                Some(mindustry::world::blocks::logic::runtime::LogicState::Display(state)) => {
                    marker_display_texture(logic, &state.root)
                }
                Some(mindustry::world::blocks::logic::runtime::LogicState::TileableDisplay(
                    state,
                )) => marker_display_texture(logic, &state.root),
                _ => None,
            };
            match name {
                Some(name) if renderer.has_region(&name) => TextureBinding::Atlas(name),
                Some(name) => {
                    TextureBinding::Missing(format!("dynamic texture {name:?} is not prepared"))
                }
                None => {
                    TextureBinding::Missing(format!("building {position:?} has no dynamic texture"))
                }
            }
        }
        TextureReference::None => TextureBinding::Missing("null marker texture".into()),
    }
}

fn marker_content_icon_name(
    logic: &Logic,
    planets: &[mindustry::type_::Planet],
    presets: &[mindustry::type_::SectorPreset],
    content: &mindustry::ctype::ContentValue,
) -> Option<String> {
    match content {
        mindustry::ctype::ContentValue::Block(reference) => logic
            .world
            .resolve_block(reference)
            .content
            .full_icon
            .as_ref()
            .map(|icon| icon.name.clone()),
        mindustry::ctype::ContentValue::Other(key) => match key.content_type {
            mindustry::ctype::ContentType::Item => logic.world.items[key.id as usize]
                .unlockable
                .full_icon
                .as_ref()
                .map(|icon| icon.name.clone()),
            mindustry::ctype::ContentType::Liquid => logic.world.liquids[key.id as usize]
                .unlockable
                .full_icon
                .as_ref()
                .map(|icon| icon.name.clone()),
            mindustry::ctype::ContentType::Unit => logic
                .units
                .unit_type(key.id)
                .unlockable
                .full_icon
                .as_ref()
                .map(|icon| icon.name.clone()),
            mindustry::ctype::ContentType::Status => logic.units.status_effects[key.id as usize]
                .unlockable
                .full_icon
                .as_ref()
                .map(|icon| icon.name.clone()),
            mindustry::ctype::ContentType::Weather => logic.weather.definitions[key.id as usize]
                .unlockable
                .full_icon
                .as_ref()
                .map(|icon| icon.name.clone()),
            mindustry::ctype::ContentType::Sector => presets
                .get(key.id as usize)
                .and_then(|preset| preset.unlockable.full_icon.as_ref())
                .map(|icon| icon.name.clone()),
            mindustry::ctype::ContentType::Planet => planets
                .get(key.id as usize)
                .and_then(|planet| planet.unlockable.full_icon.as_ref())
                .map(|icon| icon.name.clone()),
            mindustry::ctype::ContentType::Team => logic
                .world
                .processors
                .registry
                .team_entry(key.id)
                .and_then(|entry| entry.unlockable.full_icon.map(|icon| icon.name)),
            _ => None,
        },
    }
}

fn marker_display_texture(logic: &Logic, root: &mindustry::world::BuildingRef) -> Option<String> {
    logic
        .world
        .processors
        .states
        .get(&root.id())
        .and_then(|state| match state {
            mindustry::world::blocks::logic::runtime::LogicState::Display(display) => {
                display.buffer.as_ref()
            }
            mindustry::world::blocks::logic::runtime::LogicState::TileableDisplay(display) => {
                display.buffer.as_ref()
            }
            _ => None,
        })
        .map(|buffer| format!("display-buffer-{}", buffer.id))
}

fn entity_clip(logic: &Logic, entity: &DrawEntity, editor: bool) -> (f32, f32, f32) {
    match entity {
        DrawEntity::Unit(reference) => {
            let unit = logic.units.resolve_ref(&logic.world, reference, None);
            let definition = logic.units.unit_type(unit.type_id);
            (
                unit.x,
                unit.y,
                unit.clip_size(definition, &logic.world, &logic.state.rules, editor),
            )
        }
        DrawEntity::Weather(reference) => {
            let weather = logic.weather.resolve(reference);
            (weather.x, weather.y, f32::MAX)
        }
        DrawEntity::Bullet(reference) => {
            let bullet = logic.combat.captured_bullet_ref(reference);
            (
                bullet.x,
                bullet.y,
                logic.combat.bullet_types[bullet.type_id as usize].draw_size,
            )
        }
        DrawEntity::Effect(reference) => {
            let effect = logic.effects.resolve(reference);
            (
                effect.position.x,
                effect.position.y,
                effect.clip_size(&logic.effects.definitions[&effect.effect]),
            )
        }
        DrawEntity::Player(reference) => {
            let player = logic.players.resolve_handle(reference);
            // PlayerComp overrides DrawComp.clipSize with Float.MAX_VALUE.
            (player.x, player.y, player.clip_size())
        }
        DrawEntity::Fire(reference) => {
            let fire = logic.world.fires.resolve(reference);
            (fire.x, fire.y, fire.clip_size())
        }
        DrawEntity::Puddle(reference) => {
            let puddle = logic.world.puddles.resolve(reference);
            (puddle.x, puddle.y, puddle.clip_size())
        }
        DrawEntity::Decal(reference) => {
            let decal = logic.world.decals.resolve(reference);
            (decal.x, decal.y, decal.clip_size())
        }
        DrawEntity::LaunchPayload(reference) => {
            let payload = logic.world.launch_payload_ref(reference);
            // LaunchPayload inherits DrawComp.clipSize unchanged.
            (payload.x, payload.y, f32::MAX)
        }
        DrawEntity::WorldLabel(reference) => {
            let label = logic.world.world_labels.resolve(reference);
            (label.x, label.y, label.clip_size())
        }
    }
}

fn label_parent_position(logic: &Logic, parent: &WorldLabelParent) -> [f32; 2] {
    match parent {
        WorldLabelParent::Sync(entity) => match entity {
            SyncEntity::Unit(reference) => {
                let unit = logic.units.resolve_ref(&logic.world, reference, None);
                [unit.x, unit.y]
            }
            SyncEntity::Player(reference) => {
                let player = logic.players.resolve_handle(reference);
                [player.x, player.y]
            }
            SyncEntity::Fire(reference) => {
                let fire = logic.world.fires.resolve(reference);
                [fire.x, fire.y]
            }
            SyncEntity::Puddle(reference) => {
                let puddle = logic.world.puddles.resolve(reference);
                [puddle.x, puddle.y]
            }
            SyncEntity::Weather(reference) => {
                let weather = logic.weather.resolve(reference);
                [weather.x, weather.y]
            }
            SyncEntity::WorldLabel(reference) => {
                let label = logic.world.world_labels.resolve(reference);
                [label.x, label.y]
            }
        },
        WorldLabelParent::Building(reference) => {
            let building = logic
                .world
                .resolve_building_ref(&logic.units, reference, None);
            [building.x, building.y]
        }
        WorldLabelParent::Bullet(reference) => {
            let bullet = logic.combat.captured_bullet_ref(reference);
            [bullet.x, bullet.y]
        }
        WorldLabelParent::Effect(reference) => {
            let effect = logic.effects.resolve(reference);
            [effect.position.x, effect.position.y]
        }
        WorldLabelParent::Decal(reference) => {
            let decal = logic.world.decals.resolve(reference);
            [decal.x, decal.y]
        }
        WorldLabelParent::LaunchPayload(reference) => {
            let payload = logic.world.launch_payload_ref(reference);
            [payload.x, payload.y]
        }
    }
}

fn measure_player_text(
    renderer: &Renderer,
    text: &str,
    scale: f32,
    width: Option<f32>,
) -> [f32; 2] {
    let fonts = renderer.font_metrics();
    let Some(width) = width else {
        return fonts.glyph_layout_metrics(FontKind::Outline, text, scale);
    };
    let size = fonts.native_size(FontKind::Outline) * scale;
    let characters = fonts.wrap_text(text, FontKind::Outline, size, width, Color::WHITE, true);
    let mut width = 0.0_f32;
    let mut lines = 0;
    for line in characters.split(|(character, _)| *character == '\n') {
        width = width.max(fonts.line_width(line, FontKind::Outline, size));
        lines += 1;
    }
    [width, fonts.layout_height(FontKind::Outline, size, lines)]
}
