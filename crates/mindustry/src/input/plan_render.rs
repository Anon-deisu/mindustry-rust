// Source: core/src/mindustry/graphics/OverlayRenderer.java (drawBottom, drawTop)
// Source: core/src/mindustry/input/InputHandler.java (drawOtherBuildPlans, drawBuildPlans, drawOverPlan, drawArrow)
// Source: core/src/mindustry/input/DesktopInput.java (drawBottom, drawTop)
// Source: core/src/mindustry/input/InputHandler.java (drawBreakSelection, drawRebuildSelection, drawSelection)
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java (rect)
use super::{
    DesktopInput, InputHandler, PlaceMode, input_handler::QueryEachable, placement::Placement,
};
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::geom::{Geometry, QuadTree, Rect, Vec2},
        util::Time,
    },
    entities::{
        PlayerWorld, Unit,
        comp::{Player, player_comp::PreviewPlanTree},
        units::{BuildPlan, BuildPlanRef},
    },
    graphics::{
        DrawList, Drawf, FontKind, Layer, Pal, Viewport,
        draw::{RegionSource, align},
        schematic_renderer::PlanRenderer,
    },
    world::{
        Block, TILE_SIZE,
        build::{Build, BuildContext},
        draw::sprite,
    },
};

impl PreviewPlanTree {
    fn refill(&mut self, plans: &mut [BuildPlan], world: &crate::core::World) {
        if let Some(previous) = self.detached.take() {
            for plan in plans.iter_mut() {
                // sameQuadPlanFinder deliberately ignores rotation and config.
                if let Some(i) = self.index.find(
                    Rect::new(plan.draw_x(world), plan.draw_y(world), 1.0, 1.0),
                    &mut |i| previous[i].hitbox(world),
                    &mut |i| previous[i].block == plan.block && previous[i].same_pos(plan),
                ) {
                    plan.anim_scale = previous[i].anim_scale;
                }
            }
        }
        let indices: Vec<_> = (0..plans.len()).collect();
        self.index.fill(&indices, &mut |i| plans[i].hitbox(world));
    }
}

impl InputHandler {
    /// OverlayRenderer draws this pass even when the local player has no unit.
    pub fn draw_other_build_plans(
        context: &BuildContext<'_>,
        players: &mut PlayerWorld,
        player_id: EntityId,
        view: Viewport,
        cursor: Vec2,
        time: &Time,
        now_millis: i64,
        renderer: &mut PlanRenderer<'_>,
        draw: &mut DrawList,
        pixelate: bool,
        measure: impl FnOnce(&str) -> [f32; 2],
    ) {
        let world = context.world;
        let local = players.player(player_id);
        let (local, team) = (local.reference.clone(), local.team);
        let mut overlapping = None;
        draw.reset();
        draw.z = Layer::PLANS;
        for owner in players.player_group.handles() {
            let player = players.resolve_handle_mut(&owner);
            player.preview_plans(now_millis);
            if owner == local || player.team != team {
                player.clear_preview_plans();
                continue;
            }

            // The source compares the player's own position to the current
            // order's tile coordinates, not each preview to that order.
            let building = player.unit(world, context.units).is_some_and(|unit| {
                let def = context.units.unit_type(unit.type_id);
                unit.can_build(def)
                    && unit.build_plan().is_some_and(|current| {
                        player.x == current.x as f32
                            && player.y == current.y as f32
                            && unit.actively_building(
                                def,
                                world,
                                &context.state.rules,
                                context.state.is_editor(),
                            )
                    })
            });
            let tree = player
                .preview_plan_tree
                .get_or_insert_with(|| PreviewPlanTree {
                    index: QuadTree::new(Rect::new(
                        0.0,
                        0.0,
                        world.unit_width(),
                        world.unit_height(),
                    )),
                    detached: None,
                });
            if player.preview_plans_dirty {
                player.preview_plans_dirty = false;
                tree.refill(&mut player.preview_plans_current, world);
            }
            if building {
                continue;
            }
            let plans = tree
                .detached
                .as_mut()
                .unwrap_or(&mut player.preview_plans_current);
            if let Some(plan) =
                renderer.draw_other_player_plans(&tree.index, plans, view, cursor, time, draw)
            {
                let block = world.resolve_block(plan.block.as_ref().unwrap());
                overlapping = Some((owner, plan.x, plan.y, block));
            }
        }

        // All hits receive hover opacity, but only the last hit in group/tree
        // order owns the arrow, selection and non-underlined place text.
        if let Some((owner, x, y, block)) = overlapping {
            let player = players.resolve_handle(&owner);
            let dx = x as f32 * TILE_SIZE + block.offset;
            let dy = y as f32 * TILE_SIZE + block.offset;
            let size = block.size as f32 * TILE_SIZE;
            Drawf::arrow(
                draw,
                dx,
                dy,
                player.x,
                player.y,
                size * 0.6 + TILE_SIZE / 2.0,
                2.0,
                player.color,
            );
            Drawf::selected(
                draw,
                x,
                y,
                block.size,
                block.offset,
                player.color,
                &renderer.regions.region("block-select"),
            );
            // Block.drawPlaceText(name, x, y, color, false).
            if !pixelate {
                let name = player.name.as_deref().unwrap();
                let [_, height] = measure(name);
                let integer = draw.text_integer_positions;
                draw.text_integer_positions = false;
                draw.color = player.color;
                draw.text(
                    name,
                    [dx, dy + size / 2.0 + 3.0 + height + 1.0],
                    0.25,
                    0.0,
                    align::CENTER | align::TOP,
                    FontKind::Outline,
                );
                draw.text_integer_positions = integer;
                draw.reset();
            }
        }
    }
}

