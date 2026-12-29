// Source: core/src/mindustry/graphics/OverlayRenderer.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java (drawDisabled)
// Source: core/src/mindustry/input/InputHandler.java (drawArrow, canDropItem)
use super::{
    DrawList, Drawf, Layer, Pal, TextureRegion, Viewport,
    block_placement::BlockPlacement,
    building_selection,
    drawf::{axis_square, dash_circle_lines, line_poly},
};
use crate::{
    EntityId, TeamId,
    ai::types::ControllerState,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rect, geom::Geometry},
    },
    core::{Logic, World, runtime_context::RuntimeServices},
    entities::{UnitCombatAccess, UnitRef},
    game::{Team, Teams},
    input::InputHandler,
    ui::Bundle,
    world::{Building, BuildingRef, TILE_SIZE, draw::sprite},
};

fn circle(draw: &mut DrawList, x: f32, y: f32, radius: f32) {
    line_poly(draw, x, y, 11 + (radius * 0.4) as i32, radius, 0.0);
}

#[derive(Clone, Debug)]
enum ControlTarget {
    Unit(UnitRef),
    Building(BuildingRef),
}

/// The last selected object remains live through fade-out and is also used by
/// UnitType.applyColor when Groups.draw submits the unit on the next frame.
#[derive(Clone, Debug, Default)]
pub(crate) struct ControlSelection {
    last: Option<ControlTarget>,
    fade: f32,
}

impl ControlSelection {
    pub(crate) fn check_apply(&self, reference: &UnitRef, mix: &mut Color) {
        if self.fade > 0.001
            && matches!(&self.last, Some(ControlTarget::Unit(unit)) if unit == reference)
        {
            if mix.a > 0.001 {
                mix.lerp(Pal::ACCENT, self.fade);
                mix.a = mix.a.max(self.fade);
            } else {
                *mix = Color {
                    a: self.fade,
                    ..Pal::ACCENT
                };
            }
        }
    }
}

pub fn draw_control_selection(
    logic: &mut Logic,
    player_id: EntityId,
    input: &InputHandler,
    [x, y]: [f32; 2],
    control: bool,
    draw: &mut DrawList,
) -> std::io::Result<()> {
    let player = logic.players.player(player_id);
    let mut selection = match input.selected_unit(
        x,
        y,
        player,
        &mut logic.world,
        &mut logic.units,
        &logic.state.rules,
    )? {
        Some(unit) => Some(ControlTarget::Unit(unit)),
        None => input
            .selected_control_build(x, y, player, &logic.world, &logic.units, &logic.state)?
            .map(ControlTarget::Building),
    };
    if !control || !logic.state.rules.possession_allowed {
        selection = None;
    }
    let state = &mut draw.control_selection;
    state.fade = Mathf::lerp_delta(
        state.fade,
        if selection.is_some() { 1.0 } else { 0.0 },
        0.1,
        logic.time.delta,
    );
    if selection.is_some() {
        state.last = selection;
    }
    let fade = state.fade;
    let (x, y, hit_size, block_icon) = match &state.last {
        None => return Ok(()),
        Some(ControlTarget::Unit(reference)) => {
            let unit = logic.units.resolve_ref(&logic.world, reference, None);
            if !unit.is_ai() {
                return Ok(());
            }
            let icon = if unit.entity_kind == crate::type_::unit_type::UnitEntityKind::Block {
                let tile = logic
                    .units
                    .block_units
                    .values()
                    .find(|proxy| proxy.unit.reference == *reference)
                    .unwrap()
                    .tile
                    .as_ref()
                    .unwrap();
                let build = logic.world.resolve_building_ref(&logic.units, tile, None);
                logic.world.resolve_block(&build.block).full_icon.as_ref()
            } else {
                None
            };
            (unit.x, unit.y, unit.hit_size, icon)
        }
        Some(ControlTarget::Building(reference)) => {
            let build = logic
                .world
                .resolve_building_ref(&logic.units, reference, None);
            let tile = logic.world.resolve_tile(build.tile_ref());
            let size = logic.world.resolve_block(&tile.block).size as f32 * TILE_SIZE;
            (build.x, build.y, size, None)
        }
    };
    draw.reset();
    draw.z = Layer::OVERLAY_UI;
    draw.mix = Pal::ACCENT;
    draw.color.a = fade;
    if let Some(icon) = block_icon {
        sprite(draw, icon, x, y, 0.0);
    }
    let length = hit_size * 1.5 + fade * 2.5;
    for i in 0..4 {
        let rotation = (i * 90 + 45) as f32 + (-logic.time.time) % 360.0;
        draw.sprite(
            "select-arrow",
            x + Angles::trnsx(rotation, length),
            y + Angles::trnsy(rotation, length),
            length / 1.9,
            length / 1.9,
            rotation - 135.0,
        );
    }
    draw.reset();
    Ok(())
}

