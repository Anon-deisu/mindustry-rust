// Source: core/src/mindustry/input/MobileInput.java (drawBottom, drawTop, drawOverSelect)
use super::MobileInput;
use crate::{
    arc::{
        math::{Interp, Mathf, Vec2},
        util::Time,
    },
    entities::{comp::Player, units::BuildPlan},
    graphics::{DrawList, Drawf, Layer, Pal, Viewport, schematic_renderer::PlanRenderer},
    input::{InputHandler, PlaceMode, input_handler::QueryEachable, plan_render::PlanPass},
    world::build::{Build, BuildContext},
};

impl MobileInput {
    pub fn draw_bottom(
        &self,
        handler: &InputHandler,
        context: &BuildContext<'_>,
        player: &Player,
        view: Viewport,
        cursor_world: Vec2,
        time: &Time,
        renderer: &mut PlanRenderer<'_>,
        draw: &mut DrawList,
    ) {
        if player.dead(context.world, context.units) {
            return;
        }
        draw.reset();
        let mut pass = PlanPass::new(handler, context, player, time.global_time, renderer, draw);
        // Update animation before the plan trees take their read borrows.
        for reference in &self.removals {
            let mut plan = reference.borrow_mut();
            if plan.tile(context.world).is_some() {
                plan.anim_scale = Mathf::lerp_delta(plan.anim_scale, 0.0, 0.2, time.delta);
            }
        }
        if self.line_mode && self.mode == PlaceMode::Placing {
            for reference in &handler.line_plans {
                let valid = pass.valid(&reference.borrow(), None);
                reference.borrow_mut().cached_valid = valid;
            }
        }
        pass.with_plans(view, |pass, all, select_lines| {
            pass.draw_mobile_bottom(self, cursor_world, all, select_lines);
        });
        pass.draw.reset();
    }

    pub fn draw_top(
        &self,
        handler: &InputHandler,
        context: &BuildContext<'_>,
        player: &Player,
        cursor_world: Vec2,
        camera_scale: f32,
        time: &Time,
        network_client: bool,
        renderer: &mut PlanRenderer<'_>,
        draw: &mut DrawList,
    ) {
        if player.dead(context.world, context.units) {
            return;
        }
        let mut pass = PlanPass::new(handler, context, player, time.global_time, renderer, draw);
        pass.draw.z = Layer::OVERLAY_UI;
        pass.draw_mobile_top(self, cursor_world, camera_scale, network_client);
        pass.draw.reset();
    }

    /// OverlayRenderer submits this after building hover, not with the
    /// lower line/removal pass or the upper schematic rectangle.
    pub fn draw_over_select(
        &mut self,
        handler: &InputHandler,
        context: &BuildContext<'_>,
        player: &Player,
        time: &Time,
        renderer: &mut PlanRenderer<'_>,
        draw: &mut DrawList,
        draw_place: impl FnMut(&BuildPlan, &mut DrawList),
    ) {
        let mut pass = PlanPass::new(handler, context, player, time.global_time, renderer, draw);
        pass.draw.z = Layer::OVERLAY_UI;
        for reference in &handler.select_plans {
            let valid = {
                let plan = reference.borrow();
                if plan.tile(context.world).is_none() {
                    continue;
                }
                if plan.breaking {
                    Build::valid_break(context, player.team, plan.x, plan.y)
                } else {
                    pass.valid(&plan, None)
                }
            };
            let mut plan = reference.borrow_mut();
            plan.cached_valid = valid;
            // drawOverSelect eases toward the validity scale; drawPlan then
            // performs a second, independent interpolation toward full size.
            let (scale, speed) = if valid { (1.0, 0.2) } else { (0.6, 0.1) };
            let size = Mathf::lerp_delta(plan.anim_scale, scale, speed, time.delta);
            plan.anim_scale = Mathf::lerp_delta(size, 1.0, 0.1, time.delta);
        }
        handler.with_all_plans(context.world, |all, _, select_lines| {
            pass.draw_over_select(self, all, select_lines, draw_place);
        });
        self.draw_crosshair(context, time, pass.draw);
        pass.draw.reset();
    }

