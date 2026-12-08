// Source: core/src/mindustry/input/MobileInput.java (drawBottom/drawOverSelect/drawPlan)
use super::MobileInput;
use crate::{
    EntityId, arc::{graphics::Color, math::{Mathf, geom::Geometry}}, core::{Logic, World},
    entities::{units::{BuildPlan, BuildPlanRef}},
    graphics::{DrawList, Drawf, Pal, draw::RegionSource, schematic_renderer::{PlanRenderer, PlanRenderOptions, PlanTexture}},
    input::PlaceMode, world::{TILE_SIZE, build::{Build, BuildEnvironment}},
};

#[path = "selection_render.rs"]
mod selection;

impl MobileInput {
    pub fn draw_bottom(&mut self, logic: &Logic, player_id: EntityId, regions: &dyn RegionSource, options: PlanRenderOptions, cursor: [i32; 2], draw: &mut DrawList) -> Vec<PlanTexture> {
        let world = &logic.world;
        let player = logic.players.player(player_id);
        let visibility = logic.build_visibility();
        let environment = BuildEnvironment { state: &logic.state, fog: &logic.fog, visibility: &visibility, advanced_launch_pad_unlocked: logic.advanced_launch_pad_unlocked(), sun_id: crate::content::Planets::SUN };
        let context = environment.context(world, &logic.units);
        draw.stroke = 1.0;
        for reference in &self.removals {
            let mut plan = reference.borrow_mut();
            if plan.tile(world).is_some() { plan.anim_scale = Mathf::lerp_delta(plan.anim_scale, 0.0, 0.2, logic.time.delta); }
        }
        let player_plans = player.unit(world, &logic.units).map(|unit| &unit.plans);
        let all_guards: Vec<_> = player_plans.into_iter().flatten().chain(self.handler.line_plans.iter()).chain(self.handler.select_plans.iter()).map(|p| p.borrow()).collect();
        let all: Vec<_> = all_guards.iter().map(|p| &**p).collect();
        let selected_guards: Vec<_> = self.handler.select_plans.iter().chain(self.handler.line_plans.iter()).map(|p| p.borrow()).collect();
        let selected: Vec<_> = selected_guards.iter().map(|p| &**p).collect();
        let mut renderer = PlanRenderer::new(world, regions, options, "mobile-placement");
        for reference in &self.removals {
            let plan = reference.borrow();
            let Some(tile) = plan.tile(world) else { continue };
            if plan.breaking { selected_block(world, regions, plan.x, plan.y, &tile.block, Pal::REMOVE, draw); }
            else { renderer.draw_plan(&plan, &all, true, 1.0, logic.time.global_time, draw); }
        }
        draw.mix = Color::CLEAR;
        draw.color = Pal::ACCENT;
        if self.line_mode {
            if self.mode == PlaceMode::Placing && self.handler.block.is_some() {
                for (index, reference) in self.handler.line_plans.iter().enumerate() {
                    let plan = reference.borrow();
                    let block = world.resolve_block(plan.block.as_ref().unwrap());
                    let valid = self.handler.valid_place(&context, player, plan.x, plan.y, plan.block.as_ref().unwrap(), plan.rotation, false);
                    if index + 1 == self.handler.line_plans.len() && block.rotate && block.draw_arrow { draw_arrow(world, regions, &plan, valid, draw); }
                    let overlap = self.handler.plan_at(player, &logic.units, world, plan.x, plan.y, block.size).is_some();
                    renderer.draw_plan(&plan, &all, valid && !overlap, 1.0, logic.time.global_time, draw);
                    selected_block(world, regions, plan.x, plan.y, plan.block.as_ref().unwrap(), Pal::ACCENT, draw);
                }
                for reference in &self.handler.line_plans {
                    let plan = reference.borrow();
                    let valid = self.handler.valid_place(&context, player, plan.x, plan.y, plan.block.as_ref().unwrap(), plan.rotation, false);
                    draw_over_plan(&mut renderer, &plan, &selected, valid, logic.time.global_time, draw);
                }
            } else if self.mode == PlaceMode::Breaking { selection::draw_break_selection(self, logic, player, regions, cursor, draw); }
        }
        draw.reset();
        renderer.textures
    }

    pub fn draw_top(&self, logic: &Logic, player_id: EntityId, regions: &dyn RegionSource, mouse_world: crate::arc::math::Vec2, camera_scale: f32, max_schematic_size: i32, draw: &mut DrawList) {
        selection::draw_top(self, logic, logic.players.player(player_id), regions, mouse_world, camera_scale, max_schematic_size, draw);
    }

