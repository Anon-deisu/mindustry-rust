// Source: core/src/mindustry/ai/types/DefenderAI.java
use super::AiContext;
use crate::{
    arc::math::{Angles, Mathf},
    entities::{
        comp::unit_comp::Unit,
        units::{
            ai_controller::AIController,
            unit_controller::UnitControllerKind,
            weapon_mount::WeaponTargetRef,
        },
    },
    type_::{ControllerFactory, UnitType},
};

#[derive(Clone, Debug)]
pub struct DefenderAI {
    pub base: AIController,
}
impl DefenderAI {
    pub fn new(base: AIController) -> Self {
        Self { base }
    }
    pub fn update_targeting(
        &mut self,
        unit: &Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        if self.base.retarget(context.time) {
            self.base.target = self.find_target(unit, definition, context);
        }
    }
    pub fn find_target(
        &self,
        unit: &Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) -> Option<WeaponTargetRef> {
        let range = definition.max_range.max(400.0);
        let ally = context.closest_ally(unit, range, |other| {
            let other_type = context.units.unit_type(other.type_id);
            // DefenderAI deliberately ignores other defender units, matching
            // `!(u.controller() instanceof DefenderAI)` in the Java source.
            // Logic controlled units remain valid candidates regardless of the
            // block driving their controller.
            let controllable = other_type.player_controllable
                && !matches!(
                    &other.controller,
                    UnitControllerKind::Factory(ControllerFactory::Defender)
                );
            other.type_id != unit.type_id && other.targetable(other_type, unit.team) && controllable
        }, |other| -other.max_health + Mathf::dst2(other.x, other.y, unit.x, unit.y) / 6400.0);
        if let Some(ally) = ally {
            return Some(WeaponTargetRef::Unit(ally));
        }
        if let Some(core) = context.state.teams.closest_core(
            unit.x,
            unit.y,
            unit.team,
            context.world,
            context.units,
        ) {
            return Some(WeaponTargetRef::Building(core.object_ref()));
        }
        if context.state.rules.waves && unit.team == context.state.rules.wave_team {
            return context
                .closest_enemy_core(unit)
                .map(|core| WeaponTargetRef::Building(core.object_ref()));
        }
        None
    }
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        if let Some(target) = self
            .base
            .target
            .as_ref()
            .map(|reference| context.target_with_detached(reference, Some(unit)))
        {
            self.base.move_to(
                unit,
                definition,
                context,
                target.position,
                target.hit_size / 2.0 * 1.1 + unit.hit_size / 2.0 + 15.0,
                50.0,
                unit.is_flying(),
                None,
                false,
            );
            unit.look_at(
                Angles::angle_between(unit.x, unit.y, target.position.x, target.position.y),
                definition,
                context.delta,
            );
        }
    }
}