    fn draw_crosshair(&mut self, context: &BuildContext<'_>, time: &Time, draw: &mut DrawList) {
        if self.manual_shooting || context.state.is_editor() {
            return;
        }
        let Some(target) = self.target_position(context.world, context.units) else {
            return;
        };
        if self.target != self.last_target {
            self.last_target = self.target.clone();
            self.crosshair_scale = 0.0;
        }
        self.crosshair_scale = Mathf::lerp_delta(self.crosshair_scale, 1.0, 0.2, time.delta);
        Drawf::target(
            draw,
            target.x,
            target.y,
            7.0 * Interp::SWING_IN.apply(self.crosshair_scale),
            1.0,
            Pal::REMOVE,
            time.time,
        );
    }
}

impl PlanPass<'_, '_> {
    fn draw_mobile_bottom(
        &mut self,
        input: &MobileInput,
        cursor_world: Vec2,
        all: QueryEachable<'_>,
        select_lines: &[&BuildPlan],
    ) {
        let context = self.context;
        let world = context.world;
        let handler = self.handler;
        for reference in &input.removals {
            let plan = reference.borrow();
            if plan.tile(world).is_none() {
                continue;
            }
            if plan.breaking {
                self.select_plan(&plan, Pal::REMOVE);
            } else {
                self.renderer
                    .draw_plan(&plan, all, true, 1.0, self.global_time, self.draw);
            }
        }
        if !input.line_mode {
            return;
        }
        if input.mode == PlaceMode::Breaking {
            let end = handler.tile_position(world, cursor_world.x, cursor_world.y, true);
            self.draw_break_selection(
                (input.line_start_x, input.line_start_y),
                end,
                true,
                InputHandler::MAX_LENGTH,
            );
            return;
        }
        let selected_block = handler.block();
        let Some(block) = selected_block
            .as_ref()
            .filter(|_| input.mode == PlaceMode::Placing)
        else {
            return;
        };
        let lines = &select_lines[handler.select_plans.len()..];
        for (index, &plan) in lines.iter().enumerate() {
            let placed = world.resolve_block(plan.block.as_ref().unwrap());
            if index + 1 == lines.len() && placed.rotate && placed.draw_arrow {
                let valid = handler.valid_place(
                    context,
                    self.player,
                    plan.x,
                    plan.y,
                    block,
                    plan.rotation,
                    false,
                );
                self.arrow(world.resolve_block(block), plan, valid);
            }
            let valid = plan.cached_valid
                && handler
                    .plan_at(
                        self.player,
                        context.units,
                        world,
                        plan.x,
                        plan.y,
                        placed.size,
                    )
                    .is_none();
            self.renderer
                .draw_plan(plan, all, valid, 1.0, self.global_time, self.draw);
            self.select_plan(plan, Pal::ACCENT);
        }
        // Config overlays use validPlace alone, even where an existing plan
        // made the line ghost invalid.
        for plan in lines {
            self.draw_over(plan, QueryEachable::sequence(select_lines), plan.cached_valid);
        }
    }

