// Source: core/src/mindustry/game/Schematics.java
use super::{GameState, Rules, Schematic, SchematicHandle, Schematics};
use crate::{
    ContentId, EntityId, TeamId,
    arc::math::geom::Point2,
    content::Blocks,
    core::World,
    entities::{UnitWorld, units::build_plan::BuildPlan},
    io::type_io::Object,
    type_::ItemSeq,
    world::{
        Block, TILE_SIZE,
        build::{Build, BuildEnvironment},
        meta::BlockFlag,
    },
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

impl Schematics {
    pub fn rotate(
        input: &SchematicHandle,
        times: i32,
        blocks: &[Block],
        mut block_transform: impl FnMut(ContentId, &Object, &mut dyn FnMut(&mut Point2)) -> Object,
    ) -> SchematicHandle {
        let result = Self::rotate_fallible(input, times, blocks, |block, config, transform| {
            Ok::<Object, std::convert::Infallible>(block_transform(block, config, transform))
        });
        match result {
            Ok(output) => output,
            Err(error) => match error {},
        }
    }

    pub fn rotate_fallible<E>(
        input: &SchematicHandle,
        times: i32,
        blocks: &[Block],
        mut block_transform: impl FnMut(
            ContentId,
            &Object,
            &mut dyn FnMut(&mut Point2),
        ) -> Result<Object, E>,
    ) -> Result<SchematicHandle, E> {
        let mut input = Rc::clone(input);
        let direction = if times > 0 { 1 } else { -1 };
        for _ in 0..times.wrapping_abs() {
            let source = input.borrow();
            let (ox, oy) = (source.width / 2, source.height / 2);
            let mut output = Schematic::new(
                source.tiles.clone(),
                HashMap::new(),
                source.height,
                source.width,
            );
            for tile in &mut output.tiles {
                let mut plan = BuildPlan {
                    block: Some(tile.block),
                    config: Some(Rc::new(tile.config.clone())),
                    ..BuildPlan::default()
                };
                plan.try_point_config(
                    |point| {
                        let (x, y) = (point.x, point.y);
                        if direction >= 0 {
                            point.set(y.wrapping_neg(), x);
                        } else {
                            point.set(y, x.wrapping_neg());
                        }
                    },
                    &mut block_transform,
                )?;
                tile.config = plan.config.unwrap().as_ref().clone();
                let block = &blocks[tile.block as usize];
                let (wx, wy) = (
                    (tile.x as i32 - ox) as f32 * TILE_SIZE + block.offset,
                    (tile.y as i32 - oy) as f32 * TILE_SIZE + block.offset,
                );
                let (wx, wy) = if direction >= 0 { (-wy, wx) } else { (wy, -wx) };
                tile.x = (World::to_tile(wx - block.offset) + ox) as i16;
                tile.y = (World::to_tile(wy - block.offset) + oy) as i16;
                tile.rotation = (tile.rotation as i32 + direction).rem_euclid(4) as i8;
            }
            drop(source);
            input = Rc::new(RefCell::new(output));
        }
        Ok(input)
    }

    pub fn place<E>(
        schematic: &Schematic,
        world: &mut World,
        units: &UnitWorld,
        environment: &BuildEnvironment<'_>,
        x: i32,
        y: i32,
        team: TeamId,
        overwrite: bool,
        mut configure: impl FnMut(&mut World, EntityId, &Object, &Rules) -> Result<(), E>,
    ) -> Result<(), E> {
        let (ox, oy) = (x - schematic.width / 2, y - schematic.height / 2);
        for tile in &schematic.tiles {
            let (x, y) = (tile.x as i32 + ox, tile.y as i32 + oy);
            if world.tile(x, y).is_none()
                || (!overwrite
                    && !Build::valid_place(
                        &environment.context(world, units),
                        tile.block,
                        team,
                        x,
                        y,
                        tile.rotation as i32,
                        true,
                        true,
                    ))
            {
                continue;
            }
            let building = world.set_block(x, y, tile.block, team, tile.rotation as i32);
            if let Some(building) = building {
                configure(world, building, &tile.config, &environment.state.rules)?;
            }
        }
        Ok(())
    }

    pub fn place_loadout<E>(
        schematic: &Schematic,
        world: &mut World,
        state: &mut GameState,
        x: i32,
        y: i32,
        team: TeamId,
        check: bool,
        mut configure: impl FnMut(&mut World, EntityId, &Object, &Rules) -> Result<(), E>,
    ) -> Result<(), E> {
        let core = schematic
            .tiles
            .iter()
            .find(|tile| {
                world.blocks[tile.block as usize]
                    .flags
                    .contains(&BlockFlag::Core)
            })
            .expect("Loadout schematic has no core tile!");
        let (ox, oy) = (x - core.x as i32, y - core.y as i32);
        let mut tiles: Vec<_> = schematic.tiles.iter().collect();
        tiles.sort_by_key(|tile| {
            world.blocks[tile.block as usize]
                .schematic_priority
                .wrapping_neg()
        });
        for tile in tiles {
            let (x, y) = (tile.x as i32 + ox, tile.y as i32 + oy);
            if world.tile(x, y).is_none() {
                continue;
            }
            let block = &world.blocks[tile.block as usize];
            if check && !block.flags.contains(&BlockFlag::Core) {
                let (size, offset) = (block.size, block.size_offset);
                for dx in 0..size {
                    for dy in 0..size {
                        let (wx, wy) = (x + dx + offset, y + dy + offset);
                        if world
                            .tile(wx, wy)
                            .is_some_and(|tile| tile.block != Blocks::AIR)
                        {
                            world.set_block(wx, wy, Blocks::AIR, 0, 0);
                        }
                    }
                }
            }
            if let Some(building) = world.set_block(x, y, tile.block, team, tile.rotation as i32) {
                configure(world, building, &tile.config, &state.rules)?;
                let building = &world.buildings[&building];
                if world.blocks[building.block as usize]
                    .flags
                    .contains(&BlockFlag::Core)
                {
                    state
                        .teams
                        .register_core(building.team, building.tile, &state.rules);
                }
            }
        }
        Ok(())
    }

    /// The loadout and resources are the actual Universe values, not regenerated copies.
    pub fn place_launch_loadout<E>(
        loadout: &SchematicHandle,
        resources: &ItemSeq,
        world: &mut World,
        state: &mut GameState,
        x: i32,
        y: i32,
        configure: impl FnMut(&mut World, EntityId, &Object, &Rules) -> Result<(), E>,
    ) -> Result<(), E> {
        Self::place_loadout(
            &loadout.borrow(),
            world,
            state,
            x,
            y,
            state.rules.default_team,
            true,
            configure,
        )?;
        let building = world
            .build_mut(x, y)
            .expect("No core at loadout coordinates!");
        resources.each(|item, amount| building.items.as_mut().unwrap().add(item, amount));
        Ok(())
    }
}
