// Source: core/src/mindustry/world/blocks/payloads/PayloadMassDriver.java
// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
use super::{PayloadGraphics, PayloadRenderer};
use crate::{
    arc::math::{Interp, Rand},
    core::World,
    entities::UnitWorld,
    game::GameState,
    graphics::{DrawList, Lod, unit_renderer::UnitDrawContext},
    world::{
        BuildingRef,
        blocks::{
            defense::runtime::DefensePayloadState,
            payloads::{
                BuildPayload,
                payload_mass_driver::{PayloadDriverReference, PayloadMassDriverData},
            },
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
    fn context<'a>(&'a self, world: &'a World, units: &'a UnitWorld) -> UnitDrawContext<'a> {
        UnitDrawContext {
            world,
            units,
            rules: &self.game.rules,
            lod: self.lod,
            editor: self.game.is_editor(),
            time: self.time,
            delta: self.delta,
            linear: self.linear,
            pixelate: self.pixelate,
            ui_scale: self.ui_scale,
            unit_laser_opacity: self.unit_laser_opacity,
            animate_shields: self.animate_shields,
        }
    }
}

pub fn draw_holder(
    world: &mut World,
    units: &UnitWorld,
    reference: &BuildingRef,
    settings: PayloadRenderSettings<'_>,
    backend: &mut impl PayloadGraphics,
    random: &mut Rand,
    draw: &mut DrawList,
) -> Result<(), String> {
    let id = world.resolve_building_ref(units, reference, None).id;
    let mut state = world.payloads.states.remove(&id).unwrap();
    let mut renderer = PayloadRenderer::new(
        settings.context(world, units),
        units,
        settings.game,
        backend,
        random,
        settings.laser_opacity,
        settings.bridge_opacity,
    );
    renderer.draw_holder(&world.buildings[&id], &mut state, draw);
    let result = renderer.finish();
    world.payloads.states.insert(id, state);
    result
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
    let (x, y) = (
        data.x + (data.ox - data.x) * fraction,
        data.y + (data.oy - data.y) * fraction,
    );
    match &data.payload {
        PayloadDriverReference::Unit(reference) => {
            units.with_unit_ref_mut_access(world, reference, |unit, world, units| {
                // UnitPayload.set targets this same Unit even after dump has
                // moved it into Groups.unit; its original overlay is retained.
                unit.x = x;
                unit.y = y;
                unit.rotation = rotation;
                let mut renderer = PayloadRenderer::new(
                    settings.context(world, units),
                    units,
                    settings.game,
                    backend,
                    random,
                    settings.laser_opacity,
                    settings.bridge_opacity,
                );
                renderer.draw_unit_payload_fields(unit, data.unit_overlay.as_ref().unwrap(), draw);
                renderer.finish()
            })
        }
        PayloadDriverReference::Build(reference) => {
            with_build_draw(world, units, reference, |payload, world, units| {
                payload.set(x, y);
                let mut renderer = PayloadRenderer::new(
                    settings.context(world, units),
                    units,
                    settings.game,
                    backend,
                    random,
                    settings.laser_opacity,
                    settings.bridge_opacity,
                );
                renderer.draw_build_payload(payload, draw);
                renderer.finish()
            })
        }
    }
}

/// A still-referenced BuildPayload may already have been placed. Temporarily
/// collect only its actual fields, without pickup/remove hooks or initializers,
/// and restore those fields to the same original owning slots after drawing.
fn with_build_draw<R>(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &BuildingRef,
    draw: impl FnOnce(&mut BuildPayload, &World, &UnitWorld) -> R,
) -> R {
    if let Some(id) = world
        .buildings
        .iter()
        .find_map(|(&id, building)| (building.reference == *reference).then_some(id))
    {
        let build = world.buildings.remove(&id).unwrap();
        let tile = build.tile;
        let defense = world.defense.handles(&build.block).then(|| {
            Box::new(DefensePayloadState {
                defense: world.defense.states.remove(&id),
                turret: world.defense.turrets.states.remove(&id),
                point: world.defense.turrets.point_states.remove(&id),
                tractor: world.defense.turrets.tractor_states.remove(&id),
            })
        });
        let mut payload = BuildPayload {
            build,
            production: world.production.detach_payload_state(id).map(Box::new),
            defense,
            logistics: world.logistics.states.remove_ref(reference).map(Box::new),
            logic: world.processors.states.remove(&id).map(Box::new),
            payloads: world.payloads.states.remove(&id).map(Box::new),
            construction: world.construction.states.remove(&id).map(Box::new),
            cargo: world.cargo.states.get(&id).cloned(),
        };
        let result = draw(&mut payload, world, units);
        let BuildPayload {
            build,
            production,
            defense,
            logistics,
            logic,
            payloads,
            construction,
            cargo: _,
        } = payload;
        if let Some(state) = production {
            world.production.restore_payload_state(id, *state);
        }
        if let Some(state) = defense {
            world.defense.restore_payload_state(id, *state);
        }
        if let Some(state) = logistics {
            world.logistics.states.insert_for(reference, tile, *state);
        }
        if let Some(state) = logic {
            world.processors.states.insert(id, *state);
        }
        if let Some(state) = payloads {
            world.payloads.states.insert(id, *state);
        }
        if let Some(state) = construction {
            world.construction.states.insert(id, *state);
        }
        world.buildings.insert(id, build);
        result
    } else {
        let (mut payload, location) =
            crate::world::building_ref::take_carried(world, units, reference).unwrap();
        let result = draw(&mut payload, world, units);
        location.restore(world, units, payload);
        result
    }
}
