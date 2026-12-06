// Source: core/src/mindustry/input/InputHandler.java (drawCommanded / drawUnitSelection)
// Source: arc-core/src/arc/graphics/g2d/Fill.java (lightInner)
use super::{InputHandler, command_selection_queries as queries};
use crate::{
    TeamId,
    ai::{
        types::{ControllerState, command_ai::CommandPosition, command_target::CommandTarget},
        unit_command::UnitCommand,
    },
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec2},
    },
    core::World,
    entities::{Unit, UnitWorld, unit_ref::UnitRef, units::unit_controller::UnitControllerKind},
    game::{Rules, Team, team},
    graphics::{
        Drawf, Layer, Pal,
        draw::{DrawList, TextureRegion},
        drawf::line_poly,
    },
    type_::UnitEntityKind,
    world::{
        Building, BuildingRef, TILE_SIZE,
        blocks::{distribution::runtime::LogisticsState, payloads::PayloadState},
        command_building::CommandPositionRef,
    },
};

/// Regions come from the actual atlas and Icon font, including Icon.upload/download.
pub struct CommandSelectionRegions<'a> {
    pub white: &'a TextureRegion,
    pub block_select: &'a TextureRegion,
    pub download: &'a TextureRegion,
    pub upload: &'a TextureRegion,
}

/// Register the three original world layers. The existing DrawList preserves
/// submission order within a layer; no entity or command state is copied.
pub fn draw_commanded(
    draw: &mut DrawList,
    handler: &InputHandler,
    world: &World,
    units: &UnitWorld,
    time: f32,
    regions: &CommandSelectionRegions<'_>,
) {
    let z = draw.z;
    draw.z = Layer::PLANS;
    draw_commanded_layer(draw, handler, world, units, time, regions, true);
    draw.z = Layer::GROUND_UNIT - 1.0;
    draw_commanded_layer(draw, handler, world, units, time, regions, false);
    draw.z = Layer::OVERLAY_UI;
    if handler.command_mode {
        let selected = handler.command_units.borrow();
        for reference in selected.iter() {
            if let Some(ControllerState::Command(ai)) = units.controller_ref(world, reference) {
                let command = &world.unit_commands[ai.current_command() as usize];
                if let Some(target) = &ai.attack_target {
                    if command.draw_target {
                        let position = target_position(target, world, units);
                        Drawf::target(draw, position.x, position.y, 6.0, 1.0, Pal::REMOVE, time);
                    }
                }
            }
        }
    }
    draw.z = z;
}

