// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/distribution/Duct.java
// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/liquid/Conduit.java
use super::{
    runtime::{LogisticsBlock, LogisticsState},
    state_refs,
};
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::UnitCombatAccess,
    world::{
        Building, BuildingRef,
        blocks::{autotiler, defense::block_unit_world::resolve_building},
    },
};

/// Tile.nearby(rotation) and Building.nearby(rotation) always move one tile.
pub(super) fn adjacent_position(building: &Building, rotation: i32) -> Option<[i32; 2]> {
    let (dx, dy) = match rotation {
        0 => (1, 0),
        1 => (0, 1),
        2 => (-1, 0),
        3 => (0, -1),
        _ => return None,
    };
    Some([building.tile_x() + dx, building.tile_y() + dy])
}

pub(super) fn adjacent_ref(world: &World, building: &Building, rotation: i32) -> Option<BuildingRef> {
    let [x, y] = adjacent_position(building, rotation)?;
    world.tile(x, y)?.build.clone()
}

/// Building.front/back/left/right use the same distance on both axes.
pub(super) fn side_ref(world: &World, building: &Building, rotation: i32) -> Option<BuildingRef> {
    let distance = world.resolve_block(&building.block).size / 2 + 1;
    let [x, y] = autotiler::direction(rotation);
    let (dx, dy) = (x * distance, y * distance);
    world
        .tile(building.tile_x() + dx, building.tile_y() + dy)
        .and_then(|tile| tile.build.clone())
}

/// Updates the same original subtype body after the shared superclass callback.
/// Neighbour queries use current World coordinates; the receiver never does.
pub fn on_proximity_update(
    world: &mut World,
    receiver: &BuildingRef,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> bool {
    let building = resolve_building(world, access, receiver, None, None);
    let kind = match world.logistics.definition(&building.block).as_deref() {
        Some(LogisticsBlock::Duct(_)) => 0,
        Some(LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_)) => 1,
        Some(LogisticsBlock::Conduit(_) | LogisticsBlock::ArmoredConduit(_)) => 2,
        _ => return false,
    };
    if kind != 1 {
        frame.recache_building(world, building);
    }
    let bits = autotiler::build_blending_ref(world, access, building, building.rotation);
    let next = side_ref(world, building, building.rotation);
    let previous = side_ref(world, building, building.rotation + 2);
    let connected = |reference: &BuildingRef| {
        let other = resolve_building(world, access, reference, None, None);
        other.team == building.team
            && if kind == 2 {
                world.resolve_block(&other.block).has_liquids
            } else {
                world.resolve_block(&other.block).has_items
            }
    };
    let front_connected = next.as_ref().is_some_and(connected);
    let back_connected = previous.as_ref().is_some_and(connected);
    let next_conveyor = if kind == 1 {
        next.as_ref()
            .filter(|reference| {
                let other = resolve_building(world, access, reference, None, None);
                other.team == building.team
                    && matches!(
                        state_refs::state(world, access, reference, None, None),
                        Some(LogisticsState::Conveyor(_))
                    )
            })
            .cloned()
    } else {
        None
    };
    let aligned = next_conveyor.as_ref().is_some_and(|reference| {
        resolve_building(world, access, reference, None, None).rotation == building.rotation
    });
    match state_refs::state_mut(world, access, receiver, None, None).unwrap() {
        LogisticsState::Duct(state) => {
            state.apply_proximity(bits, next, previous, front_connected, back_connected)
        }
        LogisticsState::Conveyor(state) => {
            state.apply_proximity(bits, next, next_conveyor, aligned)
        }
        LogisticsState::Conduit(state) => {
            state.apply_proximity(bits, front_connected, back_connected)
        }
        _ => unreachable!("The original logistics subtype matches its declared block"),
    }
    true
}
