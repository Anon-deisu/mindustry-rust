// Source: core/src/mindustry/maps/generators/BasicGenerator.java
use crate::{
    ai::Astar,
    arc::math::{Mathf, Rand, geom::Geometry},
    content::Blocks,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess},
    world::{Tile, TileGen},
};

/// In-place generation passes over the canonical world's tile grid. Noise is
/// supplied by the concrete generator, preserving its spherical projection.
pub struct BasicGenerator;

use std::io;

impl BasicGenerator {
    // Blocks.air is an original object, not whichever block now occupies slot 0.
    fn builtin_air(world: &World) -> ContentRef {
        world.processors.registry.block_builtin_reference(Blocks::AIR)
    }

    pub fn pass(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        random: &mut Rand,
        mut action: impl FnMut(&mut World, &mut Rand, i32, i32, &mut TileGen),
    ) -> io::Result<()> {
        Self::pass_with_context(
            world,
            combat,
            access,
            frame,
            random,
            |world, random, x, y, output, _, _, _| {
                action(world, random, x, y, output);
                Ok(())
            },
        )
    }

    pub fn pass_with_context(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        random: &mut Rand,
        mut action: impl FnMut(
            &mut World,
            &mut Rand,
            i32,
            i32,
            &mut TileGen,
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
        ) -> io::Result<()>,
    ) -> io::Result<()> {
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            let (x, y) = (tile.x as i32, tile.y as i32);
            let original_tile = tile.object_ref();
            let mut output = TileGen {
                floor: tile.floor.clone(),
                block: tile.block.clone(),
                overlay: tile.overlay.clone(),
            };
            action(world, random, x, y, &mut output, combat, access, frame)?;
            world.set_floor_on_tile(&original_tile, output.floor, access, combat, frame, None)?;
            if output.block != world.resolve_tile(&original_tile).block {
                world.set_block_on_tile(
                    &original_tile,
                    output.block,
                    crate::game::team::DERELICT,
                    0,
                    combat,
                    access,
                    frame,
                    None,
                )?;
            }
            world.set_overlay_on_tile(&original_tile, output.overlay, access, combat, frame, None)?;
        }
        Ok(())
    }

    pub fn each(width: i32, height: i32, mut action: impl FnMut(i32, i32)) {
        for x in 0..width {
            for y in 0..height {
                action(x, y);
            }
        }
    }

    pub fn median(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        radius: i32,
        percentile: f64,
        target_floor: Option<&ContentRef>,
    ) -> io::Result<()> {
        let (width, height) = (world.width(), world.height());
        let mut blocks = vec![0; world.tiles.array.len()];
        let mut floors = vec![0; blocks.len()];
        for x in 0..width {
            for y in 0..height {
                if target_floor.is_some_and(|floor| &world.tiles.getn(x, y).floor != floor) {
                    continue;
                }
                let mut neighbors_floor = Vec::new();
                let mut neighbors_block = Vec::new();
                Geometry::circle_bounded(x, y, width, height, radius, |cx, cy| {
                    neighbors_floor.push(world.resolve_block(&world.tiles.getn(cx, cy).floor).id());
                    neighbors_block.push(world.resolve_block(&world.tiles.getn(cx, cy).block).id());
                });
                neighbors_floor.sort_unstable();
                neighbors_block.sort_unstable();
                let floor_index = ((neighbors_floor.len() as f64 * percentile) as i32)
                    .clamp(0, neighbors_floor.len() as i32 - 1)
                    as usize;
                let block_index = ((neighbors_block.len() as f64 * percentile) as i32)
                    .clamp(0, neighbors_block.len() as i32 - 1)
                    as usize;
                floors[(x + y * width) as usize] = neighbors_floor[floor_index];
                blocks[(x + y * width) as usize] = neighbors_block[block_index];
            }
        }
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if target_floor.is_some_and(|floor| &tile.floor != floor) {
                continue;
            }
            let original_tile = tile.object_ref();
            let overlay = tile.overlay.clone();
            // The source intentionally stores short IDs in this median buffer.
            // Bind the selected content at its original pass boundary.
            let block = world.block_ref(blocks[index]);
            let floor = world.block_ref(floors[index]);
            world.set_floor_on_tile(&original_tile, floor, access, combat, frame, None)?;
            if world.resolve_tile(&original_tile).block != block {
                world.set_block_on_tile(
                    &original_tile,
                    block,
                    crate::game::team::DERELICT,
                    0,
                    combat,
                    access,
                    frame,
                    None,
                )?;
            }
            world.set_overlay_on_tile(&original_tile, overlay, access, combat, frame, None)?;
        }
        Ok(())
    }

    pub fn ores(
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        ores: &[ContentRef],
        noise: &impl Fn(f32, f32, f64, f64, f64, f64) -> f32,
    ) -> io::Result<()> {
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if !world
                .floor(&tile.floor)
                .unwrap()
                .has_surface(world.resolve_block(&tile.floor))
            {
                continue;
            }
            let (x, y) = (tile.x as i32, tile.y as i32);
            let (ox, oy) = (x - 4, y + 23);
            for (i, ore) in ores.iter().enumerate().rev() {
                let i = i as i32;
                if (0.5
                    - noise(
                        ox as f32,
                        (oy + i * 999) as f32,
                        2.0,
                        0.7,
                        (40 + i * 2) as f64,
                        1.0,
                    ))
                .abs()
                    > 0.26
                    && (0.5
                        - noise(
                            ox as f32,
                            (oy - i * 999) as f32,
                            1.0,
                            1.0,
                            (30 + i * 4) as f64,
                            1.0,
                        ))
                    .abs()
                        > 0.37
                {
                    world.set_overlay_ref(x, y, ore.clone(), access, combat, frame)?;
                    break;
                }
            }
        }
        Ok(())
    }

    pub fn ore(
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        destination: &ContentRef,
        source: &ContentRef,
        i: f32,
        threshold: f32,
        noise: &impl Fn(f32, f32, f64, f64, f64, f64) -> f32,
    ) -> io::Result<()> {
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if &tile.floor != source {
                continue;
            }
            let (x, y) = (tile.x as i32, tile.y as i32);
            if (0.5
                - noise(
                    x as f32,
                    y as f32 + i * 999.0,
                    2.0,
                    0.7,
                    (40.0 + i * 2.0) as f64,
                    1.0,
                ))
            .abs()
                > 0.26 * threshold
                && (0.5
                    - noise(
                        x as f32,
                        y as f32 - i * 999.0,
                        1.0,
                        1.0,
                        (30.0 + i * 4.0) as f64,
                        1.0,
                    ))
                .abs()
                    > 0.37 * threshold
            {
                world.set_overlay_ref(x, y, destination.clone(), access, combat, frame)?;
            }
        }
        Ok(())
    }

    pub fn ore_around(
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        ore: &ContentRef,
        wall: &ContentRef,
        radius: i32,
        scale: f32,
        threshold: f32,
        noise: &impl Fn(f32, f32, f64, f64, f64, f64) -> f32,
    ) -> io::Result<()> {
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            let (x, y) = (tile.x as i32, tile.y as i32);
            if tile.block != world.block_ref(Blocks::AIR)
                || !world
                    .floor(&tile.floor)
                    .unwrap()
                    .has_surface(world.resolve_block(&tile.floor))
                || noise(
                    x as f32,
                    (y + world.resolve_block(ore).id() as i32 * 999) as f32,
                    1.0,
                    1.0,
                    scale as f64,
                    1.0,
                ) <= threshold
            {
                continue;
            }
            let mut found = false;
            'outer: for dx in x - radius..=x + radius {
                for dy in y - radius..=y + radius {
                    if Mathf::within(
                        dx as f32,
                        dy as f32,
                        x as f32,
                        y as f32,
                        radius as f32 + 0.001,
                    ) && world.tile(dx, dy).is_some_and(|other| &other.block == wall)
                    {
                        found = true;
                        break 'outer;
                    }
                }
            }
            if found {
                world.set_overlay_ref(x, y, ore.clone(), access, combat, frame)?;
            }
        }
        Ok(())
    }

    pub fn wall_ore(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        source: &ContentRef,
        destination: &ContentRef,
        scale: f32,
        threshold: f32,
        noise: &impl Fn(f32, f32, f64, f64, f64, f64) -> f32,
    ) -> io::Result<()> {
        let overlay = world.resolve_block(destination).is_overlay();
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            let (x, y) = (tile.x as i32, tile.y as i32);
            if tile.block == world.block_ref(Blocks::AIR) {
                continue;
            }
            let empty = Geometry::D8.iter().any(|offset| {
                world
                    .tile(x + offset.x, y + offset.y)
                    .is_some_and(|other| other.block == world.block_ref(Blocks::AIR))
            });
            if empty
                && noise(
                    (x + 78) as f32,
                    y as f32,
                    4.0,
                    0.7f32 as f64,
                    scale as f64,
                    1.0,
                ) > threshold
                && &tile.block == source
            {
                if overlay {
                    world.set_overlay_ref(x, y, destination.clone(), access, combat, frame)?;
                } else {
                    let original_tile = tile.object_ref();
                    let original_overlay = tile.overlay.clone();
                    if &tile.block != destination {
                        world.set_block_on_tile(
                            &original_tile, destination.clone(), crate::game::team::DERELICT,
                            0, combat, access, frame, None,
                        )?;
                    }
                    world.set_overlay_on_tile(
                        &original_tile, original_overlay, access, combat, frame, None,
                    )?;
                }
            }
        }
        Ok(())
    }

    pub fn cliffs(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if !world.resolve_block(&tile.block).is_static()
                || tile.block == world.block_ref(Blocks::CLIFF)
            {
                continue;
            }
            let (x, y) = (tile.x as i32, tile.y as i32);
            let mut rotation = 0;
            for (bit, offset) in Geometry::D8.iter().enumerate() {
                if world
                    .tile(x + offset.x, y + offset.y)
                    .is_some_and(|other| !world.resolve_block(&other.block).is_static())
                {
                    rotation |= 1 << bit;
                }
            }
            if rotation != 0 {
                world.set_block_static(
                    x,
                    y,
                    world.block_ref(Blocks::CLIFF),
                    combat,
                    access,
                    frame,
                )?;
            }
            world.tiles.geti_mut(index).data = rotation as i8;
        }
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if tile.block != world.block_ref(Blocks::CLIFF)
                && world.resolve_block(&tile.block).is_static()
            {
                world.set_block_static(
                    tile.x as i32,
                    tile.y as i32,
                    world.block_ref(Blocks::AIR),
                    combat,
                    access,
                    frame,
                )?;
            }
        }
        Ok(())
    }

    pub fn terrain(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        destination: &ContentRef,
        scale: f32,
        magnitude: f32,
        circle_magnitude: f32,
        noise: &impl Fn(f32, f32, f64, f64, f64, f64) -> f32,
    ) -> io::Result<()> {
        let (width, height) = (world.width(), world.height());
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            let (x, y) = (tile.x as i32, tile.y as i32);
            let mut rocks = (noise(x as f32, y as f32, 5.0, 0.5, scale as f64, 1.0) * magnitude
                + Mathf::dst(x as f32 / width as f32, y as f32 / height as f32, 0.5, 0.5)
                    * circle_magnitude) as f64;
            let edge = x
                .min(y)
                .min((x - (width - 1)).abs())
                .min((y - (height - 1)).abs()) as f64;
            if edge < 5.0 {
                rocks += (5.0 - edge) / 5.0 / 1.5;
            }
            if rocks > 0.9 {
                let original_tile = tile.object_ref();
                let original_overlay = tile.overlay.clone();
                if &tile.block != destination {
                    world.set_block_on_tile(
                        &original_tile, destination.clone(), crate::game::team::DERELICT,
                        0, combat, access, frame, None,
                    )?;
                }
                world.set_overlay_on_tile(
                    &original_tile, original_overlay, access, combat, frame, None,
                )?;
            }
        }
        Ok(())
    }

    pub fn noise_fill(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        floor: &ContentRef,
        block: &ContentRef,
        octaves: i32,
        falloff: f32,
        scale: f32,
        threshold: f32,
        noise: &impl Fn(f32, f32, f64, f64, f64, f64) -> f32,
    ) -> io::Result<()> {
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            let (x, y) = (tile.x as i32, tile.y as i32);
            // Preserve the source's unusual overload argument order.
            if noise(
                octaves as f32,
                falloff,
                scale as f64,
                x as f64,
                y as f64,
                1.0,
            ) > threshold
            {
                let original_tile = tile.object_ref();
                let original_overlay = tile.overlay.clone();
                let target_block = if world.resolve_block(&tile.block).solid {
                    block.clone()
                } else {
                    tile.block.clone()
                };
                world.set_floor_on_tile(&original_tile, floor.clone(), access, combat, frame, None)?;
                if world.resolve_tile(&original_tile).block != target_block {
                    world.set_block_on_tile(
                        &original_tile, target_block, crate::game::team::DERELICT,
                        0, combat, access, frame, None,
                    )?;
                }
                world.set_overlay_on_tile(
                    &original_tile, original_overlay, access, combat, frame, None,
                )?;
            }
        }
        Ok(())
    }

    pub fn overlay(
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        random: &mut Rand,
        floor: &ContentRef,
        block: &ContentRef,
        chance: f32,
        octaves: i32,
        falloff: f32,
        scale: f32,
        threshold: f32,
        noise: &impl Fn(f32, f32, f64, f64, f64, f64) -> f32,
    ) -> io::Result<()> {
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            let (x, y) = (tile.x as i32, tile.y as i32);
            if noise(
                x as f32,
                y as f32,
                octaves as f64,
                falloff as f64,
                scale as f64,
                1.0,
            ) > threshold
                && random.chance(chance as f64)
                && &tile.floor == floor
            {
                world.set_overlay_ref(x, y, block.clone(), access, combat, frame)?;
            }
        }
        Ok(())
    }

    pub fn tech(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        random: &mut Rand,
        floor1: &ContentRef,
        floor2: &ContentRef,
        wall: &ContentRef,
        noise: &impl Fn(f32, f32, f64, f64, f64, f64) -> f32,
    ) -> io::Result<()> {
        Self::pass(
            world,
            combat,
            access,
            frame,
            random,
            |world, random, x, y, tile| {
                if !world
                    .floor(&tile.floor)
                    .unwrap()
                    .has_surface(world.resolve_block(&tile.floor))
                {
                    return;
                }
                let (mx, my, sx, sy) = (x % 20, y % 20, x / 20, y / 20);
                if noise(sx as f32, sy as f32, 1.0, 1.0, 0.2f32 as f64, 1.0) > 0.63
                    && noise(sx as f32, (sy + 999) as f32, 1.0, 1.0, 200.0, 1.0) > 0.6
                    && (mx == 0 || my == 0 || mx == 19 || my == 19)
                {
                    if random
                        .chance(noise((x + 0x231523) as f32, y as f32, 1.0, 1.0, 40.0, 1.0) as f64)
                    {
                        tile.floor = floor1.clone();
                        if Mathf::dst(mx as f32, my as f32, 10.0, 10.0) > 12.0 {
                            tile.floor = floor2.clone();
                        }
                    }
                    if world.resolve_block(&tile.block).solid && random.chance(0.7) {
                        tile.block = wall.clone();
                    }
                }
            },
        )?;
        Ok(())
    }

    pub fn distort(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        scale: f32,
        magnitude: f32,
        noise: &impl Fn(f32, f32, f64, f64, f64, f64) -> f32,
    ) -> io::Result<()> {
        let (width, height) = (world.width(), world.height());
        let mut blocks = vec![0; world.tiles.array.len()];
        let mut floors = vec![0; blocks.len()];
        for x in 0..width {
            for y in 0..height {
                let index = (y * width + x) as usize;
                let cx = x as f32
                    + noise(
                        x as f32 - 155.0,
                        y as f32 - 200.0,
                        1.0,
                        1.0,
                        scale as f64,
                        magnitude as f64,
                    )
                    - magnitude / 2.0;
                let cy = y as f32
                    + noise(
                        x as f32 + 155.0,
                        y as f32 + 155.0,
                        1.0,
                        1.0,
                        scale as f64,
                        magnitude as f64,
                    )
                    - magnitude / 2.0;
                let other = world.tiles.getn(
                    (cx as i32).clamp(0, width - 1),
                    (cy as i32).clamp(0, height - 1),
                );
                blocks[index] = world.resolve_block(&other.block).id();
                floors[index] = world.resolve_block(&other.floor).id();
            }
        }
        for index in 0..blocks.len() {
            let original_tile = world.tiles.geti(index).object_ref();
            world.set_floor_on_tile(&original_tile, world.block_ref(floors[index]), access, combat, frame, None)?;
            world.set_block_on_tile(
                &original_tile,
                world.block_ref(blocks[index]),
                crate::game::team::DERELICT,
                0,
                combat,
                access,
                frame,
                None,
            )?;
        }
        Ok(())
    }

    pub fn scatter(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        random: &mut Rand,
        target: &ContentRef,
        destination: &ContentRef,
        chance: f32,
    ) -> io::Result<()> {
        Self::pass(
            world,
            combat,
            access,
            frame,
            random,
            |_, random, _, _, tile| {
                if !random.chance(chance as f64) {
                    return;
                }
                if &tile.floor == target {
                    tile.floor = destination.clone();
                } else if &tile.block == target {
                    tile.block = destination.clone();
                }
            },
        )?;
        Ok(())
    }

    pub fn cells(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        iterations: i32,
        birth_limit: i32,
        death_limit: i32,
        radius: i32,
    ) -> io::Result<()> {
        let (width, height) = (world.width(), world.height());
        let mut read: Vec<bool> = world
            .tiles
            .iter()
            .map(|tile| !world.resolve_block(&tile.block).is_air())
            .collect();
        let mut write = vec![false; read.len()];
        for _ in 0..iterations {
            for x in 0..width {
                for y in 0..height {
                    let mut alive = 0;
                    for cx in -radius..=radius {
                        for cy in -radius..=radius {
                            if (cx == 0 && cy == 0)
                                || !Mathf::within(cx as f32, cy as f32, 0.0, 0.0, radius as f32)
                            {
                                continue;
                            }
                            let (nx, ny) = (x + cx, y + cy);
                            if !world.tiles.in_bounds(nx, ny) || read[(nx + ny * width) as usize] {
                                alive += 1;
                            }
                        }
                    }
                    let index = (x + y * width) as usize;
                    write[index] = if read[index] {
                        alive >= death_limit
                    } else {
                        alive > birth_limit
                    };
                }
            }
            read.copy_from_slice(&write);
        }
        for (index, alive) in read.into_iter().enumerate() {
            let tile = world.tiles.geti(index);
            let block = if alive {
                world.floor(&tile.floor).unwrap().wall.clone().unwrap()
            } else {
                Self::builtin_air(world)
            };
            world.set_block_static(tile.x as i32, tile.y as i32, block, combat, access, frame)?;
        }
        Ok(())
    }

    pub fn near_wall(world: &World, x: i32, y: i32) -> bool {
        Geometry::D8.iter().any(|offset| {
            world
                .tile(x + offset.x, y + offset.y)
                .is_some_and(|tile| tile.block != Self::builtin_air(world))
        })
    }
    pub fn near_air(world: &World, x: i32, y: i32) -> bool {
        Geometry::D4.iter().any(|offset| {
            world
                .tile(x + offset.x, y + offset.y)
                .is_some_and(|tile| tile.block == Self::builtin_air(world))
        })
    }
    pub fn remove_wall(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        cx: i32,
        cy: i32,
        radius: i32,
        predicate: impl Fn(&World, &ContentRef) -> bool,
    ) -> io::Result<()> {
        for x in -radius..=radius {
            for y in -radius..=radius {
                let (wx, wy) = (cx + x, cy + y);
                if world.tiles.in_bounds(wx, wy)
                    && Mathf::within(x as f32, y as f32, 0.0, 0.0, radius as f32)
                    && predicate(world, &world.tiles.getn(wx, wy).block)
                {
                    world.set_block_static(
                        wx,
                        wy,
                        Self::builtin_air(world),
                        combat,
                        access,
                        frame,
                    )?;
                }
            }
        }
        Ok(())
    }
    pub fn near(world: &World, cx: i32, cy: i32, radius: i32, block: &ContentRef) -> bool {
        for x in -radius..=radius {
            for y in -radius..=radius {
                if Mathf::within(x as f32, y as f32, 0.0, 0.0, radius as f32)
                    && world
                        .tile(cx + x, cy + y)
                        .is_some_and(|tile| &tile.block == block)
                {
                    return true;
                }
            }
        }
        false
    }
    pub fn decoration(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        random: &mut Rand,
        chance: f32,
    ) -> io::Result<()> {
        Self::pass(
            world,
            combat,
            access,
            frame,
            random,
            |world, random, x, y, tile| {
                if Geometry::D4.iter().any(|offset| {
                    world
                        .tile(x + offset.x, y + offset.y)
                        .is_some_and(|tile| tile.block != Self::builtin_air(world))
                }) {
                    return;
                }
                if random.chance(chance as f64)
                    && world
                        .floor(&tile.floor)
                        .unwrap()
                        .has_surface(world.resolve_block(&tile.floor))
                    && tile.block == Self::builtin_air(world)
                {
                    tile.block = world
                        .floor(&tile.floor)
                        .unwrap()
                        .decoration
                        .clone()
                        .expect("Floor decoration is initialized");
                }
            },
        )?;
        Ok(())
    }
    pub fn blend(
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        floor: &ContentRef,
        around: &ContentRef,
        radius: f32,
    ) -> io::Result<()> {
        let r2 = radius * radius;
        let cap = radius.ceil() as i32;
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if &tile.floor != floor && &tile.block != floor {
                continue;
            }
            let (x, y) = (tile.x as i32, tile.y as i32);
            for cx in -cap..=cap {
                for cy in -cap..=cap {
                    if (cx * cx + cy * cy) as f32 <= r2
                        && world
                            .tile(x + cx, y + cy)
                            .is_some_and(|other| &other.floor != floor)
                    {
                        world.set_floor_ref(x + cx, y + cy, around.clone(), access, combat, frame)?;
                    }
                }
            }
        }
        Ok(())
    }
    pub fn brush(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        path: &[(i32, i32)],
        radius: i32,
    ) -> io::Result<()> {
        for &(x, y) in path {
            Self::erase(world, combat, access, frame, x, y, radius)?;
        }
        Ok(())
    }
    pub fn erase(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        cx: i32,
        cy: i32,
        radius: i32,
    ) -> io::Result<()> {
        Self::remove_wall(world, combat, access, frame, cx, cy, radius, |_, _| true)?;
        Ok(())
    }
    pub fn pathfind(
        world: &World,
        start: (i32, i32),
        end: (i32, i32),
        tile_cost: impl Fn(&Tile) -> f32,
        darkness: &impl Fn(&World, i32, i32) -> f32,
    ) -> Vec<(i32, i32)> {
        Self::pathfind_with_heuristic(
            world,
            start,
            end,
            tile_cost,
            crate::ai::astar::manhattan,
            darkness,
        )
    }
    pub fn pathfind_with_heuristic(
        world: &World,
        start: (i32, i32),
        end: (i32, i32),
        tile_cost: impl Fn(&Tile) -> f32,
        distance: impl Fn(i32, i32, i32, i32) -> f32,
        darkness: &impl Fn(&World, i32, i32) -> f32,
    ) -> Vec<(i32, i32)> {
        Astar::default()
            .pathfind_with_heuristic(
                &world.tiles,
                start,
                end,
                |_, tile| tile_cost(tile),
                distance,
                |tile| darkness(world, tile.x as i32, tile.y as i32) <= 1.0,
            )
            .into_iter()
            .map(|tile| (tile.x as i32, tile.y as i32))
            .collect()
    }
    pub fn trim_dark(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        darkness: &impl Fn(&World, i32, i32) -> f32,
    ) -> io::Result<()> {
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            let (x, y) = (tile.x as i32, tile.y as i32);
            if darkness(world, x, y) > 0.0
                || Geometry::D4
                    .iter()
                    .any(|offset| darkness(world, x + offset.x, y + offset.y) > 0.0)
            {
                let wall = world.floor(&tile.floor).unwrap().wall.clone().unwrap();
                world.set_block_static(x, y, wall, combat, access, frame)?;
            }
        }
        Ok(())
    }
    pub fn inverse_flood_fill(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        start: (i32, i32),
    ) -> io::Result<()> {
        let width = world.width();
        let mut used = vec![false; world.tiles.array.len()];
        let mut pending = vec![start];
        while let Some((x, y)) = pending.pop() {
            used[(x + y * width) as usize] = true;
            for offset in Geometry::D4 {
                let (nx, ny) = (x + offset.x, y + offset.y);
                if let Some(child) = world.tile(nx, ny) {
                    let index = child.array(width);
                    if child.block == Self::builtin_air(world) && !used[index] {
                        used[index] = true;
                        pending.push((nx, ny));
                    }
                }
            }
        }
        for (index, used) in used.into_iter().enumerate() {
            let tile = world.tiles.geti(index);
            if !used && tile.block == Self::builtin_air(world) {
                let (x, y) = (tile.x as i32, tile.y as i32);
                let wall = world.floor(&tile.floor).unwrap().wall.clone().unwrap();
                world.set_block_static(x, y, wall, combat, access, frame)?;
            }
        }
        Ok(())
    }
}
