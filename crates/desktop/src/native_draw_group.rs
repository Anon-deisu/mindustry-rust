// Source: core/src/mindustry/core/Renderer.java (Groups.draw.draw)
// Source: core/src/mindustry/entities/EntityGroup.java (draw)
// Source: core/src/mindustry/entities/comp/WorldLabelComp.java
// Source: core/src/mindustry/game/MapObjectives.java
use crate::renderer::{MarkerAssets, Renderer};
use mindustry::{
    arc::{graphics::Color, math::geom::Rect, settings::Settings},
    core::Logic,
    entities::{
        comp::world_label_comp::{WorldLabelDrawContext, WorldLabelParent},
        draw_group::DrawEntity,
        sync_group::SyncEntity,
    },
    game::{
        MarkerChannel, ObjectiveMarker,
        objective_markers::{MarkerDrawContext, TextureReference},
    },
    graphics::{
        DrawList, FontKind, Lod, UnitRenderer, Viewport,
        draw::{RegionSource, TextureBinding},
        light_renderer::{LightRenderer, Lighting},
        player_renderer::{PlayerDrawContext, PlayerRenderer},
        unit_renderer::UnitDrawContext,
    },
    ui::Ui,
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
    settings: &mut Settings,
    ui_scale: f32,
    display_scale: f32,
    random: &mut mindustry::arc::math::Rand,
    bundle: &mindustry::ui::Bundle,
    screen_size: [u32; 2],
    weather_alpha: f32,
    mut script_effect: impl FnMut(
        &mut Logic,
        &mut Settings,
        &Renderer,
        &mut DrawList,
        &mindustry::entities::entity_pool::EntityHandle,
    ) -> Result<(), String>,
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
                            game,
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
                        UnitRenderer::draw_components(
                            unit,
                            &definition,
                            &context,
                            draw,
                            |unit, draw| {
                                crate::native_payload_draw::draw_unit_body(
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
                                )
                            },
                        )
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
                let result = script_effect(logic, settings, renderer, draw, &reference);
                if render_result.is_ok() {
                    render_result = result;
                }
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
            DrawEntity::LaunchCore(core) => core.draw(&logic.world, draw),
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

/// Prepare cached text on first use of a channel, before borrowing the scene
/// immutably for the draw pass. Both map and logic markers use these locales.
pub(super) fn prepare_markers(
    logic: &mut Logic,
    renderer: &Renderer,
    ui: &Ui,
    channel: MarkerChannel,
    planets: &[mindustry::type_::Planet],
    presets: &[mindustry::type_::SectorPreset],
) -> Vec<usize> {
    let state = &mut logic.state;
    let assets = renderer.marker_assets();
    let locale = mindustry::type_::MapLocales::current_locale(
        ui.settings.settings.get_string_or("locale", "default"),
        ui.bundle.default_locale(),
    );
    let prepare = |marker: &mut ObjectiveMarker| {
        marker.prepare_text(
            &state.map_locales,
            locale,
            ui.hud.mobile,
            &ui.bundle,
            renderer.content_icons(),
        );
        if let mindustry::game::MarkerKind::Quad(quad) = &mut marker.kind {
            let (binding, _) = marker_texture(
                &assets, &logic.world, &logic.units, &logic.weather,
                planets, presets, &quad.texture.value,
            );
            quad.prepare_region(renderer.marker_region_uv(&binding));
        }
    };
    let running = state.rules.objectives.running();
    for &index in &running {
        let reference = state.rules.objectives.get_ref(index as i32).unwrap();
        for marker in &mut reference.borrow_mut().markers {
            if channel.visible(marker) {
                prepare(marker);
            }
        }
    }
    for index in 0..state.markers.list(channel).len() {
        let id = state.markers.list(channel)[index];
        prepare(state.markers.get_mut(id).unwrap());
    }
    running
}

pub(super) struct MarkerScene<'a> {
    pub logic: &'a Logic,
    pub assets: &'a MarkerAssets<'a>,
    pub planets: &'a [mindustry::type_::Planet],
    pub presets: &'a [mindustry::type_::SectorPreset],
    pub camera_scale: f32,
    pub pixelate: bool,
}
impl MarkerScene<'_> {
    pub fn draw(&self, marker: &ObjectiveMarker, channel: MarkerChannel, draw: &mut DrawList) {
        let fonts = self.assets.fonts;
        let context = MarkerDrawContext {
            global_time: self.logic.time.global_time,
            labels: WorldLabelDrawContext {
                ui_scale: fonts.ui_scale(),
                camera_scale: self.camera_scale,
                pixelate: self.pixelate,
            },
            measure: &|font, text, scale| fonts.glyph_layout_metrics(font, text, scale),
            resolve_texture: &|texture| {
                marker_texture(
                    self.assets, &self.logic.world, &self.logic.units, &self.logic.weather,
                    self.planets, self.presets, texture,
                )
            },
        };
        let scale = if marker.common.autoscale && !matches!(channel, MarkerChannel::Minimap) {
            4.0 / self.camera_scale
        } else {
            1.0
        };
        match channel {
            MarkerChannel::Light => marker.draw_light(draw, scale, &context),
            _ => marker.draw_world(draw, scale, &context),
        }
    }

    fn draw_channel(&self, running: &[usize], channel: MarkerChannel, draw: &mut DrawList) {
        let state = &self.logic.state;
        for &index in running {
            let reference = state.rules.objectives.get_ref(index as i32).unwrap();
            for marker in &reference.borrow().markers {
                if channel.visible(marker) {
                    self.draw(marker, channel, draw);
                }
            }
        }
        for &id in state.markers.list(channel) {
            self.draw(state.markers.get(id).unwrap(), channel, draw);
        }
        draw.reset();
    }

}

