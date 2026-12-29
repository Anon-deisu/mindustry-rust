// Source: core/src/mindustry/ai/types/FlyingFollowAI.java
use super::{AiContext, FlyingAI};
use crate::{
    arc::math::{Angles, Mathf, Rand},
    entities::{
        comp::unit_comp::Unit,
        units::{
            ai_controller::AIController, unit_controller::UnitControllerKind,
            weapon_mount::WeaponTargetRef,
        },
    },
    game::GameState,
    type_::{ControllerFactory, UnitType},
};

#[derive(Clone, Debug)]
pub struct FlyingFollowAI {
    pub flying: FlyingAI,
    pub following: Option<WeaponTargetRef>,
    pub fallback: Option<FlyingAI>,
}
impl FlyingFollowAI {
    pub fn new(base: AIController) -> Self {
        Self {
            flying: FlyingAI::new(base),
            following: None,
            fallback: None,
        }
    }
    pub fn use_fallback(unit: &Unit, state: &GameState) -> bool {
        state.rules.pvp || state.rules.wave_team != unit.team
    }
    pub fn prepare_fallback(
        &mut self,
        unit: &Unit,
        state: &GameState,
        time: f32,
        random: &mut Rand,
    ) {
        if Self::use_fallback(unit, state) {
            let fallback = self
                .fallback
                .get_or_insert_with(|| FlyingAI::new(AIController::new(unit.id, time, random)));
            fallback.base.bind_unit_object(unit);
        }
    }
    pub fn active_controller(&self, unit: &Unit, state: &GameState) -> &AIController {
        if Self::use_fallback(unit, state) {
            &self.fallback.as_ref().unwrap().base
        } else {
            &self.flying.base
        }
    }
    pub fn should_face_target(
        &self,
        unit: &Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) -> bool {
        self.flying.base.target.is_some()
            && (self.following.is_none()
                || self
                    .flying
                    .base
                    .target
                    .as_ref()
                    .map(|reference| context.target_with_detached(reference, Some(unit)))
                    .is_some_and(|target| {
                        unit.within(target.position.x, target.position.y, definition.max_range)
                    }))
    }
    pub fn update_visuals(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        if unit.is_flying() {
            if definition.wobble {
                unit.wobble(context.time, context.delta);
            }
            if !self.should_face_target(unit, definition, context) {
                unit.look_at(
                    unit.pref_rotation(definition, context.world, context.state),
                    definition,
                    context.delta,
                );
            }
        }
    }
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        if let Some(following) = self
            .following
            .as_ref()
            .map(|reference| context.target_with_detached(reference, Some(unit)))
        {
            self.flying.base.move_to(
                unit,
                definition,
                context,
                following.position,
                following.hit_size / 2.0 * 1.1 + unit.hit_size / 2.0 + 15.0,
                50.0,
                unit.is_flying(),
                None,
                false,
            );
        } else if !definition.weapons.is_empty() {
            if let Some(target) = self
                .flying
                .base
                .target
                .as_ref()
                .map(|reference| context.target_with_detached(reference, Some(unit)))
            {
                self.flying.base.move_to(
                    unit,
                    definition,
                    context,
                    target.position,
                    80.0,
                    100.0,
                    unit.is_flying(),
                    None,
                    false,
                );
            }
        }
        let facing = if self.should_face_target(unit, definition, context) {
            self.flying.base.target.as_ref()
        } else {
            self.following.as_ref()
        };
        if let Some(facing) =
            facing.map(|reference| context.target_with_detached(reference, Some(unit)))
        {
            unit.look_at(
                Angles::angle_between(unit.x, unit.y, facing.position.x, facing.position.y),
                definition,
                context.delta,
            );
        }
        if self.flying.base.timer_get(2, context.time, 30.0) {
            self.following = context
                .closest_ally(
                    unit,
                    definition.range.max(400.0),
                    |other| {
                        other.type_id != unit.type_id
                            && !matches!(
                                other.controller,
                                UnitControllerKind::Factory(ControllerFactory::FlyingFollow)
                            )
                    },
                    |other| {
                        -other.max_health + Mathf::dst2(other.x, other.y, unit.x, unit.y) / 6400.0
                    },
                )
                .map(WeaponTargetRef::Unit);
        }
    }
    pub fn update_unit(&mut self, unit: &mut Unit, definition: &UnitType, context: &AiContext<'_>) {
        if Self::use_fallback(unit, context.state) {
            let fallback = self.fallback.as_mut().unwrap();
            fallback.base.update_visuals(unit, definition, context);
            fallback.update_targeting(unit, definition, context);
            fallback.update_movement(unit, definition, context);
        } else {
            self.update_visuals(unit, definition, context);
            self.flying.update_targeting(unit, definition, context);
            self.update_movement(unit, definition, context);
        }
    }
}
