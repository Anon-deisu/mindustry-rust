// Source: core/src/mindustry/ai/types/DefenderAI.java
use super::AiContext;
use crate::{
    arc::math::{Angles, Mathf},
    entities::{
        comp::unit_comp::Unit,
        units::{
            ai_controller::AIController, unit_controller::UnitControllerKind,
            weapon_mount::WeaponTargetId,
        },
    },
    type_::UnitType,
    world::meta::BlockFlag,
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
    ) -> Option<WeaponTargetId> {
        let range = definition.max_range.max(400.0);
        let ally=context.units.units.values().filter(|other|{
            let other_type=context.units.unit_type(other.type_id);
            let controllable=other_type.player_controllable&&!matches!(other.controller,UnitControllerKind::Logic(Some(id)) if context.world.buildings.get(&id).is_some_and(|building|context.world.block(building.block).privileged));
            other.team==unit.team&&other.is_valid()&&other.type_id!=unit.type_id&&other.targetable(other_type,unit.team)&&controllable&&
                other.within(unit.x,unit.y,range)
        }).min_by(|a,b|(-a.max_health+Mathf::dst2(a.x,a.y,unit.x,unit.y)/6400.0).total_cmp(&(-b.max_health+Mathf::dst2(b.x,b.y,unit.x,unit.y)/6400.0)));
        if let Some(ally) = ally {
            return Some(WeaponTargetId::Unit(ally.id));
        }
        if let Some(core) =
            context.target_flag(unit.team, unit.x, unit.y, BlockFlag::Core, false, false)
        {
            return Some(core);
        }
        if context.state.rules.waves && unit.team == context.state.rules.wave_team {
            return context
                .closest_enemy_core(unit)
                .map(|core| WeaponTargetId::Building(core.id));
        }
        None
    }
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        if let Some(target) = self.base.target.and_then(|id| context.target(id)) {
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
