// Source: core/src/mindustry/world/blocks/units/UnitCargoLoader.java
// Source: core/src/mindustry/world/blocks/units/UnitCargoUnloadPoint.java
use super::{CargoDefinition, CargoStateRef, cargo_runtime::CargoState};
use crate::{
    core::World,
    entities::UnitWorld,
    graphics::{BlockRenderer, DrawList, draw::RegionSource},
    world::Building,
};

pub fn draw(
    world: &World,
    building: &Building,
    state: &CargoStateRef,
    units: &UnitWorld,
    regions: &impl RegionSource,
    draw: &mut DrawList,
) {
    let definition = world.cargo.definitions[&building.block.object_id()].borrow();
    let base = world.resolve_block(&building.block);
    match (&*definition, &*state.borrow()) {
        (CargoDefinition::Loader(config), CargoState::Loader(state)) => {
            state.draw(config, base, building, units, regions, world.time, draw);
        }
        (CargoDefinition::UnloadPoint(config), CargoState::UnloadPoint(state)) => {
            BlockRenderer::draw_building_default(
                building,
                base,
                regions,
                draw,
            );
            state.draw_top(config, building, &world.items, regions, draw);
        }
        _ => unreachable!(),
    }
}
