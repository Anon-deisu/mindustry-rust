// Source: core/src/mindustry/graphics/OverlayRenderer.java (drawBottom)
// Source: core/src/mindustry/input/InputHandler.java (drawBuildPlans, drawOverPlan, drawArrow)
// Source: core/src/mindustry/input/DesktopInput.java (drawBottom, drawTop)
// Source: core/src/mindustry/input/InputHandler.java (drawBreakSelection, drawRebuildSelection, drawSelection)
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java (rect)
use super::{DesktopInput, InputHandler, PlaceMode, placement::Placement};
use crate::{
    arc::{
        graphics::Color,
        math::geom::{Geometry, QuadTree, Rect, Vec2},
    },
    entities::{
        Unit,
        comp::Player,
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

impl DesktopInput {
    /// Local player overlay. The block-specific drawPlace pass lives between the
    /// cursor ghost and its saved config, using the very same placement query.
    pub fn draw_bottom(
        &self,
        context: &BuildContext<'_>,
        player: &Player,
        view: Viewport,
        global_time: f32,
        renderer: &mut PlanRenderer<'_>,
        draw: &mut DrawList,
        draw_place: impl FnOnce(&BuildPlan, &mut DrawList),
    ) {
        if player.dead(context.world, context.units) {
            return;
        }
        let handler = &self.handler;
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
            pass.draw_desktop(self, all, select_lines, draw_place);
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
        submit: impl FnOnce(&mut Self, &[&BuildPlan], &[&BuildPlan]),
    ) {
        let handler = self.handler;
        let context = self.context;
        let world = context.world;
        let unit = self.player.unit(world, context.units).unwrap();
        let queue: Vec<_> = unit.plans.iter().filter(|plan| !plan.is_null()).collect();
        self.draw.z = Layer::PLANS;
        let builder = self.player.is_builder(world, context.units);
        let mut camera = Rect::default();
        camera.set_centered(view.x, view.y, view.width, view.height);
        let bounds = Rect::new(0.0, 0.0, world.unit_width(), world.unit_height());
        let mut player_tree = QuadTree::new(bounds);
        let mut hitbox = |i: usize| queue[i].borrow().hitbox(world);
        for i in 0..queue.len() {
            player_tree.insert(i, &mut hitbox);
        }
        let mut visible = Vec::new();
        if builder {
            player_tree.intersect_into(camera, &mut hitbox, &mut visible);
            visible.retain(|&i| !self.skip_queued(unit, queue[i]));
            for &i in &visible {
                queue[i].borrow_mut().anim_scale = 1.0;
            }
        }

        let queued: Vec<_> = queue.iter().map(|plan| plan.borrow()).collect();
        let selected: Vec<_> = handler
            .select_plans
            .iter()
            .map(BuildPlanRef::borrow)
            .collect();
        let lines: Vec<_> = handler
            .line_plans
            .iter()
            .map(BuildPlanRef::borrow)
            .collect();
        let mut select_tree = QuadTree::new(bounds);
        let indices: Vec<_> = (0..selected.len()).collect();
        select_tree.fill(&indices, &mut |i| selected[i].hitbox(world));

        // QueryEachable: allPlans uses the two trees around the current line;
        // config searches use queued-tree order, then selected array order.
        let mut all = Vec::with_capacity(queue.len() + selected.len() + lines.len());
        player_tree.intersect_candidates(bounds, &mut |i| all.push(&*queued[i]));
        let configs = render_config_plans(all.iter().copied(), selected.iter().map(|plan| &**plan));
        all.extend(lines.iter().map(|plan| &**plan));
        select_tree.intersect_candidates(bounds, &mut |i| all.push(&*selected[i]));
        let select_lines: Vec<_> = selected.iter().chain(&lines).map(|plan| &**plan).collect();
        if builder {
            for i in visible {
                self.draw_queued(&queued[i], &all);
            }
            self.draw.reset();
            for (i, plan) in queued.iter().enumerate() {
                if !plan.breaking
                    && !self.skip_queued(unit, queue[i])
                    && self.config_visible(plan, camera)
                {
                    self.draw_over(plan, &configs, true);
                }
            }
        }

        submit(self, &all, &select_lines);
    }

    fn draw_desktop(
        &mut self,
        input: &DesktopInput,
        all: &[&BuildPlan],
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
                input.cursor_x,
                input.cursor_y,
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
            self.draw_over(plan, select_lines, plan.cached_valid);
        }
        let Some(reference) = handler
            .block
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
                self.draw_over(plan, select_lines, self.valid(plan, None));
            }
        } else {
            self.draw_cursor(input, block, all, draw_place);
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

    fn draw_queued(&mut self, plan: &BuildPlan, all: &[&BuildPlan]) {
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

    pub(crate) fn draw_over(&mut self, plan: &BuildPlan, plans: &[&BuildPlan], valid: bool) {
        self.draw.reset();
        PlanRenderer::mix_plan(self.draw, valid, self.global_time);
        self.renderer.draw_plan_config_top(plan, plans, self.draw);
        self.draw.reset();
    }

    fn draw_moving(&mut self, moving: &BuildPlanRef, all: &[&BuildPlan]) {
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
        input: &DesktopInput,
        block: &Block,
        all: &[&BuildPlan],
        draw_place: impl FnOnce(&BuildPlan, &mut DrawList),
    ) {
        let mut plan = BuildPlan::configured(
            input.cursor_x,
            input.cursor_y,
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
        let cursor = (input.cursor_x, input.cursor_y);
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
        let Some(id) = Build::enemy_overlap(self.context, block, self.player.team, plan.x, plan.y)
        else {
            return;
        };
        let world = self.context.world;
        let blocker = &world.buildings[&id];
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

fn render_config_plans<'a>(
    queued: impl IntoIterator<Item = &'a BuildPlan>,
    selected: impl IntoIterator<Item = &'a BuildPlan>,
) -> Vec<&'a BuildPlan> {
    queued.into_iter().chain(selected).collect()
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

    #[test]
    fn config_plan_search_keeps_queue_then_selected_order() {
        let block = Block::new(1, "plan-config-order");
        let queued = [
            BuildPlan::new(1, 1, 0, &block),
            BuildPlan::new(2, 1, 0, &block),
        ];
        let selected = [
            BuildPlan::new(3, 1, 0, &block),
            BuildPlan::new(4, 1, 0, &block),
        ];
        let plans = render_config_plans(queued.iter(), selected.iter());

        assert_eq!(plans.len(), 4);
        assert!(std::ptr::eq(plans[0], &queued[0]));
        assert!(std::ptr::eq(plans[1], &queued[1]));
        assert!(std::ptr::eq(plans[2], &selected[0]));
        assert!(std::ptr::eq(plans[3], &selected[1]));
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
        let schematic = BuildPlanRef::new(BuildPlan::new(5, 5, 0, block));
        schematic.borrow_mut().cached_valid = true;
        input.handler.select_plans.push(schematic.clone());
        input.handler.block = Some(reference);
        input.handler.rotation = 1;
        input.cursor_x = 7;
        input.cursor_y = 7;
        let view = Viewport {
            x: 40.0,
            y: 40.0,
            width: 80.0,
            height: 80.0,
        };
        let mut renderer =
            PlanRenderer::new(&world, &Atlas, PlanRenderOptions::default(), "placement");
        let mut draw = DrawList::new();
        input.draw_bottom(
            &context,
            &player,
            view,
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
