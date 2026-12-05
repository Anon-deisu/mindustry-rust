// Source: core/src/mindustry/ai/types/BuilderAI.java
use super::{AiContext, FlyingAI, GroundAI, prebuild_ai::PrebuildAI};
use crate::{
    EntityId, TeamId,
    arc::math::{Angles, Mathf, Rand, Rect, Vec2},
    entities::{
        PlayerWorld, UnitRef,
        comp::unit_comp::Unit,
        units::{
            BuildPlan,
            ai_controller::{AIController, AITargeting},
            weapon_mount::WeaponTargetId,
        },
    },
    game::{GameState, Rules, Team, teams::BlockPlanRef},
    type_::UnitType,
    world::build::{Build, BuildEnvironment},
};

pub const BUILD_RADIUS: f32 = 1500.0;
pub const RETREAT_DISTANCE: f32 = 110.0;
pub const RETREAT_DELAY: f32 = 120.0;
pub const DEFAULT_REBUILD_PERIOD: f32 = 120.0;

/// References into Groups.player and the canonical unit/turret spatial indices.
pub struct BuilderEnvironment<'a> {
    pub build: &'a BuildEnvironment<'a>,
    pub players: &'a PlayerWorld,
    pub near_enemy: &'a dyn Fn(TeamId, Rect) -> bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuilderFallbackKind {
    Prebuild,
    Flying,
    Ground,
}
#[derive(Clone, Debug)]
pub enum BuilderFallback {
    Prebuild(PrebuildAI),
    Flying(FlyingAI),
    Ground(GroundAI),
}

