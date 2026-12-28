// Source: core/src/mindustry/world/blocks/distribution/ChainedBuilding.java
use super::{ConveyorBuild, runtime::LogisticsState};
use crate::{
    core::World,
    entities::UnitWorld,
    world::{Building, BuildingRef},
};

/// A building whose next endpoint is used by chained placement.
///
/// ConveyorBuild returns its cached successor while ConduitBuild resolves the
/// adjacent tile at call time, matching the two source implementations.
pub trait ChainedBuilding {
    fn next(&self, world: &World, units: &UnitWorld, receiver: &BuildingRef)
    -> Option<BuildingRef>;
}

impl ChainedBuilding for ConveyorBuild {
    fn next(
        &self,
        _world: &World,
        _units: &UnitWorld,
        _receiver: &BuildingRef,
    ) -> Option<BuildingRef> {
        conveyor_next(self)
    }
}

impl ChainedBuilding for crate::world::blocks::liquid::ConduitBuild {
    fn next(
        &self,
        world: &World,
        units: &UnitWorld,
        receiver: &BuildingRef,
    ) -> Option<BuildingRef> {
        let building = world.resolve_building_ref(units, receiver, None);
        let [x, y] = adjacent_position(building)?;
        let neighbor = world.tile(x, y)?;
        let next = neighbor.build.as_ref()?;
        matches!(state(world, units, next), Some(LogisticsState::Conduit(_))).then(|| next.clone())
    }
}

pub(crate) fn state<'a>(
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

pub(crate) fn is_chained(world: &World, units: &UnitWorld, reference: &BuildingRef) -> bool {
    is_chain_state(state(world, units, reference))
}

fn conveyor_next(building: &ConveyorBuild) -> Option<BuildingRef> {
    building.next_conveyor.clone()
}

fn is_chain_state(state: Option<&LogisticsState>) -> bool {
    matches!(
        state,
        Some(LogisticsState::Conveyor(_) | LogisticsState::Conduit(_))
    )
}

pub(crate) fn next(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
) -> Option<BuildingRef> {
    match state(world, units, reference) {
        Some(LogisticsState::Conveyor(build)) => build.next(world, units, reference),
        Some(LogisticsState::Conduit(build)) => build.next(world, units, reference),
        _ => unreachable!("ChainedBuilding.next requires its actual runtime receiver"),
    }
}

/// Tile.nearby(rotation), in the same east/north/west/south rotation order.
pub(crate) fn adjacent_position(building: &Building) -> Option<[i32; 2]> {
    let (dx, dy) = match building.rotation {
        0 => (1, 0),
        1 => (0, 1),
        2 => (-1, 0),
        3 => (0, -1),
        _ => return None,
    };
    Some([building.tile_x() + dx, building.tile_y() + dy])
}

#[cfg(test)]
mod tests {
    use super::{adjacent_position, conveyor_next, is_chain_state};
    use crate::world::{Block, Building, blocks::distribution::runtime::LogisticsState};

    #[test]
    fn adjacent_position_follows_tile_nearby_rotation_order() {
        let block = Block::new(0, "conduit");
        let mut building = Building::new(&block, 0, (0, 0), 0);
        building.tile = ((7_i32 as i16 as i32) << 16) | (11_i32 as i16 as u16 as i32);
        let expected = [[8, 11], [7, 12], [6, 11], [7, 10]];

        for (rotation, position) in expected.into_iter().enumerate() {
            building.rotation = rotation as i32;
            assert_eq!(adjacent_position(&building), Some(position));
        }
    }

    #[test]
    fn conveyor_next_is_its_cached_endpoint() {
        let mut conveyor = crate::world::blocks::distribution::ConveyorBuild::default();
        let block = Block::new(0, "conveyor");
        let next = Building::new(&block, 0, (0, 0), 0).object_ref();
        conveyor.next_conveyor = Some(next.clone());

        assert_eq!(conveyor_next(&conveyor), Some(next));
    }

    #[test]
    fn only_conduits_and_conveyors_are_chained_buildings() {
        let conveyor =
            LogisticsState::Conveyor(crate::world::blocks::distribution::ConveyorBuild::default());
        let conduit =
            LogisticsState::Conduit(crate::world::blocks::liquid::ConduitBuild::default());
        let router =
            LogisticsState::Router(crate::world::blocks::distribution::RouterBuild::new(1));

        assert!(is_chain_state(Some(&conveyor)));
        assert!(is_chain_state(Some(&conduit)));
        assert!(!is_chain_state(Some(&router)));
        assert!(!is_chain_state(None));
    }
}