impl DesktopInput {
    /// Local player overlay. The block-specific drawPlace pass lives between the
    /// cursor ghost and its saved config, using the very same placement query.
    pub fn draw_bottom(
        &self,
        context: &BuildContext<'_>,
        player: &Player,
        view: Viewport,
        cursor_world: Vec2,
        global_time: f32,
        renderer: &mut PlanRenderer<'_>,
        draw: &mut DrawList,
        draw_place: impl FnOnce(&BuildPlan, &mut DrawList),
    ) {
        if player.dead(context.world, context.units) {
            return;
        }
        let handler = &self.handler;
        let cursor = handler.tile_position(
            context.world,
            cursor_world.x,
            cursor_world.y,
            self.mode == PlaceMode::Breaking,
        );
        let placing_line = player.is_builder(context.world, context.units)
            && self.mode == PlaceMode::Placing
            && handler.is_placing();
        let mut pass = PlanPass::new(handler, context, player, global_time, renderer, draw);
        // Hold one borrow per entry only after the frame's mutable fields have
        // been assigned. Autotilers and bridge searches compare plan identity.
        for plan in &handler.select_plans {
            let valid = pass.valid(&plan.borrow(), None);
            let mut plan = plan.borrow_mut();
            plan.anim_scale = 1.0;
            plan.cached_valid = valid;
        }
        if placing_line {
            for plan in &handler.line_plans {
                let valid = pass.valid(&plan.borrow(), None);
                plan.borrow_mut().cached_valid = valid;
            }
        }
        pass.with_plans(view, |pass, all, select_lines| {
            pass.draw_desktop(self, cursor, all, select_lines, draw_place);
        });
        pass.draw.reset();
    }

    pub fn draw_top(
        &self,
        context: &BuildContext<'_>,
        player: &Player,
        keys: &super::InputState,
        bindings: &super::KeyBindings,
        cursor_world: Vec2,
        camera_scale: f32,
        keyboard_focused: bool,
        network_client: bool,
        global_time: f32,
        renderer: &mut PlanRenderer<'_>,
        draw: &mut DrawList,
    ) {
        if player.dead(context.world, context.units) {
            return;
        }
        let mut pass = PlanPass::new(&self.handler, context, player, global_time, renderer, draw);
        pass.draw.z = Layer::OVERLAY_UI;
        pass.draw_desktop_top(
            self,
            keys,
            bindings,
            cursor_world,
            camera_scale,
            keyboard_focused,
            network_client,
        );
        pass.draw.reset();
    }
}

pub(crate) struct PlanPass<'a, 'atlas> {
    pub(crate) handler: &'a InputHandler,
    pub(crate) context: &'a BuildContext<'a>,
    pub(crate) player: &'a Player,
    pub(crate) global_time: f32,
    pub(crate) renderer: &'a mut PlanRenderer<'atlas>,
    pub(crate) draw: &'a mut DrawList,
}

impl<'a, 'atlas> PlanPass<'a, 'atlas> {
    pub(crate) fn new(
        handler: &'a InputHandler,
        context: &'a BuildContext<'a>,
        player: &'a Player,
        global_time: f32,
        renderer: &'a mut PlanRenderer<'atlas>,
        draw: &'a mut DrawList,
    ) -> Self {
        Self {
            handler,
            context,
            player,
            global_time,
            renderer,
            draw,
        }
    }

