// Source: core/src/mindustry/ai/types/LogicAI.java
use super::AiContext;
use crate::{
    EntityId,
    ai::control_pathfinder::PathfindResult,
    arc::math::{Angles, Mathf, Vec2},
    entities::{
        comp::unit_comp::Unit,
        units::{
            BuildPlan, BuildPlanRef,
            ai_controller::{AIController, AITargeting},
            unit_controller::UnitController,
            weapon_mount::WeaponTargetRef,
        },
    },
    logic::LUnitControl,
    type_::UnitType,
    world::BuildingRef,
};
use std::collections::{HashMap, HashSet};

pub const TRANSFER_DELAY: f32 = 60.0 * 1.5;
pub const LOGIC_CONTROL_TIMEOUT: f32 = 60.0 * 10.0;

#[derive(Clone, Debug, Default)]
pub struct LocateCache {
    pub x: f32,
    pub y: f32,
    pub found: bool,
    pub building: Option<BuildingRef>,
}
#[derive(Clone, Debug)]
pub enum ExecutionCache {
    Locate(LocateCache),
    Radar(Option<crate::entities::unit_ref::UnitRef>),
}
#[derive(Clone, Debug)]
pub struct LogicAI {
    pub base: AIController,
    pub control: LUnitControl,
    pub move_x: f32,
    pub move_y: f32,
    pub move_radius: f32,
    pub control_timer: f32,
    pub target_timer: f32,
    pub controller: Option<BuildingRef>,
    pub plan: BuildPlanRef,
    pub execution_cache: HashMap<u64, ExecutionCache>,
    pub aim_control: LUnitControl,
    pub boost: bool,
    pub main_target: Option<WeaponTargetRef>,
    pub shoot: bool,
    pub position_target: Vec2,
    radars: HashSet<u64>,
}
impl LogicAI {
    pub fn new(base: AIController) -> Self {
        Self {
            base,
            control: LUnitControl::Idle,
            move_x: 0.0,
            move_y: 0.0,
            move_radius: 0.0,
            control_timer: LOGIC_CONTROL_TIMEOUT,
            target_timer: 0.0,
            controller: None,
            plan: BuildPlan::default().into(),
            execution_cache: HashMap::new(),
            aim_control: LUnitControl::Stop,
            boost: false,
            main_target: None,
            shoot: false,
            position_target: Vec2::ZERO,
            radars: HashSet::new(),
        }
    }
    pub fn keep_state(&self) -> bool {
        true
    }
    pub fn check_target_timer(&mut self, instruction: u64) -> bool {
        self.radars.insert(instruction)
    }
    pub fn update_targeting(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        let target = match self.aim_control {
            LUnitControl::Target => Some(WeaponTargetRef::Position {
                team: 0,
                x_bits: self.position_target.x.to_bits(),
                y_bits: self.position_target.y.to_bits(),
            }),
            LUnitControl::Targetp => self.main_target.clone(),
            _ => None,
        };
        let targeting = LogicTargeting {
            target,
            shoot: self.shoot && !(definition.can_boost && self.boost),
        };
        if definition.weapons.is_empty() {
            return;
        }
        self.base
            .update_weapons_with(unit, definition, context, &targeting);
    }
    pub fn requested_path(&self, unit: &Unit) -> Option<Vec2> {
        (self.control == LUnitControl::Pathfind && !unit.is_flying())
            .then_some(Vec2::new(self.move_x, self.move_y))
    }
    /// Returns false precisely when the source resets the expired controller.
    /// Ground pathfinding is resolved by the shared ControlPathfinder before
    /// dispatch; this state never allocates a second path grid.
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        path: Option<PathfindResult>,
    ) -> bool {
        if self.target_timer > 0.0 {
            self.target_timer -= context.delta;
        } else {
            self.radars.clear();
            self.target_timer = 40.0;
        }
        if self.control_timer > 0.0
            && self
                .controller
                .as_ref()
                .is_some_and(|reference| {
                    let building = context.world.resolve_building_ref_with_detached(
                        context.units,
                        reference,
                        &[],
                        &[unit],
                        &[],
                    );
                    context.world.building_is_valid(building)
                })
        {
            self.control_timer -= context.delta;
        } else {
            return false;
        }
        let destination = Vec2::new(self.move_x, self.move_y);
        match self.control {
            LUnitControl::Move => self.base.move_to(
                unit,
                definition,
                context,
                destination,
                1.0,
                30.0,
                unit.is_flying(),
                None,
                false,
            ),
            LUnitControl::Approach => self.base.move_to(
                unit,
                definition,
                context,
                destination,
                self.move_radius - 7.0,
                7.0,
                true,
                None,
                false,
            ),
            LUnitControl::Pathfind => {
                if unit.is_flying() {
                    self.base.move_to(
                        unit,
                        definition,
                        context,
                        destination,
                        1.0,
                        30.0,
                        true,
                        None,
                        false,
                    );
                } else {
                    let path = path.expect("LogicAI ground path was resolved by ControlPathfinder");
                    if path.move_unit {
                        let near = (destination.x - path.destination.x).abs() <= 4.1
                            && (destination.y - path.destination.y).abs() <= 4.1;
                        self.base.move_to(
                            unit,
                            definition,
                            context,
                            path.destination,
                            1.0,
                            if near { 30.0 } else { 0.0 },
                            false,
                            None,
                            false,
                        );
                    }
                }
            }
            LUnitControl::AutoPathfind => {
                let core = context.closest_enemy_core(unit);
                if core.is_none_or(|core| !unit.within(core.x, core.y, definition.max_range * 0.5))
                {
                    let mut do_move = true;
                    let mut spawner = None;
                    if context.state.rules.waves && unit.team == context.state.rules.default_team {
                        spawner = context.closest_spawner(unit.x, unit.y);
                        if spawner.is_some_and(|position| {
                            unit.within(
                                position.x,
                                position.y,
                                context.state.rules.drop_zone_radius + 120.0,
                            )
                        }) {
                            do_move = false;
                        }
                    }
                    if do_move {
                        if unit.is_flying() {
                            if let Some(target) = core.map(|c| Vec2::new(c.x, c.y)).or(spawner) {
                                self.base.move_to(
                                    unit,
                                    definition,
                                    context,
                                    target,
                                    definition.max_range * 0.5,
                                    100.0,
                                    true,
                                    None,
                                    false,
                                );
                            }
                        } else {
                            self.base.pathfind(
                                unit,
                                definition,
                                context,
                                crate::ai::pathfinder::FIELD_CORE,
                                true,
                                false,
                            );
                        }
                    }
                }
            }
            LUnitControl::Stop => unit.clear_building(),
            _ => {}
        }
        if definition.can_boost && !definition.flying {
            let boosting = self.boost
                || unit.on_solid(definition, context.world)
                || (unit.is_flying() && !unit.can_land(definition, context.world, context.units));
            unit.elevation = Mathf::approach_delta(
                unit.elevation,
                if boosting { 1.0 } else { 0.0 },
                if boosting {
                    definition.rise_speed
                } else {
                    definition.descent_speed
                },
                context.delta,
            );
        }
        if !self.shoot || !definition.omni_movement {
            unit.look_at(
                unit.pref_rotation(definition, context.world),
                definition,
                context.delta,
            );
        } else if let Some(mount) = unit.mounts.first() {
            let weapon = mount.borrow().weapon.clone();
            if !weapon.borrow().ignore_rotation {
                let angle = {
                    let mount = mount.borrow();
                    Angles::angle_between(unit.x, unit.y, mount.aim_x, mount.aim_y)
                };
                unit.look_at(
                    angle,
                    definition,
                    context.delta,
                );
            }
        }
        true
    }
}
struct LogicTargeting {
    target: Option<WeaponTargetRef>,
    shoot: bool,
}
impl AITargeting for LogicTargeting {
    fn find_target(
        &self,
        _unit: &Unit,
        _definition: &UnitType,
        _context: &AiContext<'_>,
        _x: f32,
        _y: f32,
        _range: f32,
        _air: bool,
        _ground: bool,
    ) -> Option<WeaponTargetRef> {
        self.target.clone()
    }
    fn retarget_override(&self) -> Option<bool> {
        Some(true)
    }
    fn invalid(
        &self,
        _context: &AiContext<'_>,
        _target: Option<&WeaponTargetRef>,
        _unit: &Unit,
    ) -> bool {
        false
    }
    fn check_target(
        &self,
        _context: &AiContext<'_>,
        _target: Option<&WeaponTargetRef>,
        _unit: &Unit,
        _x: f32,
        _y: f32,
        _range: f32,
    ) -> bool {
        false
    }
    fn should_shoot(&self) -> bool {
        self.shoot
    }
}
impl UnitController for LogicAI {
    fn unit(&self) -> Option<EntityId> {
        self.base.unit_id
    }
    fn set_unit(&mut self, unit: EntityId) {
        self.base.unit_id = Some(unit);
    }
    fn is_logic_controllable(&self) -> bool {
        true
    }
}