pub fn draw_zones(
    logic: &Logic,
    player_id: EntityId,
    view: Viewport,
    build_fade: f32,
    draw: &mut DrawList,
) {
    let player = logic.players.player(player_id);
    let time = logic.time.time;
    let state = &logic.state;
    let rules = &state.rules;
    draw.reset();
    draw.z = Layer::OVERLAY_UI;
    draw.stroke = build_fade * 2.0;
    if build_fade > 0.005 {
        if rules.polygon_core_protection {
            building_selection::draw_protected_core_edges(
                &logic.world,
                &logic.units,
                rules,
                &state.teams,
                player.team,
                time,
                build_fade,
                draw,
            );
        } else {
            let camera = view.bounds();
            let mut bounds = Rect::default();
            state.teams.each_enemy_core(
                player.team,
                &logic.world,
                |core| {
                    let radius = rules.build_radius(core.team);
                    bounds.set_centered_square(core.x, core.y, radius * 2.0);
                    if radius > 0.0 && camera.overlaps(bounds) {
                        draw.color = Color::DARK_GRAY;
                        circle(draw, core.x, core.y - 2.0, radius);
                        draw.color = Pal::ACCENT;
                        draw.color.lerp(
                            Team::get(i32::from(core.team)).color,
                            0.5 + Mathf::absin(time, 10.0, 0.5),
                        );
                        circle(draw, core.x, core.y, radius);
                    }
                },
                &logic.units,
            );
        }
    }
    if state.has_spawns() {
        const MARGIN: f32 = TILE_SIZE * 11.0;
        let radius = rules.drop_zone_radius;
        draw.stroke = 2.0;
        draw.color = Color::GRAY;
        draw.color
            .lerp(Color::LIGHT_GRAY, Mathf::absin(time, 8.0, 1.0));
        for &position in logic.spawner.get_spawns() {
            let tile = logic.world.tile_at(position).unwrap();
            let (x, y) = (tile.worldx(), tile.worldy());
            if Mathf::within(x, y, player.x, player.y, radius + MARGIN) {
                let distance = Mathf::dst(player.x, player.y, x, y);
                draw.color.a = Mathf::clamp(1.0 - (distance - radius) / MARGIN);
                dash_circle_lines(draw, x, y, radius);
            }
        }
    }
    draw.reset();
}

pub fn draw_hover_status(
    world: &World,
    building: &Building,
    team: TeamId,
    rotate: bool,
    cancel: impl FnOnce() -> TextureRegion,
    arrow: impl FnOnce() -> TextureRegion,
    draw: &mut DrawList,
) {
    let block = world.resolve_block(&building.block);
    draw.reset();
    draw.z = Layer::OVERLAY_UI;
    if !building.enabled && block.draw_disabled {
        draw.color = Color::SCARLET;
        draw.color.a = 0.8;
        draw.sprite(cancel().name, building.x, building.y, 6.0, 6.0, 0.0);
        draw.reset();
    }
    if rotate && block.rotate && block.quick_rotate && Teams::can_interact(team, building.team) {
        let distance = (block.size / 2) as f32 * TILE_SIZE;
        let dir = Geometry::d4(building.rotation);
        let x = building.tile_x() as f32 * TILE_SIZE + block.offset + dir.x as f32 * distance;
        let y = building.tile_y() as f32 * TILE_SIZE + block.offset + dir.y as f32 * distance;
        let rotation = (building.rotation * 90 - 90) as f32;
        let arrow = arrow();
        draw.color = Pal::ACCENT_BACK;
        sprite(draw, &arrow, x, y - 1.0, rotation);
        draw.color = Pal::ACCENT;
        sprite(draw, &arrow, x, y, rotation);
        draw.color.a = 0.3 + Mathf::absin(world.time, 4.0, 0.2);
        let size = block.size as f32 * TILE_SIZE;
        draw.rect(building.x - size / 2.0, building.y - size / 2.0, size, size);
        draw.reset();
    }
}