    /// Draw the local queue first and retain its plan lookup order across
    /// the device-specific passes.
    pub(crate) fn with_plans(
        &mut self,
        view: Viewport,
        submit: impl FnOnce(&mut Self, QueryEachable<'_>, &[&BuildPlan]),
    ) {
        let handler = self.handler;
        let context = self.context;
        let world = context.world;
        let unit = self.player.unit(world, context.units).unwrap();
        let index = handler.player_plan_tree.borrow();
        let queue = &index.plans;
        self.draw.z = Layer::PLANS;
        let builder = self.player.is_builder(world, context.units);
        let mut camera = Rect::default();
        camera.set_centered(view.x, view.y, view.width, view.height);
        let mut visible = Vec::new();
        if builder {
            index.tree.intersect_into(
                camera,
                &mut |i| queue[i].borrow().hitbox(world),
                &mut visible,
            );
            visible.retain(|&i| !self.skip_queued(unit, &queue[i]));
            for &i in &visible {
                queue[i].borrow_mut().anim_scale = 1.0;
            }
        }

        handler.with_all_plans(world, |all, configs, select_lines| {
            if builder {
                for i in visible {
                    self.draw_queued(&queue[i].borrow(), all);
                }
                self.draw.reset();
                // allRenderPlansConfig looks up queued-tree order first, then
                // current selection array order. Its draw loop uses the live queue.
                for reference in unit.plans.iter().filter(|plan| !plan.is_null()) {
                    let plan = reference.borrow();
                    if !plan.breaking
                        && !self.skip_queued(unit, reference)
                        && self.config_visible(&plan, camera)
                    {
                        self.draw_over(&plan, configs, true);
                    }
                }
            }
            submit(self, all, select_lines);
        });
    }

    fn draw_desktop(
        &mut self,
        input: &DesktopInput,
        cursor: (i32, i32),
        all: QueryEachable<'_>,
        select_lines: &[&BuildPlan],
        draw_place: impl FnOnce(&BuildPlan, &mut DrawList),
    ) {
        let handler = self.handler;
        let context = self.context;
        let world = context.world;
        let (selected, lines) = select_lines.split_at(handler.select_plans.len());
        if let Some(moving) = &input.selected_plan {
            self.draw_moving(moving, all);
        }
        if input.mode == PlaceMode::None && !handler.is_placing() {
            if let Some(hover) = handler.plan_at(
                self.player,
                context.units,
                world,
                cursor.0,
                cursor.1,
                1,
            ) {
                self.select_plan(&hover.borrow(), Pal::ACCENT);
            }
        }
        for plan in selected {
            self.renderer.draw_plan(
                plan,
                all,
                plan.cached_valid,
                1.0,
                self.global_time,
                self.draw,
            );
        }
        for plan in selected {
            self.draw_over(plan, QueryEachable::sequence(select_lines), plan.cached_valid);
        }
        let selected_block = handler.block();
        let Some(reference) = selected_block
            .as_ref()
            .filter(|_| self.player.is_builder(world, context.units))
        else {
            return;
        };
        let block = world.resolve_block(reference);
        if input.mode == PlaceMode::Placing {
            for (i, plan) in lines.iter().enumerate() {
                if i + 1 == lines.len() {
                    let last = world.resolve_block(plan.block.as_ref().unwrap());
                    if last.rotate && last.draw_arrow {
                        let valid = handler.valid_place(
                            context,
                            self.player,
                            plan.x,
                            plan.y,
                            reference,
                            plan.rotation,
                            false,
                        );
                        self.arrow(block, plan, valid);
                    }
                }
                self.renderer.draw_plan(
                    plan,
                    all,
                    plan.cached_valid,
                    1.0,
                    self.global_time,
                    self.draw,
                );
            }
            for plan in lines {
                self.draw_over(plan, QueryEachable::sequence(select_lines), self.valid(plan, None));
            }
        } else {
            self.draw_cursor(cursor, block, all, draw_place);
        }
    }

    pub(crate) fn valid(&self, plan: &BuildPlan, ignore: Option<&BuildPlanRef>) -> bool {
        self.handler.valid_place_except(
            self.context,
            self.player,
            plan.x,
            plan.y,
            plan.block.as_ref().unwrap(),
            plan.rotation,
            false,
            ignore,
        )
    }

    fn skip_queued(&self, unit: &Unit, reference: &BuildPlanRef) -> bool {
        let plan = reference.borrow();
        plan.progress > 0.01
            || (plan.initialized
                && unit
                    .build_plan_ref()
                    .is_some_and(|current| current.ptr_eq(reference))
                && (unit.within(
                    plan.x as f32 * TILE_SIZE,
                    plan.y as f32 * TILE_SIZE,
                    self.context.units.unit_type(unit.type_id).build_range,
                ) || self.context.state.is_editor()))
    }

    fn config_visible(&self, plan: &BuildPlan, camera: Rect) -> bool {
        let world = self.context.world;
        let reference = plan.block.as_ref().unwrap();
        let block = world.resolve_block(reference);
        let size = world
            .logistics
            .definition(reference)
            .as_deref()
            .and_then(|definition| definition.power_node())
            .map_or(block.clip_size, |node| {
                node.laser_range * TILE_SIZE * 2.0 + block.size as f32 * TILE_SIZE
            });
        Rect::default()
            .set_centered_square(plan.draw_x(world), plan.draw_y(world), size)
            .overlaps(camera)
    }

    fn draw_queued(&mut self, plan: &BuildPlan, all: QueryEachable<'_>) {
        if plan.breaking {
            self.select_plan(plan, Pal::REMOVE);
            return;
        }
        let world = self.context.world;
        let valid = Build::valid_place(
            self.context,
            plan.block.as_ref().unwrap(),
            self.player.team,
            plan.x,
            plan.y,
            plan.rotation,
            true,
            true,
        ) || plan
            .build(world)
            .and_then(|building| world.construction.states.get(&building.id))
            .is_some_and(|state| Some(&state.current) == plan.block.as_ref());
        self.renderer
            .draw_plan(plan, all, valid, 1.0, self.global_time, self.draw);
    }

    pub(crate) fn draw_over(&mut self, plan: &BuildPlan, plans: QueryEachable<'_>, valid: bool) {
        self.draw.reset();
        PlanRenderer::mix_plan(self.draw, valid, self.global_time);
        self.renderer.draw_plan_config_top(plan, plans, self.draw);
        self.draw.reset();
    }

    fn draw_moving(&mut self, moving: &BuildPlanRef, all: QueryEachable<'_>) {
        let plan = moving.borrow();
        let world = self.context.world;
        let block = world.resolve_block(plan.block.as_ref().unwrap());
        let valid = self.valid(&plan, Some(moving));
        if block.rotate && block.draw_arrow {
            self.arrow(block, &plan, valid);
        }
        self.renderer
            .draw_plan(&plan, all, valid, 1.0, self.global_time, self.draw);
        let overlap = self
            .handler
            .plan_at_except(
                self.player,
                self.context.units,
                world,
                plan.x,
                plan.y,
                block.size,
                Some(moving),
            )
            .is_some();
        self.select_plan(&plan, if overlap { Pal::REMOVE } else { Pal::ACCENT });
    }

    fn draw_cursor(
        &mut self,
        cursor: (i32, i32),
        block: &Block,
        all: QueryEachable<'_>,
        draw_place: impl FnOnce(&BuildPlan, &mut DrawList),
    ) {
        let mut plan = BuildPlan::configured(
            cursor.0,
            cursor.1,
            self.handler.rotation,
            block,
            block.next_config(),
        );
        plan.anim_scale = 1.0;
        plan.cached_valid = self.valid(&plan, None);
        if block.rotate && block.draw_arrow {
            self.arrow(block, &plan, plan.cached_valid);
        }
        self.draw.color = Color::WHITE;
        self.renderer.draw_plan(
            &plan,
            all,
            plan.cached_valid,
            1.0,
            self.global_time,
            self.draw,
        );
        draw_place(&plan, self.draw);
        if block.save_config {
            PlanRenderer::mix_plan(self.draw, plan.cached_valid, self.global_time);
            PlanRenderer::draw_plan_config(
                self.context.world,
                &plan,
                all,
                &self.renderer.regions,
                self.draw,
            );
            self.draw.reset();
        }
        self.draw_overlap(block, &plan, plan.cached_valid);
    }

    pub(crate) fn select_plan(&mut self, plan: &BuildPlan, color: Color) {
        let world = self.context.world;
        let block = if plan.breaking {
            let Some(tile) = plan.tile(world) else { return };
            world.resolve_block(&tile.block)
        } else {
            world.resolve_block(plan.block.as_ref().unwrap())
        };
        self.selected(plan.x, plan.y, block, color);
    }

    pub(crate) fn selected(&mut self, x: i32, y: i32, block: &Block, color: Color) {
        Drawf::selected(
            self.draw,
            x,
            y,
            block.size,
            block.offset,
            color,
            &self.renderer.regions.region("block-select"),
        );
    }

    fn draw_desktop_top(
        &mut self,
        input: &DesktopInput,
        keys: &super::InputState,
        bindings: &super::KeyBindings,
        cursor_world: Vec2,
        camera_scale: f32,
        keyboard_focused: bool,
        network_client: bool,
    ) {
        use super::Binding;
        let cursor = self.handler.tile_position(
            self.context.world,
            cursor_world.x,
            cursor_world.y,
            input.mode == PlaceMode::Breaking,
        );
        let schematics = keys.down(bindings, Binding::SchematicSelect)
            && input.schem_x != -1
            && input.schem_y != -1;
        if input.mode == PlaceMode::Breaking {
            self.draw_break_selection(
                (input.select_x, input.select_y),
                cursor,
                false,
                if schematics {
                    InputHandler::MAX_SCHEMATIC_SIZE
                } else {
                    InputHandler::MAX_LENGTH
                },
            );
        }
        if keyboard_focused || input.mode == PlaceMode::Breaking {
            return;
        }
        let start = (input.schem_x, input.schem_y);
        if schematics {
            self.draw_schematic_selection(start, cursor, cursor_world, camera_scale);
        } else if keys.down(bindings, Binding::RebuildSelect) {
            self.draw_rebuild_selection(start, cursor, network_client);
        }
    }

    pub(crate) fn draw_schematic_selection(
        &mut self,
        start: (i32, i32),
        end: (i32, i32),
        cursor: Vec2,
        camera_scale: f32,
    ) {
        let bounds = self.selection_bounds(start, end, InputHandler::MAX_SCHEMATIC_SIZE);
        draw_frame(self.draw, bounds, Pal::ACCENT_BACK, Pal::ACCENT);
        draw_schematic_size(self.draw, bounds, start, cursor, camera_scale);
    }

    pub(crate) fn draw_rebuild_selection(
        &mut self,
        start: (i32, i32),
        end: (i32, i32),
        network_client: bool,
    ) {
        let bounds = self.selection_bounds(start, end, 0);
        draw_frame(self.draw, bounds, Pal::SAP_BULLET_BACK, Pal::SAP_BULLET);
        self.draw_team_plans_in(bounds, Pal::SAP_BULLET);
        let area = Placement::normalize_area(
            start.0,
            start.1,
            end.0,
            end.1,
            self.handler.rotation,
            false,
            999_999_999,
        );
        let world = self.context.world;
        let mut seen = std::collections::HashSet::new();
        for x in area.x..=area.x2 {
            for y in area.y..=area.y2 {
                let Some(building) = world.build(x, y) else {
                    continue;
                };
                if seen.insert(building.tile)
                    && self.handler.can_repair_derelict(
                        building.tile,
                        self.player,
                        self.context,
                        network_client,
                    )
                {
                    let block = world.resolve_block(&building.block);
                    self.selected(building.tile_x(), building.tile_y(), block, Pal::SAP_BULLET);
                }
            }
        }
    }

    pub(crate) fn draw_break_selection(
        &mut self,
        start: (i32, i32),
        end: (i32, i32),
        include_select_plans: bool,
        limit: i32,
    ) {
        let bounds = self.selection_bounds(start, end, limit);
        let area = Placement::normalize_area(
            start.0,
            start.1,
            end.0,
            end.1,
            self.handler.rotation,
            false,
            limit,
        );
        let world = self.context.world;
        for x in area.x..=area.x2 {
            for y in area.y..=area.y2 {
                let Some(tile) = world.tile_building(x, y) else {
                    continue;
                };
                let (x, y) = (tile.x as i32, tile.y as i32);
                if Build::valid_break(self.context, self.player.team, x, y) {
                    self.selected(x, y, world.resolve_block(&tile.block), Pal::REMOVE);
                }
            }
        }
        if let Some(unit) = self.player.unit(world, self.context.units) {
            for reference in unit.plans.iter().filter(|plan| !plan.is_null()) {
                self.draw_plan_in_bounds(reference, bounds);
            }
        }
        if include_select_plans {
            for reference in &self.handler.select_plans {
                self.draw_plan_in_bounds(reference, bounds);
            }
        }
        self.draw_team_plans_in(bounds, Pal::REMOVE);
        draw_frame(self.draw, bounds, Pal::REMOVE_BACK, Pal::REMOVE);
    }

    fn draw_plan_in_bounds(&mut self, reference: &BuildPlanRef, bounds: Rect) {
        let plan = reference.borrow();
        if !plan.breaking && plan.bounds(self.context.world).overlaps(bounds) {
            self.select_plan(&plan, Pal::REMOVE);
        }
    }

    fn selection_bounds(&self, start: (i32, i32), end: (i32, i32), limit: i32) -> Rect {
        let area = Placement::normalize_draw_area(
            self.context.world.block(crate::content::Blocks::AIR),
            start.0,
            start.1,
            end.0,
            end.1,
            false,
            limit,
            1.0,
        );
        Rect::new(area.x, area.y, area.x2 - area.x, area.y2 - area.y)
    }

    fn draw_team_plans_in(&mut self, bounds: Rect, color: Color) {
        let Some(team) = self.context.state.teams.get(self.player.team) else {
            return;
        };
        let world = self.context.world;
        for reference in team.plans.borrow().iter() {
            let plan = reference.borrow();
            let block = world.resolve_block(&plan.block);
            if Build::bounds(block, plan.x as i32, plan.y as i32).overlaps(bounds) {
                self.selected(plan.x as i32, plan.y as i32, block, color);
            }
        }
    }

    pub(crate) fn arrow(&mut self, block: &Block, plan: &BuildPlan, valid: bool) {
        let distance = (block.size / 2) as f32 * TILE_SIZE;
        let dir = Geometry::d4(plan.rotation);
        let x = plan.x as f32 * TILE_SIZE + block.offset + dir.x as f32 * distance;
        let y = plan.y as f32 * TILE_SIZE + block.offset + dir.y as f32 * distance;
        let rotation = (plan.rotation * 90 - 90) as f32;
        let arrow = self.renderer.regions.region("place-arrow");
        self.draw.color = if valid {
            Pal::ACCENT_BACK
        } else {
            Pal::REMOVE_BACK
        };
        sprite(self.draw, &arrow, x, y - 1.0, rotation);
        self.draw.color = if valid { Pal::ACCENT } else { Pal::REMOVE };
        sprite(self.draw, &arrow, x, y, rotation);
    }

    pub(crate) fn draw_overlap(&mut self, block: &Block, plan: &BuildPlan, valid: bool) {
        if valid || !self.context.state.rules.place_range_check {
            return;
        }
        let Some(reference) = Build::enemy_overlap(self.context, block, self.player.team, plan.x, plan.y)
        else {
            return;
        };
        let world = self.context.world;
        let blocker = reference.placed(&world.buildings);
        if !blocker.was_visible {
            return;
        }
        let other = world.resolve_block(&blocker.block);
        self.selected(blocker.tile_x(), blocker.tile_y(), other, Pal::REMOVE);
        let (x, y) = (plan.draw_x(world), plan.draw_y(world));
        let mut direction = Vec2::new(blocker.x - x, blocker.y - y);
        direction.nor();
        Drawf::dash_line_dst(
            self.draw,
            Pal::REMOVE,
            x + direction.x * block.size as f32 * TILE_SIZE / 2.0,
            y + direction.y * block.size as f32 * TILE_SIZE / 2.0,
            blocker.x - direction.x * other.size as f32 * TILE_SIZE / 2.0,
            blocker.y - direction.y * other.size as f32 * TILE_SIZE / 2.0,
        );
    }
}

fn draw_frame(draw: &mut DrawList, bounds: Rect, back: Color, front: Color) {
    let Rect {
        x,
        y,
        width,
        height,
    } = bounds;
    for (color, y) in [(back, y - 1.0), (front, y)] {
        draw.color = color;
        draw.rect(x, y, width, 2.0);
        draw.rect(x, y + height, width, -2.0);
        draw.rect(x + width, y, -2.0, height);
        draw.rect(x, y, 2.0, height);
    }
    draw.reset();
}

fn draw_schematic_size(
    draw: &mut DrawList,
    bounds: Rect,
    start: (i32, i32),
    cursor: Vec2,
    camera_scale: f32,
) {
    let width = (bounds.width / TILE_SIZE) as i32;
    let height = (bounds.height / TILE_SIZE) as i32;
    let offset = 5.0 / camera_scale * TILE_SIZE;
    let position = |point: f32, origin: i32| {
        point
            + if point > origin as f32 * TILE_SIZE {
                offset
            } else {
                -offset
            }
    };
    let z = draw.z;
    let integer = draw.text_integer_positions;
    draw.z = Layer::END_PIXELED;
    draw.text_integer_positions = false;
    draw.color = Pal::ACCENT;
    draw.text(
        format!("{width}x{height} ({})", width * height),
        [position(cursor.x, start.0), position(cursor.y, start.1)],
        1.0 / camera_scale,
        0.0,
        align::LEFT | align::TOP,
        FontKind::Outline,
    );
    draw.color = Color::WHITE;
    draw.text_integer_positions = integer;
    draw.z = z;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{World, logic::build_visibility_for},
        entities::UnitWorld,
        game::{GameState, fog_control::FogControl},
        graphics::{Primitive, TextureRegion, schematic_renderer::PlanRenderOptions},
        io::type_io::Object,
        type_::UnitType,
        world::{
            BlockClass, BlockStore, Definition,
            blocks::environment::{AirBlock, EnvironmentBlock},
        },
    };
    use std::rc::Rc;

