// Source: core/src/mindustry/input/MobileInput.java (touch placement/selection)
// Source: core/src/mindustry/input/InputHandler.java (plans, line placement)
use super::{MobileContext, MobileInput};
use crate::{
    arc::math::{Vec2, geom::Rect},
    core::World,
    ctype::ContentRef,
    entities::{
        UnitWorld,
        comp::Player,
        units::{BuildPlan, BuildPlanRef},
    },
    game::Schematic,
    input::{Binding, InputHandler, PlaceMode, placement::Placement},
    world::{
        TILE_SIZE,
        build::{Build, BuildEnvironment},
    },
};
use std::io;

impl MobileInput {
    pub fn has_schematic(&self, handler: &InputHandler) -> bool {
        self.last_schematic.is_some() && !handler.select_plans.is_empty()
    }

    pub fn show_cancel(
        &self,
        handler: &InputHandler,
        player: &Player,
        world: &World,
        units: &UnitWorld,
        console_shown: bool,
    ) -> bool {
        !player.dead(world, units)
            && (player
                .unit(world, units)
                .is_some_and(|unit| unit.is_building())
                || handler.block.is_some()
                || self.mode == PlaceMode::Breaking
                || !handler.select_plans.is_empty())
            && !self.has_schematic(handler)
            && !console_shown
    }

    pub fn use_schematic(
        &mut self,
        schematic: Schematic,
        camera: Vec2,
        handler: &mut InputHandler,
        world: &World,
        environment: &BuildEnvironment<'_>,
        network_client: bool,
        check_hidden: bool,
    ) {
        handler.select_plans = crate::game::Schematics::to_plans(
            &schematic,
            &world.blocks,
            environment,
            network_client,
            World::to_tile(camera.x),
            World::to_tile(camera.y),
            check_hidden,
        );
        self.last_schematic = Some(schematic);
    }

    pub(super) fn tile_position(&self, ctx: &MobileContext<'_, '_, '_>, point: Vec2) -> (i32, i32) {
        ctx.handler
            .tile_position(ctx.world, point.x, point.y, !self.is_placing(ctx.handler))
    }

    pub(super) fn has_plan(&self, point: (i32, i32), ctx: &MobileContext<'_, '_, '_>) -> bool {
        self.get_plan(point, ctx).is_some()
    }

    pub(super) fn get_plan(
        &self,
        position: (i32, i32),
        ctx: &MobileContext<'_, '_, '_>,
    ) -> Option<BuildPlanRef> {
        let (x, y) = position;
        let tile = ctx.world.tile(x, y)?;
        let target = Rect::new(
            tile.worldx() - TILE_SIZE / 2.0,
            tile.worldy() - TILE_SIZE / 2.0,
            TILE_SIZE,
            TILE_SIZE,
        );
        ctx.handler.select_plans.iter().find_map(|reference| {
            let plan = reference.borrow();
            let other = plan.tile(ctx.world)?;
            let block = if plan.breaking {
                ctx.world.resolve_block(&other.block)
            } else {
                ctx.world.resolve_block(plan.block.as_ref().unwrap())
            };
            Build::bounds(block, plan.x, plan.y)
                .overlaps(target)
                .then(|| reference.clone())
        })
    }

    pub(super) fn overlaps_plan(
        &self,
        x: i32,
        y: i32,
        block: &ContentRef,
        ctx: &MobileContext<'_, '_, '_>,
    ) -> bool {
        let definition = ctx.world.resolve_block(block);
        let bounds = Build::bounds(definition, x, y);
        if ctx.handler.select_plans.iter().any(|plan| {
            let plan = plan.borrow();
            !plan.breaking
                && plan.tile(ctx.world).is_some()
                && plan.bounds(ctx.world).overlaps(bounds)
        }) {
            return true;
        }
        if !ctx.dead() {
            return ctx
                .frame
                .players
                .resolve_handle(ctx.player)
                .unit(ctx.world, ctx.units)
                .unwrap()
                .plans
                .iter()
                .any(|plan| {
                    let plan = plan.borrow();
                    !plan.breaking
                        && plan.tile(ctx.world).is_some()
                        && plan.bounds(ctx.world).overlaps(bounds)
                });
        }
        false
    }

    pub(super) fn remove_plan(&mut self, plan: &BuildPlanRef, handler: &mut InputHandler) {
        handler.select_plans.retain(|entry| !entry.ptr_eq(plan));
        if !plan.borrow().breaking {
            self.removals.push(plan.clone());
        }
    }