fn draw_commanded_layer(
    draw: &mut DrawList,
    handler: &InputHandler,
    world: &World,
    units: &UnitWorld,
    time: f32,
    regions: &CommandSelectionRegions<'_>,
    flying: bool,
) {
    if handler.command_mode {
        // This is the original drawCommanded's allowCommand maintenance, in
        // addition to DesktopInput's validity/team maintenance during update.
        handler.command_units.borrow_mut().retain(|reference| {
            queries::is_commandable_unit(units.resolve_ref(world, reference, None))
        });
        let selected = handler.command_units.borrow();
        for reference in selected.iter() {
            let unit = units.resolve_ref(world, reference, None);
            let color = if matches!(unit.controller, UnitControllerKind::Logic(_)) {
                Team::get(team::MALIS as i32).color
            } else {
                Pal::ACCENT
            };
            let controller = units.controller_ref(world, reference);
            let command_ai = match controller {
                Some(ControllerState::Command(ai)) => Some(ai),
                _ => None,
            };
            let mut last_position = None;
            if let Some(ai) = command_ai {
                let command = &world.unit_commands[ai.current_command() as usize];
                last_position = ai
                    .attack_target
                    .as_ref()
                    .map(|target| target_position(target, world, units))
                    .or(ai.target_pos);
                if (unit.is_flying() || units.resolve_unit_type(unit.type_ref()).allow_leg_step) != flying {
                    continue;
                }
                if let Some(target) = ai.target_pos {
                    if command.draw_target {
                        let destination = ai
                            .attack_target
                            .as_ref()
                            .map(|target| target_position(target, world, units))
                            .unwrap_or(target);
                        Drawf::limit_line(
                            draw,
                            [unit.x, unit.y],
                            [destination.x, destination.y],
                            unit.hit_size + 1.0,
                            6.5,
                            alpha(color, 0.5),
                        );
                        if ai.attack_target.is_none() {
                            square(draw, destination, 3.5, alpha(color, 0.5));
                            if ai.current_command() == UnitCommand::ENTER_PAYLOAD {
                                if let Some(building) = world
                                    .build_world(destination.x, destination.y)
                                    .filter(|building| {
                                        world.resolve_block(&building.block).accepts_unit_payloads
                                            && building.team == unit.team
                                    })
                                {
                                    let tile = world.resolve_tile(building.tile_ref());
                                    let block = world.resolve_block(&tile.block);
                                    Drawf::selected(
                                        draw,
                                        tile.x as i32,
                                        tile.y as i32,
                                        block.size,
                                        block.offset,
                                        color,
                                        regions.block_select,
                                    );
                                } else {
                                    Drawf::cross(
                                        draw,
                                        destination.x,
                                        destination.y,
                                        7.0,
                                        Pal::REMOVE,
                                    );
                                }
                            }
                        }
                    }
                }
            }

            let radius = unit.hit_size + 1.0;
            light_inner(
                draw,
                regions.white,
                Vec2::new(unit.x, unit.y),
                6,
                Mathf::max(0.0, radius * 0.8),
                radius,
                color,
            );
            draw.stroke = 1.0;
            draw.color = color;
            line_poly(draw, unit.x, unit.y, 6, radius + 0.5, 0.0);
            draw.reset();
            let mut last_position = last_position.unwrap_or(Vec2::new(unit.x, unit.y));

            if let Some(ai) = command_ai {
                let command = &world.unit_commands[ai.current_command() as usize];
                if command.draw_target && !ai.command_queue.is_empty() {
                    for next in &ai.command_queue {
                        let position = command_position(next, world, units);
                        Drawf::limit_line(
                            draw,
                            [last_position.x, last_position.y],
                            [position.x, position.y],
                            6.5,
                            6.5,
                            alpha(color, 0.5),
                        );
                        last_position = position;
                        match next {
                            CommandPosition::Position(_) => {
                                square(draw, position, 3.5, alpha(color, 0.5))
                            }
                            CommandPosition::Target(_) => Drawf::target(
                                draw,
                                position.x,
                                position.y,
                                6.0,
                                1.0,
                                Pal::REMOVE,
                                time,
                            ),
                        }
                    }
                }
                if let Some(target) = ai.target_pos {
                    if ai.current_command() == UnitCommand::LOOP_PAYLOAD
                        && matches!(
                            unit.entity_kind,
                            UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload
                        )
                    {
                        draw.color = alpha(color, 0.4 + Mathf::absin(time, 5.0, 0.5));
                        let has_payload = !unit.payloads.is_empty();
                        loop_icon(
                            draw,
                            if has_payload {
                                regions.download
                            } else {
                                regions.upload
                            },
                            target,
                        );
                        if let Some(next) = ai.command_queue.first() {
                            loop_icon(
                                draw,
                                if !has_payload {
                                    regions.download
                                } else {
                                    regions.upload
                                },
                                command_position(next, world, units),
                            );
                        }
                        draw.color = Color::WHITE;
                    }
                }
            }
        }
        drop(selected);
        if flying {
            for reference in &handler.command_buildings {
                let building = world.resolve_building_ref(units, reference, None);
                let hit_size = building_hit_size(building, world);
                square(
                    draw,
                    Vec2::new(building.x, building.y),
                    hit_size / 1.4 + 1.0,
                    Pal::ACCENT,
                );
                if let Some(position) = building_command_position(reference, world, units) {
                    let position = *position.borrow();
                    Drawf::limit_line(
                        draw,
                        [building.x, building.y],
                        [position.x, position.y],
                        hit_size / 2.0,
                        6.5,
                        alpha(Pal::ACCENT, 0.5),
                    );
                    square(draw, position, 3.5, alpha(Pal::ACCENT, 0.5));
                }
            }
        }
    }
    draw.reset();
}

/// OverlayRenderer calls this after configured-building overlays, including
/// while the local player has no unit.
pub fn draw_unit_selection(
    draw: &mut DrawList,
    handler: &InputHandler,
    world: &World,
    units: &UnitWorld,
    team: TeamId,
    rules: &Rules,
    cursor: Vec2,
    time: f32,
) {
    if handler.command_rect && handler.command_mode {
        let width = cursor.x - handler.command_rect_x;
        let height = cursor.y - handler.command_rect_y;
        let selected = queries::selected_command_units(
            world,
            units,
            team,
            handler.command_rect_x,
            handler.command_rect_y,
            width,
            height,
            |_| true,
        );
        for reference in &selected {
            draw_command_unit(
                draw,
                handler,
                units.resolve_ref(world, reference, None),
                reference,
                time,
            );
        }
        if selected.is_empty() {
            for reference in queries::selected_command_buildings(
                world,
                units,
                team,
                handler.command_rect_x,
                handler.command_rect_y,
                width,
                height,
                rules,
            ) {
                let building = world.resolve_building_ref(units, &reference, None);
                Drawf::poly(
                    draw,
                    building.x,
                    building.y,
                    4,
                    building_hit_size(building, world) / 1.4 + 0.5 + Mathf::absin(time, 4.0, 1.0),
                    0.0,
                    if handler.command_buildings.contains(&reference) {
                        Pal::REMOVE
                    } else {
                        Pal::ACCENT
                    },
                );
            }
        }
        draw.color = alpha(Pal::ACCENT, 0.3);
        // Fill.crect delegates to Draw.rect, whose explicit dimensions still
        // consume Draw.xscl/yscl around the original unscaled center.
        let scaled_width = width * draw.scale[0];
        let scaled_height = height * draw.scale[1];
        draw.rect(
            handler.command_rect_x + width / 2.0 - scaled_width / 2.0,
            handler.command_rect_y + height / 2.0 - scaled_height / 2.0,
            scaled_width,
            scaled_height,
        );
    }
    if handler.command_mode && !handler.command_rect {
        if let Some(reference) =
            queries::selected_command_unit(world, units, team, cursor.x, cursor.y)
        {
            let selected = handler.command_units.borrow();
            // DesktopInput inherits InputHandler.multiUnitSelect() == false.
            if !(selected.len() == 1 && selected.contains(&reference)) {
                drop(selected);
                draw_command_unit(
                    draw,
                    handler,
                    units.resolve_ref(world, &reference, None),
                    &reference,
                    time,
                );
            }
        }
    }
}