#[derive(Clone, Debug)]
pub struct BuilderAI {
    pub base: AIController,
    pub assist_following: Option<UnitRef>,
    pub following: Option<UnitRef>,
    pub enemy: Option<WeaponTargetId>,
    pub last_plan: Option<BlockPlanRef>,
    pub flee_range: f32,
    pub rebuild_period: f32,
    pub always_flee: bool,
    pub only_assist: bool,
    pub fallback: Option<BuilderFallback>,
    retreat_timer: f32,
}
impl BuilderAI {
    pub fn new(base: AIController, always_flee: bool, flee_range: f32, only_assist: bool) -> Self {
        Self {
            base,
            assist_following: None,
            following: None,
            enemy: None,
            last_plan: None,
            flee_range,
            rebuild_period: DEFAULT_REBUILD_PERIOD,
            always_flee,
            only_assist,
            fallback: None,
            retreat_timer: 0.0,
        }
    }
    pub fn init(&mut self, unit: &Unit, rules: &Rules) {
        if self.rebuild_period == DEFAULT_REBUILD_PERIOD && rules.teams.get(unit.team).build_ai {
            self.rebuild_period = 10.0;
        }
    }
    pub fn set_unit(&mut self, id: EntityId) {
        self.base.unit_id = Some(id);
        if let Some(fallback) = &mut self.fallback {
            match fallback {
                BuilderFallback::Prebuild(ai) => ai.base.unit_id = Some(id),
                BuilderFallback::Flying(ai) => ai.base.unit_id = Some(id),
                BuilderFallback::Ground(ai) => ai.base.unit_id = Some(id),
            }
        }
    }
    pub fn prepare_fallback(
        &mut self,
        unit: &Unit,
        definition: &UnitType,
        state: &GameState,
        time: f32,
        random: &mut Rand,
    ) {
        if Self::use_fallback(unit, state) && self.fallback.is_none() {
            let base = AIController::new(unit.id, time, random);
            self.fallback = Some(match Self::fallback_kind(unit, definition, state) {
                BuilderFallbackKind::Prebuild => BuilderFallback::Prebuild(PrebuildAI::new(base)),
                BuilderFallbackKind::Flying => BuilderFallback::Flying(FlyingAI::new(base)),
                BuilderFallbackKind::Ground => BuilderFallback::Ground(GroundAI::new(base)),
            });
        }
    }
    pub fn fallback_kind(
        unit: &Unit,
        definition: &UnitType,
        state: &GameState,
    ) -> BuilderFallbackKind {
        if Team::get(unit.team.into()).is_ai(&state.rules, state.is_campaign())
            && state.rules.teams.get(unit.team).prebuild_ai
        {
            BuilderFallbackKind::Prebuild
        } else if definition.flying {
            BuilderFallbackKind::Flying
        } else {
            BuilderFallbackKind::Ground
        }
    }
    pub fn use_fallback(unit: &Unit, state: &GameState) -> bool {
        (Team::get(unit.team.into()).is_ai(&state.rules, state.is_campaign())
            && state.rules.teams.get(unit.team).prebuild_ai)
            || (state.rules.waves
                && unit.team == state.rules.wave_team
                && !state.rules.teams.get(unit.team).rts_ai)
    }
    pub fn should_shoot(unit: &Unit, definition: &UnitType) -> bool {
        !unit.is_building() && definition.can_attack
    }
    pub fn update_targeting(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        should_fire: bool,
    ) {
        if !definition.weapons.is_empty() {
            let targeting = BuilderTargeting {
                shoot: Self::should_shoot(unit, definition),
                fire: should_fire,
            };
            self.base
                .update_weapons_with(unit, definition, context, &targeting);
        }
    }
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        environment: &BuilderEnvironment<'_>,
        hold: bool,
    ) {
        let world = context.world;
        let units = context.units;
        let state = context.state;
        if self.base.target.is_some() && Self::should_shoot(unit, definition) {
            let target = context.target(self.base.target.unwrap()).unwrap();
            unit.look_at(
                Angles::angle_between(unit.x, unit.y, target.position.x, target.position.y),
                definition,
                context.delta,
            );
        } else if !definition.flying {
            unit.look_at(
                unit.pref_rotation(definition, world),
                definition,
                context.delta,
            );
        }
        unit.update_building = true;
        if self
            .assist_following
            .as_ref()
            .is_some_and(|reference| !units.resolve_ref(world, reference, Some(unit)).is_valid())
        {
            self.assist_following = None;
        }
        if self
            .following
            .as_ref()
            .is_some_and(|reference| !units.resolve_ref(world, reference, Some(unit)).is_valid())
        {
            self.following = None;
        }
        let actively_building = |other: &Unit| {
            other.actively_building(
                units.unit_type(other.type_id),
                world,
                &state.rules,
                state.rules.editor,
            )
        };
        if self.assist_following.as_ref().is_some_and(|reference| {
            actively_building(units.resolve_ref(world, reference, Some(unit)))
        }) {
            self.following = self.assist_following.clone();
        }
        let mut moving = false;
        if let Some(reference) = &self.following {
            self.retreat_timer = 0.0;
            let following = units.resolve_ref(world, reference, Some(unit));
            if !following.is_valid() || !actively_building(following) {
                self.following = None;
                unit.plans.clear();
                return;
            }
            let plan = following.plans.front().unwrap().clone();
            unit.plans.clear();
            unit.plans.push_front(plan);
            self.last_plan = None;
        } else if (unit.plans.is_empty() || self.always_flee) && !hold {
            if self.base.timer_get(3, context.time, 40.0) {
                self.enemy = context.find_target(
                    unit.team,
                    unit.x,
                    unit.y,
                    self.flee_range,
                    true,
                    true,
                    definition.target_under_blocks,
                );
            }
            self.retreat_timer += context.delta;
            if self.retreat_timer >= RETREAT_DELAY || self.always_flee {
                if self.enemy.is_some() {
                    unit.clear_building();
                    if let Some(core) = state.teams.closest_core(unit.x, unit.y, unit.team, world) {
                        if !unit.within(core.x, core.y, RETREAT_DISTANCE) {
                            self.base.move_to(
                                unit,
                                definition,
                                context,
                                Vec2::new(core.x, core.y),
                                RETREAT_DISTANCE,
                                100.0,
                                unit.is_flying(),
                                None,
                                false,
                            );
                            moving = true;
                        }
                    }
                }
            }
        }
        let build_context = environment.build.context(world, units);
        if let Some(plan_ref) = unit.plans.front().cloned() {
            if !self.always_flee {
                self.retreat_timer = 0.0;
            }
            let plan = plan_ref.borrow();
            if !plan.breaking && self.base.timer_get(1, context.time, 40.0) {
                for player in environment.players.iter_group() {
                    if let Some(reference) = &player.unit {
                        let other = units.resolve_ref(world, reference, Some(unit));
                        if other.can_build(units.unit_type(other.type_id))
                            && actively_building(other)
                            && other
                                .build_plan()
                                .is_some_and(|other| other.same_pos(&plan) && other.breaking)
                        {
                            unit.plans.pop_front();
                            state
                                .teams
                                .get(unit.team)
                                .unwrap()
                                .plans
                                .borrow_mut()
                                .retain(|other| {
                                    let other = other.borrow();
                                    other.x as i32 != plan.x || other.y as i32 != plan.y
                                });
                            return;
                        }
                    }
                }
            }
            let valid = !self
                .last_plan
                .as_ref()
                .is_some_and(|plan| plan.borrow().removed)
                && (world
                    .build(plan.x, plan.y)
                    .and_then(|build| world.construction.states.get(&build.id))
                    .is_some_and(|construct| Some(&construct.current) == plan.block.as_ref())
                    || if plan.breaking {
                        Build::valid_break(&build_context, unit.team, plan.x, plan.y)
                    } else {
                        Build::valid_place(
                            &build_context,
                            plan.block.as_ref().unwrap(),
                            unit.team,
                            plan.x,
                            plan.y,
                            plan.rotation,
                            true,
                            true,
                        )
                    });
            if valid {
                if !hold {
                    let range =
                        (definition.build_range - definition.hit_size * 2.0).min(BUILD_RADIUS);
                    let tile = world.tile(plan.x, plan.y).unwrap();
                    self.base.move_to(
                        unit,
                        definition,
                        context,
                        Vec2::new(tile.worldx(), tile.worldy()),
                        range,
                        20.0,
                        unit.is_flying(),
                        None,
                        false,
                    );
                    moving = !unit.within(tile.worldx(), tile.worldy(), range);
                } else if !unit.within(
                    plan.draw_x(world),
                    plan.draw_y(world),
                    definition.build_range - 8.0,
                ) && !state.rules.infinite_resources
                {
                    unit.plans.pop_front();
                    self.last_plan = None;
                }
            } else {
                unit.plans.pop_front();
                self.last_plan = None;
            }
        } else {
            if let Some(reference) = self.assist_following.as_ref().filter(|_| !hold) {
                let other = units.resolve_ref(world, reference, Some(unit));
                let other_type = units.unit_type(other.type_id);
                let position = Vec2::new(other.x, other.y);
                let other_hit_size = other_type.hit_size;
                self.base.move_to(
                    unit,
                    definition,
                    context,
                    position,
                    other_hit_size + definition.hit_size / 2.0 + 60.0,
                    100.0,
                    unit.is_flying(),
                    None,
                    false,
                );
                moving = !unit.within(
                    position.x,
                    position.y,
                    other_hit_size + definition.hit_size / 2.0 + 65.0,
                );
            }
            if self.base.timer_get(1, context.time, 20.0) {
                for reference in units.units_in_rect_with(
                    world,
                    Some(unit.team),
                    Rect::new(
                        unit.x - BUILD_RADIUS,
                        unit.y - BUILD_RADIUS,
                        BUILD_RADIUS * 2.0,
                        BUILD_RADIUS * 2.0,
                    ),
                    Some(unit),
                ) {
                    if reference.object_id() == unit.object_id {
                        continue;
                    }
                    let other = units.resolve_ref(world, &reference, Some(unit));
                    if !other.within(unit.x, unit.y, BUILD_RADIUS + other.hit_size / 2.0) {
                        continue;
                    }
                    if other.can_build(units.unit_type(other.type_id)) && actively_building(other) {
                        let plan = other.build_plan().unwrap();
                        if let Some(build) = world.build(plan.x, plan.y) {
                            if let Some(construct) = world.construction.states.get(&build.id) {
                                let distance = (Mathf::dst(build.x, build.y, unit.x, unit.y)
                                    - definition.build_range)
                                    .min(0.0);
                                if distance
                                    / unit.speed(
                                        definition,
                                        unit.floor_speed_multiplier(definition, world),
                                    )
                                    < construct.build_cost * 0.9
                                {
                                    self.following = Some(reference);
                                    break;
                                }
                            }
                        }
                    }
                }
                if self.only_assist {
                    self.assist_following = environment
                        .players
                        .iter_group()
                        .filter(|player| {
                            player.team == unit.team
                                && player.unit.as_ref().is_some_and(|reference| {
                                    let other = units.resolve_ref(world, reference, Some(unit));
                                    other.is_valid()
                                        && other.can_build(units.unit_type(other.type_id))
                                })
                        })
                        .min_by(|a, b| {
                            Mathf::dst2(a.x, a.y, unit.x, unit.y)
                                .total_cmp(&Mathf::dst2(b.x, b.y, unit.x, unit.y))
                        })
                        .and_then(|player| player.unit.clone());
                }
            }
            let mut plans = state.teams.get(unit.team).unwrap().plans.borrow_mut();
            if !self.only_assist
                && !plans.is_empty()
                && self.following.is_none()
                && self.base.timer_get(2, context.time, self.rebuild_period)
            {
                if hold {
                    for index in 0..plans.len() {
                        let handle = plans[index].clone();
                        let block = handle.borrow();
                        if (state.rules.infinite_resources
                            || unit.within(
                                block.x as f32 * 8.0,
                                block.y as f32 * 8.0,
                                definition.build_range,
                            ))
                            && Build::valid_place(
                                &build_context,
                                &block.block,
                                unit.team,
                                block.x as i32,
                                block.y as i32,
                                block.rotation as i32,
                                true,
                                true,
                            )
                        {
                            unit.add_build(
                                BuildPlan::configured(
                                    block.x as i32,
                                    block.y as i32,
                                    block.rotation as i32,
                                    world.resolve_block(&block.block),
                                    block.config.clone(),
                                ),
                                true,
                                definition,
                                world,
                            );
                            let shifted = plans.remove(index).unwrap();
                            plans.push_back(shifted);
                            drop(block);
                            self.last_plan = Some(handle);
                            break;
                        }
                    }
                } else {
                    let handle = plans.front().unwrap().clone();
                    let block = handle.borrow();
                    if world
                        .tile(block.x as i32, block.y as i32)
                        .is_some_and(|tile| tile.block == block.block)
                    {
                        plans.pop_front();
                    } else {
                        if Build::valid_place(
                            &build_context,
                            &block.block,
                            unit.team,
                            block.x as i32,
                            block.y as i32,
                            block.rotation as i32,
                            true,
                            true,
                        ) && (!self.always_flee
                            || !(environment.near_enemy)(
                                unit.team,
                                Rect::new(
                                    block.x as f32 * 8.0 - self.flee_range / 2.0,
                                    block.y as f32 * 8.0 - self.flee_range / 2.0,
                                    self.flee_range,
                                    self.flee_range,
                                ),
                            ))
                        {
                            self.last_plan = Some(handle.clone());
                            unit.add_build(
                                BuildPlan::configured(
                                    block.x as i32,
                                    block.y as i32,
                                    block.rotation as i32,
                                    world.resolve_block(&block.block),
                                    block.config.clone(),
                                ),
                                true,
                                definition,
                                world,
                            );
                        }
                        let shifted = plans.pop_front().unwrap();
                        plans.push_back(shifted);
                    }
                }
            }
        }
        if !definition.flying {
            let air = world.block_ref(crate::content::Blocks::AIR);
            let floor_ref = world
                .tile_world(unit.x, unit.y)
                .filter(|tile| tile.block == air)
                .map_or_else(|| air.clone(), |tile| tile.floor.clone());
            let boost_floor = {
                let floor = world.floor(&floor_ref).unwrap();
                world.resolve_block(&floor_ref).is_duct
                    || floor.damage_taken > 0.0
                    || floor.is_deep()
            };
            unit.update_boosting(
                definition.boost_when_building
                    || moving
                    || boost_floor,
                false,
                definition,
                world,
                units,
                context.delta,
            );
        }
    }
}
struct BuilderTargeting {
    shoot: bool,
    fire: bool,
}
impl AITargeting for BuilderTargeting {
    fn should_shoot(&self) -> bool {
        self.shoot
    }
    fn should_fire(&self) -> bool {
        self.fire
    }
}
