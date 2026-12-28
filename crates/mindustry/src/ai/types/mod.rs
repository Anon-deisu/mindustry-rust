pub mod assembler_ai;
pub mod boost_ai;
pub mod builder_ai;
pub mod cargo_ai;
pub mod command_ai;
pub mod command_runtime;
pub mod command_target;
pub mod defender_ai;
pub mod flying_ai;
pub mod flying_follow_ai;
pub mod ground_ai;
pub mod hug_ai;
pub mod logic_ai;
pub mod miner_ai;
pub mod missile_ai;
pub mod no_ai;
pub mod prebuild_ai;
pub mod repair_ai;
mod runtime;
pub mod suicide_ai;
#[cfg(test)]
mod tests;
pub use assembler_ai::AssemblerAI;
pub use boost_ai::BoostAI;
pub use builder_ai::BuilderAI;
pub use cargo_ai::CargoAI;
pub use defender_ai::DefenderAI;
pub use flying_ai::FlyingAI;
pub use flying_follow_ai::FlyingFollowAI;
pub use ground_ai::GroundAI;
pub use hug_ai::HugAI;
pub use logic_ai::LogicAI;
pub use miner_ai::MinerAI;
pub use missile_ai::MissileAI;
pub use no_ai::NoAI;
pub use prebuild_ai::PrebuildAI;
pub use repair_ai::RepairAI;
pub use suicide_ai::SuicideAI;

