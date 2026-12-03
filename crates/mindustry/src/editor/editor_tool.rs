// Source: core/src/mindustry/editor/EditorTool.java
use super::{EditorTile, MapEditor, OperationType, TileOp, TileOpData};
use crate::{
    content::Blocks,
    core::World,
    core::runtime_context::UnitFrameContext,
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
                editor.draw_block =
                    if tile.block == Blocks::AIR || !world.blocks[tile.block as usize].in_editor {
                        if tile.overlay == Blocks::AIR {
                            tile.floor
                        } else {
                            tile.overlay
                        }
                    } else {
                        tile.block
                    };
                let position = tile.pos();
                EnvironmentRuntime::editor_picked(world, position, editor.draw_block);
            }
            Self::Pencil => {
                if mode == 2 {
                    for (x, y) in brush_tiles(editor, world, x, y) {
                        EditorTile::set_team(editor, world, x, y, team, false, access, frame);
                    }
                } else {
                    let floor = world.blocks[editor.draw_block as usize].is_floor();
                    if mode == 3 && floor && world.floors[&editor.draw_block].is_liquid {
                        return Ok(());
                    }
                    let liquids: std::collections::HashSet<_> = world
                        .floors
                        .iter()
                        .filter(|(_, floor)| floor.is_liquid)
                        .map(|(id, _)| *id)
                        .collect();
                    editor.draw_blocks(
                        world,
                        x,
                        y,
                        mode == 1,
                        mode == 3,
                        |tile| match mode {
                            0 => tile.block != Blocks::AIR || floor,
                            3 => liquids.contains(&tile.floor),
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
                for (x, y) in brush_tiles(editor, world, x, y) {
                    if mode == 0 {
                        EditorTile::set_overlay(editor, world, x, y, Blocks::AIR, false);
                    } else {
                        EditorTile::set_block(
                            editor,
                            world,
                            x,
                            y,
                            Blocks::AIR,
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
                let block = editor.draw_block;
                let points = brush_tiles(editor, world, x, y);
                if world.blocks[block as usize].is_floor() {
                    for (x, y) in points {
                        if world.rng.chance(0.012) {
                            EditorTile::set_floor(editor, world, x, y, block, false);
                        }
                    }
                } else {
                    let selected: std::collections::HashSet<_> = points
                        .into_iter()
                        .filter(|_| world.rng.chance(0.012))
                        .collect();
                    editor.draw_blocks(
                        world,
                        x,
                        y,
                        false,
                        false,
                        |tile| {
                            selected.contains(&(tile.x as i32, tile.y as i32))
                                && (mode != 0 || tile.block != Blocks::AIR)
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
    block: crate::ContentId,
    rotation: i32,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> std::io::Result<()> {
    let config = world.blocks[block as usize]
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
    let (origin_block, origin_floor, origin_overlay) = (origin.block, origin.floor, origin.overlay);
    let block = world.blocks[editor.draw_block as usize].clone();
    let team = editor.draw_team;
    let rotation = editor.rotation;
    if block.is_multiblock() && (mode == -1 || mode == 0) {
        EditorTool::Pencil.touched(editor, world, x, y, -1, combat, access, frame)?;
        return Ok(());
    }
    if (mode == -1 || mode == 0) && world.blocks[origin_block as usize].is_multiblock() {
        return Ok(());
    }
    if mode == -1 || mode == 0 {
        let destination = if block.is_overlay() {
            origin_overlay
        } else if block.is_floor() {
            origin_floor
        } else {
            origin_block
        };
        if destination == block.id {
            return Ok(());
        }
    }
    let origin_team = world.build(x, y).map_or(0, |build| build.team);
    if mode == 1
        && (!world.blocks[origin_block as usize].synthetic() || origin_team == editor.draw_team)
    {
        return Ok(());
    }
    if mode == 3
        && (!world.blocks[origin_block as usize].is_static() || origin_block == Blocks::CLIFF)
    {
        return Ok(());
    }
    if mode == 4
        && (!block.is_floor()
            || world.floors[&block.id].is_liquid
            || !world.floors[&origin_floor].is_liquid)
    {
        return Ok(());
    }
    let matches = |tile: &Tile| match mode {
        1 => {
            world.blocks[tile.block as usize].synthetic()
                && world
                    .build(tile.x as i32, tile.y as i32)
                    .map_or(0, |build| build.team)
                    == origin_team
        }
        2 => {
            if origin_block != Blocks::AIR {
                tile.block == origin_block
            } else {
                origin_overlay != Blocks::AIR && tile.overlay == origin_overlay
            }
        }
        3 => world.blocks[tile.block as usize].is_static() && tile.block != Blocks::CLIFF,
        4 => tile.floor == origin_floor && tile.overlay == origin_overlay,
        _ => {
            if block.is_overlay() {
                tile.overlay == origin_overlay
                    && (world.floors[&tile.floor].has_surface()
                        || !world.floors[&tile.floor].needs_surface)
            } else if block.is_floor() {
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
                if origin_block != Blocks::AIR {
                    EditorTile::set_block(
                        editor,
                        world,
                        x,
                        y,
                        Blocks::AIR,
                        0,
                        0,
                        false,
                        combat,
                        access,
                        frame,
                    )?;
                } else {
                    EditorTile::set_overlay(editor, world, x, y, Blocks::AIR, false);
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
                        !world.blocks[other.block as usize].is_static()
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
                        Blocks::AIR
                    } else {
                        Blocks::CLIFF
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
            4 => EditorTile::set_overlay(editor, world, x, y, block.id, false),
            _ => {
                if block.save_data {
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
                if block.is_overlay() {
                    EditorTile::set_overlay(editor, world, x, y, block.id, false);
                } else if block.is_floor() {
                    EditorTile::set_floor(editor, world, x, y, block.id, false);
                    if !world.blocks[world.tiles.getn(x, y).overlay as usize].is_overlay()
                        && !world.floors[&block.id].supports_overlay
                    {
                        EditorTile::set_overlay(editor, world, x, y, Blocks::AIR, false);
                    }
                } else {
                    EditorTile::set_block(
                        editor, world, x, y, block.id, team, 0, false, combat, access, frame,
                    )?;
                }
                if !block.synthetic() && block.save_config {
                    place_ended(world, x, y, block.id, rotation, combat, access, frame)?;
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
