// Source: core/src/mindustry/entities/comp/BuilderComp.java (drawBuilding/drawPlan)
// Source: core/src/mindustry/input/InputHandler.java (drawOtherBuildPlans/allPlans/planMatches/drawBreaking)
use crate::renderer::Renderer;
use mindustry::{
    EntityId,
    arc::{graphics::Color, math::Mathf},
    core::Logic,
    entities::units::BuildPlan,
    game::Team,
    graphics::{
        DrawList, Drawf, FontKind, Layer, Pal,
        draw::{RegionSource, align},
        schematic_renderer::{PlanRenderOptions, PlanRenderer, PlanTexture},
    },
    input::InputHandler,
    world::{TILE_SIZE, build::{Build, BuildEnvironment}},
};
use std::error::Error;

/// OverlayRenderer.drawBottom shows teammates' previews even while the local player is dead.
pub fn draw_other_build_plans(
    logic: &mut Logic,
    player_id: EntityId,
    renderer: &mut Renderer,
    options: PlanRenderOptions,
    view: mindustry::graphics::Viewport,
    cursor: [f32; 2],
    pixelate: bool,
    ui_scale: f32,
    draw: &mut DrawList,
) -> Result<Vec<String>, Box<dyn Error>> {
    let world = &logic.world;
    let units = &logic.units;
    let team = logic.players.player(player_id).team;
    let now = mindustry::net::net::now_millis();
    let mut viewport = mindustry::arc::math::geom::Rect::new(
        view.x - view.width / 2.0, view.y - view.height / 2.0, view.width, view.height,
    );
    viewport.grow(TILE_SIZE * 2.0);
    let mut plans = PlanRenderer::new(world, renderer, options, "other-player-plan");
    let mut hovered = None;
    draw.z = Layer::PLANS;
    for id in logic.players.player_group.copy() {
        let player = logic.players.player_mut(id);
        // getPreviewPlans replaces the current group. Carry over the displayed
        // scale by block and tile before the old group leaves the player.
        if player.receiving_new_plan_group {
            let current = &player.preview_plans_current;
            for next in &mut player.preview_plans_assembling {
                if let Some(prev) = current.iter().find(|prev| {
                    prev.x == next.x && prev.y == next.y && prev.block == next.block
                }) {
                    next.anim_scale = prev.anim_scale;
                }
            }
        }
        player.preview_plans(now);
        if id == player_id || player.team != team {
            player.preview_plans_current.clear();
            continue;
        }
        player.preview_plans_dirty = false;
        if player.is_builder(world, units) {
            let unit = player.unit(world, units).unwrap();
            // InputHandler compares the player's coordinates with the current build plan.
            if unit.build_plan().is_some_and(|current| {
                player.x == current.x as f32 && player.y == current.y as f32
            }) && unit.actively_building(
                units.resolve_unit_type(unit.type_ref()), world, &logic.state.rules.borrow(),
                logic.state.is_editor(),
            ) {
                continue;
            }
        }
        let previews = &mut player.preview_plans_current;
        let mut visible = Vec::new();
        for (index, plan) in previews.iter_mut().enumerate() {
            if plan.block.is_none() || plan.is_done(world) { continue; }
            let bounds = plan.hitbox(world);
            if !bounds.overlaps(viewport) { continue; }
            let over = bounds.contains(cursor[0], cursor[1]);
            if over { hovered = Some((id, index)); }
            plan.anim_scale = Mathf::lerp_delta(plan.anim_scale, 1.0, 0.2, logic.time.delta);
            visible.push((index, over));
        }
        let all_plans: Vec<_> = previews.iter().collect();
        for (index, over) in visible {
            plans.draw_other_player_plan(
                all_plans[index], &all_plans, if over { 0.7 } else { 0.25 },
                logic.time.global_time, draw,
            );
        }
    }
    if let Some((id, index)) = hovered {
        let player = logic.players.player(id);
        let plan = &player.preview_plans_current[index];
        let block = world.resolve_block(plan.block.as_ref().unwrap());
        let (x, y) = (plan.draw_x(world), plan.draw_y(world));
        let size = block.size as f32 * TILE_SIZE;
        Drawf::arrow(draw, x, y, player.x, player.y, size * 0.6 + TILE_SIZE / 2.0, 2.0, player.color);
        Drawf::selected(draw, plan.x, plan.y, block.size, block.offset, player.color,
            &renderer.region("block-select"));
        // Block.drawPlaceText(player.name, ..., player.color, false) omits the underline.
        if !pixelate {
            let name = player.name.as_deref().unwrap();
            let [_, height] = renderer.font_metrics().glyph_layout_metrics(
                FontKind::Outline, name, 0.25 / ui_scale,
            );
            let integer_positions = draw.text_integer_positions;
            draw.text_integer_positions = false;
            draw.color = player.color;
            draw.text(name, [x, y + size / 2.0 + height + 4.0], 0.25, 0.0,
                align::CENTER | align::TOP, FontKind::Outline);
            draw.text_integer_positions = integer_positions;
        }
    }
    draw.reset();
    upload_plan_textures(plans.textures, renderer)
}

