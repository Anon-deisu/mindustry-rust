// Source: core/src/mindustry/input/MobileInput.java (pan, autoPan, panStop, zoom)
// Source: core/src/mindustry/core/Renderer.java (setScale, scaleCamera)
use super::{MobileContext, MobileInput};
use crate::{
    arc::math::Vec2,
    graphics::Viewport,
    input::{Binding, BindingValue, Key},
    type_::unit_type::UnitEntityKind,
    world::TILE_SIZE,
};

/// The renderer supplies its projected world extent and scale bounds. Commit
/// view.x/y and target_scale after each operation; display scale interpolates
/// independently and must not be used as the pinch baseline.
#[derive(Clone, Copy, Debug)]
pub struct MobileCamera {
    pub view: Viewport,
    pub screen_size: [f32; 2],
    pub target_scale: f32,
    pub ui_scale: f32,
    pub min_scale: f32,
    pub max_scale: f32,
}

impl MobileCamera {
    pub fn position(&self) -> Vec2 {
        Vec2::new(self.view.x, self.view.y)
    }

    pub fn world_point(&self, screen: [f32; 2]) -> Vec2 {
        Vec2::new(
            self.view.x + (screen[0] / self.screen_size[0] - 0.5) * self.view.width,
            self.view.y + (screen[1] / self.screen_size[1] - 0.5) * self.view.height,
        )
    }

    fn set_scale(&mut self, scale: f32) {
        self.target_scale = scale.clamp(self.min_scale, self.max_scale);
    }

    pub(super) fn auto_pan(&mut self, screen: [f32; 2]) {
        let edge = 60.0 * self.ui_scale;
        let amount = |point, size: f32| {
            if point >= size - edge {
                point - size + edge
            } else if point <= edge {
                point - edge
            } else {
                0.0
            }
        };
        let mut pan = Vec2::new(
            amount(screen[0], self.screen_size[0]),
            amount(screen[1], self.screen_size[1]),
        );
        pan.scl(self.view.width / self.screen_size[0]).limit(1.3);
        self.view.x += pan.x;
        self.view.y += pan.y;
    }
}

impl MobileInput {
    pub(super) fn pan(&mut self, delta: [f32; 2], ctx: &mut MobileContext<'_, '_, '_>) {
        if ctx.scene.has_dialog
            || ctx.frame.services.settings.get_bool("keyboard")
            || ctx.locked()
            || ctx.handler.command_rect
            || (self.line_mode && !self.detector.touched(1))
            || ctx.handler.dropping_item
            || self.schematic_mode
            || !self.down
            || self.manual_shooting
        {
            return;
        }
        let view = &mut ctx.camera.view;
        let scale = view.width / ctx.camera.screen_size[0];
        let (dx, dy) = (delta[0] * scale, delta[1] * scale);
        if self.selecting {
            self.shift_delta_x += dx;
            self.shift_delta_y += dy;
            let sx = (self.shift_delta_x / TILE_SIZE) as i32;
            let sy = (self.shift_delta_y / TILE_SIZE) as i32;
            if sx != 0 || sy != 0 {
                for plan in &ctx.handler.select_plans {
                    let mut plan = plan.borrow_mut();
                    if !plan.breaking {
                        plan.x += sx;
                        plan.y += sy;
                    }
                }
                self.shift_delta_x %= TILE_SIZE;
                self.shift_delta_y %= TILE_SIZE;
            }
        } else {
            view.x -= dx;
            view.y -= dy;
            ctx.handler.spectating = None;
        }
        view.x = view
            .x
            .clamp(-view.width / 4.0, ctx.world.unit_width() + view.width / 4.0);
        view.y = view.y.clamp(
            -view.height / 4.0,
            ctx.world.unit_height() + view.height / 4.0,
        );
    }

    pub(super) fn pan_stop(&mut self) {
        self.shift_delta_x = 0.0;
        self.shift_delta_y = 0.0;
    }

    pub(super) fn zoom(
        &mut self,
        initial: f32,
        distance: f32,
        ctx: &mut MobileContext<'_, '_, '_>,
    ) {
        if ctx.frame.services.settings.get_bool("keyboard") {
            return;
        }
        if self.last_zoom < 0.0 {
            self.last_zoom = ctx.camera.target_scale;
        }
        ctx.camera.set_scale(distance / initial * self.last_zoom);
    }

    pub(super) fn update_camera(
        &mut self,
        ctx: &mut MobileContext<'_, '_, '_>,
        locked: bool,
        delta: f32,
    ) {
        let player = ctx.frame.players.resolve_handle_mut(ctx.player);
        let input = ctx.input;
        let keys = ctx.bindings;
        let zoom = match keys.get(Binding::Zoom) {
            BindingValue::Key(Key::Scroll) => input.scroll,
            BindingValue::Key(_) => 0.0,
            BindingValue::Axis(a, b) => {
                input.tapped(b) as i32 as f32 - input.tapped(a) as i32 as f32
            }
        };
        if !locked
            && !ctx.scene.has_keyboard
            && !ctx.scene.has_scroll
            && zoom.abs() > 0.0
            && !input.down(keys, Binding::RotatePlaced)
            && (input.down(keys, Binding::DiagonalPlacement)
                || ((!player.is_builder(ctx.world, ctx.units)
                    || !self.is_placing(ctx.handler)
                    || !ctx
                        .world
                        .resolve_block(ctx.handler.block.as_ref().unwrap())
                        .rotate)
                    && ctx.handler.select_plans.is_empty()))
        {
            ctx.camera
                .set_scale(ctx.camera.target_scale * (1.0 + zoom / 4.0));
        }

        if !ctx.frame.services.settings.get_bool("keyboard") {
            if !locked && !ctx.scene.has_keyboard {
                let movement = &mut self.movement_scratch;
                movement
                    .set(
                        input.axis(keys, Binding::MoveX),
                        input.axis(keys, Binding::MoveY),
                    )
                    .nor()
                    .scl(6.0 * delta);
                ctx.camera.view.x += movement.x;
                ctx.camera.view.y += movement.y;
                if !movement.is_zero() {
                    ctx.handler.spectating = None;
                }
            }
        } else {
            let released = match keys.get(Binding::Select) {
                BindingValue::Key(key) => input.released(key),
                BindingValue::Axis(a, b) => input.released(a) || input.released(b),
            };
            if released {
                player.shooting = false;
            }
            if player.shooting {
                let can_shoot = ctx.handler.block.is_none()
                    && !ctx.handler.dropping_item
                    && !ctx.handler.command_mode
                    && player.unit(ctx.world, ctx.units).is_some_and(|unit| {
                        let def = ctx.units.unit_type(unit.type_id);
                        let rules = &ctx.frame.state.rules;
                        let editor = ctx.frame.state.is_editor();
                        !unit.actively_building(def, ctx.world, rules, editor)
                            && !(def.constructor == UnitEntityKind::Mech && unit.is_flying())
                            && !unit.mining(def, ctx.world, rules, editor)
                    });
                if !can_shoot {
                    player.shooting = false;
                }
            }
        }
    }
}
