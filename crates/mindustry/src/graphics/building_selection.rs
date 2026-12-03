// Source: core/src/mindustry/graphics/OverlayRenderer.java (selected block)
// Source: core/src/mindustry/entities/comp/BuildingComp.java (drawSelect)
// Source: core/src/mindustry/world/blocks/sandbox/ItemSource.java
// Source: core/src/mindustry/world/blocks/sandbox/LiquidSource.java
// Source: core/src/mindustry/world/blocks/units/UnitCargoUnloadPoint.java
use crate::{
    core::World,
    entities::UnitWorld,
    graphics::DrawList,
    world::{
        BuildingRef,
        blocks::{
            distribution::runtime::{LogisticsBlock, LogisticsState},
            units::cargo_runtime::{CargoDefinition, CargoState},
        },
    },
};

/// The three original selection-icon overrides share the ordinary Block base:
/// its drawOverlay is empty, and none has inactiveUnitFactory status. Resolve
/// their actual subclass state through the same original Building reference.
pub fn draw_item_select(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
    draw: &mut DrawList,
) -> bool {
    let building = world.resolve_building_ref(units, reference, None);
    let block = world.block(building.block);
    match world.logistics.definitions.get(&building.block) {
        Some(LogisticsBlock::ItemSource(_)) | Some(LogisticsBlock::LiquidSource(_)) => {
            let state = world.logistics.states.get_ref(reference).or_else(|| {
                world.building_ref_parts(units).find_payload(reference)
                    .and_then(|payload| payload.logistics.as_deref())
            }).unwrap();
            match state {
                LogisticsState::ItemSource(state) => {
                    state.draw_item_selection(block, building, &world.items, draw);
                }
                LogisticsState::LiquidSource(state) => {
                    state.draw_item_selection(world, building, draw);
                }
                _ => unreachable!("Source block retains its original subclass state"),
            }
            true
        }
        _ => {
            if let Some(CargoDefinition::UnloadPoint(config)) = world.cargo.definitions.get(&building.block) {
                let state = world.cargo.state_ref(reference);
                let state = state.borrow();
                let CargoState::UnloadPoint(state) = &*state else {
                    unreachable!("Cargo unload point retains its original subclass state");
                };
                state.draw_item_selection(config, building, &world.items, draw);
                true
            } else {
                false
            }
        }
    }
}
