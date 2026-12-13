// Source: core/src/mindustry/ai/types/BoostAI.java
use super::{
    AiContext,
    command_ai::{CommandAI, CommandContext, CommandError, CommandUpdate},
};
use crate::{
    ai::unit_command::UnitCommand,
    entities::{comp::unit_comp::Unit, units::ai_controller::AIController},
    type_::UnitType,
};

/// Intended for RTS-AI command controllers, rather than the independent boost stance.
#[derive(Clone, Debug)]
pub struct BoostAI {
    pub base: AIController,
}
impl BoostAI {
    pub fn new(base: AIController) -> Self {
        Self { base }
    }

    pub fn update_unit(&mut self, unit: &mut Unit, definition: &UnitType, context: &AiContext<'_>) {
        unit.update_boosting(
            true,
            true,
            definition,
            context.world,
            context.units,
            context.delta,
        );
    }

    /// The owner stays in place while defaultBehavior forwards callbacks to its
    /// nested controller and advances the real command queue and movement state.
    pub fn update_command_unit(
        command: &mut CommandAI,
        unit: &mut Unit,
        context: &mut dyn CommandContext,
    ) -> Result<CommandUpdate, CommandError> {
        let outcome = command.default_behavior(unit, context)?;
        let ai = context.ai();
        let definition = ai.units.resolve_unit_type(unit.type_ref());
        unit.update_boosting(true, true, definition, ai.world, ai.units, ai.delta);
        if let Some(target) = &command.attack_target {
            let position = target.position(&ai, Some(unit));
            if unit.within(position.x, position.y, definition.max_range) {
                command.command(UnitCommand::MOVE, unit, definition);
            }
        }
        Ok(outcome)
    }
}
