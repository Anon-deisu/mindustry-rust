// Source: core/src/mindustry/world/blocks/payloads/PayloadMassDriver.java
// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
use super::{PayloadGraphics, PayloadRenderer};
use crate::{
    arc::math::{Interp, Rand},
    core::World,
    entities::UnitWorld,
    game::{GameState, Rules},
    graphics::{DrawList, Lod, unit_renderer::UnitDrawContext},
    world::{
        BuildingRef,
        blocks::{
            payloads::payload_mass_driver::PayloadMassDriverData,
        },
    },
};

/// Read-only inputs from the active client draw frame; owners are borrowed only
/// after selecting the original Unit/Building payload allocation.
#[derive(Clone, Copy)]
pub struct PayloadRenderSettings<'a> {
    pub game: &'a GameState,
    pub lod: &'a Lod,
    pub time: f32,
    pub delta: f32,
    pub linear: bool,
    pub pixelate: bool,
    pub ui_scale: f32,
    pub unit_laser_opacity: f32,
    pub animate_shields: bool,
    pub laser_opacity: f32,
    pub bridge_opacity: f32,
}
impl PayloadRenderSettings<'_> {
    pub(super) fn context<'a>(&'a self, world: &'a World, units: &'a UnitWorld, rules: &'a Rules) -> UnitDrawContext<'a> {
        UnitDrawContext {
            world, units, rules, lod: self.lod,
            editor: self.game.is_editor(), time: self.time, delta: self.delta,
            linear: self.linear, pixelate: self.pixelate, ui_scale: self.ui_scale,
            unit_laser_opacity: self.unit_laser_opacity, animate_shields: self.animate_shields,
        }
    }
}

pub fn draw_holder(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &BuildingRef,
    settings: PayloadRenderSettings<'_>,
    backend: &mut impl PayloadGraphics,
    random: &mut Rand,
    draw: &mut DrawList,
) -> Result<(), String> {
    let mut phase = 0;
    loop {
        let id = world.resolve_building_ref(units, reference, None).id;
        let mut state = world.payloads.states.remove(&id).unwrap();
        let rules = settings.game.rules.borrow();
        let mut renderer = PayloadRenderer::new(
            settings.context(world, units, &rules), units, settings.game, backend, random,
            settings.laser_opacity, settings.bridge_opacity,
        ).at_phase(phase);
        renderer.draw_holder(&world.buildings[&id], &mut state, draw);
        let resume = renderer.resume_phase();
        let result = renderer.finish();
        drop(rules);
        world.payloads.states.insert(id, state);
        result?;
        super::flush_payload_requests(world, units, settings, backend, random, draw)?;
        match resume { Some(next) => phase = next, None => return Ok(()) }
    }
}

pub fn draw_transfer(
    world: &mut World,
    units: &mut UnitWorld,
    data: &PayloadMassDriverData,
    progress: f32,
    rotation: f32,
    settings: PayloadRenderSettings<'_>,
    backend: &mut impl PayloadGraphics,
    random: &mut Rand,
    draw: &mut DrawList,
) -> Result<(), String> {
    let fraction = Interp::SINE_IN.apply(progress);
    let (x, y) = (data.x + (data.ox - data.x) * fraction, data.y + (data.oy - data.y) * fraction);
    super::draw_reference(
        world, units, &data.payload,
        crate::world::blocks::payloads::render::PayloadTransform { x, y, rotation },
        settings, backend, random, draw,
    )
}
