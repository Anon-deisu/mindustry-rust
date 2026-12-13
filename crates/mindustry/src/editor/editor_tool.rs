// Source: core/src/mindustry/editor/EditorTool.java
use super::{EditorTile, MapEditor};
use crate::{
    arc::math::{Mathf, geom::Geometry},
    content::Blocks,
    core::World,
    core::runtime_context::UnitFrameContext,
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess},
    world::{Tile, TileRef, blocks::environment::runtime::EnvironmentRuntime},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorTool {
    #[default]
    Zoom,
    Pick,
    Line,
    Pencil,
    Eraser,
    Fill,
    Spray,
}

impl EditorTool {
    pub const ALL: [Self; 7] = [
        Self::Zoom,
        Self::Pick,
        Self::Line,
        Self::Pencil,
        Self::Eraser,
        Self::Fill,
        Self::Spray,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Zoom => "zoom",
            Self::Pick => "pick",
            Self::Line => "line",
            Self::Pencil => "pencil",
            Self::Eraser => "eraser",
            Self::Fill => "fill",
            Self::Spray => "spray",
        }
    }
    pub fn key(self) -> crate::input::Key {
        use crate::input::Key;
        match self {
            Self::Zoom => Key::V,
            Self::Pick => Key::I,
            Self::Line => Key::L,
            Self::Pencil => Key::B,
            Self::Eraser => Key::E,
            Self::Fill => Key::G,
            Self::Spray => Key::R,
        }
    }
    pub fn modes(self) -> &'static [&'static str] {
        match self {
            Self::Line => &["replace", "orthogonal"],
            Self::Pencil => &["replace", "square", "drawteams", "underliquid"],
            Self::Eraser => &["eraseores"],
            Self::Spray => &["replace"],
            Self::Fill => &[
                "replaceall",
                "fillteams",
                "fillerase",
                "fillcliffs",
                "fillunderliquid",
            ],
            Self::Zoom | Self::Pick => &[],
        }
    }
    pub fn draggable(self) -> bool {
        matches!(self, Self::Pencil | Self::Eraser | Self::Spray)
    }
    pub fn edits(self) -> bool {
        matches!(
            self,
            Self::Pencil | Self::Eraser | Self::Fill | Self::Spray
        )
    }
    pub fn touched(
        self,
        editor: &mut MapEditor,
        world: &mut World,
        x: i32,
        y: i32,
        modes: &[i32; Self::ALL.len()],
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let mode = modes[self as usize];
        let team = editor.draw_team;
        match self {
            Self::Zoom | Self::Line => {}
            Self::Pick => {
                let Some(tile) = world.tile(x, y) else {
                    return Ok(());
                };
                let air = world.block_ref(Blocks::AIR);
                editor.draw_block =
                    if tile.block == air || !world.resolve_block(&tile.block).in_editor {
                        if tile.overlay == air {
                            tile.floor.clone()
                        } else {
                            tile.overlay.clone()
                        }
                    } else {
                        tile.block.clone()
                    };
                let position = tile.pos();
                EnvironmentRuntime::editor_picked(world, position, &editor.draw_block);
            }
            Self::Pencil => {
                if mode == 2 {
                    for (x, y) in brush_tiles(editor, world, x, y) {
                        EditorTile::set_team(editor, world, x, y, team, false, access, frame);
                    }
                } else if matches!(mode, -1 | 0 | 1 | 3) {
                    let floor = world.resolve_block(&editor.draw_block).is_floor();
                    if mode == 3 && floor && world.floor(&editor.draw_block).unwrap().is_liquid {
                        return Ok(());
                    }
                    let air = world.block_ref(Blocks::AIR);
                    editor.draw_blocks(
                        world,
                        x,
                        y,
                        mode == 1,
                        mode == 3,
                        |world, tile| match mode {
                            0 => world.resolve_tile(tile).block != air || floor,
                            3 => world.floor(&world.resolve_tile(tile).floor).unwrap().is_liquid,
                            _ => true,
                        },
                        place_ended,
                        combat,
                        access,
                        frame,
                    )?;
                }
            }
            Self::Eraser => {
                let air = world.block_ref(Blocks::AIR);
                for (x, y) in brush_tiles(editor, world, x, y) {
                    if mode == 0 {
                        EditorTile::set_overlay(editor, world, x, y, air.clone(), false, access, combat, frame)?;
                    } else if mode == -1 {
                        EditorTile::set_block(
                            editor,
                            world,
                            x,
                            y,
                            air.clone(),
                            0,
                            0,
                            false,
                            combat,
                            access,
                            frame,
                        )?;
                    }
                }
            }
            Self::Fill => {
                if matches!(mode, -1..=4) {
                    fill(editor, world, x, y, modes, combat, access, frame)?;
                }
            }
            Self::Spray => {
                const CHANCE: f64 = 0.012;
                let block = editor.draw_block.clone();
                if world.resolve_block(&block).is_floor() {
                    for (x, y) in brush_tiles(editor, world, x, y) {
                        if Mathf::chance(&mut world.rng, CHANCE) {
                            let block = editor.draw_block.clone();
                            EditorTile::set_floor(editor, world, x, y, block, false, access, combat, frame)?;
                        }
                    }
                } else {
                    let air = world.block_ref(Blocks::AIR);
                    editor.draw_blocks(
                        world,
                        x,
                        y,
                        false,
                        false,
                        |world, tile| {
                            Mathf::chance(&mut world.rng, CHANCE)
                                && (mode != 0 || world.resolve_tile(tile).block != air)
                        },
                        place_ended,
                        combat,
                        access,
                        frame,
                    )?;
                }
            }
        }
        Ok(())
    }
    pub fn touched_line(
        self,
        editor: &mut MapEditor,
        world: &mut World,
        from: (i32, i32),
        mut to: (i32, i32),
        mode: i32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        if self != Self::Line {
            return Ok(());
        }
        if mode == 1 {
            if (to.0 - from.0).abs() > (to.1 - from.1).abs() {
                to.1 = from.1;
            } else {
                to.0 = from.0;
            }
        }
        for (x, y) in line_tiles(from, to) {
            let air = world.block_ref(Blocks::AIR);
            let floor = world.resolve_block(&editor.draw_block).is_floor();
            editor.draw_blocks(
                world,
                x,
                y,
                false,
                false,
                |world, tile| mode != 0 || world.resolve_tile(tile).block != air || floor,
                place_ended,
                combat,
                access,
                frame,
            )?;
        }
        Ok(())
    }
}

