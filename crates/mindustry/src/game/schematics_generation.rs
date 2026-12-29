// Source: core/src/mindustry/game/Schematics.java
use super::{Schematic, SchematicHandle, Schematics};
use crate::{
    EntityId, TeamId,
    content::Blocks,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess, units::build_plan::BuildPlan},
    io::type_io::Object,
    world::{TILE_SIZE, build::Build},
};
use std::{cell::RefCell, rc::Rc};

impl Schematics {
    pub fn rotate(
        input: &SchematicHandle,
        times: i32,
        world: &World,
    ) -> std::io::Result<SchematicHandle> {
        let mut input = Rc::clone(input);
        let direction = if times > 0 { 1 } else { -1 };
        for _ in 0..times.wrapping_abs() {
            let source = input.borrow();
            let (ox, oy) = (source.width / 2, source.height / 2);
            let mut output = Schematic::new(
                source.tiles.clone(),
                Default::default(),
                source.height,
                source.width,
            );
            for tile in &mut output.tiles {
                if let Some(config) = &tile.config {
                    tile.config = Some(BuildPlan::point_config_shared(
                        world,
                        &tile.block,
                        config,
                        |point| {
                            let (x, y) = (point.x, point.y);
                            if direction >= 0 {
                                point.set(y.wrapping_neg(), x);
                            } else {
                                point.set(y, x.wrapping_neg());
                            }
                        },
                    )?);
                }
                let block = world.resolve_block(&tile.block);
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

    pub fn place<E: From<std::io::Error>>(
        schematic: &Schematic,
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
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
            EntityId,
            &Object,
        ) -> Result<(), E>,
    ) -> Result<(), E> {
        let (ox, oy) = (x - schematic.width / 2, y - schematic.height / 2);
        for tile in &schematic.tiles {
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
            let building = world.set_block_ref(
                x,
                y,
                tile.block.clone(),
                team,
                tile.rotation as i32,
                combat,
                access,
                frame,
            )?;
            if let Some(building) = building {
                configure(world, combat, access, frame, building, tile.config_value())?;
            }
        }
        Ok(())
    }

    pub fn place_loadout<E: From<std::io::Error>>(
        schematic: &Schematic,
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
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
            EntityId,
            &Object,
        ) -> Result<(), E>,
    ) -> Result<(), E> {
        let core = schematic
            .core_tile(&world.blocks)
            .expect("Loadout schematic has no core tile!");
        let (ox, oy) = (x - core.x as i32, y - core.y as i32);
        let mut tiles: Vec<_> = schematic.tiles.iter().collect();
        tiles.sort_by_key(|tile| {
            world
                .resolve_block(&tile.block)
                .schematic_priority
                .wrapping_neg()
        });
        for tile in tiles {
            let (x, y) = (tile.x as i32 + ox, tile.y as i32 + oy);
            if world.tile(x, y).is_none() {
                continue;
            }
            let block = world.resolve_block(&tile.block);
            if check && !Schematic::is_core(block) {
                let (size, offset) = (block.size, block.size_offset);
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
            if let Some(building) = world.set_block_ref(
                x,
                y,
                tile.block.clone(),
                team,
                tile.rotation as i32,
                combat,
                access,
                frame,
            )? {
                configure(world, combat, access, frame, building, tile.config_value())?;
            }
            // Map generation defers proximity updates. A freshly configured
            // CoreBuild must already be visible to the next loadout and team.
            if let Some(core) = world.build(x, y)
                && Schematic::is_core(world.resolve_block(&core.block))
            {
                frame
                    .state
                    .teams
                    .register_core(core.team, core.object_ref(), &frame.state.rules);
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
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
            EntityId,
            &Object,
        ) -> Result<(), E>,
    ) -> Result<(), E> {
        Self::place_loadout(
            &loadout.borrow(),
            world,
            combat,
            access,
            frame,
            x,
            y,
            frame.state.rules.default_team,
            true,
            configure,
        )?;
        let building = world
            .build_mut(x, y)
            .expect("No core at loadout coordinates!");
        let resources = frame
            .services
            .universe
            .get_launch_resources(frame.services.settings, frame.services.registry)
            .map_err(std::io::Error::other)?;
        resources.each(|item, amount| building.items.as_mut().unwrap().add(item, amount));
        Ok(())
    }
}