fn marker_texture(
    assets: &MarkerAssets<'_>,
    world: &mindustry::core::World,
    units: &mindustry::entities::UnitWorld,
    weather: &mindustry::entities::WeatherWorld,
    planets: &[mindustry::type_::Planet],
    presets: &[mindustry::type_::SectorPreset],
    texture: &TextureReference,
) -> (TextureBinding, [f32; 2]) {
    let name = match texture {
        TextureReference::String(name) => return assets.texture(name),
        TextureReference::Content(content) => {
            marker_content_icon_name(world, units, weather, planets, presets, content)
        }
        TextureReference::Building(reference) => {
            use mindustry::world::blocks::logic::runtime::LogicState;
            world
                .buildings
                .get(&reference.id())
                .filter(|build| build.added && build.reference == *reference)
                .and_then(|build| {
                    match world.processors.states.get(&build.id) {
                        Some(LogicState::Canvas(_)) => Some(format!("canvas-{}", build.id)),
                        Some(LogicState::Display(state)) => marker_display_texture(world, &state.root),
                        Some(LogicState::TileableDisplay(state)) => {
                            marker_display_texture(world, &state.root)
                        }
                        _ => None,
                    }
                })
        }
        TextureReference::None | TextureReference::PendingBuilding(_) => None,
    };
    assets.texture(name.as_deref().unwrap_or("error"))
}

pub fn draw_objective_markers(
    logic: &mut Logic,
    renderer: &Renderer,
    ui: &Ui,
    planets: &[mindustry::type_::Planet],
    presets: &[mindustry::type_::SectorPreset],
    draw: &mut DrawList,
    camera_scale: f32,
) {
    let running = prepare_markers(logic, renderer, ui, MarkerChannel::World, planets, presets);
    MarkerScene {
        logic,
        assets: &renderer.marker_assets(),
        planets,
        presets,
        camera_scale,
        pixelate: ui.settings.settings.get_bool("pixelate"),
    }
    .draw_channel(&running, MarkerChannel::World, draw);
}

pub fn draw_objective_lights(
    logic: &mut Logic,
    renderer: &Renderer,
    ui: &Ui,
    planets: &[mindustry::type_::Planet],
    presets: &[mindustry::type_::SectorPreset],
    lights: &mut LightRenderer,
    lighting: &Lighting,
    camera_scale: f32,
) {
    let running = prepare_markers(logic, renderer, ui, MarkerChannel::Light, planets, presets);
    // Geometry is still in world space: LightRenderer applies its own projection.
    let mut marker_draw = DrawList::new();
    MarkerScene {
        logic,
        assets: &renderer.marker_assets(),
        planets,
        presets,
        camera_scale,
        pixelate: ui.settings.settings.get_bool("pixelate"),
    }
    .draw_channel(&running, MarkerChannel::Light, &mut marker_draw);
    for request in &marker_draw.lights {
        lights.enqueue(lighting, request);
    }
    lights.add_commands(lighting, marker_draw);
}
fn marker_content_icon_name(
    world: &mindustry::core::World,
    units: &mindustry::entities::UnitWorld,
    weather: &mindustry::entities::WeatherWorld,
    planets: &[mindustry::type_::Planet],
    presets: &[mindustry::type_::SectorPreset],
    content: &mindustry::ctype::ContentValue,
) -> Option<String> {
    match content {
        mindustry::ctype::ContentValue::Block(reference) => world
            .resolve_block(reference)
            .content
            .full_icon
            .as_ref()
            .map(|icon| icon.name.clone()),
        mindustry::ctype::ContentValue::Other(key) => match key.content_type {
            mindustry::ctype::ContentType::Item => world.items[key.id as usize]
                .unlockable
                .full_icon
                .as_ref()
                .map(|icon| icon.name.clone()),
            mindustry::ctype::ContentType::Liquid => world.liquids[key.id as usize]
                .unlockable
                .full_icon
                .as_ref()
                .map(|icon| icon.name.clone()),
            mindustry::ctype::ContentType::Unit => units
                .unit_type(key.id)
                .unlockable
                .full_icon
                .as_ref()
                .map(|icon| icon.name.clone()),
            mindustry::ctype::ContentType::Status => units.status_effects[key.id as usize]
                .unlockable
                .full_icon
                .as_ref()
                .map(|icon| icon.name.clone()),
            mindustry::ctype::ContentType::Weather => weather.definitions[key.id as usize]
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
            mindustry::ctype::ContentType::Team => world
                .processors
                .registry
                .team_entry(key.id)
                .and_then(|entry| entry.unlockable.full_icon.map(|icon| icon.name)),
            _ => None,
        },
    }
}

fn marker_display_texture(world: &mindustry::core::World, root: &mindustry::world::BuildingRef) -> Option<String> {
    world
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
        DrawEntity::LaunchCore(core) => {
            let core = core.borrow();
            (core.x, core.y, f32::MAX)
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
        WorldLabelParent::LaunchCore(core) => {
            let core = core.borrow();
            [core.x, core.y]
        }
        WorldLabelParent::LaunchPayload(reference) => {
            let payload = logic.world.launch_payload_ref(reference);
            [payload.x, payload.y]
        }
    }
}

pub(super) fn measure_player_text(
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
