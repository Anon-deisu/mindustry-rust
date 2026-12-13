// Source: core/src/mindustry/ai/types/HugAI.java
use super::AiContext;
use crate::{
    arc::math::{Mathf, Vec2},
    core::World,
    entities::{
        comp::unit_comp::Unit,
        units::{ai_controller::AIController, weapon_mount::WeaponTargetRef},
    },
    type_::UnitType,
};

#[derive(Clone, Debug)]
pub struct HugAI {
    pub base: AIController,
}
impl HugAI {
    pub fn new(base: AIController) -> Self {
        Self { base }
    }
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        if let Some(core) = context.closest_enemy_core(unit) {
            if unit.within(
                core.x,
                core.y,
                definition.max_range / 1.1
                    + context.world.resolve_block(&core.block).size as f32 * 4.0,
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
        let do_move = !(context.state.rules.borrow().waves
            && unit.team == context.state.rules.borrow().default_team
            && context
                .closest_spawner(unit.x, unit.y)
                .is_some_and(|spawn| {
                    unit.within(
                        spawn.x,
                        spawn.y,
                        context.state.rules.borrow().drop_zone_radius + 120.0,
                    )
                }));
        let target = self
            .base
            .target
            .as_ref()
            .map(|reference| context.target_with_detached(reference, Some(unit)));
        if let Some(target) = target.filter(|target| {
            unit.within(target.position.x, target.position.y, definition.range)
                && !World::raycast(
                    unit.tile_x(),
                    unit.tile_y(),
                    World::to_tile(target.position.x),
                    World::to_tile(target.position.y),
                    |x, y| {
                        [(1, 0), (0, 1), (-1, 0), (0, -1), (0, 0)]
                            .into_iter()
                            .any(|(dx, dy)| {
                                !unit.can_pass(x + dx, y + dy, definition, context.world)
                            })
                    },
                )
        }) {
            let mut vector = Vec2::new(target.position.x - unit.x, target.position.y - unit.y);
            if unit.within(
                target.position.x,
                target.position.y,
                (unit.hit_size + target.hit_size) * 0.5,
            ) {
                vector
                    .rotate(90.0)
                    .set_length(self.base.pref_speed(unit, definition, context));
            } else {
                vector.limit(self.base.pref_speed(unit, definition, context));
            }
            unit.move_pref(vector, definition, context.delta);
        } else if do_move {
            self.base.pathfind(
                unit,
                definition,
                context,
                crate::ai::pathfinder::FIELD_CORE,
                true,
                false,
            );
        }
        if definition.can_boost
            && unit.elevation > 0.001
            && !unit.on_solid(definition, context.world)
        {
            unit.elevation =
                Mathf::approach_delta(unit.elevation, 0.0, definition.descent_speed, context.delta);
        }
        self.base.face_target(unit, definition, context);
    }
}
