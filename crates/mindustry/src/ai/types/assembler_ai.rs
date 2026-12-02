// Source: core/src/mindustry/ai/types/AssemblerAI.java
use super::AiContext;
use crate::{
    arc::math::{Angles, Vec2},
    entities::{comp::unit_comp::Unit, units::ai_controller::AIController},
    type_::UnitType,
};

#[derive(Clone, Debug)]
pub struct AssemblerAI {
    pub base: AIController,
    pub target_pos: Vec2,
    pub target_angle: f32,
}
impl AssemblerAI {
    pub fn new(base: AIController) -> Self {
        Self {
            base,
            target_pos: Vec2::ZERO,
            target_angle: 0.0,
        }
    }
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        if self.target_pos != Vec2::ZERO {
            self.base.move_to(
                unit,
                definition,
                context,
                self.target_pos,
                1.0,
                3.0,
                unit.is_flying(),
                None,
                false,
            );
        }
        if unit.within(self.target_pos.x, self.target_pos.y, 5.0) {
            unit.look_at(self.target_angle, definition, context.delta);
        }
    }
    pub fn in_position(&self, unit: &Unit) -> bool {
        unit.within(self.target_pos.x, self.target_pos.y, 10.0)
            && Angles::within(unit.rotation, self.target_angle, 15.0)
    }
}