pub fn draw_logic_control(logic: &Logic, reference: &UnitRef, draw: &mut DrawList) {
    let Some(ControllerState::Logic(ai)) = logic.units.controller_ref(&logic.world, reference)
    else {
        return;
    };
    let Some(controller) = &ai.controller else {
        return;
    };
    let build = logic
        .world
        .resolve_building_ref(&logic.units, controller, None);
    let block = logic.world.resolve_block(&build.block);
    if !logic.world.building_is_valid(build) || (block.privileged && !logic.state.is_editor()) {
        return;
    }
    let unit = logic.units.resolve_ref(&logic.world, reference, None);
    draw.z = Layer::OVERLAY_UI;
    Drawf::square(
        draw,
        build.x,
        build.y,
        block.size as f32 * TILE_SIZE / 2.0 + 2.0,
        45.0,
        Pal::ACCENT,
        Pal::GRAY,
        1.0,
    );
    let length = unit.hit_size * 2.0;
    if !unit.within(build.x, build.y, length) {
        Drawf::arrow(
            draw,
            unit.x,
            unit.y,
            build.x,
            build.y,
            length,
            4.0,
            Pal::ACCENT,
        );
    }
}

pub fn draw_dragged_item(
    logic: &Logic,
    player_id: EntityId,
    input: &InputHandler,
    mobile: bool,
    [x, y]: [f32; 2],
    draw: &mut DrawList,
) -> Option<BuildingRef> {
    let player = logic.players.player(player_id);
    let world = &logic.world;
    let unit = player.unit(world, &logic.units).unwrap();
    let icon = world.items[unit.stack.item as usize]
        .full_icon
        .as_ref()
        .unwrap();
    draw.reset();
    draw.z = Layer::OVERLAY_UI;
    draw.sprite(&icon.name, x, y, 8.0, 8.0, 0.0);
    draw.color = Pal::ACCENT;
    circle(draw, x, y, 6.0 + Mathf::absin(logic.time.time, 5.0, 1.0));
    draw.reset();
    let range = if mobile {
        InputHandler::MOBILE_PLAYER_SELECT_RANGE
    } else {
        InputHandler::PLAYER_SELECT_RANGE
    };
    if input.can_tap_player_in_range(x, y, player, world, &logic.units, range) {
        return None;
    }
    let build = world.build_world(x, y)?;
    (Teams::can_interact(player.team, build.team)
        && Mathf::within(
            player.x,
            player.y,
            build.x,
            build.y,
            InputHandler::ITEM_TRANSFER_RANGE,
        )
        && input.can_deposit_item(build, world, &logic.state.rules))
    .then(|| build.object_ref())
}

/// Query the same virtual acceptStack implementation as the actual transfer.
pub fn accepts_drop(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    player_id: EntityId,
    target: &BuildingRef,
) -> std::io::Result<bool> {
    logic.with_frame(services, |world, units, _, frame| {
        let player = frame.players.player(player_id);
        let stack = player.unit(world, units).unwrap().stack;
        Ok(
            crate::world::blocks::distribution::stack_refs::accept_stack_ref(
                world,
                &UnitCombatAccess::new(units),
                frame,
                target,
                stack.item,
                stack.amount,
                Some(player.team),
                None,
                None,
            ) > 0,
        )
    })
}

pub fn draw_drop_target(
    logic: &Logic,
    target: &BuildingRef,
    bundle: &Bundle,
    pixelate: bool,
    measure: &dyn Fn(&str) -> [f32; 2],
    draw: &mut DrawList,
) {
    let world = &logic.world;
    let building = world.resolve_building_ref(&logic.units, target, None);
    let block = world.resolve_block(&building.block);
    let valid = world.allow_deposit(building, &logic.state.rules);
    let size = block.size as f32 * TILE_SIZE / 2.0 + Mathf::absin(logic.time.time, 5.0, 1.0);
    draw.stroke = 3.0;
    draw.color = Pal::GRAY;
    axis_square(draw, building.x, building.y, size + 3.0);
    draw.stroke = 1.0;
    draw.color = if valid { Pal::PLACE } else { Pal::REMOVE };
    axis_square(draw, building.x, building.y, size + 2.0);
    draw.reset();
    if !valid {
        BlockPlacement {
            world,
            block,
            x: building.tile_x(),
            y: building.tile_y(),
            rotation: building.rotation,
            valid,
            bundle,
            pixelate,
            measure,
        }
        .text(draw, bundle.get("bar.onlycoredeposit").unwrap(), false);
    }
}
