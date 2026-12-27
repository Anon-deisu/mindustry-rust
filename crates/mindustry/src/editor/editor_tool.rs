// Source: core/src/mindustry/editor/EditorTool.java
use super::{EditorTile, MapEditor, OperationType, TileOp, TileOpData};
use crate::{
    arc::math::geom::Geometry,
    content::Blocks,
    core::World,
    core::runtime_context::UnitFrameContext,
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess},
    world::{
        Tile,
        blocks::environment::{EnvironmentBlock, EnvironmentRuntime},
    },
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
        matches!(self, Self::Pencil | Self::Eraser | Self::Fill | Self::Spray)
    }
    pub fn touched(
        self,
        editor: &mut MapEditor,
        world: &mut World,
        x: i32,
        y: i32,
        mode: i32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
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
                } else {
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
                            0 => tile.block != air || floor,
                            3 => world.floor(&tile.floor).unwrap().is_liquid,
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
                        EditorTile::set_overlay(editor, world, x, y, air.clone(), false, access, frame);
                    } else {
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
            Self::Fill => fill(editor, world, x, y, mode, combat, access, frame)?,
            Self::Spray => {
                let block = editor.draw_block.clone();
                if world.resolve_block(&block).is_floor() {
                    for (x, y) in brush_tiles(editor, world, x, y) {
                        if world.rng.chance(0.012) {
                            EditorTile::set_floor(editor, world, x, y, block.clone(), false, access, frame);
                        }
                    }
                } else {
                    let air = world.block_ref(Blocks::AIR);
                    editor.draw_blocks_filtered(
                        world,
                        x,
                        y,
                        false,
                        false,
                        |world, x, y| {
                            world.rng.chance(0.012)
                                && (mode != 0 || world.tiles.getn(x, y).block != air)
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
        to: (i32, i32),
        mode: i32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        if self != Self::Line {
            return Ok(());
        }
        for (x, y) in line_tiles(from, line_end(from, to, mode)) {
            Self::Pencil.touched(
                editor,
                world,
                x,
                y,
                if mode == 0 { 0 } else { -1 },
                combat,
                access,
                frame,
            )?;
        }
        Ok(())
    }
}

pub(crate) fn line_end(from: (i32, i32), to: (i32, i32), mode: i32) -> (i32, i32) {
    if mode != 1 {
        to
    } else if (to.0 - from.0).abs() > (to.1 - from.1).abs() {
        (to.0, from.1)
    } else {
        (from.0, to.1)
    }
}

// Arc Geometry.raycast and Bresenham2.line(Intc2) share strict half-tile ties.
pub fn line_tiles(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let mut points = Vec::new();
    Geometry::raycast(from.0, from.1, to.0, to.1, |x, y| {
        points.push((x, y));
        false
    });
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
    // The two glyph overlays store editorPicked's selection on their concrete
    // environment definition. Colored blocks store it on the base Block.
    let config = match world
        .environment
        .definitions
        .get(&block.object_id())
        .map(|definition| definition.borrow())
        .as_deref()
    {
        Some(EnvironmentBlock::CharacterOverlay(config)) => config.last_config,
        Some(EnvironmentBlock::RuneOverlay(config)) => config.last_config,
        _ => match world.resolve_block(block).last_config.as_deref() {
            Some(crate::io::type_io::Object::Integer(value)) => Some(*value),
            _ => None,
        },
    };
    EnvironmentRuntime::place_ended(world, x, y, block, rotation, config, combat, access, frame)?;
    Ok(())
}

fn fill(
    editor: &mut MapEditor,
    world: &mut World,
    x: i32,
    y: i32,
    mode: i32,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> std::io::Result<()> {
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
        EditorTool::Pencil.touched(editor, world, x, y, -1, combat, access, frame)?;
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
    let origin_team = world.build(x, y).map_or(0, |build| build.team);
    if mode == 1
        && (!world.resolve_block(&origin_block).synthetic() || origin_team == editor.draw_team)
    {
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
    if mode == 2 && origin_block == air && origin_overlay == air {
        return Ok(());
    }
    let matches = |world: &World, tile: &Tile| match mode {
        1 => {
            world.resolve_block(&tile.block).synthetic()
                && world
                    .build(tile.x as i32, tile.y as i32)
                    .map_or(0, |build| build.team)
                    == origin_team
        }
        2 => {
            if origin_block != air {
                tile.block == origin_block
            } else {
                origin_overlay != air && tile.overlay == origin_overlay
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
    let mut setter = |world: &mut World, x: i32, y: i32| -> std::io::Result<()> {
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
                    EditorTile::set_overlay(editor, world, x, y, air.clone(), false, access, frame);
                }
            }
            3 => {
                let mut rotation = 0;
                for (bit, offset) in Geometry::D8.into_iter().enumerate() {
                    if world.tile(x + offset.x, y + offset.y).is_some_and(|other| {
                        !world.resolve_block(&other.block).is_static()
                            && !was_static.contains(&other.pos())
                    }) {
                        rotation |= 1 << bit;
                    }
                }
                EditorTile::set_block(
                    editor,
                    world,
                    x,
                    y,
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
                    was_static.insert(world.tiles.getn(x, y).pos());
                }
                world.tiles.getn_mut(x, y).data = rotation as i8;
            }
            4 => {
                if world.tiles.getn(x, y).overlay != block {
                    EditorTile::set_overlay(editor, world, x, y, block.clone(), false, access, frame);
                }
            }
            _ => {
                if world.resolve_block(&editor.draw_block).save_data {
                    let tile = world.tiles.getn(x, y);
                    editor.add_tile_op(TileOp::get(
                        x,
                        y,
                        OperationType::Data,
                        TileOpData::get(tile.data, tile.floor_data, tile.overlay_data),
                    ));
                    editor.add_tile_op(TileOp::get(
                        x,
                        y,
                        OperationType::DataExtra,
                        tile.extra_data,
                    ));
                }
                let drawn = editor.draw_block.clone();
                if is_overlay {
                    EditorTile::set_overlay(editor, world, x, y, drawn, false, access, frame);
                } else if is_floor {
                    EditorTile::set_floor(editor, world, x, y, drawn, false, access, frame);
                    if !world
                        .resolve_block(&world.tiles.getn(x, y).overlay)
                        .is_overlay()
                        && !world
                            .floor(&world.tiles.getn(x, y).floor)
                            .unwrap()
                            .supports_overlay
                    {
                        EditorTile::set_overlay(editor, world, x, y, air.clone(), false, access, frame);
                    }
                } else {
                    let team = editor.draw_team;
                    EditorTile::set_block(
                        editor, world, x, y, drawn, team, 0, false, combat, access, frame,
                    )?;
                }
                if !world.resolve_block(&editor.draw_block).synthetic()
                    && world.resolve_block(&editor.draw_block).save_config
                {
                    place_ended(
                        world,
                        x,
                        y,
                        &editor.draw_block,
                        rotation,
                        combat,
                        access,
                        frame,
                    )?;
                    editor
                        .invalidations
                        .static_tiles
                        .insert(world.tiles.getn(x, y).pos());
                }
            }
        }
        Ok(())
    };
    let (width, height) = (world.width(), world.height());
    if matches!(mode, 0 | 1) {
        for cx in 0..width {
            for cy in 0..height {
                if matches(world, world.tiles.getn(cx, cy)) {
                    setter(world, cx, cy)?;
                }
            }
        }
        return Ok(());
    }

    // Test against the live grid after each write: removing a multiblock can
    // remove its other tiles before the neighboring span is considered.
    let mut visited = (mode == 4).then(|| vec![false; world.tiles.array.len()]);
    let test = |world: &World, x, y, visited: &Option<Vec<bool>>| {
        let tile = world.tiles.getn(x, y);
        visited.as_ref().is_none_or(|bits| !bits[tile.array(width)]) && matches(world, tile)
    };
    let mut stack = vec![(x, y)];
    while !stack.is_empty() && stack.len() < world.tiles.array.len() {
        let (mut start, row) = stack.pop().unwrap();
        while start >= 0 && test(world, start, row, &visited) {
            start -= 1;
        }
        start += 1;
        let mut spans = [false; 2];
        while start < width && test(world, start, row, &visited) {
            if let Some(bits) = &mut visited {
                // The editor may reject a floor used as an underwater overlay.
                bits[world.tiles.getn(start, row).array(width)] = true;
            }
            setter(world, start, row)?;
            for (span, adjacent) in spans.iter_mut().zip([row - 1, row + 1]) {
                let matches =
                    (0..height).contains(&adjacent) && test(world, start, adjacent, &visited);
                if !*span && matches {
                    stack.push((start, adjacent));
                }
                *span = matches;
            }
            start += 1;
        }
    }
    Ok(())
}
