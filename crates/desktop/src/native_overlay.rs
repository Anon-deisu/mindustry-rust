// Source: core/src/mindustry/graphics/OverlayRenderer.java
// Source: core/src/mindustry/graphics/BlockRenderer.java
use super::Application;
use mindustry::{
    TeamId,
    arc::math::{Rect, Vec2},
    game::Team,
    graphics::{DrawList, Layer, Viewport},
    input::{Binding, PlaceMode},
};

impl Application {
    pub(super) fn rebuild_preview(&self, keyboard_focus: bool) -> Option<bool> {
        if !self.ui.settings.settings.get_bool("destroyedblocks") {
            return None;
        }
        let handler = &self.desktop_input.handler;
        let (placing, breaking, rebuilding) = match &self.mobile_input {
            Some(mobile) => (
                mobile.input.is_placing(handler),
                mobile.input.is_breaking(),
                mobile.input.is_rebuild_selecting(),
            ),
            None => (
                handler.is_placing(),
                self.desktop_input.mode == PlaceMode::Breaking,
                self.input.down(&self.bindings, Binding::RebuildSelect),
            ),
        };
        Some(placing || breaking || (rebuilding && !keyboard_focus))
    }

    pub(super) fn append_native_indicators(&mut self, view: Viewport) {
        let logic = &self.logic;
        let player = logic.players.player(self.local_player_id);
        if player.dead(&logic.world, &logic.units) || !self.ui.hud.shown() {
            return;
        }
        let mut bounds = Rect::default();
        bounds.set_centered(view.x, view.y, view.width * 0.9, view.height * 0.9);
        let origin = Vec2::new(player.x, player.y);
        let settings = &self.ui.settings.settings;
        let draw = &mut self.draw_list;
        draw.z = Layer::OVERLAY_UI;
        if settings.get_bool("playerindicators") {
            for reference in logic.players.player_group.handles() {
                let ally = logic.players.resolve_handle(&reference);
                if !reference.ptr_eq(&player.reference)
                    && ally.team == player.team
                    && !bounds.contains(ally.x, ally.y)
                {
                    indicator(draw, origin, Vec2::new(ally.x, ally.y), ally.team, 2.0, 4.0);
                }
            }
        }
        if settings.get_bool("indicators") && !logic.state.rules.fog {
            let group = &logic.units.unit_group;
            for index in 0..group.size() {
                let unit = logic.units.group_unit(&group.index(index));
                if !unit.local && unit.team != player.team && !bounds.contains(unit.x, unit.y) {
                    indicator(draw, origin, Vec2::new(unit.x, unit.y), unit.team, 1.0, 3.0);
                }
            }
        }
    }
}

fn indicator(
    draw: &mut DrawList,
    origin: Vec2,
    mut target: Vec2,
    team: TeamId,
    stroke: f32,
    length: f32,
) {
    target.sub(origin).set_length(14.0);
    let x = origin.x + target.x;
    let y = origin.y + target.y;
    let mut line = Vec2::ZERO;
    line.trns(target.angle(), length);
    draw.stroke = stroke;
    draw.color = Team::get(i32::from(team)).color;
    draw.line([x, y], [x + line.x, y + line.y]);
    draw.reset();
}