    struct Atlas;
    impl RegionSource for Atlas {
        fn region(&self, name: &str) -> TextureRegion {
            TextureRegion::new(name, 32.0, 32.0)
        }
        fn has_region(&self, name: &str) -> bool {
            matches!(name, "place-arrow" | "block-select" | "ghost")
        }
        fn is_found(&self, region: &TextureRegion) -> bool {
            self.has_region(&region.name)
        }
    }

    struct PreviewScene {
        world: World,
        units: UnitWorld,
        players: PlayerWorld,
        state: GameState,
        local: EntityId,
        remote: EntityId,
    }

    impl PreviewScene {
        fn new() -> Self {
            let mut blocks = BlockStore::new();
            blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
            for (id, name, size, offset) in [(1, "ghost", 2, 4.0), (2, "other", 1, 0.0)] {
                let mut block = Block::new(id, name);
                block.rotate = true;
                block.size = size;
                block.offset = offset;
                block.full_icon = Some(Atlas.region(name));
                blocks.declare(block, BlockClass::Block);
            }
            let mut world = World::new(blocks, 0, 0);
            world.resize(24, 24);
            let mut state = GameState::default();
            let units = UnitWorld::new(
                world.sync_entities.clone(),
                world.draw_entities.clone(),
                state.teams.unit_counts(),
                1,
            );
            let mut players =
                PlayerWorld::new(world.sync_entities.clone(), world.draw_entities.clone());
            let local = players.create();
            let remote = players.create();
            players.add(local);
            players.add(remote);
            Self {
                world,
                units,
                players,
                state,
                local,
                remote,
            }
        }

