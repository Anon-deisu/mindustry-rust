// Source: core/src/mindustry/entities/comp/BuildingComp.java (drawLight)
// Source: core/src/mindustry/graphics/BlockRenderer.java (lightview)
// Source: core/src/mindustry/world/blocks/defense/MendProjector.java
// Source: core/src/mindustry/world/blocks/defense/OverdriveProjector.java
// Source: core/src/mindustry/world/blocks/defense/RegenProjector.java
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
//! The actual Building.drawLight receiver and its original subtype fields.
use crate::{
    arc::math::Mathf,
    core::World,
    entities::UnitWorld,
    graphics::{DrawList, Drawf, Lod, Pal, draw::RegionSource,
        light_renderer::{LightRenderer, Lighting}},
    world::{Building, BuildingRef, building_ref::{with_building_ref, BuildingRefTarget},
        blocks::{
            defense::runtime::{DefenseBlock, DefenseState},
            distribution::runtime::{LogisticsBlock, LogisticsRuntime, LogisticsState},
            heat::runtime::HeatState,
            logic::runtime::{LogicDefinition, LogicState},
            production::runtime::ProductionState,
        },
        draw::DrawContext,
    },
};

/// Invoke exactly once for each lightview entry. The renderer deliberately
/// retains duplicate Tile entries from its independent trees, as the source does.
pub fn draw_building_light(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &BuildingRef,
    delta: f32,
    regions: &impl RegionSource,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
    lod: &Lod,
) {
    let light_start = draw.lights.len();
    with_building_ref(world, units, reference, |target, world, _| match target {
        BuildingRefTarget::Live(id) => {
            // Only borrow-out the original fields mutated by drawLight. The
            // allocation identity, group membership and subclass owners remain.
            let mut building = world.buildings.remove(&id).unwrap();
            let mut logistics = world.logistics.states.remove_ref(reference);
            draw_fields(
                world, &mut building,
                world.production.states.get(&id), world.production.heat_states.get(&id),
                world.defense.states.get(&id), logistics.as_mut(), world.processors.states.get(&id),
                delta, regions, draw, lights, lighting, lod,
            );
            if let Some(state) = logistics {
                world.logistics.states.insert_for(reference, building.tile, state);
            }
            world.buildings.insert(id, building);
        }
        BuildingRefTarget::Payload(payload) => {
            draw_fields(
                world, &mut payload.build,
                payload.production.as_ref().map(|state| &state.state),
                payload.production.as_ref().and_then(|state| state.heat.as_ref()),
                payload.defense.as_ref().and_then(|state| state.defense.as_ref()),
                payload.logistics.as_deref_mut(), payload.logic.as_deref(),
                delta, regions, draw, lights, lighting, lod,
            );
        }
    });
    for request in draw.lights.drain(light_start..) {
        lights.enqueue(lighting, &request);
    }
}

fn draw_fields(
    world: &World,
    building: &mut Building,
    production: Option<&ProductionState>,
    heat: Option<&HeatState>,
    defense: Option<&DefenseState>,
    mut logistics: Option<&mut LogisticsState>,
    logic: Option<&LogicState>,
    delta: f32,
    regions: &impl RegionSource,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
    lod: &Lod,
) {
    let block = world.resolve_block(&building.block);
    if let Some(definition) = world.logistics.definition(&building.block) {
        match &*definition {
            LogisticsBlock::Core(_) => {
                Drawf::light_circle(draw, building.x, building.y, block.light_radius,
                    Pal::ACCENT, 0.65 + Mathf::absin(world.time, 20.0, 0.1));
                return;
            }
            LogisticsBlock::LandingPad(_) => {
                let LogisticsState::LandingPad(state) = logistics.as_deref().unwrap() else { unreachable!() };
                state.draw_light(block, building, draw);
                return;
            }
            LogisticsBlock::Accelerator(_) => {
                let LogisticsState::Accelerator(state) = logistics.as_deref().unwrap() else { unreachable!() };
                state.draw_light(block, building, draw);
                return;
            }
            _ => {},
        }
    }
    if let Some(state) = logistics.as_deref_mut() {
        if LogisticsRuntime::draw_power_light_fields(
            world, building, state, delta, regions, draw, lights, lighting, lod,
        ) {
            return;
        }
    }
    if let Some(definition) = world.defense.blocks.get(&building.block.object_id()) {
        match &*definition.borrow() {
            DefenseBlock::Mend(config) => {
                let DefenseState::Mend { smooth_efficiency, .. } = defense.unwrap() else { unreachable!() };
                Drawf::light_circle(draw, building.x, building.y,
                    block.light_radius * smooth_efficiency, config.base_color, 0.7 * smooth_efficiency);
                return;
            }
            DefenseBlock::Overdrive(config) => {
                let DefenseState::Overdrive { smooth_efficiency, .. } = defense.unwrap() else { unreachable!() };
                Drawf::light_circle(draw, building.x, building.y,
                    block.light_radius * smooth_efficiency, config.base_color, 0.7 * smooth_efficiency);
                return;
            }
            DefenseBlock::Regen(config) => {
                let DefenseState::Regen(state) = defense.unwrap() else { unreachable!() };
                draw_base_light(world, building, delta, lights, lighting);
                let mut context = DrawContext {
                    world, building, block, lod: *lod, warmup: state.warmup,
                    total_progress: state.total_time, progress: 0.0, heat: 0.0,
                    heat_fraction: 0.0, heat_requirement: 0.0, side_heat: [0.0; 4],
                    liquid_drop: None, output_liquids: &[], liquid_output_directions: &[],
                };
                state.draw_light(config, &mut context, regions, lights, lighting);
                return;
            }
            _ => {},
        }
    }
    if let Some(definition) = world.processors.definitions.get(&building.block.object_id()) {
        if let LogicDefinition::Light(config) = &*definition.borrow() {
            let LogicState::Light(state) = logic.unwrap() else { unreachable!() };
            state.draw_light(config, building, block, draw);
            return;
        }
    }
    draw_base_light(world, building, delta, lights, lighting);
    if let Some(state) = production {
        world.production.draw_light_fields(world, building, state, heat, regions, lights, lighting, lod);
    }
}

/// The inherited BuildingComp drawLight body, not a frame-update approximation.
pub(crate) fn draw_base_light(
    world: &World,
    building: &mut Building,
    delta: f32,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    let block = world.resolve_block(&building.block);
    if block.has_liquids && block.draw_liquid_light {
        let module = building.liquids.as_ref().unwrap();
        let liquid_ref = block.light_liquid.as_ref().unwrap_or_else(|| module.current());
        let liquid = world.liquids.resolve(liquid_ref);
        if liquid.light_color.a > 0.001 {
            building.visual_liquid = Mathf::lerp_delta(
                building.visual_liquid, if module.get(liquid_ref) >= 0.01 { 1.0 } else { 0.0 },
                0.06, delta,
            );
            if building.visual_liquid > 0.01 {
                lights.add(lighting, building.x, building.y, block.size as f32 * 30.0,
                    liquid.light_color, liquid.light_color.a * building.visual_liquid);
            }
        }
    }
}