use super::{
    ControlPathGrid, ControlPathfinder, PathCost, UnitGroup, WorldPathAdapter, WorldPathfinder,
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
            weapon_mount::{WeaponTarget, WeaponTargetRef},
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
use std::time::Duration;

/// Returns the deterministic simulation timestamp used by AI path requests.
///
/// `GameState::tick` advances in 60 Hz simulation ticks.  Path request caches
/// use millisecond durations, so convert the simulation clock to the same unit
/// instead of consulting the host wall clock.  This keeps cache expiry and
/// request scheduling identical when a simulation is replayed.
pub(crate) fn simulation_time_ms(tick: f64) -> u64 {
    (tick * (1000.0 / 60.0)) as u64
}

pub enum ControllerState {
    Base(AIController),
    Ground(GroundAI),
    Flying(FlyingAI),
    Boost(BoostAI),
    Builder(BuilderAI),
    Missile(MissileAI),
    Hug(HugAI),
    Suicide(SuicideAI),
    Logic(LogicAI),
    NoAI(NoAI),
    Command(command_ai::CommandAI),
    Repair(RepairAI),
    Defender(DefenderAI),
    FlyingFollow(FlyingFollowAI),
    Miner(MinerAI),
    Assembler(AssemblerAI),
    Cargo(CargoAI),
}
pub enum AiUpdate {
    Active,
    EnterPayload {
        building: crate::world::BuildingRef,
        controller: Box<ControllerState>,
    },
}
impl ControllerState {
    /// The Unit allocation bound by AIController.unit, independent of its ID.
    pub(crate) fn bound_unit_object(&self) -> Option<u64> {
        match self {
            Self::Base(ai) => ai.bound_object,
            Self::Ground(ai) => ai.base.bound_object,
            Self::Flying(ai) => ai.base.bound_object,
            Self::Boost(ai) => ai.base.bound_object,
            Self::Builder(ai) => ai.base.bound_object,
            Self::Missile(ai) => ai.base.bound_object,
            Self::Hug(ai) => ai.base.bound_object,
            Self::Suicide(ai) => ai.base.bound_object,
            Self::Logic(ai) => ai.base.bound_object,
            Self::NoAI(ai) => ai.bound_object,
            Self::Command(ai) => ai.base.bound_object,
            Self::Repair(ai) => ai.base.bound_object,
            Self::Defender(ai) => ai.base.bound_object,
            Self::FlyingFollow(ai) => ai.flying.base.bound_object,
            Self::Miner(ai) => ai.base.bound_object,
            Self::Assembler(ai) => ai.base.bound_object,
            Self::Cargo(ai) => ai.base.bound_object,
        }
    }
    fn matches_kind(&self, kind: &UnitControllerKind) -> bool {
        matches!(
            (self, kind),
            (Self::Base(_), UnitControllerKind::Ai)
                | (Self::Ground(_), UnitControllerKind::Ground)
                | (
                    Self::Flying(_),
                    UnitControllerKind::Factory(ControllerFactory::Flying)
                )
                | (
                    Self::Boost(_),
                    UnitControllerKind::Factory(ControllerFactory::Boost)
                )
                | (
                    Self::Builder(_),
                    UnitControllerKind::Factory(ControllerFactory::Builder { .. })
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
                | (Self::Command(_), UnitControllerKind::Command)
                | (
                    Self::Repair(_),
                    UnitControllerKind::Factory(ControllerFactory::Repair)
                )
                | (
                    Self::Defender(_),
                    UnitControllerKind::Factory(ControllerFactory::Defender)
                )
                | (
                    Self::FlyingFollow(_),
                    UnitControllerKind::Factory(ControllerFactory::FlyingFollow)
                )
                | (
                    Self::Miner(_),
                    UnitControllerKind::Factory(ControllerFactory::Miner)
                )
                | (
                    Self::Cargo(_),
                    UnitControllerKind::Factory(ControllerFactory::Cargo)
                )
                | (
                    Self::Assembler(_),
                    UnitControllerKind::Factory(ControllerFactory::Assembler)
                )
        )
    }
    pub fn removed(&mut self) {
        if let Self::Command(controller) = self {
            controller.clear_commands();
        }
    }
    pub fn bind_sync_unit(
        &mut self,
        unit: &Unit,
        definition: &UnitType,
        rules: &crate::game::Rules,
    ) {
        let base = match self {
            Self::Base(ai) => ai,
            Self::Ground(ai) => &mut ai.base,
            Self::Flying(ai) => &mut ai.base,
            Self::Boost(ai) => &mut ai.base,
            Self::Missile(ai) => &mut ai.base,
            Self::Hug(ai) => &mut ai.base,
            Self::Suicide(ai) => &mut ai.base,
            Self::Logic(ai) => &mut ai.base,
            Self::Repair(ai) => &mut ai.base,
            Self::Defender(ai) => &mut ai.base,
            Self::FlyingFollow(ai) => &mut ai.flying.base,
            Self::Miner(ai) => &mut ai.base,
            Self::Assembler(ai) => &mut ai.base,
            Self::Cargo(ai) => &mut ai.base,
            Self::Builder(ai) => {
                if ai.base.bind_unit_object(unit) {
                    ai.init(unit, rules);
                }
                return;
            }
            Self::NoAI(ai) => {
                ai.unit_id = Some(unit.id);
                ai.bound_object = Some(unit.object_id);
                return;
            }
            Self::Command(ai) => {
                if ai.base.bind_unit_object(unit) {
                    ai.init(definition);
                }
                return;
            }
        };
        base.bind_unit_object(unit);
    }
    pub fn set_unit(&mut self, id: EntityId) {
        match self {
            Self::Base(c) => c.unit_id = Some(id),
            Self::Ground(c) => c.base.unit_id = Some(id),
            Self::Flying(c) => c.base.unit_id = Some(id),
            Self::Boost(c) => c.base.unit_id = Some(id),
            Self::Builder(c) => c.set_unit(id),
            Self::Missile(c) => c.base.unit_id = Some(id),
            Self::Hug(c) => c.base.unit_id = Some(id),
            Self::Suicide(c) => c.base.unit_id = Some(id),
            Self::Logic(c) => c.base.unit_id = Some(id),
            Self::NoAI(c) => c.unit_id = Some(id),
            Self::Command(c) => {
                c.base.unit_id = Some(id);
                if let Some(nested) = &mut c.command_controller {
                    nested.set_unit(id);
                }
            }
            Self::Repair(c) => c.base.unit_id = Some(id),
            Self::Defender(c) => c.base.unit_id = Some(id),
            Self::Miner(c) => c.base.unit_id = Some(id),
            Self::Assembler(c) => c.base.unit_id = Some(id),
            Self::Cargo(c) => c.base.unit_id = Some(id),
            Self::FlyingFollow(c) => {
                c.flying.base.unit_id = Some(id);
                if let Some(fallback) = &mut c.fallback {
                    fallback.base.unit_id = Some(id);
                }
            }
        }
    }
}
pub struct AiRuntime {
    pub controllers: BTreeMap<EntityId, ControllerState>,
    pub queued_commands:
        BTreeMap<(u32, u32), std::rc::Rc<std::cell::RefCell<Vec<crate::entities::UnitRef>>>>,
    pub avoidance: AvoidanceProcess,
    pub control_pathfinder: ControlPathfinder,
    pub groups: Vec<UnitGroup>,
    pub errors: Vec<(EntityId, command_ai::CommandError)>,
    pub(crate) frame_spawns: Vec<Vec2>,
}
impl Default for AiRuntime {
    fn default() -> Self {
        Self {
            controllers: BTreeMap::new(),
            queued_commands: BTreeMap::new(),
            avoidance: AvoidanceProcess::default(),
            control_pathfinder: ControlPathfinder::new(0, 0),
            groups: Vec::new(),
            errors: Vec::new(),
            frame_spawns: Vec::new(),
        }
    }
}
impl AiRuntime {
    pub fn is_logic_controllable(&self, id: EntityId, kind: &UnitControllerKind) -> bool {
        match kind {
            UnitControllerKind::Uninitialized => {
                panic!("Uninitialized unit controller queried before afterSync")
            }
            UnitControllerKind::Player(_)
            | UnitControllerKind::Factory(ControllerFactory::None) => false,
            UnitControllerKind::Command => match self.controllers.get(&id) {
                Some(ControllerState::Command(controller)) => !controller.has_command(),
                _ => true,
            },
            _ => true,
        }
    }
    pub fn command_mut(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        time: f32,
        random: &mut crate::arc::math::Rand,
    ) -> &mut command_ai::CommandAI {
        if !matches!(
            self.controllers.get(&unit.id),
            Some(ControllerState::Command(_))
        ) {
            self.controllers.insert(
                unit.id,
                ControllerState::Command(command_ai::CommandAI::new(
                    AIController::new(unit.id, time, random),
                    definition,
                )),
            );
        }
        unit.controller = UnitControllerKind::Command;
        let ControllerState::Command(controller) = self.controllers.get_mut(&unit.id).unwrap()
        else {
            unreachable!()
        };
        controller.base.bind_unit_object(unit);
        controller
    }
    pub fn logic_mut(
        &mut self,
        unit: &mut Unit,
        processor: crate::world::BuildingRef,
        time: f32,
        random: &mut crate::arc::math::Rand,
    ) -> &mut LogicAI {
        self.logic_mut_optional(unit, Some(processor), time, random)
    }
    pub fn logic_mut_optional(
        &mut self,
        unit: &mut Unit,
        processor: Option<crate::world::BuildingRef>,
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
        unit.controller = UnitControllerKind::Logic(processor.clone());
        let ControllerState::Logic(controller) = self.controllers.get_mut(&unit.id).unwrap() else {
            unreachable!()
        };
        controller.controller = processor;
        controller.control_timer = logic_ai::LOGIC_CONTROL_TIMEOUT;
        controller.base.bind_unit_object(unit);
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
        let size = self.world.resolve_block(&building.block).size;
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
    pub fn target(&self, reference: &WeaponTargetRef) -> WeaponTarget {
        self.target_with_detached(reference, None)
    }
    /// Reads the same selected allocation, including the Unit currently being updated.
    pub fn target_with_detached(
        &self,
        reference: &WeaponTargetRef,
        detached: Option<&Unit>,
    ) -> WeaponTarget {
        reference.view(self.world, self.units, self.combat, detached)
    }
    /// BuildingComp.tileX/Y use the anchor tile even when an even-sized block's
    /// world-space center rounds into the next tile.
    fn target_tile(&self, target: &WeaponTarget, unit: &Unit) -> (i32, i32) {
        if let WeaponTargetRef::Building(reference) = &target.reference {
            let building = self.world.resolve_building_ref_with_detached(
                self.units,
                reference,
                &[],
                &[unit],
                &[],
            );
            (building.tile_x(), building.tile_y())
        } else {
            (
                World::to_tile(target.position.x),
                World::to_tile(target.position.y),
            )
        }
    }
    pub fn target_is_added(&self, reference: &WeaponTargetRef, detached: Option<&Unit>) -> bool {
        reference.is_added(self.world, self.units, self.combat, detached)
    }
    pub fn invalid(
        &self,
        reference: Option<&WeaponTargetRef>,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
    ) -> bool {
        self.invalid_with_detached(reference, team, x, y, range, None)
    }
    pub fn invalid_with_detached(
        &self,
        reference: Option<&WeaponTargetRef>,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        detached: Option<&Unit>,
    ) -> bool {
        let Some(reference) = reference else {
            return true;
        };
        let target = self.target_with_detached(reference, detached);
        (range != f32::MAX
            && !Mathf::within(
                x,
                y,
                target.position.x,
                target.position.y,
                range + target.hit_size / 2.0,
            ))
            || target.team == team
            || (matches!(
                reference,
                WeaponTargetRef::Unit(_) | WeaponTargetRef::Building(_)
            ) && !target.valid)
            || match reference {
                WeaponTargetRef::Unit(reference) => {
                    let unit = self.units.resolve_ref(self.world, reference, detached);
                    !unit.targetable(self.units.unit_type(unit.type_id), team)
                }
                _ => false,
            }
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
    ) -> Option<WeaponTargetRef> {
        self.find_target_with_detached(team, x, y, range, air, ground, target_under_blocks, None)
    }
    pub fn find_target_with_detached(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        air: bool,
        ground: bool,
        target_under_blocks: bool,
        detached: Option<&Unit>,
    ) -> Option<WeaponTargetRef> {
        self.find_target_filtered_with_detached(
            team,
            x,
            y,
            range,
            |unit, _| unit.check_target(air, ground),
            |building| {
                ground
                    && (target_under_blocks
                        || !self.world.resolve_block(&building.block).under_bullets)
            },
            detached,
        )
    }
    pub fn closest_enemy(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        unit_predicate: impl Fn(&Unit, &UnitType) -> bool,
    ) -> Option<WeaponTargetRef> {
        self.closest_enemy_with_detached(team, x, y, range, unit_predicate, None)
    }
    fn closest_enemy_with_detached(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        unit_predicate: impl Fn(&Unit, &UnitType) -> bool,
        detached: Option<&Unit>,
    ) -> Option<WeaponTargetRef> {
        if team == 0 {
            return None;
        }
        let mut result = None;
        let mut distance = 0.0;
        let mut priority = -99999.0;
        for reference in self.units.enemy_units_in_rect(
            self.world,
            team,
            crate::arc::math::Rect::new(x - range, y - range, range * 2.0, range * 2.0),
            detached,
        ) {
            let unit = self.units.resolve_ref(self.world, &reference, detached);
            let definition = self.units.unit_type(unit.type_id);
            if unit.dead
                || !unit_predicate(unit, definition)
                || unit.team == 0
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
                result = Some(WeaponTargetRef::Unit(reference));
                distance = squared;
                priority = definition.target_priority;
            }
        }
        result
    }
    pub fn find_target_filtered(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        unit_predicate: impl Fn(&Unit, &UnitType) -> bool,
        building_predicate: impl Fn(&Building) -> bool,
    ) -> Option<WeaponTargetRef> {
        self.find_target_filtered_with_detached(
            team,
            x,
            y,
            range,
            unit_predicate,
            building_predicate,
            None,
        )
    }
    fn find_target_filtered_with_detached(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        unit_predicate: impl Fn(&Unit, &UnitType) -> bool,
        building_predicate: impl Fn(&Building) -> bool,
        detached: Option<&Unit>,
    ) -> Option<WeaponTargetRef> {
        if team == 0 {
            return None;
        }
        let result = self.closest_enemy_with_detached(team, x, y, range, unit_predicate, detached);
        if result.is_some() {
            return result;
        }
        self.world
            .block_indexer
            .find_enemy_tile(
                self.world,
                team,
                x,
                y,
                range,
                self.state.rules.core_capture,
                |building| self.world.resolve_block(&building.block).priority,
                building_predicate,
                |building| self.building_discovered(building, team),
                None,
            )
            .map(|id| WeaponTargetRef::Building(self.world.buildings[&id].object_ref()))
    }
    pub fn closest_ally(
        &self,
        unit: &Unit,
        range: f32,
        predicate: impl Fn(&Unit) -> bool,
        cost: impl Fn(&Unit) -> f32,
    ) -> Option<crate::entities::UnitRef> {
        let mut result = None;
        let mut minimum = 0.0;
        for reference in self.units.units_in_rect_with(
            self.world,
            Some(unit.team),
            crate::arc::math::Rect::new(unit.x - range, unit.y - range, range * 2.0, range * 2.0),
            Some(unit),
        ) {
            let other = self.units.resolve_ref(self.world, &reference, Some(unit));
            if !other.within(unit.x, unit.y, range + other.hit_size / 2.0)
                || !other.is_valid()
                || !predicate(other)
            {
                continue;
            }
            let score = cost(other);
            if result.is_none() || score < minimum {
                result = Some(reference);
                minimum = score;
            }
        }
        result
    }
    pub fn closest_enemy_core(&self, unit: &Unit) -> Option<&Building> {
        self.state
            .teams
            .closest_enemy_core(unit.x, unit.y, unit.team, self.world, self.units)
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
    ) -> Option<WeaponTargetRef> {
        if team == 0 {
            return None;
        }
        let candidates = if enemy {
            self.world
                .block_indexer
                .enemy_flagged(team, flag, self.state)
        } else {
            self.world.block_indexer.flagged(team, flag).to_vec()
        };
        candidates
            .into_iter()
            .map(|id| &self.world.buildings[&id])
            .filter(|building| {
                let block = self.world.resolve_block(&building.block);
                !active
                    || ((building.items.as_ref().is_some_and(|items| items.any())
                        || building_status(self.world, self.units, building, self.state)
                            != BlockStatus::NoInput)
                        && block.targetable)
            })
            .min_by(|a, b| Mathf::dst2(x, y, a.x, a.y).total_cmp(&Mathf::dst2(x, y, b.x, b.y)))
            .map(|building| WeaponTargetRef::Building(building.object_ref()))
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

pub(crate) fn building_status(
    world: &World,
    units: &UnitWorld,
    building: &Building,
    state: &GameState,
) -> BlockStatus {
    if world
        .logistics
        .definitions
        .get(&building.block.object_id())
        .is_some_and(|block| {
            matches!(
                &*block.borrow(),
                crate::world::blocks::distribution::runtime::LogisticsBlock::Battery(_)
            )
        })
    {
        return crate::world::blocks::power::Battery::status(building);
    }
    if let Some(status) =
        crate::world::blocks::defense::runtime::DefenseRuntime::build_turret_status(
            world, units, building, state.tick,
        )
    {
        return status;
    }
    if let Some(status) = world.defense.repair_turret_status(building, state.tick) {
        return status;
    }
    if let Some(status) =
        crate::world::blocks::distribution::runtime::LogisticsRuntime::beam_node_status(
            world, building,
        )
    {
        return status;
    }
    match crate::world::blocks::production::runtime::ProductionRuntime::building_status(
        world,
        building,
        state.tick,
        &state.env_attrs,
    ) {
        Some(status) => status,
        None => building.status(state.tick, true, true),
    }
}
