// Source: core/src/mindustry/ai/types/FlyingAI.java
use super::AiContext;
use crate::{
    EntityId,
    arc::math::{Angles, Mathf, Rand},
    entities::{
        comp::unit_comp::Unit,
        units::{
            ai_controller::{AIController, AITargeting},
            unit_controller::UnitController,
            weapon_mount::WeaponTargetRef,
        },
    },
    type_::UnitType,
    world::meta::BlockFlag,
};

#[derive(Clone, Debug)]
pub struct FlyingAI {
    pub base: AIController,
}
impl FlyingAI {
    pub fn new(base: AIController) -> Self {
        Self { base }
    }
    pub fn update_targeting(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        if !definition.weapons.is_empty() {
            self.base
                .update_weapons_with(unit, definition, context, &FlyingTargeting);
        }
    }
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        if let Some(reference) = self.base.target.as_ref() {
            let target = context.target_with_detached(reference, Some(unit));
            if !definition.weapons.is_empty() {
                if definition.circle_target {
                    self.base.circle_attack(
                        unit,
                        definition,
                        context,
                        definition.circle_target_radius,
                    );
                } else {
                    self.base.move_to(
                        unit,
                        definition,
                        context,
                        target.position,
                        definition.range * 0.8,
                        100.0,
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
        if self.base.target.is_none()
            && context.state.rules.borrow().waves
            && unit.team == context.state.rules.borrow().default_team
        {
            if let Some(spawner) = context.closest_spawner(unit.x, unit.y) {
                self.base.move_to(
                    unit,
                    definition,
                    context,
                    spawner,
                    context.state.rules.borrow().drop_zone_radius + 130.0,
                    100.0,
                    unit.is_flying(),
                    None,
                    false,
                );
            }
        }
    }
}

/// Stateless virtual target selection used by FlyingAI and its derived controllers.
pub struct FlyingTargeting;
impl AITargeting for FlyingTargeting {
    fn find_main_target(
        &self,
        unit: &Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        x: f32,
        y: f32,
        range: f32,
        air: bool,
        ground: bool,
    ) -> Option<WeaponTargetRef> {
        let core = context.target_flag(unit.team, x, y, BlockFlag::Core, true, false);
        if core
            .as_ref()
            .map(|reference| context.target_with_detached(reference, Some(unit)))
            .is_some_and(|target| Mathf::within(x, y, target.position.x, target.position.y, range))
        {
            return core;
        }
        if context.state.rules.borrow().random_wave_ai {
            let seed = unit.type_id() as i32
                + if context.state.rules.borrow().waves {
                    context.state.wave
                } else {
                    unit.id as i32
                };
            let mut random = Rand::new(seed as i64);
            let flags = [
                BlockFlag::Core,
                BlockFlag::Storage,
                BlockFlag::Generator,
                BlockFlag::LaunchPad,
                BlockFlag::Factory,
                BlockFlag::Repair,
                BlockFlag::Battery,
                BlockFlag::Reactor,
                BlockFlag::Drill,
            ];
            for _ in 0..5 {
                let flag = flags[random.random_int_max(flags.len() as i32 - 1) as usize];
                if let Some(target) = context.target_flag(unit.team, x, y, flag, true, true) {
                    return Some(target);
                }
            }
            if let Some(target) = context.find_target(
                unit.team,
                x,
                y,
                range,
                air,
                ground,
                definition.target_under_blocks,
            ) {
                return Some(target);
            }
        } else {
            for flag in &definition.target_flags {
                match flag {
                    None => {
                        if let Some(target) = context.find_target(
                            unit.team,
                            x,
                            y,
                            range,
                            air,
                            ground,
                            definition.target_under_blocks,
                        ) {
                            return Some(target);
                        }
                    }
                    Some(flag) if ground => {
                        if let Some(target) =
                            context.target_flag(unit.team, x, y, *flag, true, true)
                        {
                            return Some(target);
                        }
                    }
                    _ => {}
                }
            }
        }
        core
    }
    fn find_target(
        &self,
        unit: &Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        x: f32,
        y: f32,
        range: f32,
        air: bool,
        ground: bool,
    ) -> Option<WeaponTargetRef> {
        let target = self.find_main_target(unit, definition, context, x, y, range, air, ground);
        if self.check_target(context, target.as_ref(), unit, x, y, range) {
            context.find_target(
                unit.team,
                x,
                y,
                range,
                air,
                ground,
                definition.target_under_blocks,
            )
        } else {
            target
        }
    }
}
impl UnitController for FlyingAI {
    fn unit(&self) -> Option<EntityId> {
        self.base.unit_id
    }
    fn set_unit(&mut self, unit: EntityId) {
        self.base.set_unit(unit);
    }
    fn is_logic_controllable(&self) -> bool {
        true
    }
}