/// OverlayRenderer.drawBottom invokes InputHandler.drawBuildPlans before the
/// selected controller's temporary plans. Both controllers use these same
/// canonical queue members and return their GPU textures to the frame owner.
pub fn draw_player_plans(
    logic: &Logic,
    input: &InputHandler,
    player_id: EntityId,
    renderer: &mut Renderer,
    options: PlanRenderOptions,
    view: mindustry::graphics::Viewport,
    draw: &mut DrawList,
) -> Result<Vec<String>, Box<dyn Error>> {
    let world = &logic.world;
    let units = &logic.units;
    let player = logic.players.player(player_id);
    if player.dead(world, units) || !player.is_builder(world, units) {
        return Ok(Vec::new());
    }
    let visibility = logic.build_visibility();
    let environment = BuildEnvironment {
        state: &logic.state,
        fog: &logic.fog,
        visibility: &visibility,
        advanced_launch_pad_unlocked: logic.advanced_launch_pad_unlocked(),
        sun_id: mindustry::content::Planets::SUN,
    };
    let context = environment.context(world, units);
    let unit = player.unit(world, units).unwrap();
    let definition = units.resolve_unit_type(unit.type_ref());
    let player_plans = &unit.plans;
    let viewport = mindustry::arc::math::geom::Rect::new(
        view.x - view.width / 2.0, view.y - view.height / 2.0, view.width, view.height,
    );
    let queued: Vec<_> = player_plans.iter().enumerate().map(|(index, reference)| {
        let mut plan = reference.borrow_mut();
        let visible = plan.progress <= 0.01
            && !(index == 0 && plan.initialized && (unit.within(
                plan.x as f32 * mindustry::world::TILE_SIZE,
                plan.y as f32 * mindustry::world::TILE_SIZE,
                definition.build_range,
            ) || logic.state.is_editor()));
        // QuadTree.intersect uses BuildPlan.hitbox, including queued removals.
        // BuildPlan.bounds intentionally gives breaking plans an empty rectangle.
        let body_visible = visible && plan.hitbox(world).overlaps(viewport);
        if body_visible { plan.anim_scale = 1.0; }
        (body_visible, visible && !plan.breaking)
    }).collect();
    let all_guards: Vec<_> = player_plans.iter()
        .chain(input.line_plans.iter()).chain(input.select_plans.iter())
        .map(|plan| plan.borrow()).collect();
    let all_plans: Vec<_> = all_guards.iter().map(|plan| &**plan).collect();
    let mut plans = PlanRenderer::new(world, renderer, options, "player-plan");
    draw.z = Layer::PLANS;

    // OverlayRenderer draws the local player's not-yet-started queue before
    // DesktopInput's temporary plans. Active construction retains its own pass.
    for (reference, &(body_visible, _)) in player_plans.iter().zip(&queued) {
        if !body_visible { continue; }
        let plan = reference.borrow();
        if plan.breaking {
            if let Some(tile) = plan.tile(world) {
                let block = world.resolve_block(&tile.block);
                Drawf::selected(draw, plan.x, plan.y, block.size, block.offset,
                    Pal::REMOVE, &renderer.region("block-select"));
            }
        } else {
            let matches = plan.build(world)
                .and_then(|building| world.construction.states.get(&building.id))
                .is_some_and(|state| Some(&state.current) == plan.block.as_ref());
            let valid = Build::valid_place(&context, plan.block.as_ref().unwrap(), player.team,
                plan.x, plan.y, plan.rotation, true, true) || matches;
            plans.draw_plan(&plan, &all_plans, valid, 1.0, logic.time.global_time, draw);
        }
    }
    let render_config: Vec<_> = all_plans[..player_plans.len()].iter().copied()
        .chain(all_plans[player_plans.len() + input.line_plans.len()..].iter().copied()).collect();
    // Config links can cross the viewport while their source tile is offscreen.
    for (reference, &(_, show_config)) in player_plans.iter().zip(&queued) {
        if !show_config { continue; }
        let plan = reference.borrow();
        let id = plan.block.as_ref().unwrap();
        let block = world.resolve_block(id);
        let definition = world.logistics.definition(id);
        let clip = match definition.as_deref().and_then(|def| def.power_node()) {
            Some(node) => (node.laser_range * 2.0 + block.size as f32) * TILE_SIZE,
            None => block.clip_size,
        };
        let mut bounds = mindustry::arc::math::Rect::default();
        bounds.set_centered_square(plan.draw_x(world), plan.draw_y(world), clip);
        if !bounds.overlaps(viewport) { continue; }
        draw.reset();
        draw.mix = Color::WHITE;
        draw.mix.a = 0.24 + Mathf::absin(logic.time.global_time, 6.0, 0.28);
        plans.draw_plan_config_top(&plan, &render_config, draw);
    }
    draw.reset();

    upload_plan_textures(plans.textures, renderer)
}

