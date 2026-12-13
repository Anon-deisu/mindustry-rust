// Sources: Conveyor.ConveyorBuild.next(), Conduit.ConduitBuild.next(), Tile.nearby(int).
use crate::{
    core::World,
    entities::UnitWorld,
    world::{BuildingRef, blocks::distribution::runtime::LogisticsState},
};

fn state<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
) -> Option<&'a LogisticsState> {
    world.logistics.states.get_ref(reference).or_else(|| {
        world
            .building_ref_parts(units)
            .find_payload(reference)
            .and_then(|payload| payload.logistics.as_deref())
    })
}

/// The original ChainedBuilding interface is implemented by ConveyorBuild and
/// ConduitBuild, including their armored subclasses. Duct/StackConveyor do not
/// implement that interface.
pub fn is_chained(world: &World, units: &UnitWorld, reference: &BuildingRef) -> bool {
    matches!(
        state(world, units, reference),
        Some(LogisticsState::Conveyor(_) | LogisticsState::Conduit(_))
    )
}

/// Calls next() on the original ChainedBuilding receiver. A conveyor retains
/// its cached nextc; a conduit resolves the current occupant next to its own
/// original Tile. Neither path substitutes a building sharing a network ID.
pub fn next(world: &World, units: &UnitWorld, reference: &BuildingRef) -> Option<BuildingRef> {
    match state(world, units, reference) {
        Some(LogisticsState::Conveyor(conveyor)) => conveyor.next_conveyor.clone(),
        Some(LogisticsState::Conduit(_)) => {
            let building = world.resolve_building_ref(units, reference, None);
            let tile = building.tile_ref();
            let neighbor = match building.rotation {
                0 => world.tile(tile.x() + 1, tile.y()),
                1 => world.tile(tile.x(), tile.y() + 1),
                2 => world.tile(tile.x() - 1, tile.y()),
                3 => world.tile(tile.x(), tile.y() - 1),
                _ => None,
            }?;
            let next = neighbor.build.as_ref()?;
            matches!(state(world, units, next), Some(LogisticsState::Conduit(_)))
                .then(|| next.clone())
        }
        _ => unreachable!("ChainedBuilding.next requires its actual runtime receiver"),
    }
}