        fn render(&mut self, now: i64, cursor: Vec2, pixelate: bool) -> DrawList {
            let context = BuildContext {
                world: &self.world,
                units: &self.units,
                state: &self.state,
                fog: &FogControl::default(),
                visibility: &build_visibility_for(&self.world, &self.state, false),
                advanced_launch_pad_unlocked: false,
                sun_id: crate::content::Planets::SUN,
            };
            let view = Viewport {
                x: 40.0,
                y: 40.0,
                width: 80.0,
                height: 80.0,
            };
            let mut renderer = PlanRenderer::new(
                &self.world,
                &self.units,
                &Atlas,
                PlanRenderOptions::default(),
                "remote",
            );
            let mut draw = DrawList::new();
            InputHandler::draw_other_build_plans(
                &context,
                &mut self.players,
                self.local,
                view,
                cursor,
                &Time::default(),
                now,
                &mut renderer,
                &mut draw,
                pixelate,
                |_| {
                    assert!(!pixelate);
                    [12.0, 5.0]
                },
            );
            draw
        }
    }

    #[test]
    fn remote_plans_commit_in_groups_and_retain_only_matching_block_positions() {
        let mut scene = PreviewScene::new();
        let remote = scene.remote;
        let first = BuildPlan::new(3, 3, 0, scene.world.block(1));
        let second = BuildPlan::new(6, 6, 0, scene.world.block(1));
        let player = scene.players.player_mut(remote);
        player.handle_preview_plans(1, Some(&[first.clone()]), 100);
        player.handle_preview_plans(1, Some(&[second]), 170);
        assert!(scene.render(199, Vec2::ZERO, false).commands.is_empty());
        let draw = scene.render(200, Vec2::ZERO, false);
        assert_eq!(draw.commands.len(), 2);
        assert_eq!(draw.commands[0].color.a, 0.25);
        assert_eq!(draw.commands[0].mix.a, 0.15 / 2.0);
        assert!(matches!(
            &draw.commands[0].primitive,
            Primitive::Sprite {
                center: [28.0, 28.0],
                size: [1.6, 1.6],
                ..
            }
        ));
        let player = scene.players.player_mut(remote);
        assert!(!player.preview_plans_dirty);
        assert_eq!(player.preview_plans_current[0].anim_scale, 0.2);
        player.handle_preview_plans(1, Some(&[first.clone()]), 210);
        player.handle_preview_plans(2, None, 220);
        // A server can commit more than one group before drawing again.
        assert!(player.preview_plans(320).is_empty());
        let mut turned = first;
        turned.rotation = 1;
        turned.config = Some(Rc::new(Object::Integer(7)));
        let changed = BuildPlan::new(6, 6, 0, scene.world.block(2));
        let moved = BuildPlan::new(4, 3, 0, scene.world.block(1));
        player.handle_preview_plans(3, Some(&[turned, changed, moved]), 330);
        assert_eq!(player.preview_plans(430).len(), 3);
        let draw = scene.render(430, Vec2::ZERO, false);
        assert_eq!(draw.commands.len(), 3);
        assert!(matches!(
            draw.commands[0].primitive,
            Primitive::Sprite { rotation: 90.0, .. }
        ));
        let player = scene.players.player_mut(remote);
        let scales: Vec<_> = player
            .preview_plans_current
            .iter()
            .map(|plan| plan.anim_scale)
            .collect();
        assert_eq!(scales, [0.2 + 0.8 * 0.2, 0.2, 0.2]);
        player.handle_preview_plans(4, None, 450);
        assert_eq!(scene.render(549, Vec2::ZERO, false).commands.len(), 3);
        assert!(scene.render(550, Vec2::ZERO, false).commands.is_empty());
        scene
            .players
            .player_mut(remote)
            .reset(&mut scene.world, &mut scene.units, &scene.state.rules)
            .unwrap();
        assert!(scene.players.player(remote).preview_plan_tree.is_none());
    }

