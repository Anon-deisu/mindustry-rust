// Source: core/src/mindustry/world/blocks/power/BeamNode.java
// Source: core/src/mindustry/world/Block.java (drawPotentialLinks)
use crate::{
    TeamId,
    arc::math::geom::Point2,
    core::World,
    entities::UnitCombatAccess,
    graphics::{DrawList, Drawf, Lod, Pal, draw::RegionSource},
    input::placement::Placement,
    world::{Block, TILE_SIZE, Tile, blocks::distribution::runtime::LogisticsBlock},
};

const DIRECTIONS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

pub fn change_placement_path(
    points: &mut Vec<Point2>,
    range: i32,
    size: i32,
    diagonal: bool,
    valid: impl FnMut(Point2) -> bool,
) {
    if !diagonal {
        Placement::calculate_nodes(points, valid, |point, other| {
            (point.x - other.x).abs().max((point.y - other.y).abs()) <= range + size - 1
        });
    }
}

pub fn draw_place(
    world: &World,
    access: &UnitCombatAccess<'_>,
    block: &Block,
    range: i32,
    team: TeamId,
    x: i32,
    y: i32,
    draw: &mut DrawList,
) {
    for (dx, dy) in DIRECTIONS {
        let offset = block.size / 2;
        let mut max_len = range + offset;
        let mut destination = None;
        for j in 1 + offset..=range + offset {
            let other = world
                .tile(x + j * dx, y + j * dy)
                .and_then(|tile| tile.build.as_ref())
                .map(|reference| {
                    super::super::defense::block_unit_world::resolve_building(
                        world, access, reference, None, None,
                    )
                });
            if other.is_some_and(|other| world.resolve_block(&other.block).insulated) {
                break;
            }
            if let Some(other) = other {
                if world.resolve_block(&other.block).has_power
                    && other.team == team
                    && super::PowerNode::definition_ref(world, &other.block).is_none()
                {
                    max_len = j;
                    destination = Some(other);
                    break;
                }
            }
        }
        Drawf::dash_line_auto(
            draw,
            Pal::PLACING,
            x as f32 * TILE_SIZE + dx as f32 * (TILE_SIZE * block.size as f32 / 2.0 + 2.0),
            y as f32 * TILE_SIZE + dy as f32 * (TILE_SIZE * block.size as f32 / 2.0 + 2.0),
            (x + dx * max_len) as f32 * TILE_SIZE,
            (y + dy * max_len) as f32 * TILE_SIZE,
        );
        if let Some(other) = destination {
            Drawf::square(
                draw,
                other.x,
                other.y,
                world.resolve_block(&other.block).size as f32 * TILE_SIZE / 2.0 + 2.5,
                0.0,
                Pal::ACCENT,
                Pal::GRAY,
                1.0,
            );
        }
    }
}

pub fn draw_potential_links(
    world: &World,
    access: &UnitCombatAccess<'_>,
    block: &Block,
    team: TeamId,
    x: i32,
    y: i32,
    opacity: f32,
    regions: &impl RegionSource,
    lod: &Lod,
    draw: &mut DrawList,
) {
    if !(block.consumes_power || block.outputs_power) || !block.has_power || !block.connected_power
    {
        return;
    }
    let Some(tile) = world.tile(x, y) else {
        return;
    };
    let (center_x, center_y) = (
        x as f32 * TILE_SIZE + block.offset,
        y as f32 * TILE_SIZE + block.offset,
    );
    super::placement_callbacks::each_node_link(
        world,
        access,
        &tile.object_ref(),
        &block.reference(),
        team,
        |reference| {
            let other = super::super::defense::block_unit_world::resolve_building(
                world, access, reference, None, None,
            );
            let definition = world.logistics.definitions[&other.block.object_id()].borrow();
            let node = world.resolve_block(&other.block);
            let laser = super::render::power_node_regions(&definition, node, regions);
            definition.power_node().unwrap().draw_place_link(
                [center_x, center_y],
                block.size,
                other,
                node.size,
                opacity,
                &laser,
                lod,
                draw,
            );
        },
    );
    super::beam_node::get_node_links(
        world,
        access,
        &tile.object_ref(),
        block,
        team,
        |reference| {
            let other = super::super::defense::block_unit_world::resolve_building(
                world, access, &reference, None, None,
            );
            let definition = world.logistics.definitions[&other.block.object_id()].borrow();
            let LogisticsBlock::BeamNode(config) = &*definition else {
                unreachable!()
            };
            let node = world.resolve_block(&other.block);
            draw.color = config.laser_color1;
            draw.color.a = opacity * 0.5;
            let distance = (other.x - center_x).abs().max((center_y - other.y).abs()) / TILE_SIZE;
            if distance > (1 + node.size / 2) as f32 {
                let direction = Tile::relative_float(other.x, other.y, center_x, center_y) as usize;
                let (dx, dy) = DIRECTIONS[direction];
                let offset = TILE_SIZE / 2.0 * node.size as f32;
                let end = offset + distance * TILE_SIZE
                    - (block.size + node.size) as f32 * TILE_SIZE / 2.0;
                let laser_name = format!("{}-beam", node.name);
                let end_name = format!("{}-beam-end", node.name);
                let laser = regions.region(if regions.has_region(&laser_name) {
                    &laser_name
                } else {
                    "power-beam"
                });
                let cap = regions.region(if regions.has_region(&end_name) {
                    &end_name
                } else {
                    "power-beam-end"
                });
                Drawf::laser_edge(
                    draw,
                    &laser,
                    &cap,
                    other.x + offset * dx as f32,
                    other.y + offset * dy as f32,
                    other.x + end * dx as f32,
                    other.y + end * dy as f32,
                    config.laser_width,
                    lod,
                );
            }
            Drawf::square(
                draw,
                other.x,
                other.y,
                node.size as f32 * TILE_SIZE / 2.0 + 2.0,
                45.0,
                Pal::PLACE,
                Pal::GRAY,
                1.0,
            );
        },
    );
}
