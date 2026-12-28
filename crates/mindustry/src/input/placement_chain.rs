// Sources: Conveyor.ConveyorBuild.next(), Conduit.ConduitBuild.next(), Tile.nearby(int).
use crate::{
    core::World,
    entities::UnitWorld,
    world::{BuildingRef, blocks::distribution::chained_building},
};

/// The original ChainedBuilding interface is implemented by ConveyorBuild and
/// ConduitBuild, including their armored subclasses. Duct/StackConveyor do not
/// implement that interface.
pub fn is_chained(world: &World, units: &UnitWorld, reference: &BuildingRef) -> bool {
    chained_building::is_chained(world, units, reference)
}

/// Calls next() on the original ChainedBuilding receiver. A conveyor retains
/// its cached nextc; a conduit resolves the current occupant next to its own
/// original Tile. Neither path substitutes a building sharing a network ID.
pub fn next(world: &World, units: &UnitWorld, reference: &BuildingRef) -> Option<BuildingRef> {
    chained_building::next(world, units, reference)
}
