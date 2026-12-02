pub mod command_ai;
pub mod flying_ai;
pub mod ground_ai;
pub mod hug_ai;
pub mod logic_ai;
pub mod missile_ai;
pub mod no_ai;
pub mod suicide_ai;
pub use flying_ai::FlyingAI;
pub use ground_ai::GroundAI;
pub use hug_ai::HugAI;
pub use logic_ai::LogicAI;
pub use missile_ai::MissileAI;
pub use no_ai::NoAI;
pub use suicide_ai::SuicideAI;

use super::{
    ControlPathGrid, ControlPathfinder, EnemyCoreField, PathCost, UnitGroup, WorldPathAdapter,
    WorldPathfinder,
};
use crate::{
    ContentId, EntityId, TeamId,
    arc::math::{Mathf, Vec2},
    asyncs::avoidance_process::{AvoidanceProcess, AvoidanceRequest},
    core::World,
    entities::{
        CombatWorld,
        comp::unit_comp::Unit,
        unit_world::UnitWorld,
        units::{
            ai_controller::AIController,
            unit_controller::UnitControllerKind,
            weapon_mount::{WeaponTarget, WeaponTargetId},
        },
    },
    game::{FogControl, GameState, Team},
    type_::{ControllerFactory, UnitType},
    world::{
        Building,
        meta::{BlockFlag, BlockStatus},
    },
};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub enum ControllerState {
    Base(AIController),
    Ground(GroundAI),
    Flying(FlyingAI),
    Missile(MissileAI),
    Hug(HugAI),
    Suicide(SuicideAI),
    Logic(LogicAI),
    NoAI(NoAI),
}
impl ControllerState {
    fn matches_kind(&self, kind: UnitControllerKind) -> bool {
        matches!(
            (self, kind),
            (Self::Base(_), UnitControllerKind::Ai)
                | (Self::Ground(_), UnitControllerKind::Ground)
                | (
                    Self::Flying(_),
                    UnitControllerKind::Factory(ControllerFactory::Flying)
                )
                | (Self::Missile(_), UnitControllerKind::Missile { .. })
                | (
                    Self::Hug(_),
                    UnitControllerKind::Factory(ControllerFactory::Hug)
                )
                | (
                    Self::Suicide(_),
                    UnitControllerKind::Factory(ControllerFactory::Suicide)
                )
                | (Self::Logic(_), UnitControllerKind::Logic(_))
                | (
                    Self::NoAI(_),
                    UnitControllerKind::Factory(ControllerFactory::None)
                )
        )
    }
}
pub struct AiRuntime {
    pub controllers: BTreeMap<EntityId, ControllerState>,
    pub avoidance: AvoidanceProcess,
    pub control_pathfinder: ControlPathfinder,
    pub groups: Vec<UnitGroup>,
    target_fields: BTreeMap<(TeamId, PathCost), EnemyCoreField>,
}
impl Default for AiRuntime {
    fn default() -> Self {
        Self {
            controllers: BTreeMap::new(),
            avoidance: AvoidanceProcess::default(),
            control_pathfinder: ControlPathfinder::new(0, 0),
            groups: Vec::new(),
            target_fields: BTreeMap::new(),
        }
    }
}
impl AiRuntime {
    pub fn logic_mut(
        &mut self,
        unit: &mut Unit,
        processor: EntityId,
        time: f32,
        random: &mut crate::arc::math::Rand,
    ) -> &mut LogicAI {
        self.logic_mut_optional(unit, Some(processor), time, random)
    }
    pub fn logic_mut_optional(
        &mut self,
        unit: &mut Unit,
        processor: Option<EntityId>,
        time: f32,
        random: &mut crate::arc::math::Rand,
    ) -> &mut LogicAI {
        if !matches!(
            self.controllers.get(&unit.id),
            Some(ControllerState::Logic(_))
        ) {
            self.controllers.insert(
                unit.id,
                ControllerState::Logic(LogicAI::new(AIController::new(unit.id, time, random))),
            );
        }
        unit.controller = UnitControllerKind::Logic(processor);
        let ControllerState::Logic(controller) = self.controllers.get_mut(&unit.id).unwrap() else {
            unreachable!()
        };
        controller.controller = processor;
        controller.control_timer = logic_ai::LOGIC_CONTROL_TIMEOUT;
        controller
    }
}

