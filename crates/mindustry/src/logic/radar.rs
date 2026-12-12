// Source: core/src/mindustry/logic/LExecutor.java, RadarI
// Source: core/src/mindustry/logic/RadarTarget.java, attacker
// Source: core/src/mindustry/entities/comp/UnitComp.java, canShoot
use super::{LogicAccess, LogicObject, RadarSort, RadarTarget, VarRef, radar_target::RadarUnit};
use crate::{
    TeamId,
    ai::types::{ControllerState, logic_ai::ExecutionCache},
    arc::{math::Rect, util::Interval},
    core::World,
    entities::{
        CombatWorld, Unit, UnitWorld, unit_ref::UnitRef, units::unit_controller::UnitControllerKind,
    },
    game::GameState,
    world::blocks::logic::runtime::{LogicDefinition, LogicRuntime},
};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_INSTRUCTION: AtomicU64 = AtomicU64::new(0);
pub(super) fn next_instruction_identity() -> u64 {
    NEXT_INSTRUCTION.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug)]
pub struct RadarInstruction {
    pub identity: u64,
    pub targets: [RadarTarget; 3],
    pub sort: RadarSort,
    pub radar: VarRef,
    pub order: VarRef,
    pub output: VarRef,
    timer: Interval,
    last_source: Option<LogicObject>,
    last_target: Option<UnitRef>,
}
impl RadarInstruction {
    /// Borrow the original cached objects for the canonical retained-object graph.
    pub(crate) fn retained_cache(&self) -> (Option<&LogicObject>, Option<&UnitRef>) {
        (self.last_source.as_ref(), self.last_target.as_ref())
    }
    pub fn new(
        targets: [RadarTarget; 3],
        sort: RadarSort,
        radar: VarRef,
        order: VarRef,
        output: VarRef,
    ) -> Self {
        Self {
            identity: next_instruction_identity(),
            targets,
            sort,
            radar,
            order,
            output,
            timer: Interval::default(),
            last_source: None,
            last_target: None,
        }
    }
    pub fn run(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &CombatWorld,
        runtime: &LogicRuntime,
        state: &GameState,
        bound: Option<&UnitRef>,
        access: LogicAccess,
    ) {
        let source = self.radar.borrow().obj().cloned();
        let origin = match &source {
            Some(LogicObject::Building(reference)) => {
                let building = world.resolve_building_ref(units, reference, None);
                let block = world.resolve_block(&building.block);
                let processor_range = runtime
                    .definitions
                    .get(&building.block.object_id())
                    .and_then(|definition| match &*definition.borrow() {
                        LogicDefinition::Processor(config) => Some(config.range),
                        _ => None,
                    });
                let range = processor_range
                    .or_else(|| building_range(world, units, combat, reference));
                range
                    .filter(|_| {
                        (access.privileged || building.team == access.team)
                            && (!block.privileged || access.privileged)
                    })
                    .map(|range| (building.x, building.y, building.team, range, None))
            }
            Some(LogicObject::Unit(reference)) if bound == Some(reference) => {
                let unit = units.resolve_ref(world, reference, None);
                if unit.is_valid()
                    && (access.privileged || unit.team == access.team)
                    && units.is_logic_controllable_ref(world, reference, None)
                {
                    let (x, y, team, range) = (
                        unit.x,
                        unit.y,
                        unit.team,
                        units.resolve_unit_type(unit.type_ref()).max_range,
                    );
                    let was_logic = matches!(&unit.controller, UnitControllerKind::Logic(_));
                    units.logic_mut_ref(world, reference, access.processor.clone());
                    if !was_logic {
                        let unit = units.resolve_ref_mut(world, reference, None);
                        unit.mine_tile = None;
                        unit.clear_building();
                    }
                    Some((x, y, team, range, Some(reference.clone())))
                } else {
                    None
                }
            }
            _ => None,
        };
        let Some((x, y, team, range, ai_unit)) = origin else {
            self.output.borrow_mut().setobj(None);
            return;
        };
        let refresh = if let Some(reference) = ai_unit.as_ref() {
            let ControllerState::Logic(ai) = units.controller_ref_mut(world, reference, None).unwrap() else {
                unreachable!()
            };
            ai.check_target_timer(self.identity)
        } else {
            self.timer.get_first(30.0, world.time) || self.last_source != source
        };
        let targeted = if refresh {
            let enemies = self.targets.contains(&RadarTarget::Enemy);
            let allies = self.targets.contains(&RadarTarget::Ally);
            let teams = if enemies {
                state
                    .teams
                    .present
                    .iter()
                    .copied()
                    .filter(|other| *other != team)
                    .collect::<Vec<_>>()
            } else if !allies {
                state.teams.present.clone()
            } else {
                vec![team]
            };
            let direction = if self.order.borrow().bool() {
                1.0
            } else {
                -1.0
            };
            let mut best = None;
            let mut best_value = 0.0;
            for searched_team in teams {
                for reference in units.units_in_rect(
                    world,
                    Some(searched_team),
                    Rect::new(x - range, y - range, range * 2.0, range * 2.0),
                ) {
                    let unit = units.resolve_ref(world, &reference, None);
                    let unit_type = units.resolve_unit_type(unit.type_ref());
                    if !unit.within(x, y, range)
                        || !unit.targetable(unit_type, searched_team)
                        || matches!(&source,Some(LogicObject::Unit(current)) if *current==reference)
                    {
                        continue;
                    }
                    let sensed = RadarUnitView {
                        unit,
                        can_boost: unit_type.can_boost,
                        boss: &units.boss_status,
                    };
                    if !self.targets.iter().all(|target| target.test(team, &sensed)) {
                        continue;
                    }
                    let value = self.sort.value(x, y, &sensed) * direction;
                    if value > best_value || best.is_none() {
                        best_value = value;
                        best = Some(reference);
                    }
                }
            }
            if let Some(reference) = ai_unit.as_ref() {
                let ControllerState::Logic(ai) = units.controller_ref_mut(world, reference, None).unwrap() else {
                    unreachable!()
                };
                ai.execution_cache
                    .insert(self.identity, ExecutionCache::Radar(best.clone()));
            }
            self.last_source = source;
            self.last_target = best.clone();
            best
        } else if let Some(reference) = ai_unit.as_ref() {
            let ControllerState::Logic(ai) = units.controller_ref(world, reference).unwrap() else {
                unreachable!()
            };
            match ai.execution_cache.get(&self.identity) {
                Some(ExecutionCache::Radar(target)) => target.clone(),
                None => None,
                Some(ExecutionCache::Locate(_)) => {
                    unreachable!("instruction identity has one cache type")
                }
            }
        } else {
            self.last_target.clone()
        };
        self.output
            .borrow_mut()
            .setobj(targeted.map(LogicObject::Unit));
    }
}