    #[test]
    fn remote_plans_filter_by_team_done_and_grown_camera_before_local_respawn() {
        let mut scene = PreviewScene::new();
        let enemy = scene.players.create();
        scene.players.add(enemy);
        scene.players.player_mut(enemy).team = 2;
        let block = scene.world.block(2);
        let visible = BuildPlan::new(11, 3, 0, block);
        let outside = BuildPlan::new(12, 3, 0, block);
        let done = BuildPlan::new(4, 3, 0, block);
        scene
            .world
            .tile_mut(4, 3)
            .unwrap()
            .update_block_reference(done.block.clone().unwrap());
        for id in [scene.local, enemy] {
            scene
                .players
                .player_mut(id)
                .handle_preview_plans(1, Some(&[visible.clone()]), 100);
        }
        scene.players.player_mut(scene.remote).handle_preview_plans(
            1,
            Some(&[visible, outside, done, BuildPlan::default()]),
            100,
        );
        assert!(
            scene
                .players
                .player(scene.local)
                .dead(&scene.world, &scene.units)
        );
        let draw = scene.render(200, Vec2::ZERO, false);
        assert_eq!(draw.commands.len(), 1);
        assert!(matches!(
            draw.commands[0].primitive,
            Primitive::Sprite {
                center: [88.0, 24.0],
                ..
            }
        ));
        for id in [scene.local, enemy] {
            let player = scene.players.player(id);
            assert!(player.preview_plans_current.is_empty());
            assert!(!player.receiving_new_plan_group);
            assert!(player.preview_plan_tree.is_none());
        }
        let plans = &scene.players.player(scene.remote).preview_plans_current;
        assert_eq!(plans[0].anim_scale, 0.2);
        assert!(plans[1..].iter().all(|plan| plan.anim_scale == 0.0));
    }

