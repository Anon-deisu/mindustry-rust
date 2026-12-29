// Source: core/src/mindustry/ai/types/MissileAI.java
use super::{
    AiContext,
    command_ai::{CommandContext, CommandError, CommandUpdate},
};
use crate::{
    EntityId,
    arc::math::{Angles, Vec2},
    entities::{
        comp::unit_comp::Unit,
        units::{
            ai_controller::{AIController, AITargeting},
            unit_controller::{UnitController, UnitControllerKind},
            weapon_mount::WeaponTargetRef,
        },
    },
    type_::{UnitEntityKind, UnitType},
};

#[derive(Clone, Debug)]
pub struct MissileAI {
    pub base: AIController,
}
impl MissileAI {
    /// MissileAI.resetTimers overrides the base initializer and consumes no random values.
    pub fn new(unit: EntityId, time: f32) -> Self {
        Self {
            base: AIController {
                unit_id: Some(unit),
                bound_object: None,
                timers: [time - 5.0, 0.0, 0.0, 0.0],
                no_target_time: 0.0,
                target: None,
                bomber_target: None,
                turning_away: false,
            },
        }
    }
    pub fn update_targeting(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        if !definition.weapons.is_empty() {
            self.base
                .update_weapons_with(unit, definition, context, &MissileTargeting);
        }
    }
    pub fn update(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &mut dyn CommandContext,
    ) -> Result<CommandUpdate, CommandError> {
        let view = context.ai();
        self.base.update_visuals(unit, definition, &view);
        self.update_targeting(unit, definition, &view);
        if self.base.should_unload_payload(unit, definition, &view) {
            context.unload_payload(unit, definition)?;
        }
        if self.update_movement(unit, definition, &context.ai()) {
            Ok(CommandUpdate::MissileImpact)
        } else {
            Ok(CommandUpdate::Active)
        }
    }
    /// A contact requests UnitComp.kill from the owning simulation frame.
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) -> bool {
        let time = if unit.entity_kind == UnitEntityKind::TimedKill {
            unit.time
        } else {
            1_000_000.0
        };
        if time >= definition.homing_delay {
            if let UnitControllerKind::Missile {
                shooter: Some(shooter),
            } = &unit.controller
            {
                let shooter = context.units.resolve_ref(context.world, shooter, Some(unit));
                if !shooter.dead {
                    unit.look_at(
                        Angles::angle_between(unit.x, unit.y, shooter.aim_x, shooter.aim_y),
                        definition,
                        context.delta,
                    );
                }
            }
        }
        let speed = self.base.pref_speed(unit, definition, context)
            * if definition.missile_accel_time <= 0.0 {
                1.0
            } else {
                (time / definition.missile_accel_time).min(1.0).powi(2)
            };
        let mut movement = Vec2::ZERO;
        movement.trns(unit.rotation, speed);
        unit.move_at(movement, definition.accel, context.delta);
        if let Some(building) = context.world.build_world(unit.x, unit.y) {
            if definition.target_ground
                && building.team != unit.team
                && (self.base.target.as_ref()
                    == Some(&WeaponTargetRef::Building(building.object_ref()))
                    || !context.world.resolve_block(&building.block).under_bullets)
            {
                unit.has_target = true;
                return true;
            }
        }
        false
    }
}
pub struct MissileTargeting;
impl AITargeting for MissileTargeting {
    fn retarget_interval(&self, _target: Option<&WeaponTargetRef>) -> f32 {
        4.0
    }
    fn find_target(
        &self,
        unit: &Unit,
        _definition: &UnitType,
        context: &AiContext<'_>,
        x: f32,
        y: f32,
        range: f32,
        air: bool,
        ground: bool,
    ) -> Option<WeaponTargetRef> {
        let aimed_building =
            if let UnitControllerKind::Missile { shooter: Some(shooter) } = &unit.controller {
                let shooter = context.units.resolve_ref(context.world, shooter, Some(unit));
                context
                    .world
                    .build_world(shooter.aim_x, shooter.aim_y)
                    .map(|building| building.object_ref())
            } else {
                None
            };
        context.find_target_filtered_with_detached(
            unit.team,
            x,
            y,
            range,
            |target, _| {
                target.check_target(air, ground) && target.entity_kind != UnitEntityKind::TimedKill
            },
            |building| {
                ground
                    && (!context.world.resolve_block(&building.block).under_bullets
                        || Some(&building.object_ref()) == aimed_building.as_ref())
            },
            Some(unit),
        )
    }
}
impl UnitController for MissileAI {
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