pub struct AiContext<'a> {
    pub world: &'a World,
    pub units: &'a UnitWorld,
    pub state: &'a GameState,
    pub paths: &'a WorldPathfinder,
    pub combat: &'a CombatWorld,
    pub fog: &'a FogControl,
    pub spawns: &'a [Vec2],
    pub avoidance: Option<&'a [i32]>,
    pub time: f32,
    pub delta: f32,
}
impl AiContext<'_> {
    pub fn unit_in_fog(&self, unit: &Unit, viewer: TeamId) -> bool {
        if unit.team == viewer || !self.state.rules.fog {
            return false;
        }
        if unit.hit_size <= 16.0 {
            !self.fog.is_visible(
                Some(viewer),
                unit.x,
                unit.y,
                &self.state.rules,
                self.state.is_campaign(),
            )
        } else {
            let radius = unit.hit_size / 2.0;
            ![
                (1, 0),
                (1, 1),
                (0, 1),
                (-1, 1),
                (-1, 0),
                (-1, -1),
                (0, -1),
                (1, -1),
            ]
            .into_iter()
            .any(|(x, y)| {
                self.fog.is_visible(
                    Some(viewer),
                    unit.x + x as f32 * radius,
                    unit.y + y as f32 * radius,
                    &self.state.rules,
                    self.state.is_campaign(),
                )
            })
        }
    }
    pub fn building_discovered(&self, building: &Building, viewer: TeamId) -> bool {
        let (x, y) = (building.tile_x(), building.tile_y());
        if self.state.rules.limit_map_area
            && self.world.get_darkness(x, y, &self.state.rules) >= 3.0
        {
            return false;
        }
        if !self.state.rules.static_fog || !self.state.rules.fog {
            return true;
        }
        let size = self.world.block(building.block).size;
        let discovered = |x, y| {
            self.fog.is_discovered(
                Some(viewer),
                x,
                y,
                &self.state.rules,
                self.state.is_campaign(),
            )
        };
        if size <= 2 {
            discovered(x, y)
        } else {
            let offset = size / 2;
            discovered(x, y)
                || discovered(x - offset, y - offset)
                || discovered(x - offset, y + offset)
                || discovered(x + offset, y + offset)
                || discovered(x + offset, y - offset)
        }
    }
    pub fn target(&self, id: WeaponTargetId) -> Option<WeaponTarget> {
        match id {
            WeaponTargetId::Position {
                team,
                x_bits,
                y_bits,
            } => Some(WeaponTarget {
                id,
                team,
                position: Vec2::new(f32::from_bits(x_bits), f32::from_bits(y_bits)),
                delta: Vec2::ZERO,
                hit_size: 0.0,
                priority: 0.0,
                flying: false,
                under_bullets: false,
                valid: true,
            }),
            WeaponTargetId::Unit(id) => self.units.units.get(&id).map(|unit| WeaponTarget {
                id: WeaponTargetId::Unit(id),
                team: unit.team,
                position: Vec2::new(unit.x, unit.y),
                delta: Vec2::new(unit.delta_x, unit.delta_y),
                hit_size: unit.hit_size,
                priority: self.units.unit_type(unit.type_id).target_priority,
                flying: unit.is_flying(),
                under_bullets: false,
                valid: unit.is_valid(),
            }),
            WeaponTargetId::Building(id) => {
                self.world.buildings.get(&id).map(|building| WeaponTarget {
                    id: WeaponTargetId::Building(id),
                    team: building.team,
                    position: Vec2::new(building.x, building.y),
                    delta: Vec2::ZERO,
                    hit_size: self.world.block(building.block).size as f32 * 8.0,
                    priority: self.world.block(building.block).priority,
                    flying: false,
                    under_bullets: self.world.block(building.block).under_bullets,
                    valid: !building.dead,
                })
            }
        }
    }
    pub fn invalid(
        &self,
        id: Option<WeaponTargetId>,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
    ) -> bool {
        let Some(id) = id else {
            return true;
        };
        let Some(target) = self.target(id) else {
            return true;
        };
        !target.valid
            || target.team == team
            || (range != f32::MAX
                && !Mathf::within(
                    x,
                    y,
                    target.position.x,
                    target.position.y,
                    range + target.hit_size / 2.0,
                ))
            || matches!(id,WeaponTargetId::Unit(id) if !self.units.units[&id].targetable(self.units.unit_type(self.units.units[&id].type_id),team))
    }
    /// Units.closestTarget: unit-first selection with exact targetPriority ordering.
    pub fn find_target(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        air: bool,
        ground: bool,
        target_under_blocks: bool,
    ) -> Option<WeaponTargetId> {
        self.find_target_filtered(
            team,
            x,
            y,
            range,
            |unit, _| unit.check_target(air, ground),
            |building| {
                ground && (target_under_blocks || !self.world.block(building.block).under_bullets)
            },
        )
    }
    pub fn find_target_filtered(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        unit_predicate: impl Fn(&Unit, &UnitType) -> bool,
        building_predicate: impl Fn(&Building) -> bool,
    ) -> Option<WeaponTargetId> {
        if team == 0 {
            return None;
        }
        let mut result = None;
        let mut distance = 0.0;
        let mut priority = -99999.0;
        for unit in self.units.units.values() {
            let definition = self.units.unit_type(unit.type_id);
            if unit.team == team
                || unit.team == 0
                || unit.dead
                || !unit.added
                || !unit_predicate(unit, definition)
                || !unit.targetable(definition, team)
                || self.unit_in_fog(unit, team)
            {
                continue;
            }
            let squared = Mathf::dst2(unit.x, unit.y, x, y) - unit.hit_size * unit.hit_size;
            if squared < range * range
                && (result.is_none() || squared < distance || definition.target_priority > priority)
                && definition.target_priority >= priority
            {
                result = Some(WeaponTargetId::Unit(unit.id));
                distance = squared;
                priority = definition.target_priority;
            }
        }
        if result.is_some() {
            return result;
        }
        for building in self.world.buildings.values() {
            let block = self.world.block(building.block);
            if building.team == team
                || (building.team == 0 && !self.state.rules.core_capture)
                || building.dead
                || !block.targetable
                || !building_predicate(building)
                || !self.building_discovered(building, team)
            {
                continue;
            }
            let current = Mathf::dst(x, y, building.x, building.y) - block.size as f32 * 4.0;
            if current < range
                && (result.is_none()
                    || (current < distance && block.priority >= priority)
                    || block.priority > priority)
            {
                result = Some(WeaponTargetId::Building(building.id));
                distance = current;
                priority = block.priority;
            }
        }
        result
    }
    pub fn closest_enemy_core(&self, unit: &Unit) -> Option<&Building> {
        self.world
            .buildings
            .values()
            .filter(|building| {
                building.team != unit.team
                    && (building.team != 0 || self.state.rules.core_capture)
                    && self
                        .world
                        .block(building.block)
                        .flags
                        .contains(&BlockFlag::Core)
            })
            .min_by(|a, b| {
                Mathf::dst2(unit.x, unit.y, a.x, a.y)
                    .total_cmp(&Mathf::dst2(unit.x, unit.y, b.x, b.y))
            })
    }
    pub fn closest_spawner(&self, x: f32, y: f32) -> Option<Vec2> {
        self.spawns
            .iter()
            .min_by(|a, b| Mathf::dst2(x, y, a.x, a.y).total_cmp(&Mathf::dst2(x, y, b.x, b.y)))
            .copied()
    }
    pub fn target_flag(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        flag: BlockFlag,
        enemy: bool,
        active: bool,
    ) -> Option<WeaponTargetId> {
        if team == 0 {
            return None;
        }
        self.world
            .buildings
            .values()
            .filter(|building| {
                let block = self.world.block(building.block);
                (if enemy {
                    building.team != team && (building.team != 0 || self.state.rules.core_capture)
                } else {
                    building.team == team
                }) && block.flags.contains(&flag)
                    && (!active
                        || ((building.items.as_ref().is_some_and(|items| items.any())
                            || building_status(self.world, building, self.state.tick)
                                != BlockStatus::NoInput)
                            && block.targetable))
            })
            .min_by(|a, b| Mathf::dst2(x, y, a.x, a.y).total_cmp(&Mathf::dst2(x, y, b.x, b.y)))
            .map(|building| WeaponTargetId::Building(building.id))
    }
}
pub fn path_cost(id: i32) -> PathCost {
    [
        PathCost::Ground,
        PathCost::Legs,
        PathCost::Naval,
        PathCost::Neoplasm,
        PathCost::None,
        PathCost::Hover,
    ][id as usize]
}

