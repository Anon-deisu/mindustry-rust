// Source: core/src/mindustry/world/blocks/Autotiler.java
// Source: core/src/mindustry/input/InputHandler.java (QueryEachable)
// Source: core/src/mindustry/game/Schematics.java (getBuffer's BuildPlan.tile)
// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/ArmoredConveyor.java
// Source: core/src/mindustry/world/blocks/distribution/Duct.java
// Source: core/src/mindustry/world/blocks/distribution/StackConveyor.java
// Source: core/src/mindustry/world/blocks/liquid/Conduit.java
// Source: core/src/mindustry/world/blocks/liquid/ArmoredConduit.java
//! BuildPlan-side autotiling. Plans are the ordered fallback sequence of the
//! source QueryEachable, not instantiated buildings or simulation snapshots.
use super::{
    autotiler,
    distribution::{StackConveyorState, runtime::LogisticsBlock},
};
use crate::{
    core::World,
    entities::units::BuildPlan,
    game::team::DERELICT,
    world::{Block, Building, Tile, edges},
};

/// The plan must be the actual member of `plans`, preserving Java's reference
/// comparison when excluding itself. Later overlapping plans replace earlier
/// directionals, exactly as QueryEachable(null, plans)'s fallback scan does.
pub fn get_tiling(world: &World, plan: &BuildPlan, plans: &[&BuildPlan]) -> Option<[i32; 5]> {
    let preview_tile;
    let tile = if plan.world_context {
        plan.tile(world)?
    } else {
        // Schematics.getBuffer overrides BuildPlan.tile(), updating the shorts
        // on Vars.emptyTile. The real tile at these coordinates is not used.
        preview_tile = Tile::new(plan.x, plan.y, world.block_ref(crate::content::Blocks::AIR));
        &preview_tile
    };
    let mut directionals = [None; 4];
    for &other in plans {
        if other.breaking || std::ptr::eq(plan, other) {
            continue;
        }
        let block = world.resolve_block(other.block.as_ref().unwrap());
        for (direction, directional) in directionals.iter_mut().enumerate() {
            let [dx, dy] = autotiler::direction(direction as i32);
            let x = plan.x + dx;
            let y = plan.y + dy;
            if x >= other.x - (block.size - 1) / 2
                && x <= other.x + block.size / 2
                && y >= other.y - (block.size - 1) / 2
                && y <= other.y + block.size / 2
            {
                *directional = Some(other);
            }
        }
    }
    let block = world.resolve_block(plan.block.as_ref().unwrap());
    let connects = |relative| {
        blends_direction(
            world,
            block,
            tile,
            plan.rotation,
            &directionals,
            relative,
            plan.world_context,
        )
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
    autotiler::transform_case(number, &mut bits);
    for relative in 0..4 {
        if connects(relative) {
            bits[3] |= 1 << relative;
        }
    }
    for relative in 0..4 {
        let [dx, dy] = autotiler::direction(plan.rotation - relative);
        // Source does this lookup even for the schematic's emptyTile and even
        // when worldContext is false; it is not the world-blending branch.
        if connects(relative)
            && world
                .build(tile.x as i32 + dx, tile.y as i32 + dy)
                .is_some_and(|other| !world.resolve_block(&other.block).square_sprite)
        {
            bits[4] |= 1 << relative;
        }
    }
    Some(bits)
}

fn blends_direction(
    world: &World,
    block: &Block,
    tile: &Tile,
    rotation: i32,
    directionals: &[Option<&BuildPlan>; 4],
    direction: i32,
    check_world: bool,
) -> bool {
    let real_direction = (rotation - direction).rem_euclid(4);
    if let Some(other) = directionals[real_direction as usize] {
        if blends(
            world,
            block,
            tile,
            rotation,
            other.x,
            other.y,
            other.rotation,
            world.resolve_block(other.block.as_ref().unwrap()),
        ) {
            return true;
        }
    }
    if !check_world {
        return false;
    }
    let [dx, dy] = autotiler::direction(real_direction);
    let team = tile
        .build_id()
        .map_or(DERELICT, |id| world.buildings[&id].team);
    world
        .build(tile.x as i32 + dx, tile.y as i32 + dy)
        .is_some_and(|other| {
            other.team == team
                && blends(
                    world,
                    block,
                    tile,
                    rotation,
                    other.tile_x(),
                    other.tile_y(),
                    other.rotation,
                    world.resolve_block(&other.block),
                )
        })
}

/// The source blend overload takes a Tile and another block's coordinates; no
/// Building is manufactured for a pending plan. Shared runtime direction,
/// output-property, facing, and transform-case implementations are reused.
fn blends(
    world: &World,
    block: &Block,
    tile: &Tile,
    rotation: i32,
    other_x: i32,
    other_y: i32,
    other_rotation: i32,
    other_block: &Block,
) -> bool {
    let view = BlendView {
        world,
        tile,
        rotation,
        other_x,
        other_y,
        other_rotation,
        other_block,
    };
    let outputs_items = || autotiler::outputs_items(world, other_block);
    let other_definition = world
        .logistics
        .definitions
        .get(&other_block.object_id())
        .map(|handle| handle.borrow());
    let definition = world
        .logistics
        .definitions
        .get(&block.object_id())
        .map(|handle| handle.borrow());
    match definition.as_deref() {
        Some(LogisticsBlock::Conveyor(_)) => {
            (outputs_items() || (view.looking_at() && other_block.has_items))
                && view.looking_at_either()
        }
        Some(LogisticsBlock::ArmoredConveyor(_)) => {
            (outputs_items()
                && view.blends_armored(matches!(
                    other_definition.as_deref(),
                    Some(LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_))
                )))
                || (view.looking_at() && other_block.has_items)
        }
        Some(LogisticsBlock::Duct(config)) => {
            if config.armored {
                (outputs_items() && view.blends_armored(other_block.is_duct))
                    || (view.looking_at() && other_block.has_items)
            } else {
                (outputs_items() || (view.looking_at() && other_block.has_items))
                    && view.looking_at_either()
            }
        }
        Some(LogisticsBlock::Conduit(_)) => {
            other_block.has_liquids
                && (other_block.outputs_liquid || view.looking_at())
                && view.looking_at_either()
        }
        Some(LogisticsBlock::ArmoredConduit(_)) => {
            (other_block.outputs_liquid && view.blends_armored(true))
                || (view.looking_at() && other_block.has_liquids)
                || matches!(
                    other_definition.as_deref(),
                    Some(LogisticsBlock::LiquidJunction)
                )
        }
        Some(LogisticsBlock::StackConveyor(config)) => {
            let other_stack = matches!(
                other_definition.as_deref(),
                Some(LogisticsBlock::StackConveyor(_))
            );
            if let Some(state) = tile
                .build_id()
                .and_then(|id| stack_state(world, &world.buildings[&id]))
            {
                if state == StackConveyorState::Load {
                    return outputs_items() && view.looking_at_either();
                }
                if state == StackConveyorState::Unload && !config.output_router {
                    return other_block.accepts_items
                        && (!other_block.no_side_blend || view.looking_at_either())
                        && (view.not_looking_at() || (other_stack && view.other_faces_source()))
                        && !world
                            .build(other_x, other_y)
                            .and_then(|other| stack_state(world, other))
                            .is_some_and(|state| state == StackConveyorState::Unload)
                        && !world
                            .build(other_x, other_y)
                            .and_then(|other| stack_state(world, other))
                            .is_some_and(|state| {
                                state == StackConveyorState::Move && !view.other_faces_source()
                            });
                }
            }
            outputs_items() && view.blends_armored(true) && other_stack
        }
        _ => unreachable!("Only Autotiler block subclasses request plan tiling"),
    }
}

