// Source: core/src/mindustry/world/blocks/Autotiler.java
use crate::{
    TilePosition,
    core::World,
    world::blocks::distribution::runtime::LogisticsBlock,
    world::blocks::payloads::runtime::PayloadDefinition,
    world::{Block, Building, edges},
};

pub fn direction(rotation: i32) -> [i32; 2] {
    match rotation.rem_euclid(4) {
        0 => [1, 0],
        1 => [0, 1],
        2 => [-1, 0],
        _ => [0, -1],
    }
}
pub fn facing(x: i32, y: i32, rotation: i32, other_x: i32, other_y: i32) -> bool {
    let [dx, dy] = direction(rotation);
    x + dx == other_x && y + dy == other_y
}
pub fn transform_case(number: i32, bits: &mut [i32; 5]) {
    match number {
        0 => bits[0] = 3,
        1 => bits[0] = 4,
        2 => bits[0] = 2,
        3 => {
            bits[0] = 2;
            bits[2] = -1;
        }
        4 => {
            bits[0] = 1;
            bits[2] = -1;
        }
        5 => bits[0] = 1,
        _ => {}
    }
}
pub fn build_blending(world: &World, position: TilePosition, rotation: i32) -> [i32; 5] {
    build_blending_for(world, world.build_at(position).unwrap(), rotation)
}
/// The source Tile receiver may belong to a retained original Building.
/// Only adjacent tile queries address the current World.
pub fn build_blending_for(world: &World, build: &Building, rotation: i32) -> [i32; 5] {
    let mut connects = [false; 4];
    let mut nonsquare = 0;
    for relative in 0..4 {
        let [dx, dy] = direction(rotation - relative as i32);
        if let Some(other) = world.build(build.tile_x() + dx, build.tile_y() + dy) {
            connects[relative] = other.team == build.team && blends(world, build, rotation, other);
            if connects[relative] && !world.resolve_block(&other.block).square_sprite {
                nonsquare |= 1 << relative;
            }
        }
    }
    let number = if connects[2] && connects[1] && connects[3] {
        0
    } else if connects[1] && connects[3] {
        1
    } else if connects[1] && connects[2] {
        2
    } else if connects[3] && connects[2] {
        3
    } else if connects[1] {
        4
    } else if connects[3] {
        5
    } else {
        -1
    };
    let mut bits = [0, 1, 1, 0, nonsquare];
    transform_case(number, &mut bits);
    for (i, &connect) in connects.iter().enumerate() {
        if connect {
            bits[3] |= 1 << i;
        }
    }
    bits
}
/// Original repeated blend evaluation on a retained Tile receiver.
pub fn build_blending_ref(
    world: &World,
    access: &crate::entities::UnitCombatAccess<'_>,
    build: &Building,
    rotation: i32,
) -> [i32; 5] {
    use crate::world::blocks::defense::block_unit_world::resolve_building;
    let connects = |relative| {
        let [dx, dy] = direction(rotation - relative);
        let other = world
            .tile(build.tile_x() + dx, build.tile_y() + dy)
            .and_then(|tile| tile.build.as_ref());
        other.is_some_and(|reference| {
            let other = resolve_building(world, access, reference, None, None);
            let team = world
                .resolve_tile(build.tile_ref())
                .build
                .as_ref()
                .map_or(crate::game::team::DERELICT, |reference| {
                    resolve_building(world, access, reference, None, None).team
                });
            other.team == team && blends(world, build, rotation, other)
        })
    };
    let number = if connects(2) && connects(1) && connects(3) {
        0
    } else if connects(1) && connects(3) {
        1
    } else if connects(1) && connects(2) {
        2
    } else if connects(3) && connects(2) {
        3
    } else if connects(1) {
        4
    } else if connects(3) {
        5
    } else {
        -1
    };
    let mut bits = [0, 1, 1, 0, 0];
    transform_case(number, &mut bits);
    for relative in 0..4 {
        if connects(relative) {
            bits[3] |= 1 << relative;
        }
    }
    for relative in 0..4 {
        if connects(relative) {
            let [dx, dy] = direction(rotation - relative);
            if let Some(reference) = world
                .tile(build.tile_x() + dx, build.tile_y() + dy)
                .and_then(|tile| tile.build.as_ref())
            {
                if !world
                    .resolve_block(&resolve_building(world, access, reference, None, None).block)
                    .square_sprite
                {
                    bits[4] |= 1 << relative;
                }
            }
        }
    }
    bits
}
pub fn rotated_output(world: &World, block: &Block, x: i32, y: i32) -> bool {
    if let Some(rotated) = world.defense.rotated_output(&block.reference(), x, y) {
        return rotated;
    }
    if let Some(handle) = world.payloads.definitions.get(&block.object_id()) {
        if let PayloadDefinition::Unloader(config) = &*handle.borrow() {
            return config.rotated_output(0, 0);
        }
    }
    let logistics = world
        .logistics
        .definitions
        .get(&block.object_id())
        .map(|handle| handle.borrow());
    match logistics.as_deref() {
        Some(LogisticsBlock::StackConveyor(config)) => {
            config.rotated_output(world, ((x as i16 as i32) << 16) | y as i16 as u16 as i32)
        }
        Some(
            LogisticsBlock::DuctRouter(_)
            | LogisticsBlock::StackRouter(_)
            | LogisticsBlock::HeaterGenerator(_)
            | LogisticsBlock::OverflowDuct(_),
        ) => false,
        _ => block.rotate,
    }
}
pub fn rotated_output_to(
    world: &World,
    block: &Block,
    x: i32,
    y: i32,
    destination: &crate::world::Tile,
) -> bool {
    if let Some(rotated) =
        crate::world::blocks::production::runtime::ProductionRuntime::rotated_output_to(
            world,
            block,
            x,
            y,
            destination,
        )
    {
        return rotated;
    }
    rotated_output(world, block, x, y)
}
pub fn outputs_items(world: &World, block: &Block) -> bool {
    if let Some(outputs) = world.cargo.outputs_items(block) {
        return outputs;
    }
    if let Some(outputs) = world.production.outputs_items(&block.reference()) {
        return outputs;
    }
    if let Some(outputs) = world.defense.outputs_items(&block.reference()) {
        return outputs;
    }
    let payload = world
        .payloads
        .definitions
        .get(&block.object_id())
        .map(|handle| handle.borrow());
    match payload.as_deref() {
        Some(PayloadDefinition::Units(config)) => return config.outputs_items(block),
        Some(PayloadDefinition::Loader(config)) => return config.outputs_items(),
        Some(PayloadDefinition::Unloader(config)) => return config.outputs_items(),
        _ => {}
    }
    let logistics = world
        .logistics
        .definitions
        .get(&block.object_id())
        .map(|handle| handle.borrow());
    match logistics.as_deref() {
        Some(definition) if definition.power_generator().is_some() => false,
        Some(LogisticsBlock::Storage(_) | LogisticsBlock::Core(_)) => false,
        Some(LogisticsBlock::Accelerator(config)) => config.outputs_items(),
        Some(LogisticsBlock::LaunchPad(config)) => config.outputs_items(),
        Some(LogisticsBlock::LandingPad(config)) => config.outputs_items(),
        Some(LogisticsBlock::ItemSource(config)) => config.outputs_items(),
        Some(
            LogisticsBlock::Sorter(_)
            | LogisticsBlock::OverflowGate(_)
            | LogisticsBlock::Junction(_)
            | LogisticsBlock::DuctJunction(_),
        ) => true,
        _ => block.has_items,
    }
}
pub fn looking_at(world: &World, source: &Building, rotation: i32, other: &Building) -> bool {
    edges::get_facing_edge(
        &world.tiles,
        world.resolve_block(&other.block).size,
        other.tile_x(),
        other.tile_y(),
        source.tile_x(),
        source.tile_y(),
    )
    .is_some_and(|edge| {
        facing(
            source.tile_x(),
            source.tile_y(),
            rotation,
            edge.x as i32,
            edge.y as i32,
        )
    })
}
pub fn looking_at_either(
    world: &World,
    source: &Building,
    rotation: i32,
    other: &Building,
) -> bool {
    facing(
        source.tile_x(),
        source.tile_y(),
        rotation,
        other.tile_x(),
        other.tile_y(),
    ) || !rotated_output_to(
        world,
        world.resolve_block(&other.block),
        other.tile_x(),
        other.tile_y(),
        world.resolve_tile(source.tile_ref()),
    ) || facing(
        other.tile_x(),
        other.tile_y(),
        other.rotation,
        source.tile_x(),
        source.tile_y(),
    )
}
pub fn blends_armored(
    world: &World,
    source: &Building,
    rotation: i32,
    other: &Building,
    rotated_kind: bool,
) -> bool {
    let rotated = rotated_output_to(
        world,
        world.resolve_block(&other.block),
        other.tile_x(),
        other.tile_y(),
        world.resolve_tile(source.tile_ref()),
    );
    facing(
        source.tile_x(),
        source.tile_y(),
        rotation,
        other.tile_x(),
        other.tile_y(),
    ) || (!rotated
        && edges::get_facing_edge(
            &world.tiles,
            world.resolve_block(&other.block).size,
            other.tile_x(),
            other.tile_y(),
            source.tile_x(),
            source.tile_y(),
        )
        .is_some_and(|edge| edge.relative_to(source.tile_x(), source.tile_y()) as i32 == rotation))
        || (rotated_kind
            && rotated
            && facing(
                other.tile_x(),
                other.tile_y(),
                other.rotation,
                source.tile_x(),
                source.tile_y(),
            ))
}
pub fn blends(world: &World, source: &Building, rotation: i32, other: &Building) -> bool {
    let block = world.resolve_block(&other.block);
    let other_definition = world
        .logistics
        .definitions
        .get(&other.block.object_id())
        .map(|handle| handle.borrow());
    let source_definition = world
        .logistics
        .definitions
        .get(&source.block.object_id())
        .map(|handle| handle.borrow());
    match source_definition.as_deref() {
        Some(LogisticsBlock::StackConveyor(config)) => {
            let super::distribution::runtime::LogisticsState::StackConveyor(state) = world
                .logistics
                .states
                .get_ref(&source.object_ref())
                .unwrap()
            else {
                unreachable!("StackConveyor owns StackConveyorBuild");
            };
            config.blends(world, source, rotation, other, state.state)
        }
        Some(LogisticsBlock::Conveyor(_)) => {
            (outputs_items(world, block)
                || (looking_at(world, source, rotation, other) && block.has_items))
                && looking_at_either(world, source, rotation, other)
        }
        Some(LogisticsBlock::ArmoredConveyor(_)) => {
            (outputs_items(world, block)
                && blends_armored(
                    world,
                    source,
                    rotation,
                    other,
                    matches!(
                        other_definition.as_deref(),
                        Some(LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_))
                    ),
                ))
                || (looking_at(world, source, rotation, other) && block.has_items)
        }
        Some(LogisticsBlock::Duct(config)) => {
            if config.armored {
                (outputs_items(world, block)
                    && blends_armored(world, source, rotation, other, block.is_duct))
                    || (looking_at(world, source, rotation, other) && block.has_items)
            } else {
                (outputs_items(world, block)
                    || (looking_at(world, source, rotation, other) && block.has_items))
                    && looking_at_either(world, source, rotation, other)
            }
        }
        Some(LogisticsBlock::Conduit(_)) => {
            block.has_liquids
                && (block.outputs_liquid || looking_at(world, source, rotation, other))
                && looking_at_either(world, source, rotation, other)
        }
        Some(LogisticsBlock::ArmoredConduit(_)) => {
            (block.outputs_liquid && blends_armored(world, source, rotation, other, true))
                || (looking_at(world, source, rotation, other) && block.has_liquids)
                || matches!(
                    other_definition.as_deref(),
                    Some(LogisticsBlock::LiquidJunction)
                )
        }
        _ => false,
    }
}
