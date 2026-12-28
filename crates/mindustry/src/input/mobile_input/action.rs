// Source: core/src/mindustry/input/MobileInput.java (build UI actions)
use super::{MobileContext, MobileInput};
use crate::{
    arc::math::Vec2,
    entities::units::BuildPlanRef,
    input::{InputHandler, PlaceMode},
};
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobileAction {
    Break,
    Diagonal,
    RotateOrCopy,
    Confirm,
    Cancel,
    Pause,
    Queue,
    Command,
    CancelSchematic,
    FlipX,
    FlipY,
    RotateSchematic,
}

impl MobileInput {
    pub fn action(
        &mut self,
        action: MobileAction,
        ctx: &mut MobileContext<'_, '_, '_>,
    ) -> io::Result<()> {
        match action {
            MobileAction::Break => {
                self.mode = if self.mode == PlaceMode::Breaking {
                    if ctx.handler.block.is_some() {
                        PlaceMode::Placing
                    } else {
                        PlaceMode::None
                    }
                } else {
                    PlaceMode::Breaking
                };
                self.last_block = ctx.handler.block.clone();
            }
            MobileAction::Diagonal => ctx.frame.services.settings.toggle("swapdiagonal"),
            MobileAction::RotateOrCopy => {
                let block = ctx
                    .handler
                    .block
                    .as_ref()
                    .map(|id| ctx.world.resolve_block(id));
                if block.is_some_and(|block| block.rotate) {
                    ctx.handler.rotation = (ctx.handler.rotation + 1).rem_euclid(4);
                } else {
                    self.schematic_mode = !self.schematic_mode;
                    if self.schematic_mode {
                        ctx.handler.select_block(None);
                        self.mode = PlaceMode::None;
                    } else {
                        self.rebuild_mode = false;
                    }
                }
            }
            MobileAction::Confirm => {
                if self.schematic_mode {
                    self.rebuild_mode = !self.rebuild_mode;
                } else if !ctx.dead() {
                    self.flush_selected(ctx);
                }
            }
            MobileAction::Cancel => {
                if !ctx.dead() {
                    ctx.frame
                        .players
                        .resolve_handle(ctx.player)
                        .unit_mut(ctx.world, ctx.units)
                        .unwrap()
                        .clear_building();
                }
                ctx.handler.select_plans.clear();
                self.mode = PlaceMode::None;
                ctx.handler.select_block(None);
            }
            MobileAction::Pause => ctx.handler.is_building = !ctx.handler.is_building,
            MobileAction::Queue => self.queue_command_mode = !self.queue_command_mode,
            MobileAction::Command => {
                ctx.handler.command_mode = !ctx.handler.command_mode;
                if ctx.handler.command_mode {
                    ctx.handler.select_block(None);
                    self.rebuild_mode = false;
                    self.mode = PlaceMode::None;
                }
            }
            MobileAction::CancelSchematic => {
                ctx.handler.select_plans.clear();
                self.last_schematic = None;
            }
            MobileAction::FlipX => {
                let origin = self.schematic_origin(ctx);
                ctx.handler.flip_plans(ctx.world, origin, true)?;
            }
            MobileAction::FlipY => {
                let origin = self.schematic_origin(ctx);
                ctx.handler.flip_plans(ctx.world, origin, false)?;
            }
            MobileAction::RotateSchematic => {
                let origin = self.schematic_origin(ctx);
                ctx.handler.rotate_plans(ctx.world, origin, 1)?;
            }
        }
        Ok(())
    }

    fn schematic_origin(&self, ctx: &MobileContext<'_, '_, '_>) -> (i32, i32) {
        let mut origin = Vec2::ZERO;
        let plans = &ctx.handler.select_plans;
        for plan in plans {
            let plan = plan.borrow();
            origin.x += plan.draw_x(ctx.world);
            origin.y += plan.draw_y(ctx.world);
        }
        if plans.is_empty() {
            return (0, 0);
        }
        origin.scl(1.0 / plans.len() as f32);
        (
            crate::core::World::to_tile(origin.x),
            crate::core::World::to_tile(origin.y),
        )
    }

    pub fn get_synced_plans(&self, handler: &InputHandler, out: &mut Vec<BuildPlanRef>) {
        out.extend(
            handler
                .last_plans
                .iter()
                .chain(&handler.select_plans)
                .filter(|plan| !plan.is_null() && !plan.borrow().breaking)
                .cloned(),
        );
    }
}