fn stack_state(world: &World, building: &Building) -> Option<StackConveyorState> {
    use super::distribution::runtime::LogisticsState;
    match world.logistics.states.get(&building.tile) {
        Some(LogisticsState::StackConveyor(state)) => Some(state.state),
        _ => None,
    }
}

struct BlendView<'a> {
    world: &'a World,
    tile: &'a Tile,
    rotation: i32,
    other_x: i32,
    other_y: i32,
    other_rotation: i32,
    other_block: &'a Block,
}

impl BlendView<'_> {
    fn source_faces_other(&self) -> bool {
        autotiler::facing(
            self.tile.x as i32,
            self.tile.y as i32,
            self.rotation,
            self.other_x,
            self.other_y,
        )
    }

    fn other_faces_source(&self) -> bool {
        autotiler::facing(
            self.other_x,
            self.other_y,
            self.other_rotation,
            self.tile.x as i32,
            self.tile.y as i32,
        )
    }

    fn rotated_output(&self) -> bool {
        autotiler::rotated_output_to(
            self.world,
            self.other_block,
            self.other_x,
            self.other_y,
            self.tile,
        )
    }

    fn facing_edge(&self) -> Option<&Tile> {
        edges::get_facing_edge(
            &self.world.tiles,
            self.other_block.size,
            self.other_x,
            self.other_y,
            self.tile.x as i32,
            self.tile.y as i32,
        )
    }

    fn looking_at(&self) -> bool {
        self.facing_edge().is_some_and(|edge| {
            autotiler::facing(
                self.tile.x as i32,
                self.tile.y as i32,
                self.rotation,
                edge.x as i32,
                edge.y as i32,
            )
        })
    }

    fn looking_at_either(&self) -> bool {
        self.source_faces_other() || !self.rotated_output() || self.other_faces_source()
    }

    fn not_looking_at(&self) -> bool {
        !(self.rotated_output() && self.other_faces_source())
    }

    fn blends_armored(&self, rotated_kind: bool) -> bool {
        self.source_faces_other()
            || (!self.rotated_output()
                && self.facing_edge().is_some_and(|edge| {
                    edge.relative_to(self.tile.x as i32, self.tile.y as i32) as i32 == self.rotation
                }))
            || (rotated_kind && self.rotated_output() && self.other_faces_source())
    }
}