    #[test]
    fn remote_plans_hover_uses_last_group_hit_and_suppresses_only_pixelated_text() {
        let mut scene = PreviewScene::new();
        // Insert a lower ID after the first owner to distinguish group order from map order.
        let last = scene.players.create_pending(-101);
        scene.players.add_pending(&last);
        let player = scene.players.resolve_handle_mut(&last);
        player.name = Some("[green]alice".into());
        player.color = Color::CYAN;
        (player.x, player.y) = (100.0, 28.0);
        let plan = BuildPlan::new(3, 3, 0, scene.world.block(1));
        player.handle_preview_plans(1, Some(&[plan.clone()]), 100);
        scene
            .players
            .player_mut(scene.remote)
            .handle_preview_plans(1, Some(&[plan]), 100);
        let cursor = Vec2::new(36.0, 28.0);
        let draw = scene.render(200, cursor, false);
        assert_eq!(draw.commands.len(), 9);
        assert!(draw.commands.iter().all(|c| c.z == Layer::PLANS));
        assert!(draw.commands[..2].iter().all(|c| c.color.a == 0.7));
        assert_eq!(draw.commands[2].color, Pal::GRAY);
        assert!(
            matches!(&draw.commands[3].primitive, Primitive::Polygon(points)
            if points.len() == 3 && (points[0][0] - 43.6).abs() < 0.001)
        );
        assert!(draw.commands[3..].iter().all(|c| c.color == Color::CYAN));
        assert!(draw.commands[4..8].iter().all(
            |c| matches!(&c.primitive, Primitive::Sprite {region, ..} if region == "block-select")
        ));
        assert!(matches!(&draw.commands[8].primitive, Primitive::Text {
            text, position: [28.0, 45.0], scale: 0.25, integer_positions: false,
            font: FontKind::Outline, ..
        } if text == "[green]alice"));
        assert!(draw.text_integer_positions);
        assert_eq!(draw.mix, Color::CLEAR);
        let pixelated = scene.render(201, cursor, true);
        assert_eq!(pixelated.commands.len(), 8);
        let away = scene.render(202, Vec2::ZERO, false);
        assert_eq!(away.commands.len(), 2);
        assert!(away.commands.iter().all(|c| c.color.a == 0.25));
    }

    #[test]
    fn remote_plans_compare_builder_position_with_current_order_tile_coordinates() {
        let mut scene = PreviewScene::new();
        let mut def = UnitType::new(0, "builder");
        def.build_speed = 1.0;
        def.build_range = 100.0;
        let mut unit = Unit::new(88, &def, 1);
        unit.added = true;
        let block = scene.world.block(1);
        unit.plans.push_back(BuildPlan::new(3, 3, 0, block).into());
        let player = scene.players.player_mut(scene.remote);
        player.unit = Some(unit.unit_ref());
        (player.x, player.y) = (3.0, 3.0);
        player.handle_preview_plans(1, Some(&[BuildPlan::new(5, 5, 0, block)]), 100);
        scene.units.unit_types.insert(0, def.into());
        scene.units.units.insert(unit.id, unit);
        assert!(scene.render(200, Vec2::ZERO, false).commands.is_empty());
        assert_eq!(
            scene.players.player(scene.remote).preview_plans_current[0].anim_scale,
            0.0
        );
        scene.players.player_mut(scene.remote).x = 24.0;
        assert_eq!(scene.render(201, Vec2::ZERO, false).commands.len(), 1);
        scene.players.player_mut(scene.remote).x = 3.0;
        scene.units.units.get_mut(&88).unwrap().update_building = false;
        assert_eq!(scene.render(202, Vec2::ZERO, false).commands.len(), 1);
    }

    #[test]
    fn config_plan_search_keeps_queue_then_selected_order() {
        let mut scene = PreviewScene::new();
        let block = scene.world.block(2);
        let plan = |x| BuildPlanRef::new(BuildPlan::new(x, 1, 0, block));
        let queued = [plan(1), plan(2)];
        let mut unit = Unit::new(88, &UnitType::new(0, "builder"), 1);
        unit.added = true;
        unit.plans.extend(queued.iter().cloned());
        let player = scene.players.player_mut(scene.local);
        player.unit = Some(unit.unit_ref());
        scene.units.units.insert(unit.id, unit);
        let mut input = InputHandler::default();
        input.index_player_plans(player, &scene.world, &scene.units);
        input.select_plans.extend([plan(3), plan(4)]);
        input.line_plans.push(plan(5));
        input.update_select_quadtree(&scene.world);
        input.with_all_plans(&scene.world, |all, configs, select_lines| {
            let mut visited = Vec::new();
            let first = configs.find(1, 1, 1, |other| {
                visited.push(other.x);
                other.x == 4
            });
            // Only tree nodes use the square; both selected plans are visited.
            assert_eq!(visited, [1, 3, 4]);
            assert!(std::ptr::eq(first.unwrap(), select_lines[1]));
            assert!(std::ptr::eq(
                configs.find(2, 1, 1, |_| true).unwrap(),
                &*queued[1].borrow()
            ));
            visited.clear();
            let _ = all.find(2, 1, 3, |other| {
                visited.push(other.x);
                false
            });
            assert_eq!(visited, [1, 2, 5, 3]);
        });
    }