/// Ranged state stays with the referenced original building when it leaves the world.
pub(crate) fn building_range(
    world: &World,
    units: &UnitWorld,
    combat: &CombatWorld,
    reference: &crate::world::BuildingRef,
) -> Option<f32> {
    use crate::world::blocks::defense::runtime::{DefenseBlock, DefenseState};

    let building = world.resolve_building_ref(units, reference, None);
    let payload = world.building_ref_parts(units).find_payload(reference);
    if let Some(config) = world.defense.turrets.blocks.get(&building.block.object_id()) {
        let state = match payload {
            Some(payload) => payload.defense.as_ref().unwrap().turret.as_ref().unwrap(),
            None => &world.defense.turrets.states[&building.id],
        };
        return Some(state.range(&config.borrow(), building, &combat.bullet_types));
    }
    if let Some(definition) = world.defense.blocks.get(&building.block.object_id()) {
        if let DefenseBlock::Force(config) = &*definition.borrow() {
            let state = match payload {
                Some(payload) => payload.defense.as_ref().unwrap().defense.as_ref().unwrap(),
                None => &world.defense.states[&building.id],
            };
            let DefenseState::Force { phase_heat, radscl, .. } = state else {
                unreachable!()
            };
            return Some((config.radius + phase_heat * config.phase_radius_boost) * radscl);
        }
    }
    world.defense.range(building, &combat.bullet_types)
}

struct RadarUnitView<'a> {
    unit: &'a Unit,
    can_boost: bool,
    boss: &'a crate::type_::StatusEffectRef,
}
impl RadarUnit for RadarUnitView<'_> {
    fn team(&self) -> TeamId {
        self.unit.team
    }
    fn is_player(&self) -> bool {
        self.unit.is_player()
    }
    fn can_shoot(&self) -> bool {
        self.unit.can_shoot() && !(self.can_boost && self.unit.is_flying())
    }
    fn is_flying(&self) -> bool {
        self.unit.is_flying()
    }
    fn is_boss(&self) -> bool {
        self.unit.is_boss(self.boss)
    }
    fn is_grounded(&self) -> bool {
        self.unit.is_grounded()
    }
    fn x(&self) -> f32 {
        self.unit.x
    }
    fn y(&self) -> f32 {
        self.unit.y
    }
    fn health(&self) -> f32 {
        self.unit.health
    }
    fn shield(&self) -> f32 {
        self.unit.shield_comp.shield
    }
    fn armor(&self) -> f32 {
        self.unit.shield_comp.armor
    }
    fn max_health(&self) -> f32 {
        self.unit.max_health
    }
}
