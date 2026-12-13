// Source: core/src/mindustry/input/MobileInput.java (drawTop)
// Source: core/src/mindustry/input/InputHandler.java (selection rendering)
use super::MobileInput;
use crate::{
    arc::{graphics::Color, math::{Rect, Vec2}},
    content::{Blocks, Planets}, core::Logic, entities::comp::Player,
    game::team::DERELICT,
    graphics::{DrawList, Drawf, Layer, Pal, draw::{FontKind, Primitive, RegionSource}},
    input::{InputHandler, PlaceMode, placement::{NormalizeDrawResult, Placement}},
    world::{Block, TILE_SIZE, build::{Build, BuildEnvironment}},
};

pub(super) fn draw_break_selection(
    input: &MobileInput, logic: &Logic, player: &Player, regions: &dyn RegionSource,
    cursor: [i32; 2], draw: &mut DrawList,
) {
    let world = &logic.world;
    let result = Placement::normalize_draw_area(world.resolve_block(&world.block_ref(Blocks::AIR)),
        input.line_start_x, input.line_start_y, cursor[0], cursor[1], false, InputHandler::MAX_LENGTH, 1.0);
    let area = Placement::normalize_area(input.line_start_x, input.line_start_y,
        cursor[0], cursor[1], input.handler.rotation, false, InputHandler::MAX_LENGTH);
    let rules = logic.state.rules.borrow();
    for x in area.x..=area.x2 {
        for y in area.y..=area.y2 {
            let Some(tile) = world.tile_building(x, y) else { continue; };
            if !Build::valid_break_with_rules(world, &rules, player.team, tile.x as i32, tile.y as i32) { continue; }
            selected(draw, tile.x as i32, tile.y as i32, world.resolve_block(&tile.block), Pal::REMOVE, regions);
        }
    }
    let bounds = draw_bounds(result);
    draw.color = Pal::REMOVE;
    draw.stroke = 1.0;
    if !player.dead(world, &logic.units) {
        for reference in &player.unit(world, &logic.units).unwrap().plans {
            let plan = reference.borrow();
            if !plan.breaking && plan.bounds(world).overlaps(bounds) {
                selected(draw, plan.x, plan.y, world.resolve_block(plan.block.as_ref().unwrap()), Pal::REMOVE, regions);
            }
        }
    }
    for reference in &input.handler.select_plans {
        let plan = reference.borrow();
        if !plan.breaking && plan.bounds(world).overlaps(bounds) {
            selected(draw, plan.x, plan.y, world.resolve_block(plan.block.as_ref().unwrap()), Pal::REMOVE, regions);
        }
    }
    if let Some(team) = logic.state.teams.get(player.team) {
        for reference in team.plans.borrow().iter() {
            let plan = reference.borrow();
            let block = world.resolve_block(&plan.block);
            if Build::bounds(block, plan.x as i32, plan.y as i32).overlaps(bounds) {
                selected(draw, plan.x as i32, plan.y as i32, block, Pal::REMOVE, regions);
            }
        }
    }
    outline(draw, result, Pal::REMOVE_BACK, Pal::REMOVE);
}

pub(super) fn draw_top(
    input: &MobileInput, logic: &Logic, player: &Player, regions: &dyn RegionSource,
    mouse_world: Vec2, camera_scale: f32, max_schematic_size: i32, draw: &mut DrawList,
) {
    match input.mode {
        PlaceMode::SchematicSelect => {
            let result = normalized_selection(input, logic, max_schematic_size);
            outline(draw, result, Pal::ACCENT_BACK, Pal::ACCENT);
            let width = ((result.x2 - result.x) / TILE_SIZE) as i32;
            let height = ((result.y2 - result.y) / TILE_SIZE) as i32;
            let offset = 5.0 / camera_scale * TILE_SIZE;
            let z = draw.z;
            let ints = draw.text_integer_positions;
            draw.z = Layer::END_PIXELED;
            draw.text_integer_positions = false;
            draw.color = Pal::ACCENT;
            draw.text(format!("{width}x{height} ({})", width * height), [
                mouse_world.x + if mouse_world.x > input.line_start_x as f32 * TILE_SIZE { offset } else { -offset },
                mouse_world.y + if mouse_world.y > input.line_start_y as f32 * TILE_SIZE { offset } else { -offset },
            ], 1.0 / camera_scale, 0.0, 8, FontKind::Outline);
            draw.color = Color::WHITE;
            draw.text_integer_positions = ints;
            draw.z = z;
        }
        PlaceMode::RebuildSelect => draw_rebuild_selection(input, logic, player, regions, draw),
        _ => {}
    }
}