    pub(super) fn valid_break(
        &self,
        position: (i32, i32),
        ctx: &MobileContext<'_, '_, '_>,
    ) -> bool {
        Build::valid_break(
            &ctx.environment().context(ctx.world, ctx.units),
            ctx.frame.players.resolve_handle(ctx.player).team,
            position.0,
            position.1,
        )
    }

    fn try_break(&self, position: (i32, i32), ctx: &mut MobileContext<'_, '_, '_>) -> bool {
        ctx.with_build(|handler, player, world, units, environment| {
            handler.break_block(position.0, position.1, player, world, units, environment)
        })
    }

    pub(super) fn remove_selection(
        &mut self,
        start: (i32, i32),
        end: (i32, i32),
        flush: bool,
        max: i32,
        ctx: &mut MobileContext<'_, '_, '_>,
    ) -> io::Result<()> {
        let area = Placement::normalize_area(
            start.0,
            start.1,
            end.0,
            end.1,
            ctx.handler.rotation,
            false,
            max,
        );
        for dx in 0..=(area.x2 - area.x).abs() {
            for dy in 0..=(area.y2 - area.y).abs() {
                let x = start.0 + dx * (end.0 - start.0).signum();
                let y = start.1 + dy * (end.1 - start.1).signum();
                let Some(tile) = ctx.world.tile_building(x, y) else {
                    continue;
                };
                if flush {
                    let position = (tile.x as i32, tile.y as i32);
                    if self.valid_break(position, ctx)
                        && !ctx.handler.select_plans.iter().any(|entry| {
                            let plan = entry.borrow();
                            (plan.x, plan.y) == position
                        })
                    {
                        ctx.handler
                            .select_plans
                            .push(BuildPlan::breaking(position.0, position.1, ctx.world).into());
                    }
                } else {
                    self.try_break((x, y), ctx);
                }
            }
        }
        let bounds = Rect::new(
            area.x as f32 * TILE_SIZE,
            area.y as f32 * TILE_SIZE,
            (area.x2 - area.x) as f32 * TILE_SIZE,
            (area.y2 - area.y) as f32 * TILE_SIZE,
        );
        let player = ctx.frame.players.resolve_handle(ctx.player);
        if !player.dead(ctx.world, ctx.units) {
            let reference = player.unit.as_ref().unwrap();
            ctx.units
                .with_unit_ref_mut(ctx.world, reference, |unit, world| {
                    unit.plans.retain(|plan| {
                        let plan = plan.borrow();
                        plan.breaking || !plan.bounds(world).overlaps(bounds)
                    });
                });
            if flush {
                ctx.handler.select_plans.retain(|reference| {
                    let plan = reference.borrow();
                    plan.breaking || !plan.bounds(ctx.world).overlaps(bounds)
                });
            }
        }
        let positions = ctx.handler.remove_team_plan_positions(
            start.0,
            start.1,
            end.0,
            end.1,
            player.team,
            ctx.frame.state,
            ctx.world,
        );
        if !positions.is_empty() && ctx.frame.services.net.active() {
            crate::net::input_calls::call_input(
                ctx.frame,
                ctx.world,
                ctx.units,
                ctx.combat,
                Some(ctx.player.id()),
                crate::net::input_calls::InputCall::DeletePlans { positions },
            )?;
        }
        Ok(())
    }

    pub(super) fn flush_select_plans(&mut self, ctx: &mut MobileContext<'_, '_, '_>) {
        ctx.with_build(|handler, player, world, units, environment| {
            let context = environment.context(world, units);
            for reference in &handler.line_plans {
                let plan = reference.borrow();
                let Some(block_id) = &plan.block else {
                    continue;
                };
                if !handler.valid_place(
                    &context,
                    player,
                    plan.x,
                    plan.y,
                    block_id,
                    plan.rotation,
                    true,
                ) {
                    continue;
                }
                let size = world.resolve_block(block_id).size;
                if let Some(other) = handler
                    .plan_at(player, units, world, plan.x, plan.y, size)
                    .cloned()
                {
                    if !Self::can_replace_plan(&plan, &other, size, world) {
                        continue;
                    }
                    handler.select_plans.retain(|entry| !entry.ptr_eq(&other));
                }
                handler.select_plans.push(plan.copy().into());
            }
        });
    }

    fn can_replace_plan(plan: &BuildPlan, other: &BuildPlanRef, size: i32, world: &World) -> bool {
        let other = other.borrow();
        !other.breaking
            && other.same_pos(plan)
            && world.resolve_block(other.block.as_ref().unwrap()).size == size
    }