    fn draw_over_select(
        &mut self,
        input: &MobileInput,
        all: QueryEachable<'_>,
        select_lines: &[&BuildPlan],
        mut draw_place: impl FnMut(&BuildPlan, &mut DrawList),
    ) {
        let world = self.context.world;
        for (reference, &plan) in self.handler.select_plans.iter().zip(select_lines) {
            if plan.tile(world).is_none() {
                continue;
            }
            if plan.breaking {
                self.select_plan(plan, Pal::REMOVE);
                continue;
            }
            let block = world.resolve_block(plan.block.as_ref().unwrap());
            let last = input
                .last_placed
                .as_ref()
                .is_some_and(|last| last.ptr_eq(reference));
            if last && block.rotate && block.draw_arrow {
                self.arrow(block, plan, plan.cached_valid);
            }
            self.renderer.draw_plan(
                plan,
                all,
                plan.cached_valid,
                1.0,
                self.global_time,
                self.draw,
            );
            self.select_plan(plan, Pal::ACCENT);
            self.draw_over(plan, QueryEachable::sequence(select_lines), plan.cached_valid);
            if last {
                // BuildPlan::new applies Block.planRotation to the preview.
                let mut place = BuildPlan::new(plan.x, plan.y, plan.rotation, block);
                place.cached_valid = self.valid(&place, None);
                draw_place(&place, self.draw);
                self.draw_overlap(block, &place, place.cached_valid);
            }
        }
    }

    fn draw_mobile_top(
        &mut self,
        input: &MobileInput,
        cursor_world: Vec2,
        camera_scale: f32,
        network_client: bool,
    ) {
        let start = (input.line_start_x, input.line_start_y);
        let end = (input.last_line_x, input.last_line_y);
        match input.mode {
            PlaceMode::SchematicSelect => {
                self.draw_schematic_selection(start, end, cursor_world, camera_scale)
            }
            PlaceMode::RebuildSelect => self.draw_rebuild_selection(start, end, network_client),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{World, logic::build_visibility_for},
        entities::{Unit, UnitWorld, units::BuildPlanRef},
        game::{BlockPlan, GameState, fog_control::FogControl},
        graphics::{Primitive, TextureRegion, draw::RegionSource},
        input::mobile_input::MobileTarget,
        io::type_io::Object,
        type_::UnitType,
        world::{Block, BlockClass, BlockStore},
    };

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
    fn touch_previews_keep_plan_identity_layers_and_screen_scaled_selection() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut block = Block::new(1, "ghost");
        block.rotate = true;
        block.full_icon = Some(Atlas.region("ghost"));
        let reference = blocks.declare(block, BlockClass::Block);
        let mut world = World::new(blocks, 0, 0);
        world.resize(16, 16);
        let mut state = GameState::default();
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            state.teams.unit_counts(),
            1,
        );
        let def = UnitType::new(0, "builder");
        let mut unit = Unit::new(1, &def, 1);
        unit.added = true;
        let mut player = Player::new(2);
        player.team = unit.team;
        player.unit = Some(unit.unit_ref());
        let mut enemy = Unit::new(3, &def, 2);
        enemy.added = true;
        let mut input = MobileInput::default();
        input.target = Some(MobileTarget::Unit(enemy.unit_ref()));
        units.units.insert(unit.id, unit);
        units.units.insert(enemy.id, enemy);
        units.unit_types.insert(0, def.into());
        state
            .teams
            .get_mut(player.team)
            .plans
            .borrow_mut()
            .push_back(BlockPlan::new(5, 2, 0, reference.clone(), Object::Null).into());
        let context = BuildContext {
            world: &world,
            units: &units,
            state: &state,
            fog: &FogControl::default(),
            visibility: &build_visibility_for(&world, &state, false),
            advanced_launch_pad_unlocked: false,
            sun_id: crate::content::Planets::SUN,
        };
        let mut handler = InputHandler::default();
        let block = world.resolve_block(&reference);
        *handler.block_mut() = Some(reference);
        let last = BuildPlanRef::new(BuildPlan::new(4, 2, 1, block));
        handler.select_plans.push(last.clone());
        handler
            .select_plans
            .push(BuildPlan::breaking(3, 1, &world).into());
        handler.update_select_quadtree(&world);
        let line = BuildPlanRef::new(BuildPlan::new(5, 2, 0, block));
        line.borrow_mut().anim_scale = 1.0;
        handler.line_plans.push(line);
        input.last_placed = Some(last.clone());
        input.removals.push(last.copy());
        input.removals[0].borrow_mut().anim_scale = 1.0;
        input.mode = PlaceMode::Placing;
        input.line_mode = true;
        let mut plans = PlanRenderer::new(&world, &units, &Atlas, Default::default(), "mobile");
        let mut draw = DrawList::new();
        let view = Viewport {
            x: 64.0,
            y: 64.0,
            width: 128.0,
            height: 128.0,
        };
        let mut placements = Vec::new();
        let time = Time::default();
        input.draw_bottom(
            &handler,
            &context,
            &player,
            view,
            Vec2::ZERO,
            &time,
            &mut plans,
            &mut draw,
        );
        input.draw_over_select(
            &handler,
            &context,
            &player,
            &time,
            &mut plans,
            &mut draw,
            |plan, draw| placements.push((plan.x, plan.y, plan.rotation, draw.z)),
        );
        assert_eq!(placements, [(4, 2, 1, Layer::OVERLAY_UI)]);
        assert_eq!(input.removals[0].borrow().anim_scale, 0.8);
        assert!((last.borrow().anim_scale - 0.154).abs() < 0.00001);
        assert_eq!(input.last_target, input.target);
        assert_eq!(input.crosshair_scale, 0.2);
        let arrows: Vec<_> = draw
            .commands
            .iter()
            .filter_map(|command| match &command.primitive {
                Primitive::Sprite { region, .. } if region == "place-arrow" => Some(command.z),
                _ => None,
            })
            .collect();
        assert_eq!(
            arrows,
            [
                Layer::PLANS,
                Layer::PLANS,
                Layer::OVERLAY_UI,
                Layer::OVERLAY_UI
            ]
        );