fn upload_plan_textures(
    images: Vec<PlanTexture>, renderer: &mut Renderer,
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut textures = Vec::with_capacity(images.len());
    for image in images {
        renderer.upload_logic_pixels(&image.region, &image.image)?;
        textures.push(image.region);
    }
    Ok(textures)
}

/// DesktopInput.drawBottom: these plans have not necessarily entered a
/// builder's queue. Keep them in the world plan layer, before camera projection.
pub fn draw_placement_plans(
    logic: &Logic,
    desktop: &mindustry::input::DesktopInput,
    cursor: [f32; 2],
    player_id: EntityId,
    renderer: &mut Renderer,
    options: PlanRenderOptions,
    draw: &mut DrawList,
) -> Result<(Vec<String>, Option<BuildPlan>), Box<dyn Error>> {
    use mindustry::input::PlaceMode;

    let world = &logic.world;
    let units = &logic.units;
    let player = logic.players.player(player_id);
    if player.dead(world, units) {
        return Ok((Vec::new(), None));
    }
    let input = &desktop.handler;
    // DesktopInput.drawBottom samples the mouse again after the camera update.
    let (cursor_x, cursor_y) = input.tile_position(
        world, cursor[0], cursor[1], desktop.mode == PlaceMode::Breaking,
    );
    let mut held = None;
    let visibility = logic.build_visibility();
    let environment = BuildEnvironment {
        state: &logic.state,
        fog: &logic.fog,
        visibility: &visibility,
        advanced_launch_pad_unlocked: logic.advanced_launch_pad_unlocked(),
        sun_id: mindustry::content::Planets::SUN,
    };
    let context = environment.context(world, units);
    let valid = |plan: &BuildPlan| input.valid_place(
        &context, player, plan.x, plan.y, plan.block.as_ref().unwrap(), plan.rotation, false,
    );

    // The same canonical BuildPlans remain available to the configuration
    // lookups. Only their original draw-time cache/animation fields change.
    for reference in &input.select_plans {
        let valid = valid(&reference.borrow());
        let mut plan = reference.borrow_mut();
        plan.anim_scale = 1.0;
        plan.cached_valid = valid;
    }
    if player.is_builder(world, units) && desktop.mode == PlaceMode::Placing && input.block.is_some() {
        for reference in &input.line_plans {
            let valid = valid(&reference.borrow());
            reference.borrow_mut().cached_valid = valid;
        }
    }
    let player_plans = &player.unit(world, units).unwrap().plans;
    let all_guards: Vec<_> = player_plans.iter()
        .chain(input.line_plans.iter()).chain(input.select_plans.iter())
        .map(|plan| plan.borrow()).collect();
    let all_plans: Vec<_> = all_guards.iter().map(|plan| &**plan).collect();
    let selected_guards: Vec<_> = input.select_plans.iter().chain(input.line_plans.iter())
        .map(|plan| plan.borrow()).collect();
    let selected_lines: Vec<_> = selected_guards.iter().map(|plan| &**plan).collect();
    let mut plans = PlanRenderer::new(world, renderer, options, "placement-plan");
    draw.z = Layer::PLANS;

    // The plan being dragged is an existing queue member; ignore that exact
    // member, not all plans at the same position, in the overlap query.
    if let Some(reference) = &desktop.selected_plan {
        let plan = reference.borrow();
        let block = world.resolve_block(plan.block.as_ref().unwrap());
        let valid = input.valid_place_ignoring(
            &context, player, plan.x, plan.y, plan.block.as_ref().unwrap(), plan.rotation,
            Some(reference), false,
        );
        let highlight_overlap = input.overlaps_moved_plan(player, units, world, reference);
        if block.rotate && block.draw_arrow {
            draw_place_arrow(&plan, world, renderer, valid, draw);
        }
        plans.draw_plan(&plan, &all_plans, valid, 1.0, logic.time.global_time, draw);
        Drawf::selected(draw, plan.x, plan.y, block.size, block.offset,
            if highlight_overlap { Pal::REMOVE } else { Pal::ACCENT }, &renderer.region("block-select"));
    }
    if desktop.mode == PlaceMode::None && !input.is_placing() {
        if let Some(reference) = input.plan_at(player, units, world, cursor_x, cursor_y, 1) {
            let plan = reference.borrow();
            let block = if plan.breaking {
                world.resolve_block(&plan.tile(world).unwrap().block)
            } else {
                world.resolve_block(plan.block.as_ref().unwrap())
            };
            Drawf::selected(draw, plan.x, plan.y, block.size, block.offset,
                Pal::ACCENT, &renderer.region("block-select"));
        }
    }
    for reference in &input.select_plans {
        let plan = reference.borrow();
        plans.draw_plan(&plan, &all_plans, plan.cached_valid, 1.0, logic.time.global_time, draw);
    }
    for reference in &input.select_plans {
        let plan = reference.borrow();
        draw_over_placement(&mut plans, &plan, &selected_lines, logic.time.global_time, draw);
    }
    if player.is_builder(world, units) {
        if desktop.mode == PlaceMode::Placing && input.block.is_some() {
            for (index, reference) in input.line_plans.iter().enumerate() {
                let plan = reference.borrow();
                let block = world.resolve_block(plan.block.as_ref().unwrap());
                if index + 1 == input.line_plans.len() && block.rotate && block.draw_arrow {
                    draw_place_arrow(&plan, world, renderer, plan.cached_valid, draw);
                }
                plans.draw_plan(&plan, &all_plans, plan.cached_valid, 1.0, logic.time.global_time, draw);
            }
            for reference in &input.line_plans {
                let plan = reference.borrow();
                draw_over_placement(&mut plans, &plan, &selected_lines, logic.time.global_time, draw);
            }
        } else if let Some(reference) = &input.block {
            let block = world.resolve_block(reference);
            let mut plan = BuildPlan::configured(cursor_x, cursor_y, input.rotation, block, block.next_config());
            plan.anim_scale = 1.0;
            plan.cached_valid = valid(&plan);
            if block.rotate && block.draw_arrow {
                draw_place_arrow(&plan, world, renderer, plan.cached_valid, draw);
            }
            plans.draw_plan(&plan, &all_plans, plan.cached_valid, 1.0, logic.time.global_time, draw);
            held = Some(plan);
        }
    }
    draw.reset();
    let images = std::mem::take(&mut plans.textures);
    drop(plans);
    let mut textures = Vec::with_capacity(images.len());
    for image in images {
        renderer.upload_logic_pixels(&image.region, &image.image)?;
        textures.push(image.region);
    }
    Ok((textures, held))
}

