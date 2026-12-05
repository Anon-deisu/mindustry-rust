// Source: core/src/mindustry/ai/types/RepairAI.java
use super::AiContext;
use crate::{
    arc::math::{Angles, Vec2},
    entities::{
        comp::unit_comp::Unit,
        units::{ai_controller::AIController, weapon_mount::WeaponTargetRef},
    },
    type_::UnitType,
    world::BuildingRef,
};

pub const RETREAT_DISTANCE: f32 = 160.0;
pub const FLEE_RANGE: f32 = 310.0;
pub const RETREAT_DELAY: f32 = 180.0;
#[derive(Clone, Debug)]
pub struct RepairAI {
    pub base: AIController,
    pub avoid: Option<WeaponTargetRef>,
    pub retreat_timer: f32,
    pub damaged_target: Option<BuildingRef>,
}
impl RepairAI {
    pub fn new(base: AIController) -> Self {
        Self {
            base,
            avoid: None,
            retreat_timer: 0.0,
            damaged_target: None,
        }
    }
    pub fn update_targeting(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        if self.base.timer_get(0, context.time, 15.0) {
            self.damaged_target = context
                .world
                .block_indexer
                .find_damaged(context.world, unit.team, unit.x, unit.y)
                .map(|id| context.world.buildings[&id].object_ref());
            if self.damaged_target.as_ref().is_some_and(|reference| {
                let building = context.world.resolve_building_ref_with_detached(
                    context.units,
                    reference,
                    &[],
                    &[unit],
                    &[],
                );
                context
                    .world
                    .resolve_block(&building.block)
                    .subclass
                    .as_deref()
                    == Some("ConstructBlock")
            }) {
                self.damaged_target = None;
            }
        }
        if let Some(reference) = &self.damaged_target {
            self.base.target = Some(WeaponTargetRef::Building(reference.clone()));
        } else {
            self.base.update_targeting(unit, definition, context);
        }
    }
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        hold_position: bool,
    ) {
        let target = self
            .base
            .target
            .as_ref()
            .map(|reference| context.target_with_detached(reference, Some(unit)));
        let building = matches!(
            self.base.target.as_ref(),
            Some(WeaponTargetRef::Building(_))
        );
        if building {
            let shoot = target.as_ref().is_some_and(|target| {
                unit.within(target.position.x, target.position.y, definition.range)
            });
            if shoot {
                let target = target.as_ref().unwrap();
                unit.aim(target.position.x, target.position.y, definition, false);
            }
            unit.control_weapons(shoot, shoot, definition);
        } else if self.base.target.is_none() {
            unit.control_weapons(false, false, definition);
        }
        if let Some(target) = target.filter(|target| building && target.team == unit.team) {
            if !hold_position {
                if definition.circle_target {
                    self.base.circle_attack(
                        unit,
                        definition,
                        context,
                        definition.circle_target_radius,
                    );
                } else if !unit.within(
                    target.position.x,
                    target.position.y,
                    definition.range * 0.65,
                ) {
                    self.base.move_to(
                        unit,
                        definition,
                        context,
                        target.position,
                        definition.range * 0.65,
                        100.0,
                        unit.is_flying(),
                        None,
                        false,
                    );
                }
            }
            if !definition.circle_target {
                unit.look_at(
                    Angles::angle_between(unit.x, unit.y, target.position.x, target.position.y),
                    definition,
                    context.delta,
                );
            }
        }
        if !building && !hold_position {
            if self.base.timer_get(3, context.time, 40.0) {
                self.avoid = context.find_target(
                    unit.team,
                    unit.x,
                    unit.y,
                    FLEE_RANGE,
                    true,
                    true,
                    definition.target_under_blocks,
                );
            }
            self.retreat_timer += context.delta;
            if self.retreat_timer >= RETREAT_DELAY && self.avoid.is_some() {
                if let Some(core) = context
                    .target_flag(
                        unit.team,
                        unit.x,
                        unit.y,
                        crate::world::meta::BlockFlag::Core,
                        false,
                        false,
                    )
                    .as_ref()
                    .map(|reference| context.target_with_detached(reference, Some(unit)))
                {
                    if !unit.within(core.position.x, core.position.y, RETREAT_DISTANCE) {
                        self.base.move_to(
                            unit,
                            definition,
                            context,
                            Vec2::new(core.position.x, core.position.y),
                            RETREAT_DISTANCE,
                            100.0,
                            unit.is_flying(),
                            None,
                            false,
                        );
                    }
                }
            }
        } else {
            self.retreat_timer = 0.0;
        }
    }
}
