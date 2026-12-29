// Source: core/src/mindustry/entities/comp/UnderwaterMoveComp.java
// Source: core/src/mindustry/type/UnitType.java (drawBody)
use super::unit_comp::Unit;
use crate::{
    TeamId,
    arc::graphics::Color,
    asyncs::physics_process::LAYER_UNDERWATER,
    core::World,
    graphics::{DrawList, Drawf},
};

/// UnderwaterMovec extends WaterMovec; no vanilla entity definition selects it.
#[derive(Clone, Copy, Debug)]
pub struct UnderwaterMoveComp;

impl Unit {
    pub fn underwater_move(&self) -> Option<UnderwaterMoveComp> {
        self.water_move.as_ref()?.underwater
    }
}

impl UnderwaterMoveComp {
    /// @Replace skips both the ordinary component drawing and the wake trails.
    pub fn draw<R>(self, draw: &mut DrawList, draw_type: impl FnOnce(&mut DrawList) -> R) -> R {
        Drawf::underwater(draw, draw_type)
    }

    pub fn body_mix(self, unit: &Unit, world: &World) -> Color {
        let mut color = world.resolve_block(&unit.floor_on(world)).map_color;
        color.mul(0.9);
        color.a = 1.0;
        color
    }

    pub const fn collision_layer(self) -> i32 {
        LAYER_UNDERWATER
    }

    pub const fn hittable(self) -> bool {
        false
    }

    pub const fn targetable(self, _targeter: Option<TeamId>) -> bool {
        false
    }
}
