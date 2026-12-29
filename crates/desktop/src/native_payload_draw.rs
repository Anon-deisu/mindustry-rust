// Source: core/src/mindustry/world/blocks/payloads/Payload.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadMassDriver.java
use crate::renderer::Renderer;
use mindustry::{
    arc::{math::Rand, settings::Settings},
    core::{Logic, World},
    entities::UnitWorld,
    game::{FogControl, GameState},
    graphics::{
        DrawList, Lod,
        draw::{PayloadDrawState, RegionSource, TextureRegion},
        payload_renderer::{self, PayloadGraphics, PayloadRenderSettings},
    },
    ui::Bundle,
    world::{
        Building,
        blocks::{defense::target_dummy::TargetDummyDisplay, logic::runtime::LogicState},
    },
};

struct NativePayloadGraphics<'a> {
    renderer: &'a mut Renderer,
    bundle: &'a Bundle,
    draw_displays: bool,
    screen_size: [u32; 2],
}
impl RegionSource for NativePayloadGraphics<'_> {
    fn region(&self, name: &str) -> TextureRegion {
        self.renderer.region(name)
    }
    fn has_region(&self, name: &str) -> bool {
        self.renderer.has_region(name)
    }
    fn is_found(&self, region: &TextureRegion) -> bool {
        self.renderer.is_found(region)
    }
}
impl TargetDummyDisplay for NativePayloadGraphics<'_> {
    fn format(&self, key: &str, values: &[String]) -> String {
        self.bundle
            .format(key, &values.iter().map(String::as_str).collect::<Vec<_>>())
    }
}
impl PayloadGraphics for NativePayloadGraphics<'_> {
    fn draw_logic_payload(
        &mut self,
        world: &World,
        building: &mut Building,
        state: &mut LogicState,
        draw: &mut DrawList,
    ) -> Result<(), String> {
        self.renderer
            .draw_logic_payload_fields(
                world,
                building,
                state,
                draw,
                self.draw_displays,
                self.screen_size,
            )
            .map_err(|error| error.to_string())
    }
}

pub fn draw_unit_body(
    unit: &mut mindustry::entities::Unit,
    definition: &mindustry::type_::UnitType,
    context: mindustry::graphics::unit_renderer::UnitDrawContext<'_>,
    game: &GameState,
    renderer: &mut Renderer,
    random: &mut Rand,
    settings: &Settings,
    bundle: &Bundle,
    screen_size: [u32; 2],
    draw: &mut DrawList,
) -> Result<(), String> {
    let mut backend = NativePayloadGraphics {
        renderer,
        bundle,
        draw_displays: !settings.get_bool("hidedisplays"),
        screen_size,
    };
    let mut payloads = payload_renderer::PayloadRenderer::new(
        context,
        context.units,
        game,
        &mut backend,
        random,
        settings.get_int("lasersopacity") as f32 / 100.0,
        settings.get_int("bridgeopacity") as f32 / 100.0,
    );
    payloads.draw_unit(unit, definition, draw);
    payloads.finish()
}

pub fn draw_holders(
    world: &mut World,
    units: &mut UnitWorld,
    game: &GameState,
    fog: &FogControl,
    player_team: mindustry::TeamId,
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
        let mut submission = draw.payload_submission(&request.state);
        let context = frame_settings(game, fog, player_team, time, delta, lod, settings, ui_scale);
        let mut backend = NativePayloadGraphics {
            renderer: &mut *renderer,
            bundle,
            draw_displays: !settings.get_bool("hidedisplays"),
            screen_size,
        };
        payload_renderer::draw_holder(
            world,
            units,
            &request.building,
            context,
            &mut backend,
            random,
            &mut submission,
        )?;
        let completed_state = PayloadDrawState::capture(&submission);
        backend
            .renderer
            .flush_logic_payloads(world, units, &mut submission, screen_size)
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
        let mut submission = draw.payload_submission(&request.state);
        let context = frame_settings(
            &logic.state,
            &logic.fog,
            logic.player_team,
            logic.world.time,
            logic.time.delta,
            lod,
            settings,
            ui_scale,
        );
        let mut backend = NativePayloadGraphics {
            renderer: &mut *renderer,
            bundle,
            draw_displays: !settings.get_bool("hidedisplays"),
            screen_size,
        };
        payload_renderer::draw_transfer(
            &mut logic.world,
            &mut logic.units,
            &request.data,
            request.progress,
            request.rotation,
            context,
            &mut backend,
            random,
            &mut submission,
        )?;
        let completed_state = PayloadDrawState::capture(&submission);
        backend
            .renderer
            .flush_logic_payloads(
                &mut logic.world,
                &mut logic.units,
                &mut submission,
                screen_size,
            )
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
    fog: &'a FogControl,
    player_team: mindustry::TeamId,
    time: f32,
    delta: f32,
    lod: &'a Lod,
    settings: &Settings,
    ui_scale: f32,
) -> PayloadRenderSettings<'a> {
    PayloadRenderSettings {
        game,
        fog,
        player_team,
        lod,
        time,
        delta,
        linear: settings.get_bool("linear"),
        pixelate: settings.get_bool("pixelate"),
        ui_scale,
        unit_laser_opacity: settings.get_int("unitlaseropacity") as f32 / 100.0,
        animate_shields: settings.get_bool("animatedwater"),
        laser_opacity: settings.get_int("lasersopacity") as f32 / 100.0,
        bridge_opacity: settings.get_int("bridgeopacity") as f32 / 100.0,
    }
}
