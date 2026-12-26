// Source: core/src/mindustry/graphics/OverlayRenderer.java (selected block)
// Source: core/src/mindustry/entities/comp/BuildingComp.java (drawSelect)
// Source: core/src/mindustry/world/blocks/sandbox/ItemSource.java
// Source: core/src/mindustry/world/blocks/sandbox/LiquidSource.java
// Source: core/src/mindustry/world/blocks/units/UnitCargoUnloadPoint.java
// Source: core/src/mindustry/world/blocks/power/PowerNode.java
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
    let block = world.resolve_block(&building.block);
    let object_id = building.block.object_id();
    if let Some(definition) = world.defense.blocks.get(&object_id) {
        let config = definition.borrow();
        if let crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(config) = &*config
        {
            crate::graphics::Drawf::dash_circle(
                draw,
                building.x,
                building.y,
                config.base.range,
                crate::game::Team::get(building.team as i32).color,
            );
            return true;
        }
        if let crate::world::blocks::defense::runtime::DefenseBlock::RepairTurret(config) = &*config
        {
            config.draw_select(building, draw);
            return true;
        }
    }
    if let Some(definition) = world.logistics.definitions.get(&object_id) {
        let config = definition.borrow();
        if let Some(config) = config.power_node() {
            config.draw_select(building, draw);
            return true;
        }
        if matches!(
            &*config,
            LogisticsBlock::ItemSource(_) | LogisticsBlock::LiquidSource(_)
        ) {
            let state = world
                .logistics
                .states
                .get_ref(reference)
                .or_else(|| {
                    world
                        .building_ref_parts(units)
                        .find_payload(reference)
                        .and_then(|payload| payload.logistics.as_deref())
                })
                .unwrap();
            match state {
                LogisticsState::ItemSource(state) => {
                    state.draw_item_selection(block, building, &world.items, draw);
                }
                LogisticsState::LiquidSource(state) => {
                    state.draw_item_selection(world, building, draw);
                }
                _ => unreachable!("Source block retains its original subclass state"),
            }
            return true;
        }
    }
    if let Some(definition) = world.cargo.definitions.get(&object_id) {
        let config = definition.borrow();
        if let CargoDefinition::UnloadPoint(config) = &*config {
            let state = world.cargo.state_ref(reference);
            let state = state.borrow();
            let CargoState::UnloadPoint(state) = &*state else {
                unreachable!("Cargo unload point retains its original subclass state");
            };
            state.draw_item_selection(config, block, building, &world.items, draw);
            return true;
        }
    }
    false
}

pub fn draw_power_configure(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
    draw: &mut DrawList,
) -> bool {
    let building = world.resolve_building_ref(units, reference, None);
    if let Some(definition) = world.logistics.definitions.get(&building.block.object_id()) {
        let config = definition.borrow();
        if let Some(config) = config.power_node() {
            config.draw_configure(world, building, draw);
            return true;
        }
    }
    false
}