        input.removals.clear();
        handler.select_plans.clear();
        handler.update_select_quadtree(&world);
        handler.line_plans.clear();
        input.manual_shooting = true;
        input.line_mode = false;
        input.mode = PlaceMode::SchematicSelect;
        (input.line_start_x, input.line_start_y) = (2, 3);
        (input.last_line_x, input.last_line_y) = (6, 2);
        let cursor = Vec2::new(49.0, 15.0);
        draw.commands.clear();
        input.draw_top(
            &handler,
            &context,
            &player,
            cursor,
            4.0,
            &time,
            false,
            &mut plans,
            &mut draw,
        );
        assert_eq!(draw.commands.len(), 9);
        assert_eq!(draw.commands[0].color, Pal::ACCENT_BACK);
        assert_eq!(draw.commands[4].color, Pal::ACCENT);
        assert_eq!(draw.commands[8].z, Layer::END_PIXELED);
        assert!(matches!(&draw.commands[8].primitive, Primitive::Text {
            text, position: [59.0, 5.0], scale: 0.25, integer_positions: false, ..
        } if text == "5x2 (10)"));
        assert_eq!(draw.z, Layer::OVERLAY_UI);

        for (mode, layer, color) in [
            (PlaceMode::Breaking, Layer::PLANS, Pal::REMOVE),
            (PlaceMode::RebuildSelect, Layer::OVERLAY_UI, Pal::SAP_BULLET),
        ] {
            input.mode = mode;
            input.line_mode = mode == PlaceMode::Breaking;
            draw.commands.clear();
            input.draw_bottom(
                &handler,
                &context,
                &player,
                view,
                cursor,
                &time,
                &mut plans,
                &mut draw,
            );
            input.draw_top(
                &handler,
                &context,
                &player,
                cursor,
                4.0,
                &time,
                false,
                &mut plans,
                &mut draw,
            );
            assert_eq!(draw.commands.len(), 12);
            assert!(draw.commands.iter().all(|command| command.z == layer));
            assert_eq!(draw.commands.iter().filter(|command| {
                command.color == color && matches!(
                    &command.primitive,
                    Primitive::Sprite { region, center: [40.0, 16.0], .. } if region == "block-select"
                )
            }).count(), 4);
        }
    }
}