fn draw_command_unit(
    draw: &mut DrawList,
    handler: &InputHandler,
    unit: &Unit,
    reference: &UnitRef,
    time: f32,
) {
    Drawf::poly(
        draw,
        unit.x,
        unit.y,
        6,
        unit.hit_size + Mathf::absin(time, 4.0, 1.0),
        0.0,
        if handler.command_units.borrow().contains(reference) {
            Pal::REMOVE
        } else {
            Pal::ACCENT
        },
    );
}

fn building_hit_size(building: &Building, world: &World) -> f32 {
    world
        .resolve_block(&world.resolve_tile(building.tile_ref()).block)
        .size as f32
        * TILE_SIZE
}

fn building_command_position(
    reference: &BuildingRef,
    world: &World,
    units: &UnitWorld,
) -> Option<CommandPositionRef> {
    let building = world.resolve_building_ref(units, reference, None);
    let current = world
        .buildings
        .get(&building.id)
        .is_some_and(|other| other.reference == *reference);
    if current {
        if let Some(LogisticsState::Core(state)) = world.logistics.states.get_ref(reference) {
            return state.command_position.clone();
        }
        return world
            .payloads
            .states
            .get(&building.id)
            .and_then(payload_command_position);
    }
    let parts = world.building_ref_parts(units);
    let payload = parts.find_payload(reference).unwrap();
    if let Some(LogisticsState::Core(state)) = payload.logistics.as_deref() {
        return state.command_position.clone();
    }
    payload
        .payloads
        .as_deref()
        .and_then(payload_command_position)
}

fn payload_command_position(state: &PayloadState) -> Option<CommandPositionRef> {
    match state {
        PayloadState::Units(state) => state.command_position(),
        PayloadState::Extra(state) => state.command_position(),
        _ => None, // The inherited Building.getCommandPosition() returns null.
    }
}

fn target_position(target: &CommandTarget, world: &World, units: &UnitWorld) -> Vec2 {
    match target {
        CommandTarget::Unit(reference) => {
            let unit = units.resolve_ref(world, reference, None);
            Vec2::new(unit.x, unit.y)
        }
        CommandTarget::Building(reference) => {
            let building = world.resolve_building_ref(units, reference, None);
            Vec2::new(building.x, building.y)
        }
    }
}

fn command_position(position: &CommandPosition, world: &World, units: &UnitWorld) -> Vec2 {
    match position {
        CommandPosition::Position(position) => *position,
        CommandPosition::Target(target) => target_position(target, world, units),
    }
}

fn loop_icon(draw: &mut DrawList, region: &TextureRegion, position: Vec2) {
    draw.sprite(
        &region.name,
        position.x,
        position.y + 11.0,
        8.0,
        8.0 / (region.width / region.height),
        0.0,
    );
}

fn square(draw: &mut DrawList, position: Vec2, radius: f32, color: Color) {
    Drawf::square(
        draw,
        position.x,
        position.y,
        radius,
        45.0,
        color,
        alpha(Pal::GRAY, color.a),
        1.0,
    );
}

fn alpha(color: Color, a: f32) -> Color {
    Color { a, ..color }
}

fn light_inner(
    draw: &mut DrawList,
    white: &TextureRegion,
    position: Vec2,
    sides: i32,
    inner_radius: f32,
    radius: f32,
    color: Color,
) {
    let space = 360.0 / sides as f32;
    for i in 0..sides {
        let first = space * i as f32;
        let next = space * (i + 1) as f32;
        let point = |angle, radius| {
            [
                position.x + Angles::trnsx(angle, radius),
                position.y + Angles::trnsy(angle, radius),
            ]
        };
        draw.textured_quad(
            &white.name,
            [
                point(first, inner_radius),
                point(first, radius),
                point(next, radius),
                point(next, inner_radius),
            ],
            [
                alpha(color, 0.0),
                alpha(color, 0.7),
                alpha(color, 0.7),
                alpha(color, 0.0),
            ],
        );
    }
}