// Arc Bresenham2.line(Intc2) uses strict comparisons on half-step ties.
pub fn line_tiles(mut from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let (dx, dy) = ((to.0 - from.0).abs(), -(to.1 - from.1).abs());
    let (sx, sy) = (
        if from.0 < to.0 { 1 } else { -1 },
        if from.1 < to.1 { 1 } else { -1 },
    );
    let mut error = dx + dy;
    let mut points = Vec::new();
    loop {
        points.push(from);
        if from == to {
            break;
        }
        let twice = 2 * error;
        if twice > dy {
            error += dy;
            from.0 += sx;
        }
        if twice < dx {
            error += dx;
            from.1 += sy;
        }
    }
    points
}

fn brush_tiles(editor: &MapEditor, world: &World, x: i32, y: i32) -> Vec<(i32, i32)> {
    let mut points = Vec::new();
    let radius = editor.brush_size as i32;
    let distance = editor.brush_size - 0.5 + 0.0001;
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            if ((dx * dx + dy * dy) as f32) < distance * distance
                && world.tiles.in_bounds(x + dx, y + dy)
            {
                points.push((x + dx, y + dy));
            }
        }
    }
    points
}

fn place_ended(
    world: &mut World,
    x: i32,
    y: i32,
    block: &ContentRef,
    rotation: i32,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> std::io::Result<()> {
    let tile = world.tiles.getn(x, y).object_ref();
    place_ended_ref(world, &tile, block, rotation, combat, access, frame)
}

fn place_ended_ref(
    world: &mut World,
    tile: &TileRef,
    block: &ContentRef,
    rotation: i32,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> std::io::Result<()> {
    let config = world
        .resolve_block(block)
        .last_config
        .as_deref()
        .and_then(|value| {
            if let crate::io::type_io::Object::Integer(value) = value {
                Some(*value)
            } else {
                None
            }
        });
    EnvironmentRuntime::place_ended_ref(
        world, block, tile, rotation, config, combat, access, frame, None,
    )?;
    Ok(())
}

fn fill(
    editor: &mut MapEditor,
    world: &mut World,
    x: i32,
    y: i32,
    modes: &[i32; EditorTool::ALL.len()],
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> std::io::Result<()> {
    let mode = modes[EditorTool::Fill as usize];
    let Some(origin) = world.tile(x, y) else {
        return Ok(());
    };
    let (origin_block, origin_floor, origin_overlay) = (
        origin.block.clone(),
        origin.floor.clone(),
        origin.overlay.clone(),
    );
    let block = editor.draw_block.clone();
    let is_overlay = world.resolve_block(&block).is_overlay();
    let is_floor = world.resolve_block(&block).is_floor();
    let air = world.block_ref(Blocks::AIR);
    let cliff = world.block_ref(Blocks::CLIFF);
    let team = editor.draw_team;
    let rotation = editor.rotation;
    if world.resolve_block(&block).is_multiblock() && (mode == -1 || mode == 0) {
        EditorTool::Pencil.touched(editor, world, x, y, modes, combat, access, frame)?;
        return Ok(());
    }
    if (mode == -1 || mode == 0) && world.resolve_block(&origin_block).is_multiblock() {
        return Ok(());
    }
    if mode == -1 || mode == 0 {
        let destination = if is_overlay {
            &origin_overlay
        } else if is_floor {
            &origin_floor
        } else {
            &origin_block
        };
        if destination == &block {
            return Ok(());
        }
    }
    let origin_team = world.tiles.getn(x, y).build.as_ref().map_or(0, |reference| {
        world.resolve_building_ref(access.world, reference, None).team
    });
    if mode == 1
        && (!world.resolve_block(&origin_block).synthetic() || origin_team == editor.draw_team)
    {
        return Ok(());
    }
    if mode == 2 && origin_block == air && origin_overlay == air {
        return Ok(());
    }
    if mode == 3 && (!world.resolve_block(&origin_block).is_static() || origin_block == cliff) {
        return Ok(());
    }
    if mode == 4
        && (!world.resolve_block(&block).is_floor()
            || world.floor(&block).unwrap().is_liquid
            || !world.floor(&origin_floor).unwrap().is_liquid)
    {
        return Ok(());
    }
    let matches = |world: &World, tile: &Tile, access: &UnitCombatAccess<'_>| match mode {
        1 => {
            world.resolve_block(&tile.block).synthetic()
                && tile.build.as_ref().map_or(0, |reference| {
                    world.resolve_building_ref(access.world, reference, None).team
                }) == origin_team
        }
        2 => {
            if origin_block != air {
                tile.block == origin_block
            } else {
                tile.overlay == origin_overlay
            }
        }
        3 => world.resolve_block(&tile.block).is_static() && tile.block != cliff,
        4 => tile.floor == origin_floor && tile.overlay == origin_overlay,
        _ => {
            if is_overlay {
                tile.overlay == origin_overlay
                    && (world
                        .floor(&tile.floor)
                        .unwrap()
                        .has_surface(world.resolve_block(&tile.floor))
                        || !world.floor(&tile.floor).unwrap().needs_surface)
            } else if is_floor {
                tile.floor == origin_floor
            } else {
                tile.block == origin_block
            }
        }
    };
    let mut was_static = std::collections::HashSet::new();
    fill_tiles(
        editor,
        world,
        x,
        y,
        mode == 0 || mode == 1,
        mode == 4,
        access,
        matches,
        |editor, world, x, y, access| {
            match mode {
                1 => EditorTile::set_team(editor, world, x, y, team, false, access, frame),
                2 => {
                    if origin_block != air {
                        EditorTile::set_block(
                            editor,
                            world,
                            x,
                            y,
                            air.clone(),
                            0,
                            0,
                            false,
                            combat,
                            access,
                            frame,
                        )?;
                    } else {
                        EditorTile::set_overlay(editor, world, x, y, air.clone(), false, access, combat, frame)?;
                    }
                }
                3 => {
                    let tile = world.tiles.getn(x, y).object_ref();
                    let mut rotation = 0;
                    for (bit, offset) in Geometry::D8.iter().enumerate() {
                        if world.tile(x + offset.x, y + offset.y).is_some_and(|other| {
                            !world.resolve_block(&other.block).is_static()
                                && !was_static.contains(&other.array(world.width()))
                        }) {
                            rotation |= 1 << bit;
                        }
                    }
                    EditorTile::set_block_ref(
                        editor,
                        world,
                        &tile,
                        if rotation == 0 {
                            air.clone()
                        } else {
                            cliff.clone()
                        },
                        0,
                        0,
                        false,
                        combat,
                        access,
                        frame,
                    )?;
                    if rotation == 0 {
                        was_static.insert(world.resolve_tile(&tile).array(world.width()));
                    }
                    world.resolve_tile_mut(&tile).data = rotation as i8;
                }
                4 => {
                    if world.tiles.getn(x, y).overlay != editor.draw_block {
                        let block = editor.draw_block.clone();
                        EditorTile::set_overlay(editor, world, x, y, block, false, access, combat, frame)?;
                    }
                }
                _ => {
                    // The setter and placeEnded receive the same Tile, including
                    // when a synchronous callback changes the world grid.
                    let tile = world.tiles.getn(x, y).object_ref();
                    if world.resolve_block(&editor.draw_block).save_data {
                        editor.record_tile_data(world.resolve_tile(&tile));
                    }
                    let drawn = editor.draw_block.clone();
                    if is_overlay {
                        EditorTile::set_overlay_ref(
                            editor, world, &tile, drawn, false, access, combat, frame,
                        )?;
                    } else if is_floor {
                        EditorTile::set_floor_ref(
                            editor, world, &tile, drawn, false, access, combat, frame,
                        )?;
                        let changed = world.resolve_tile(&tile);
                        if !world.resolve_block(&changed.overlay).is_overlay()
                            && !world.floor(&changed.floor).unwrap().supports_overlay
                        {
                            EditorTile::set_overlay_ref(
                                editor, world, &tile, air.clone(), false, access, combat, frame,
                            )?;
                        }
                    } else {
                        let team = editor.draw_team;
                        EditorTile::set_block_ref(
                            editor, world, &tile, drawn, team, 0, false, combat, access, frame,
                        )?;
                    }
                    if !world.resolve_block(&editor.draw_block).synthetic()
                        && world.resolve_block(&editor.draw_block).save_config
                    {
                        place_ended_ref(
                            world,
                            &tile,
                            &editor.draw_block,
                            rotation,
                            combat,
                            access,
                            frame,
                        )?;
                        editor.invalidations.static_tiles.insert(tile.pos());
                    }
                }
            }
            Ok(())
        },
    )
}

fn fill_tiles(
    editor: &mut MapEditor,
    world: &mut World,
    x: i32,
    y: i32,
    replace: bool,
    track_visited: bool,
    access: &mut UnitCombatAccess<'_>,
    mut tester: impl FnMut(&World, &Tile, &UnitCombatAccess<'_>) -> bool,
    mut filler: impl FnMut(
        &mut MapEditor, &mut World, i32, i32, &mut UnitCombatAccess<'_>,
    ) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let width = world.width();
    let height = world.height();
    if replace {
        for x in 0..width {
            for y in 0..height {
                if tester(world, world.tiles.getn(x, y), access) {
                    filler(editor, world, x, y, access)?;
                }
            }
        }
        return Ok(());
    }

    let area = (width * height) as usize;
    let mut visited = track_visited.then(|| vec![false; area]);
    let mut stack = vec![(x, y)];
    while !stack.is_empty() && stack.len() < area {
        let (x, y) = stack.pop().unwrap();
        let mut x1 = x;
        while x1 >= 0 && fill_matches(world, x1, y, visited.as_deref(), access, &mut tester) {
            x1 -= 1;
        }
        x1 += 1;
        let mut span_above = false;
        let mut span_below = false;
        while x1 < width && fill_matches(world, x1, y, visited.as_deref(), access, &mut tester) {
            if let Some(visited) = &mut visited {
                visited[world.tiles.getn(x1, y).array(width)] = true;
            }
            filler(editor, world, x1, y, access)?;

            if !span_above
                && y > 0
                && fill_matches(world, x1, y - 1, visited.as_deref(), access, &mut tester)
            {
                stack.push((x1, y - 1));
                span_above = true;
            } else if span_above
                && !fill_matches(world, x1, y - 1, visited.as_deref(), access, &mut tester)
            {
                span_above = false;
            }
            if !span_below
                && y < height - 1
                && fill_matches(world, x1, y + 1, visited.as_deref(), access, &mut tester)
            {
                stack.push((x1, y + 1));
                span_below = true;
            } else if span_below
                && y < height - 1
                && !fill_matches(world, x1, y + 1, visited.as_deref(), access, &mut tester)
            {
                span_below = false;
            }
            x1 += 1;
        }
    }
    Ok(())
}

fn fill_matches(
    world: &World,
    x: i32,
    y: i32,
    visited: Option<&[bool]>,
    access: &UnitCombatAccess<'_>,
    tester: &mut impl FnMut(&World, &Tile, &UnitCombatAccess<'_>) -> bool,
) -> bool {
    let tile = world.tiles.getn(x, y);
    visited.is_none_or(|visited| !visited[tile.array(world.width())]) && tester(world, tile, access)
}
