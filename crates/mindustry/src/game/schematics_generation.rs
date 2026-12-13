// Source: core/src/mindustry/game/Schematics.java
use super::{Schematic, SchematicHandle, Schematics};
use crate::{
    EntityId, TeamId,
    arc::math::geom::Point2,
    content::Blocks,
    ctype::ContentRef,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess, units::build_plan::BuildPlan},
    io::type_io::Object,
    world::{BlockStore, TILE_SIZE, build::Build, meta::BlockFlag},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

impl Schematics {
    pub fn rotate(
        input: &SchematicHandle,
        times: i32,
        blocks: &BlockStore,
        mut block_transform: impl FnMut(&ContentRef, &Object, &mut dyn FnMut(&mut Point2)) -> Object,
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
        blocks: &BlockStore,
        mut block_transform: impl FnMut(
            &ContentRef,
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
                source.tiles.borrow().iter().map(|tile| tile.borrow().copy()).collect(),
                HashMap::new(),
                source.height,
                source.width,
            );
            drop(source);
            for tile in output.tiles.borrow().iter() {
                let mut tile = tile.borrow_mut();
                let mut plan = BuildPlan {
                    block: Some(tile.block.clone()),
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
                let block = blocks.resolve(&tile.block);
                let (wx, wy) = (
                    (tile.x as i32 - ox) as f32 * TILE_SIZE + block.offset,
                    (tile.y as i32 - oy) as f32 * TILE_SIZE + block.offset,
                );
                let (wx, wy) = if direction >= 0 { (-wy, wx) } else { (wy, -wx) };
                tile.x = (World::to_tile(wx - block.offset) + ox) as i16;
                tile.y = (World::to_tile(wy - block.offset) + oy) as i16;
                tile.rotation = (tile.rotation as i32 + direction).rem_euclid(4) as i8;
            }
            input = Rc::new(RefCell::new(output));
        }
        Ok(input)
    }

    pub fn place<E: From<std::io::Error>>(
        schematic: &SchematicHandle,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        x: i32,
        y: i32,
        team: TeamId,
        overwrite: bool,
        mut configure: impl FnMut(
            &mut World,
            EntityId,
            &Object,
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
        ) -> Result<(), E>,
    ) -> Result<(), E> {
        let (ox, oy, tiles) = {
            let schematic = schematic.borrow();
            (x - schematic.width / 2, y - schematic.height / 2, schematic.tiles.clone())
        };
        let mut tile_index = 0;
        while tile_index < tiles.len() {
            let reference = tiles.get(tile_index);
            tile_index += 1;
            let tile = reference.borrow();
            let (x, y) = (tile.x as i32 + ox, tile.y as i32 + oy);
            let visibility = crate::core::logic::frame_build_visibility(world, frame);
            let environment =
                crate::core::logic::frame_build_environment(world, frame, &visibility);
            if world.tile(x, y).is_none()
                || (!overwrite
                    && !Build::valid_place(
                        &environment.context(world, access.world),
                        &tile.block,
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
            let block = tile.block.clone();
            let rotation = tile.rotation;
            drop(tile);
            let building = world.set_block_ref(
                x,
                y,
                block,
                team,
                rotation as i32,
                combat,
                access,
                frame,
            )?;
            if let Some(building) = building {
                let config = reference.borrow().config.clone();
                configure(world, building, &config, combat, access, frame)?;
            }
        }
        Ok(())
    }

    pub fn place_loadout<E: From<std::io::Error>>(
        schematic: &SchematicHandle,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        x: i32,
        y: i32,
        team: TeamId,
        check: bool,
        mut configure: impl FnMut(
            &mut World,
            EntityId,
            &Object,
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
        ) -> Result<(), E>,
    ) -> Result<(), E> {
        let source_tiles = schematic.borrow().tiles.clone();
        let core = source_tiles
            .borrow()
            .iter()
            .find(|tile| {
                world.resolve_block(&tile.borrow().block)
                    .flags
                    .contains(&BlockFlag::Core)
            })
            .cloned()
            .expect("Loadout schematic has no core tile!");
        let (ox, oy) = {
            let core = core.borrow();
            (x - core.x as i32, y - core.y as i32)
        };
        // Java explicitly copies this Seq before sorting; its Stiles stay shared.
        let mut tiles = source_tiles.borrow().clone();
        tiles.sort_by_key(|tile| {
            world.resolve_block(&tile.borrow().block)
                .schematic_priority
                .wrapping_neg()
        });
        for reference in tiles {
            let tile = reference.borrow();
            let (x, y) = (tile.x as i32 + ox, tile.y as i32 + oy);
            if world.tile(x, y).is_none() {
                continue;
            }
            let block = world.resolve_block(&tile.block);
            let (is_core, size, offset) = (
                block.flags.contains(&BlockFlag::Core), block.size, block.size_offset,
            );
            drop(tile);
            if check && !is_core {
                for dx in 0..size {
                    for dy in 0..size {
                        let (wx, wy) = (x + dx + offset, y + dy + offset);
                        if world
                            .tile(wx, wy)
                            .is_some_and(|tile| tile.block != world.block_ref(Blocks::AIR))
                        {
                            world.set_block(wx, wy, Blocks::AIR, 0, 0, combat, access, frame)?;
                        }
                    }
                }
            }
            let (block, rotation) = {
                let tile = reference.borrow();
                (tile.block.clone(), tile.rotation)
            };
            if let Some(building) = world.set_block_ref(
                x,
                y,
                block,
                team,
                rotation as i32,
                combat,
                access,
                frame,
            )? {
                let config = reference.borrow().config.clone();
                configure(world, building, &config, combat, access, frame)?;
            }
        }
        Ok(())
    }

    /// The loadout and resources are the actual Universe values, not regenerated copies.
    pub fn place_launch_loadout<E: From<std::io::Error>>(
        loadout: &SchematicHandle,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        x: i32,
        y: i32,
        configure: impl FnMut(
            &mut World,
            EntityId,
            &Object,
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
        ) -> Result<(), E>,
    ) -> Result<(), E> {
        let team = frame.state.rules.borrow().default_team;
        Self::place_loadout(
            loadout,
            world,
            combat,
            access,
            frame,
            x,
            y,
            team,
            true,
            configure,
        )?;
        let mut storage = world
            .build(x, y)
            .expect("No core at loadout coordinates!")
            .items.as_ref().unwrap().share();
        let resources = frame
            .services
            .universe
            .get_launch_resources(frame.services.settings, &world.items)
            .map_err(std::io::Error::other)?;
        resources.each(&world.items, |item, amount| storage.add(&item, amount));
        Ok(())
    }
}
