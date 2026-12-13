// Source: core/src/mindustry/world/blocks/power/PowerDiode.java (setBars/bar)
// Source: core/src/mindustry/entities/comp/BuildingComp.java (front/back)
use crate::{
    core::World,
    entities::UnitWorld,
    graphics::Pal,
    ui::{Bundle, bar::Bar},
    world::{Block, Building, blocks::autotiler},
};

#[derive(Clone, Copy, Debug)]
pub(super) enum Side {
    Back,
    Front,
}

pub(super) fn sample(
    side: Side,
    world: &World,
    units: &UnitWorld,
    building: &Building,
    block: &Block,
    bundle: &Bundle,
) -> Bar {
    let name = match side {
        Side::Back => "bar.input",
        Side::Front => "bar.output",
    };
    // String/Color overload: no initial clamp or division-by-zero rewrite.
    Bar::new(
        bundle.get(name).unwrap(),
        Pal::POWER_BAR,
        fraction(side, world, units, building, block),
    )
}

/// The original Floatp captures the diode, not its neighbor or graph. Labels
/// are not resolved again when the existing Bar actor draws this fraction.
pub(super) fn fraction(
    side: Side,
    world: &World,
    units: &UnitWorld,
    building: &Building,
    block: &Block,
) -> f32 {
    let direction = match side {
        Side::Back => building.rotation + 2,
        Side::Front => building.rotation,
    };
    let distance = block.size / 2 + 1;
    let [dx, dy] = autotiler::direction(direction);
    let tile = building.tile_ref();
    // Building.front/back read coordinates of this original Tile, then the
    // current world's neighbor. Never re-resolve the receiver by its old ID.
    let neighbor = world
        .tile(tile.x() + dx * distance, tile.y() + dy * distance)
        .and_then(|tile| tile.build.as_ref());
    match neighbor {
        Some(reference) => {
            let other = world.resolve_building_ref(units, reference, None);
            if world.resolve_block(&other.block).has_power {
                let graph = world.power_graph(other.power.as_ref().unwrap().graph);
                graph.last_power_stored()
                    / graph.total_battery_capacity_with(
                        |reference| world.resolve_building_ref(units, reference, None),
                        |reference| world.resolve_block(reference),
                    )
            } else {
                // This is PowerDiode.bar's original non-power-neighbor branch.
                0.0
            }
        }
        None => 0.0,
    }
}