fn draw_over_placement(
    plans: &mut PlanRenderer<'_>,
    plan: &mindustry::entities::units::BuildPlan,
    selected_lines: &[&mindustry::entities::units::BuildPlan],
    time: f32,
    draw: &mut DrawList,
) {
    draw.reset();
    draw.mix = if plan.cached_valid { Color::WHITE } else { Pal::BREAK_INVALID };
    draw.mix.a = (if plan.cached_valid { 0.24 } else { 0.4 }) + Mathf::absin(time, 6.0, 0.28);
    plans.draw_plan_config_top(plan, selected_lines, draw);
    draw.reset();
}

fn draw_place_arrow(
    plan: &mindustry::entities::units::BuildPlan,
    world: &mindustry::core::World,
    renderer: &Renderer,
    valid: bool,
    draw: &mut DrawList,
) {
    let block = world.resolve_block(plan.block.as_ref().unwrap());
    draw_arrow(block, plan.x, plan.y, plan.rotation, renderer, valid, draw);
}

// InputHandler.drawArrow is shared by placement plans and quick rotation.
pub(super) fn draw_arrow(
    block: &mindustry::world::Block,
    tile_x: i32,
    tile_y: i32,
    rotation: i32,
    renderer: &Renderer,
    valid: bool,
    draw: &mut DrawList,
) {
    let direction = mindustry::arc::math::geom::Geometry::d4(rotation);
    let distance = (block.size / 2) as f32 * TILE_SIZE;
    let x = tile_x as f32 * TILE_SIZE + block.offset + direction.x as f32 * distance;
    let y = tile_y as f32 * TILE_SIZE + block.offset + direction.y as f32 * distance;
    let arrow = renderer.region("place-arrow");
    draw.color = if valid { Pal::ACCENT_BACK } else { Pal::REMOVE_BACK };
    draw.sprite(&arrow.name, x, y - 1.0, arrow.width * arrow.scale, arrow.height * arrow.scale,
        rotation as f32 * 90.0 - 90.0);
    draw.color = if valid { Pal::ACCENT } else { Pal::REMOVE };
    draw.sprite(&arrow.name, x, y, arrow.width * arrow.scale, arrow.height * arrow.scale,
        rotation as f32 * 90.0 - 90.0);
    draw.reset();
}