    /// The host runs the existing block-specific drawPlace dispatcher here,
    /// synchronously between this plan's top-config pass and overlap indicator.
    pub fn draw_over_select(&mut self, logic: &mut Logic, player_id: EntityId, regions: &dyn RegionSource, options: PlanRenderOptions, draw_place: &mut impl FnMut(&mut Logic, &BuildPlanRef, i32, bool, &mut DrawList), draw: &mut DrawList) -> Vec<PlanTexture> {
        let mut textures = Vec::new();
        for reference in &self.handler.select_plans {
            let placement = {
            let world = &logic.world;
            let player = logic.players.player(player_id);
            let visibility = logic.build_visibility();
            let environment = BuildEnvironment { state: &logic.state, fog: &logic.fog, visibility: &visibility, advanced_launch_pad_unlocked: logic.advanced_launch_pad_unlocked(), sun_id: crate::content::Planets::SUN };
            let context = environment.context(world, &logic.units);
            let namespace = format!("mobile-selection-{}", textures.len());
            let mut renderer = PlanRenderer::new(world, regions, options, &namespace);
            let Some(_) = reference.borrow().tile(world) else { continue };
            {
                let mut plan = reference.borrow_mut();
                let valid = if plan.breaking { Build::valid_break(&context, player.team, plan.x, plan.y) } else { self.handler.valid_place(&context, player, plan.x, plan.y, plan.block.as_ref().unwrap(), plan.rotation, false) };
                plan.anim_scale = Mathf::lerp_delta(plan.anim_scale, if valid {1.0} else {0.6}, if valid {0.2} else {0.1}, logic.time.delta);
                // MobileInput.drawPlan performs its second, unconditional lerp.
                plan.anim_scale = Mathf::lerp_delta(plan.anim_scale, 1.0, 0.1, logic.time.delta);
            }
            let player_plans = player.unit(world, &logic.units).map(|unit| &unit.plans);
            let all_guards: Vec<_> = player_plans.into_iter().flatten().chain(self.handler.line_plans.iter()).chain(self.handler.select_plans.iter()).map(|p| p.borrow()).collect();
            let all: Vec<_> = all_guards.iter().map(|p| &**p).collect();
            let selected_guards: Vec<_> = self.handler.select_plans.iter().chain(self.handler.line_plans.iter()).map(|p| p.borrow()).collect();
            let selected: Vec<_> = selected_guards.iter().map(|p| &**p).collect();
            let plan = reference.borrow();
            if plan.breaking { selected_block(world, regions, plan.x, plan.y, &plan.tile(world).unwrap().block, Pal::REMOVE, draw); continue; }
            let block = world.resolve_block(plan.block.as_ref().unwrap());
            let valid = self.handler.valid_place(&context, player, plan.x, plan.y, plan.block.as_ref().unwrap(), plan.rotation, false);
            let last = self.last_placed.as_ref().is_some_and(|last| last.ptr_eq(reference));
            if last && block.rotate && block.draw_arrow { draw_arrow(world, regions, &plan, valid, draw); }
            draw.reset();
            renderer.draw_plan(&plan, &all, valid, 1.0, logic.time.global_time, draw);
            selected_block(world, regions, plan.x, plan.y, plan.block.as_ref().unwrap(), Pal::ACCENT, draw);
            draw_over_plan(&mut renderer, &plan, &selected, valid, logic.time.global_time, draw);
            textures.append(&mut renderer.textures);
            if last {
                let rotation = if !block.rotate && block.lock_rotation { 0 } else { plan.rotation };
                let placement_valid = self.handler.valid_place(&context, player, plan.x, plan.y, plan.block.as_ref().unwrap(), rotation, false);
                Some((rotation, placement_valid))
            } else { None }
            };
            if let Some((rotation, placement_valid)) = placement {
                draw.mix = Color::CLEAR;
                draw_place(logic, reference, rotation, placement_valid, draw);
                let world = &logic.world;
                let player = logic.players.player(player_id);
                let visibility = logic.build_visibility();
                let environment = BuildEnvironment { state: &logic.state, fog: &logic.fog, visibility: &visibility, advanced_launch_pad_unlocked: logic.advanced_launch_pad_unlocked(), sun_id: crate::content::Planets::SUN };
                let context = environment.context(world, &logic.units);
                let plan = reference.borrow();
                let block = world.resolve_block(plan.block.as_ref().unwrap());
                if !placement_valid && logic.state.rules.borrow().place_range_check {
                    if let Some(id) = Build::enemy_overlap(&context, block, player.team, plan.x, plan.y) {
                        let blocker = &world.buildings[&id];
                        if blocker.was_visible {
                            selected_block(world, regions, world.tile_at(blocker.tile).unwrap().x as i32, world.tile_at(blocker.tile).unwrap().y as i32, &blocker.block, Pal::REMOVE, draw);
                            let mut direction = crate::arc::math::Vec2::new(blocker.x - plan.draw_x(world), blocker.y - plan.draw_y(world));
                            direction.nor();
                            let own_radius = block.size as f32 * TILE_SIZE / 2.0;
                            let other_radius = world.resolve_block(&blocker.block).size as f32 * TILE_SIZE / 2.0;
                            Drawf::dash_line_dst(draw, Pal::REMOVE, plan.draw_x(world) + direction.x * own_radius, plan.draw_y(world) + direction.y * own_radius, blocker.x - direction.x * other_radius, blocker.y - direction.y * other_radius);
                        }
                    }
                }
            }
        }
        self.draw_target(logic, draw);
        draw.reset();
        textures
    }