fn building_status(world: &World, building: &Building, tick: f64) -> BlockStatus {
    match crate::world::blocks::production::runtime::ProductionRuntime::building_status(
        world, building, tick,
    ) {
        Some(status) => status,
        None => building.status(tick, true, true),
    }
}

/// Runs the actual controller states against the single UnitWorld store, before velocity integration.
pub fn update_unit_ai(
    world: &mut World,
    units: &mut UnitWorld,
    state: &GameState,
    paths: &mut WorldPathfinder,
    combat: &CombatWorld,
    fog: &FogControl,
    delta: f32,
) {
    let mut runtime = std::mem::take(&mut units.ai);
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    runtime.control_pathfinder.update_world(
        world,
        units,
        state,
        &paths.pathfinder.tiles,
        now_ms,
        Some(Duration::from_millis(12)),
    );
    runtime
        .controllers
        .retain(|id, _| units.units.contains_key(id));
    if runtime.avoidance.width != world.width() || runtime.avoidance.height != world.height() {
        runtime.avoidance.reset();
        runtime.avoidance.init(world.width(), world.height());
    }
    let spawns: Vec<_> = world
        .tiles
        .iter()
        .filter(|tile| tile.overlay == crate::content::Blocks::SPAWN)
        .map(|tile| Vec2::new(tile.worldx(), tile.worldy()))
        .collect();
    let spawn_positions: Vec<_> = world
        .tiles
        .iter()
        .filter(|tile| tile.overlay == crate::content::Blocks::SPAWN)
        .map(|tile| tile.x as i32 + tile.y as i32 * world.width())
        .collect();
    let ids: Vec<_> = units
        .units
        .values()
        .filter(|unit| {
            unit.is_valid()
                && unit.parent_segment.is_none()
                && matches!(
                    unit.controller,
                    UnitControllerKind::Ai
                        | UnitControllerKind::Ground
                        | UnitControllerKind::Factory(ControllerFactory::Flying)
                        | UnitControllerKind::Missile { .. }
                        | UnitControllerKind::Factory(
                            ControllerFactory::Hug | ControllerFactory::Suicide
                        )
                        | UnitControllerKind::Logic(_)
                        | UnitControllerKind::Factory(ControllerFactory::None)
                )
        })
        .map(|unit| unit.id)
        .collect();
    let required: BTreeSet<_> = ids
        .iter()
        .filter_map(|id| {
            let unit = &units.units[id];
            (matches!(unit.controller, UnitControllerKind::Ground|UnitControllerKind::Factory(ControllerFactory::Hug|ControllerFactory::Suicide)) ||
                matches!(runtime.controllers.get(id),Some(ControllerState::Logic(logic)) if logic.control==crate::logic::LUnitControl::AutoPathfind&&!unit.is_flying())).then_some((
                unit.team,
                path_cost(units.unit_type(unit.type_id).flowfield_path_type),
            ))
        })
        .collect();
    {
        let status_damage = |id: ContentId| units.status_effects[id as usize].damage;
        let building_solid = |building: &Building| world.block(building.block).solid;
        let adapter = WorldPathAdapter {
            world,
            rules: &state.rules,
            status_damage: &status_damage,
            building_solid: &building_solid,
        };
        paths
            .pathfinder
            .refresh_targets(now_ms, |team, cost, _field_type| {
                let field = runtime
                    .target_fields
                    .entry((team, cost))
                    .or_insert_with(|| EnemyCoreField::new(team as i32 * 6 + cost as i32));
                adapter.core_targets(field, team, state, &spawn_positions, |building| {
                    building_status(world, building, state.tick) == BlockStatus::NoInput
                })
            });
        for (team, cost) in required {
            let field = runtime
                .target_fields
                .entry((team, cost))
                .or_insert_with(|| EnemyCoreField::new(team as i32 * 6 + cost as i32));
            let targets = adapter.core_targets(field, team, state, &spawn_positions, |building| {
                building_status(world, building, state.tick) == BlockStatus::NoInput
            });
            paths.pathfinder.get_field(
                team,
                cost,
                crate::ai::pathfinder::FIELD_CORE,
                targets,
                now_ms,
            );
        }
    }
    for &id in &ids {
        let kind = units.units[&id].controller;
        let matches = runtime
            .controllers
            .get(&id)
            .is_some_and(|controller| controller.matches_kind(kind));
        if !matches {
            runtime.controllers.insert(
                id,
                match kind {
                    UnitControllerKind::Ground => ControllerState::Ground(GroundAI::new(
                        AIController::new(id, world.time, &mut world.rng),
                    )),
                    UnitControllerKind::Factory(ControllerFactory::Flying) => {
                        ControllerState::Flying(FlyingAI::new(AIController::new(
                            id,
                            world.time,
                            &mut world.rng,
                        )))
                    }
                    UnitControllerKind::Missile { .. } => {
                        ControllerState::Missile(MissileAI::new(id, world.time))
                    }
                    UnitControllerKind::Factory(ControllerFactory::Hug) => ControllerState::Hug(
                        HugAI::new(AIController::new(id, world.time, &mut world.rng)),
                    ),
                    UnitControllerKind::Factory(ControllerFactory::Suicide) => {
                        ControllerState::Suicide(SuicideAI::new(AIController::new(
                            id,
                            world.time,
                            &mut world.rng,
                        )))
                    }
                    UnitControllerKind::Logic(owner) => {
                        let mut logic =
                            LogicAI::new(AIController::new(id, world.time, &mut world.rng));
                        logic.controller = owner;
                        ControllerState::Logic(logic)
                    }
                    UnitControllerKind::Factory(ControllerFactory::None) => {
                        ControllerState::NoAI(NoAI::new(id))
                    }
                    UnitControllerKind::Ai => {
                        ControllerState::Base(AIController::new(id, world.time, &mut world.rng))
                    }
                    _ => unreachable!("controller list contains only implemented kinds"),
                },
            );
        }
    }
    for id in ids {
        let mut unit = units.units.remove(&id).unwrap();
        let definition = units.unit_type(unit.type_id);
        let controller = runtime.controllers.get_mut(&id).unwrap();
        let logic_path = if let ControllerState::Logic(logic) = controller {
            logic.requested_path(&unit).map(|destination| {
                let grid = ControlPathGrid::for_unit(
                    world,
                    &state.rules,
                    &paths.pathfinder.tiles,
                    &unit,
                    definition,
                );
                let status_damage = |id: ContentId| units.status_effects[id as usize].damage;
                let building_solid = |building: &Building| world.block(building.block).solid;
                let adapter = WorldPathAdapter {
                    world,
                    rules: &state.rules,
                    status_damage: &status_damage,
                    building_solid: &building_solid,
                };
                runtime.control_pathfinder.get_path_position(
                    &unit,
                    definition,
                    world,
                    &state.rules,
                    &grid,
                    destination,
                    destination,
                    state.update_id,
                    now_ms,
                    |x, y| adapter.dangerous(x, y),
                )
            })
        } else {
            None
        };
        let requested_avoidance = matches!(controller,ControllerState::Ground(ground) if ground.stuck_time >= (ground_ai::STUCK_RANGE*2.0/definition.speed).max(1.0));
        let avoidance = if requested_avoidance {
            runtime.avoidance.get_avoidance()
        } else {
            None
        };
        let context = AiContext {
            world,
            units,
            state,
            paths,
            combat,
            fog,
            spawns: &spawns,
            avoidance,
            time: world.time,
            delta,
        };
        let radius = match controller {
            ControllerState::Base(base) => {
                base.update_visuals(&mut unit, definition, &context);
                base.update_targeting(&mut unit, definition, &context);
                None
            }
            ControllerState::Ground(ground) => {
                ground.base.update_visuals(&mut unit, definition, &context);
                ground
                    .base
                    .update_targeting(&mut unit, definition, &context);
                ground.update_movement(&mut unit, definition, &context)
            }
            ControllerState::Flying(flying) => {
                flying.base.update_visuals(&mut unit, definition, &context);
                flying.update_targeting(&mut unit, definition, &context);
                flying.update_movement(&mut unit, definition, &context);
                None
            }
            ControllerState::Missile(missile) => {
                missile.base.update_visuals(&mut unit, definition, &context);
                missile.update_targeting(&mut unit, definition, &context);
                missile.update_movement(&mut unit, definition, &context);
                None
            }
            ControllerState::Hug(hug) => {
                hug.base.update_visuals(&mut unit, definition, &context);
                hug.base.update_targeting(&mut unit, definition, &context);
                hug.update_movement(&mut unit, definition, &context);
                None
            }
            ControllerState::Suicide(suicide) => {
                suicide.update_unit(&mut unit, definition, &context);
                None
            }
            ControllerState::Logic(logic) => {
                logic.base.update_visuals(&mut unit, definition, &context);
                logic.update_targeting(&mut unit, definition, &context);
                if !logic.update_movement(&mut unit, definition, &context, logic_path) {
                    unit.controller = crate::entities::units::unit_controller::assign_kind(
                        definition,
                        unit.team,
                        &state.rules,
                    );
                }
                None
            }
            ControllerState::NoAI(controller) => {
                controller.update_unit();
                None
            }
        };
        if let Some(radius) = radius {
            for other in units.units.values() {
                if other.team == unit.team
                    && Mathf::within(
                        other.x,
                        other.y,
                        unit.x,
                        unit.y,
                        radius + other.hit_size * 0.6,
                    )
                {
                    if let Some(ControllerState::Ground(other_ai)) =
                        runtime.controllers.get_mut(&other.id)
                    {
                        other_ai.stuck_x = other.x;
                        other_ai.stuck_y = other.y;
                        other_ai.stuck_time = (ground_ai::STUCK_RANGE * 2.0
                            / units.unit_type(other.type_id).speed)
                            .max(1.0)
                            + 1.0;
                    }
                }
            }
        }
        units.units.insert(id, unit);
    }
    let avoidance_requests = units
        .units
        .values()
        .filter(|unit| {
            let definition = units.unit_type(unit.type_id);
            Team::get(unit.team.into()).needs_flow_field(&state.rules, state.is_campaign())
                && unit.collision_layer(definition) == crate::asyncs::physics_process::LAYER_GROUND
        })
        .map(|unit| AvoidanceRequest {
            tile_x: unit.tile_x() as i16,
            tile_y: unit.tile_y() as i16,
            radius: unit.hit_size * 0.6 / 8.0 * 2.0,
            entity_id: unit.id as i32,
        });
    runtime.avoidance.begin(avoidance_requests);
    runtime.avoidance.process();
    units.ai = runtime;
}