/// The world/payload passes retained the canonical unit and their original
/// insertion positions. Resolve plans against this frame's real input and
/// place the resulting commands back before each builder's beam submission.
pub fn draw_building_plans(
    logic: &Logic,
    input: &InputHandler,
    player_id: EntityId,
    renderer: &mut Renderer,
    options: PlanRenderOptions,
    draw: &mut DrawList,
) -> Result<Vec<String>, Box<dyn Error>> {
    let visibility = logic.build_visibility();
    let environment = BuildEnvironment {
        state: &logic.state,
        fog: &logic.fog,
        visibility: &visibility,
        advanced_launch_pad_unlocked: logic.advanced_launch_pad_unlocked(),
        sun_id: mindustry::content::Planets::SUN,
    };
    let world = &logic.world;
    let units = &logic.units;
    let player = logic.players.player(player_id);
    let mut textures = Vec::new();
    let mut inserted = 0;
    for request in std::mem::take(&mut draw.builder_plans) {
        let unit = units.resolve_ref(world, &request.unit, None);
        let definition = units.resolve_unit_type(unit.type_ref());
        if logic.state.is_paused()
            || unit.local
            || !unit.actively_building(definition, world, &logic.state.rules.borrow(), logic.state.is_editor())
            || Team::get(unit.team as i32).core(&logic.state.teams, world, units).is_none()
        {
            continue;
        }
        let current = unit.plans.front().unwrap();
        {
            let plan = current.borrow();
            let Some(tile) = plan.tile(world) else { continue };
            if world.resolve_block(&tile.block).subclass.as_deref() == Some("ConstructBlock")
                || !unit.within(
                    plan.draw_x(world), plan.draw_y(world),
                    if logic.state.rules.borrow().infinite_resources { f32::MAX } else { definition.build_range },
                )
            {
                continue;
            }
        }
        current.borrow_mut().anim_scale = 1.0;
        // QueryEachable queries the player's plans, the current placement line,
        // then selected plans. Every entry borrows its original BuildPlanRef.
        let player_plans = if player.dead(world, units) {
            None
        } else {
            Some(&player.unit(world, units).unwrap().plans)
        };
        let all_guards: Vec<_> = player_plans.into_iter().flat_map(|plans| plans.iter())
            .chain(input.line_plans.iter())
            .chain(input.select_plans.iter())
            .map(|plan| plan.borrow())
            .collect();
        let all_plans: Vec<_> = all_guards.iter().map(|plan| &**plan).collect();
        let own_guards: Vec<_> = unit.plans.iter().map(|plan| plan.borrow()).collect();
        let own_plans: Vec<_> = own_guards.iter().map(|plan| &**plan).collect();
        let plan = current.borrow();
        let mut commands = request.draw_list();
        commands.z = Layer::PLANS - 1.0;
        let namespace = format!("builder-plan-{}", request.unit.id());
        let mut plans = PlanRenderer::new(world, renderer, options, &namespace);
        if plan.breaking {
            let block = world.resolve_block(&plan.tile(world).unwrap().block);
            Drawf::selected(
                &mut commands, plan.x, plan.y, block.size, block.offset, Pal::REMOVE,
                &renderer.region("block-select"),
            );
        } else {
            let matches = plan.build(world)
                .and_then(|building| world.construction.states.get(&building.id))
                .is_some_and(|state| Some(&state.current) == plan.block.as_ref());
            let valid = Build::valid_place(
                &environment.context(world, units), plan.block.as_ref().unwrap(),
                unit.team, plan.x, plan.y, plan.rotation, true, true,
            ) || matches;
            plans.draw_plan(&plan, &all_plans, valid, 0.5, logic.time.global_time, &mut commands);
            commands.reset();
            commands.mix = Color::WHITE;
            commands.mix.a = 0.24 + Mathf::absin(logic.time.global_time, 6.0, 0.28);
            commands.color.a = 0.5;
            plans.draw_plan_config_top(&plan, &own_plans, &mut commands);
        }
        let images = std::mem::take(&mut plans.textures);
        drop(plans);
        for texture in images {
            renderer.upload_logic_pixels(&texture.region, &texture.image)?;
            textures.push(texture.region);
        }
        let at = request.command_index + inserted;
        inserted += commands.commands.len();
        draw.insert_commands(at, commands.commands);
    }
    Ok(textures)
}