    pub(crate) fn update_line(&mut self, ctx: &mut MobileContext<'_, '_, '_>, x: i32, y: i32) {
        let block_replace = ctx.frame.services.settings.get_bool("blockreplace");
        let conveyor = ctx.frame.services.settings.get_bool("conveyorpathfinding");
        let swap = ctx.frame.services.settings.get_bool("swapdiagonal");
        let diagonal = ctx.input.down(ctx.bindings, Binding::DiagonalPlacement);
        ctx.with_build(|handler, player, world, units, environment| {
            handler.update_line(
                world,
                units,
                environment,
                player.team,
                self.line_start_x,
                self.line_start_y,
                x,
                y,
                diagonal,
                true,
                swap,
                conveyor,
                block_replace,
            );
        });
        self.last_line_x = x;
        self.last_line_y = y;
    }

    pub(super) fn repair_derelict(
        &mut self,
        position: (i32, i32),
        ctx: &mut MobileContext<'_, '_, '_>,
    ) -> io::Result<bool> {
        let Some(tile) = ctx
            .world
            .tile_building(position.0, position.1)
            .map(|tile| tile.pos())
        else {
            return Ok(false);
        };
        ctx.with_build(|handler, player, world, units, environment| {
            let network_client = units.network_client;
            handler.try_repair_derelict(tile, player, world, units, environment, network_client)
        })
    }

    pub(super) fn confirm_selection(
        &mut self,
        ctx: &mut MobileContext<'_, '_, '_>,
    ) -> io::Result<()> {
        let start = (self.line_start_x, self.line_start_y);
        let end = (self.last_line_x, self.last_line_y);
        if self.mode == PlaceMode::SchematicSelect {
            let camera = ctx.camera.position();
            ctx.with_build(
                |handler, player, world, units, environment| -> io::Result<()> {
                    handler.select_plans.clear();
                    let schematic = crate::game::Schematics::create(
                        world,
                        environment,
                        Some(player.team),
                        start.0,
                        start.1,
                        end.0,
                        end.1,
                        InputHandler::MAX_SCHEMATIC_SIZE,
                    )
                    .map_err(io::Error::other)?;
                    self.use_schematic(
                        schematic,
                        camera,
                        handler,
                        world,
                        environment,
                        units.network_client,
                        true,
                    );
                    if handler.select_plans.is_empty() {
                        self.last_schematic = None;
                    }
                    Ok(())
                },
            )?;
            self.schematic_mode = false;
            self.mode = PlaceMode::None;
        } else if self.mode == PlaceMode::RebuildSelect {
            ctx.with_build(|handler, player, world, units, environment| {
                let network_client = units.network_client;
                handler.rebuild_area(
                    start,
                    end,
                    player,
                    world,
                    units,
                    environment,
                    network_client,
                )
            })?;
            self.mode = PlaceMode::None;
        }
        Ok(())
    }

    pub(super) fn flush_selected(&mut self, ctx: &mut MobileContext<'_, '_, '_>) {
        ctx.with_build(|handler, player, world, units, environment| {
            let unit_ref = player.unit.as_ref().unwrap();
            let def = units.unit_type_ref(units.resolve_ref(world, unit_ref, None).type_id);
            for reference in &handler.select_plans {
                let plan = reference.borrow();
                if plan.tile(world).is_none() {
                    continue;
                }
                if plan.breaking {
                    handler.break_block(plan.x, plan.y, player, world, units, environment);
                    continue;
                }
                handler.rotation = plan.rotation;
                let block_id = plan.block.as_ref().unwrap();
                if !handler.valid_place(
                    &environment.context(world, units),
                    player,
                    plan.x,
                    plan.y,
                    block_id,
                    plan.rotation,
                    true,
                ) {
                    continue;
                }
                let size = world.resolve_block(block_id).size;
                let other = handler
                    .plan_at(player, units, world, plan.x, plan.y, size)
                    .cloned();
                if other
                    .as_ref()
                    .is_some_and(|other| !Self::can_replace_plan(&plan, other, size, world))
                {
                    continue;
                }
                units.with_unit_ref_mut(world, unit_ref, |unit, world| {
                    if let Some(other) = other {
                        unit.plans.retain(|entry| !entry.ptr_eq(&other));
                    }
                    unit.add_build(plan.copy(), true, &def, world);
                });
            }
            self.removals.extend(
                handler
                    .select_plans
                    .drain(..)
                    .filter(|plan| !plan.borrow().breaking),
            );
        });
        self.selecting = false;
    }
}
