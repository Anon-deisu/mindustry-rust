// Source: core/src/mindustry/ai/types/GroundAI.java
use super::AiContext;
use crate::{
    EntityId,
    arc::math::Mathf,
    entities::{
        comp::unit_comp::Unit,
        units::{
            ai_controller::AIController, unit_controller::UnitController,
            weapon_mount::WeaponTargetRef,
        },
    },
    type_::UnitType,
};

pub const STUCK_RANGE: f32 = 12.0;
#[derive(Clone, Debug)]
pub struct GroundAI {
    pub base: AIController,
    pub stuck_time: f32,
    pub stuck_x: f32,
    pub stuck_y: f32,
}
impl GroundAI {
    pub fn new(base: AIController) -> Self {
        Self {
            base,
            stuck_time: 0.0,
            stuck_x: -999.0,
            stuck_y: -999.0,
        }
    }
    /// Returns the radius of the source game's neighboring-controller stuck notification.
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) -> Option<f32> {
        let threshold = (STUCK_RANGE * 2.0 / definition.speed).max(1.0);
        let core = context.closest_enemy_core(unit);
        let mut moved = false;
        if let Some(core) = core {
            let block = context.world.resolve_block(&core.block);
            if unit.within(
                core.x,
                core.y,
                definition.max_range / 1.3 + block.size as f32 * 4.0,
            ) {
                self.base.target = Some(WeaponTargetRef::Building(core.object_ref()));
                for reference in &unit.mounts {
                    let weapon_ref = reference.borrow().weapon.clone();
                    let weapon = weapon_ref.borrow();
                    if weapon.controllable
                        && context.combat.bullet_types[weapon.bullet as usize].collides_ground
                    {
                        reference.borrow_mut().target = self.base.target.clone();
                    }
                }
            }
        }
        if core.is_none_or(|core| !unit.within(core.x, core.y, definition.range * 0.5)) {
            let mut do_move = true;
            let spawner = context.closest_spawner(unit.x, unit.y);
            if context.state.rules.waves && unit.team == context.state.rules.default_team {
                if spawner.is_some_and(|position| {
                    unit.within(
                        position.x,
                        position.y,
                        context.state.rules.drop_zone_radius + 120.0,
                    )
                }) {
                    do_move = false;
                }
                if spawner.is_none() && core.is_none() {
                    do_move = false;
                }
            }
            if core.is_none() && (!context.state.rules.waves || spawner.is_none()) {
                do_move = false;
            }
            moved = do_move;
            if do_move {
                self.base.pathfind(
                    unit,
                    definition,
                    context,
                    crate::ai::pathfinder::FIELD_CORE,
                    true,
                    self.stuck_time >= threshold,
                );
            }
        }
        if definition.can_boost
            && unit.elevation > 0.001
            && !unit.on_solid(definition, context.world)
        {
            unit.elevation =
                Mathf::approach_delta(unit.elevation, 0.0, definition.descent_speed, context.delta);
        }
        self.base.face_target(unit, definition, context);
        if moved {
            if unit.within(self.stuck_x, self.stuck_y, STUCK_RANGE) {
                self.stuck_time += context.delta;
                if self.stuck_time - context.delta < threshold && self.stuck_time >= threshold {
                    return Some(unit.hit_size * 0.6 * 2.0);
                }
            } else {
                self.stuck_x = unit.x;
                self.stuck_y = unit.y;
                self.stuck_time = 0.0;
            }
        } else {
            self.stuck_time = 0.0;
        }
        None
    }
}
impl UnitController for GroundAI {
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