    #[test]
    fn local_queue_schematic_and_cursor_keep_identity_visibility_and_draw_order() {
        let mut blocks = BlockStore::new();
        let mut air = Block::new(0, "air");
        let air_definition = AirBlock::new(&mut air);
        let air = blocks.declare(air, BlockClass::AirBlock);
        let mut block = Block::new(1, "ghost");
        block.rotate = true;
        block.size = 2;
        block.offset = 4.0;
        block.clip_size = 16.0;
        block.full_icon = Some(Atlas.region("ghost"));
        block.save_config = true;
        let saved = Rc::new(Object::Integer(9));
        block.last_config = Some(saved.clone());
        let reference = blocks.declare(block, BlockClass::Block);
        let mut world = World::new(blocks, 0, 0);
        world.environment.definitions.insert(
            air.object_id(),
            Definition::new(air, EnvironmentBlock::Air(air_definition)),
        );
        world.resize(24, 24);
        let block = world.resolve_block(&reference);
        let mut state = GameState::default();
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            state.teams.unit_counts(),
            1,
        );
        let mut def = UnitType::new(0, "builder");
        def.build_speed = 1.0;
        def.build_range = 64.0;
        let mut unit = Unit::new(1, &def, 1);
        unit.added = true;
        let mut player = Player::new(2);
        player.team = unit.team;
        player.unit = Some(unit.unit_ref());
        units.unit_types.insert(0, def.into());
        let current = BuildPlanRef::new(BuildPlan::new(1, 1, 0, block));
        current.borrow_mut().initialized = true;
        let visible = BuildPlanRef::new(BuildPlan::new(3, 3, 0, block));
        visible.borrow_mut().progress = 0.01;
        let offscreen = BuildPlanRef::new(BuildPlan::new(20, 20, 0, block));
        unit.plans.extend([
            current.clone(),
            BuildPlan::breaking(2, 2, &world).into(),
            visible.clone(),
            offscreen.clone(),
        ]);
        units.units.insert(unit.id, unit);
        let fog = FogControl::default();
        let visibility = build_visibility_for(&world, &state, false);
        let context = BuildContext {
            world: &world,
            units: &units,
            state: &state,
            fog: &fog,
            visibility: &visibility,
            advanced_launch_pad_unlocked: false,
            sun_id: crate::content::Planets::SUN,
        };
        let mut input = DesktopInput::default();
        input.handler.index_player_plans(&player, &world, &units);
        let schematic = BuildPlanRef::new(BuildPlan::new(5, 5, 0, block));
        schematic.borrow_mut().cached_valid = true;
        input.handler.select_plans.push(schematic.clone());
        input.handler.update_select_quadtree(&world);
        *input.handler.block_mut() = Some(reference);
        input.handler.rotation = 1;
        let view = Viewport {
            x: 40.0,
            y: 40.0,
            width: 80.0,
            height: 80.0,
        };
        let mut renderer =
            PlanRenderer::new(&world, &units, &Atlas, PlanRenderOptions::default(), "placement");
        let mut draw = DrawList::new();
        input.draw_bottom(
            &context,
            &player,
            view,
            Vec2::new(60.0, 60.0),
            0.0,
            &mut renderer,
            &mut draw,
            |plan, draw| {
                assert!(Rc::ptr_eq(plan.config.as_ref().unwrap(), &saved));
                assert!(!plan.cached_valid);
                draw.rect(0.0, 0.0, 1.0, 1.0);
            },
        );
        assert_eq!(current.borrow().anim_scale, 0.0);
        assert_eq!(visible.borrow().anim_scale, 1.0);
        assert_eq!(offscreen.borrow().anim_scale, 0.0);
        assert_eq!(schematic.borrow().anim_scale, 1.0);
        assert!(!schematic.borrow().cached_valid);
        assert_eq!(draw.commands.len(), 10);
        assert!(
            draw.commands
                .iter()
                .all(|command| command.z == Layer::PLANS)
        );
        assert!(
            draw.commands[..4]
                .iter()
                .all(|command| command.color == Pal::REMOVE)
        );
        let sprites: Vec<_> = draw.commands[4..9]
            .iter()
            .map(|command| {
                let Primitive::Sprite {
                    region,
                    center,
                    rotation,
                    ..
                } = &command.primitive
                else {
                    unreachable!()
                };
                (region.as_str(), *center, *rotation)
            })
            .collect();
        assert_eq!(
            sprites,
            [
                ("ghost", [28.0, 28.0], 0.0),
                ("ghost", [44.0, 44.0], 0.0),
                ("place-arrow", [60.0, 67.0], 0.0),
                ("place-arrow", [60.0, 68.0], 0.0),
                ("ghost", [60.0, 60.0], 90.0),
            ]
        );
        assert_eq!(draw.commands[6].color, Pal::REMOVE_BACK);
        assert_eq!(draw.commands[7].color, Pal::REMOVE);
        // Arc's absin starts at half its magnitude at global time zero.
        assert_eq!(draw.commands[8].mix.a, 0.4 + 0.28 / 2.0);
        assert_eq!(draw.mix, Color::CLEAR);
    }
}