fn draw_rebuild_selection(input: &MobileInput, logic: &Logic, player: &Player, regions: &dyn RegionSource, draw: &mut DrawList) {
    let result = normalized_selection(input, logic, 0);
    outline(draw, result, Pal::SAP_BULLET_BACK, Pal::SAP_BULLET);
    let bounds = draw_bounds(result);
    let world = &logic.world;
    if let Some(team) = logic.state.teams.get(player.team) {
        for reference in team.plans.borrow().iter() {
            let plan = reference.borrow();
            let block = world.resolve_block(&plan.block);
            if Build::bounds(block, plan.x as i32, plan.y as i32).overlaps(bounds) {
                selected(draw, plan.x as i32, plan.y as i32, block, Pal::SAP_BULLET, regions);
            }
        }
    }
    let area = Placement::normalize_area(input.line_start_x, input.line_start_y,
        input.last_line_x, input.last_line_y, input.handler.rotation, false, 999_999_999);
    let visibility = logic.build_visibility();
    let environment = BuildEnvironment {
        state: &logic.state, fog: &logic.fog, visibility: &visibility,
        advanced_launch_pad_unlocked: logic.advanced_launch_pad_unlocked(), sun_id: Planets::SUN,
    };
    let context = environment.context(world, &logic.units);
    let rules = logic.state.rules.borrow();
    let mut visited = std::collections::HashSet::new();
    for x in area.x..=area.x2 {
        for y in area.y..=area.y2 {
            let Some(tile) = world.tile_building(x, y) else { continue; };
            if !visited.insert(tile.pos()) { continue; }
            let Some(building) = world.build_at(tile.pos()) else { continue; };
            let block = world.resolve_block(&building.block);
            if !player.dead(world, &logic.units) && !rules.editor && player.team != DERELICT
                && building.team == DERELICT
                && block.unlocked_now_host_rules(logic.state.is_campaign(), logic.network_client, &rules.researched)
                && Build::valid_place(&context, &building.block, player.team,
                    building.tile_x(), building.tile_y(), building.rotation, true, true)
            {
                selected(draw, tile.x as i32, tile.y as i32, world.resolve_block(&tile.block), Pal::SAP_BULLET, regions);
            }
        }
    }
}

fn normalized_selection(input: &MobileInput, logic: &Logic, max_length: i32) -> NormalizeDrawResult {
    Placement::normalize_draw_area(logic.world.resolve_block(&logic.world.block_ref(Blocks::AIR)),
        input.line_start_x, input.line_start_y, input.last_line_x, input.last_line_y, false, max_length, 1.0)
}
fn draw_bounds(result: NormalizeDrawResult) -> Rect {
    Rect::new(result.x, result.y, result.x2 - result.x, result.y2 - result.y)
}
fn selected(draw: &mut DrawList, x: i32, y: i32, block: &Block, color: Color, regions: &dyn RegionSource) {
    Drawf::selected(draw, x, y, block.size, block.offset, color, &regions.region("block-select"));
}
fn outline(draw: &mut DrawList, area: NormalizeDrawResult, back: Color, front: Color) {
    draw.stroke = 2.0;
    for (offset, color) in [(-1.0, back), (0.0, front)] {
        draw.color = color;
        draw.push(Primitive::Polyline { points: vec![
            [area.x, area.y + offset], [area.x2, area.y + offset],
            [area.x2, area.y2 + offset], [area.x, area.y2 + offset],
        ], stroke: 2.0, closed: true });
    }
}
