// Source: core/src/mindustry/editor/EditorTool.java
use super::{EditorTile, MapEditor, OperationType, TileOp, TileOpData};
use crate::{
    content::Blocks,
    core::World,
    core::runtime_context::UnitFrameContext,
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess},
    world::{Tile, blocks::environment::runtime::EnvironmentRuntime},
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
        matches!(
            self,
            Self::Line | Self::Pencil | Self::Eraser | Self::Fill | Self::Spray
        )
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
                        EditorTile::set_overlay(editor, world, x, y, air.clone(), false);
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
                let points = brush_tiles(editor, world, x, y);
                if world.resolve_block(&block).is_floor() {
                    for (x, y) in points {
                        if world.rng.chance(0.012) {
                            let block = editor.draw_block.clone();
                            EditorTile::set_floor(editor, world, x, y, block, false);
                        }
                    }
                } else {
                    let selected: std::collections::HashSet<_> = points
                        .into_iter()
                        .filter(|_| world.rng.chance(0.012))
                        .collect();
                    let air = world.block_ref(Blocks::AIR);
                    editor.draw_blocks(
                        world,
                        x,
                        y,
                        false,
                        false,
                        |_, tile| {
                            selected.contains(&(tile.x as i32, tile.y as i32))
                                && (mode != 0 || tile.block != air)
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
        if mode == 1 {
            if (to.0 - from.0).abs() > (to.1 - from.1).abs() {
                to.1 = from.1;
            } else {
                to.0 = from.0;
            }
        }
        for (x, y) in line_tiles(from, to) {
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
        if twice >= dy {
            error += dy;
            from.0 += sx;
        }
        if twice <= dx {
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
    let matches = |tile: &Tile| match mode {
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
    let mut selected = Vec::new();
    if mode == 0 || mode == 1 {
        selected.extend(
            world
                .tiles
                .iter()
                .filter(|tile| matches(tile))
                .map(|tile| (tile.x as i32, tile.y as i32)),
        );
    } else {
        let mut pending = vec![(x, y)];
        let mut visited = vec![false; world.tiles.array.len()];
        while let Some((x, y)) = pending.pop() {
            let Some(tile) = world.tile(x, y) else {
                continue;
            };
            let index = tile.array(world.width());
            if visited[index] {
                continue;
            }
            visited[index] = true;
            if !matches(tile) {
                continue;
            }
            selected.push((x, y));
            pending.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
        }
    }
    let mut was_static = std::collections::HashSet::new();
    for (x, y) in selected {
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
                    EditorTile::set_overlay(editor, world, x, y, air.clone(), false);
                }
            }
            3 => {
                let mut rotation = 0;
                for (bit, (dx, dy)) in [
                    (1, 0),
                    (1, 1),
                    (0, 1),
                    (-1, 1),
                    (-1, 0),
                    (-1, -1),
                    (0, -1),
                    (1, -1),
                ]
                .into_iter()
                .enumerate()
                {
                    if world.tile(x + dx, y + dy).is_some_and(|other| {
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
                let block = editor.draw_block.clone();
                EditorTile::set_overlay(editor, world, x, y, block, false);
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
                    EditorTile::set_overlay(editor, world, x, y, drawn, false);
                } else if is_floor {
                    EditorTile::set_floor(editor, world, x, y, drawn, false);
                    if !world
                        .resolve_block(&world.tiles.getn(x, y).overlay)
                        .is_overlay()
                        && !world
                            .floor(&world.tiles.getn(x, y).floor)
                            .unwrap()
                            .supports_overlay
                    {
                        EditorTile::set_overlay(editor, world, x, y, air.clone(), false);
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
    }
    Ok(())
}
