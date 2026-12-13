// Source: core/src/mindustry/world/blocks/payloads/Payload.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadMassDriver.java
use crate::renderer::Renderer;
use mindustry::{
    arc::{math::Rand, settings::Settings},
    core::{Logic, World},
    entities::UnitWorld,
    game::GameState,
    graphics::{
        DrawList, Lod,
        draw::{PayloadDrawState, RegionSource, TextureRegion},
        payload_renderer::{self, PayloadGraphics, PayloadRenderSettings},
    },
    ui::Bundle,
    world::{Building, blocks::{defense::target_dummy::TargetDummyDisplay, logic::runtime::LogicState}},
};

struct NativePayloadGraphics<'a> {
    renderer: &'a mut Renderer,
    bundle: &'a Bundle,
    draw_displays: bool,
    screen_size: [u32; 2],
}
impl RegionSource for NativePayloadGraphics<'_> {
    fn region(&self, name: &str) -> TextureRegion { self.renderer.region(name) }
    fn has_region(&self, name: &str) -> bool { self.renderer.has_region(name) }
    fn is_found(&self, region: &TextureRegion) -> bool { self.renderer.is_found(region) }
}
impl TargetDummyDisplay for NativePayloadGraphics<'_> {
    fn format(&self, key: &str, values: &[String]) -> String {
        self.bundle.format(key, &values.iter().map(String::as_str).collect::<Vec<_>>())
    }
}
impl PayloadGraphics for NativePayloadGraphics<'_> {
    fn overlay_icon(&self, name: &str) -> TextureRegion {
        self.renderer.icon_region(name)
    }
    fn draw_logic_payload(
        &mut self,
        world: &World,
        building: &mut Building,
        state: &mut LogicState,
        draw: &mut DrawList,
    ) -> Result<(), String> {
        self.renderer.draw_logic_payload_fields(
            world, building, state, draw, self.draw_displays, self.screen_size,
        ).map_err(|error| error.to_string())
    }
    fn finish_payload_submission(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        draw: &mut DrawList,
    ) -> Result<(), String> {
        self.renderer.flush_nested_logic_payloads(world, units, draw, self.screen_size)
            .map_err(|error| error.to_string())
    }
}

pub fn draw_unit_reference(
    logic: &mut Logic,
    reference: &mindustry::entities::UnitRef,
    renderer: &mut Renderer,
    lod: &Lod,
    random: &mut Rand,
    settings: &Settings,
    bundle: &Bundle,
    ui_scale: f32,
    screen_size: [u32; 2],
    draw: &mut DrawList,
) -> Result<(), String> {
    let mut backend = NativePayloadGraphics {
        renderer, bundle, draw_displays: !settings.get_bool("hidedisplays"), screen_size,
    };
    let context = frame_settings(&logic.state, logic.world.time, logic.time.delta, lod, settings, ui_scale);
    // UnitType.draw checks the live team before drawing the body and its payload.
    // WaterMoveComp.draw follows UnitComp.draw independently.
    let unit = logic.units.resolve_ref(&logic.world, reference, None);
    if !mindustry::input::command_selection_queries::unit_in_fog(
        unit, logic.player_team, &logic.fog, &logic.state.rules.borrow(), logic.state.is_campaign(),
    ) {
        payload_renderer::draw_unit_reference(
            &mut logic.world, &mut logic.units, reference, context, &mut backend, random, draw,
        )?;
    }
    logic.units.with_unit_ref_mut_access(&mut logic.world, reference, |unit, world, units| {
        let definition = units.resolve_unit_type(unit.type_ref());
        let rules = logic.state.rules.borrow();
        let unit_context = mindustry::graphics::unit_renderer::UnitDrawContext {
            world, units, rules: &rules, lod,
            editor: logic.state.is_editor(), time: context.time, delta: context.delta,
            linear: context.linear, pixelate: context.pixelate, ui_scale,
            unit_laser_opacity: context.unit_laser_opacity,
            animate_shields: context.animate_shields,
        };
        mindustry::graphics::UnitRenderer::draw_components(unit, definition, &unit_context, draw);
    });
    backend.renderer.flush_logic_payloads(&mut logic.world, &mut logic.units, draw, screen_size)
        .map_err(|error| error.to_string())
}

pub fn draw_holders(
    world: &mut World,
    units: &mut UnitWorld,
    game: &GameState,
    time: f32,
    delta: f32,
    renderer: &mut Renderer,
    lod: &Lod,
    random: &mut Rand,
    settings: &Settings,
    bundle: &Bundle,
    ui_scale: f32,
    screen_size: [u32; 2],
    draw: &mut DrawList,
) -> Result<(), String> {
    let mut inserted = 0;
    for request in std::mem::take(&mut draw.payload_holders) {
        let mut submission = request.state.draw_list();
        let context = frame_settings(game, time, delta, lod, settings, ui_scale);
        let mut backend = NativePayloadGraphics {
            renderer: &mut *renderer, bundle, draw_displays: !settings.get_bool("hidedisplays"), screen_size,
        };
        payload_renderer::draw_holder(
            world, units, &request.building, context,
            &mut backend, random, &mut submission,
        )?;
        let completed_state = PayloadDrawState::capture(&submission);
        backend.renderer.flush_logic_payloads(world, units, &mut submission, screen_size)
            .map_err(|error| error.to_string())?;
        inserted += draw.insert_submission(request.command_index + inserted, submission);
        completed_state.apply(draw);
    }
    Ok(())
}

/// Called directly after this EffectState.draw, before the next Groups.draw
/// member. The real payload mutations are visible to that next member.
pub fn draw_effect_transfers(
    logic: &mut Logic,
    renderer: &mut Renderer,
    lod: &Lod,
    random: &mut Rand,
    settings: &Settings,
    bundle: &Bundle,
    ui_scale: f32,
    screen_size: [u32; 2],
    draw: &mut DrawList,
) -> Result<(), String> {
    let mut inserted = 0;
    for request in std::mem::take(&mut draw.payload_transfers) {
        let mut submission = request.state.draw_list();
        let context = frame_settings(&logic.state, logic.world.time, logic.time.delta, lod, settings, ui_scale);
        let mut backend = NativePayloadGraphics {
            renderer: &mut *renderer, bundle, draw_displays: !settings.get_bool("hidedisplays"), screen_size,
        };
        payload_renderer::draw_transfer(
            &mut logic.world, &mut logic.units, &request.data, request.progress, request.rotation,
            context, &mut backend, random, &mut submission,
        )?;
        let completed_state = PayloadDrawState::capture(&submission);
        backend.renderer.flush_logic_payloads(&mut logic.world, &mut logic.units, &mut submission, screen_size)
            .map_err(|error| error.to_string())?;
        inserted += draw.insert_submission(request.command_index + inserted, submission);
        completed_state.apply(draw);
        // Effect.render resets batch color/stroke/scale after its renderer.
        draw.reset();
    }
    Ok(())
}

fn frame_settings<'a>(
    game: &'a GameState,
    time: f32,
    delta: f32,
    lod: &'a Lod,
    settings: &Settings,
    ui_scale: f32,
) -> PayloadRenderSettings<'a> {
    PayloadRenderSettings {
        game, lod, time, delta,
        linear: settings.get_bool("linear"), pixelate: settings.get_bool("pixelate"), ui_scale,
        unit_laser_opacity: settings.get_int("unitlaseropacity") as f32 / 100.0,
        animate_shields: settings.get_bool("animatedwater"),
        laser_opacity: settings.get_int("lasersopacity") as f32 / 100.0,
        bridge_opacity: settings.get_int("bridgeopacity") as f32 / 100.0,
    }
}