    fn draw_target(&mut self, logic: &Logic, draw: &mut DrawList) {
        if logic.state.is_editor() || self.manual_shooting { return; }
        let Some(target) = &self.target else { return; };
        if self.last_target.as_ref() != Some(target) {
            self.crosshair_scale = 0.0;
            self.last_target = Some(target.clone());
        }
        self.crosshair_scale = Mathf::lerp_delta(self.crosshair_scale, 1.0, 0.2, logic.time.delta);
        let (x, y) = match target {
            super::MobileTarget::Unit(reference) => {
                let unit = logic.units.resolve_ref(&logic.world, reference, None);
                (unit.x, unit.y)
            },
            super::MobileTarget::Building(reference) => {
                let building = logic.world.resolve_building_ref(&logic.units, reference, None);
                (building.x, building.y)
            },
            // MobileInput target is a Teamc selected only from units/buildings.
            super::MobileTarget::Bullet(_) | super::MobileTarget::Position { .. } => unreachable!(),
        };
        let scale = self.crosshair_scale;
        let swing_in = scale * scale * (3.0 * scale - 2.0);
        Drawf::target(draw, x, y, 7.0 * swing_in, 1.0, Pal::REMOVE, logic.time.global_time);
    }
}

fn selected_block(world: &World, regions: &dyn RegionSource, x: i32, y: i32, reference: &crate::ctype::ContentRef, color: Color, draw: &mut DrawList) {
    let block = world.resolve_block(reference);
    Drawf::selected(draw, x, y, block.size, block.offset, color, &regions.region("block-select"));
}
fn draw_arrow(world: &World, regions: &dyn RegionSource, plan: &BuildPlan, valid: bool, draw: &mut DrawList) {
    let block = world.resolve_block(plan.block.as_ref().unwrap());
    let d = Geometry::d4(plan.rotation);
    let distance = (block.size / 2) as f32 * TILE_SIZE;
    let x = plan.draw_x(world) + d.x as f32 * distance;
    let y = plan.draw_y(world) + d.y as f32 * distance;
    let arrow = regions.region("place-arrow");
    for (offset, color) in [(-1.0, if valid {Pal::ACCENT_BACK} else {Pal::REMOVE_BACK}), (0.0, if valid {Pal::ACCENT} else {Pal::REMOVE})] {
        draw.color = color; draw.sprite(&arrow.name, x, y + offset, arrow.width * arrow.scale, arrow.height * arrow.scale, plan.rotation as f32 * 90.0 - 90.0);
    }
    draw.reset();
}
fn draw_over_plan(renderer: &mut PlanRenderer<'_>, plan: &BuildPlan, selected: &[&BuildPlan], valid: bool, time: f32, draw: &mut DrawList) {
    draw.reset(); draw.mix = if valid {Color::WHITE} else {Pal::BREAK_INVALID};
    draw.mix.a = (if valid {0.24} else {0.4}) + Mathf::absin(time, 6.0, 0.28);
    renderer.draw_plan_config_top(plan, selected, draw); draw.reset();
}
