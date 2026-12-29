// Source: core/src/mindustry/ai/RtsAI.java
use super::{
    ControlPathGrid, WorldPathfinder,
    base_builder_ai::{core_unit_type, is_core_build, spawn_core_unit},
    types::{AiContext, AiRuntime, ControllerState, command_target::CommandTarget},
};
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::{
        graphics::Color,
        math::{Mathf, Rand, Rect, Vec2, geom::Intersector},
        structs::{ObjectMap, ObjectSet},
        util::{Interval, strings},
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, UnitWorld, comp::world_label_comp::WorldLabel, unit_ref::UnitRef,
        units::UnitControllerKind, world_labels::WorldLabelUi,
    },
    game::{FogControl, GameState},
    graphics::{DrawList, FontKind, Layer, draw::align},
    type_::UnitEntityKind,
    world::{Building, BuildingRef, building_ref::BuildingRefParts, meta::BlockFlag},
};
use std::collections::HashSet;

pub struct RtsContext<'a> {
    pub state: &'a GameState,
    pub paths: &'a WorldPathfinder,
    pub combat: &'a CombatWorld,
    pub fog: &'a FogControl,
    pub spawns: &'a [TilePosition],
    pub delta: f32,
}
impl RtsContext<'_> {
    fn ai<'a>(&'a self, world: &'a World, units: &'a UnitWorld) -> AiContext<'a> {
        AiContext {
            world,
            units,
            state: self.state,
            paths: self.paths,
            combat: self.combat,
            fog: self.fog,
            spawns: self.spawns,
            avoidance: units.ai.avoidance.visible_avoidance(),
            time: world.time,
            delta: self.delta,
        }
    }
}

// Static in RtsAI: the most recent target search supplies one set of
// weights to every team, and keys retain the original Building objects.
#[derive(Default)]
pub(super) struct RtsWeights {
    values: ObjectMap<BuildingRef, f32>,
    debug: bool,
}

impl AiRuntime {
    pub fn draw_rts_weights(&self, world: &World, units: &UnitWorld, draw: &mut DrawList) {
        if !self.rts_weights.debug {
            return;
        }
        let (z, color, markup) = (draw.z, draw.color, draw.text_markup);
        draw.z = Layer::OVERLAY_UI;
        draw.color = Color::WHITE;
        draw.text_markup = true;
        for (reference, weight) in &self.rts_weights.values {
            let building = world.resolve_building_ref(units, reference, None);
            draw.text(
                format!("[sky]{}", strings::fixed(*weight.unwrap(), 2)),
                [building.x, building.y],
                0.5,
                0.0,
                align::CENTER,
                FontKind::Outline,
            );
        }
        draw.z = z;
        draw.color = color;
        draw.text_markup = markup;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RtsError {
    RangedBlockUnavailable(ContentId),
    TurretRuntimeUnavailable(ContentId),
}
impl std::fmt::Display for RtsError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RangedBlockUnavailable(id) => {
                write!(out, "RtsAI requires Ranged building runtime for block {id}")
            }
            Self::TurretRuntimeUnavailable(id) => {
                write!(out, "RtsAI requires Turret building runtime for block {id}")
            }
        }
    }
}
impl std::error::Error for RtsError {}

#[derive(Debug)]
pub struct RtsAI {
    pub team: TeamId,
    timer: Interval,
    damaged_set: ObjectSet<BuildingRef>,
    damaged: Vec<BuildingRef>,
    assigned_targets: HashSet<EntityId>,
    invalid_targets: HashSet<TilePosition>,
    used: HashSet<EntityId>,
    pub debug: bool,
}
impl RtsAI {
    pub fn new(team: TeamId, time: f32, random: &mut Rand, debug: bool) -> Self {
        let mut timer = Interval::new(10);
        timer.reset(0, random.random_max(120.0), time);
        Self {
            team,
            timer,
            damaged_set: ObjectSet::new(),
            damaged: Vec::new(),
            assigned_targets: HashSet::new(),
            invalid_targets: HashSet::new(),
            used: HashSet::new(),
            debug,
        }
    }

    pub fn register_build_damage(events: &crate::core::simulation_events::SimulationEventBus) {
        use crate::{
            arc::events::EventListener, core::simulation_events::SimulationEvents,
            game::event_type::BuildDamageEvent,
        };
        events.on(&EventListener::<SimulationEvents, BuildDamageEvent>::new(
            |_, context, event| {
                let reference = event.build.as_ref().unwrap();
                let team = context.building(reference).team;
                if let Some(ai) = context
                    .state
                    .teams
                    .get(team)
                    .and_then(|data| data.rts_ai.as_ref())
                {
                    ai.borrow_mut()
                        .build_damaged(reference.clone(), context.state);
                }
                Ok(())
            },
        ));
    }

    pub fn build_damaged(&mut self, handle: BuildingRef, state: &GameState) {
        if state.rules.teams.get(self.team).rts_ai {
            self.damaged_set.add(handle);
        }
    }

    pub fn update(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        combat: &CombatWorld,
        delta: f32,
    ) -> std::io::Result<()> {
        if self.timer.get(0, 120.0, world.time) {
            let rts = RtsContext {
                state: frame.state,
                paths: frame.paths,
                combat,
                fog: frame.fog,
                spawns: frame.spawner.get_spawns(),
                delta,
            };
            self.assign_squads(world, units, &rts)
                .map_err(std::io::Error::other)?;
            let state = &*frame.state;
            let data = state.teams.get(self.team).unwrap();
            if state.rules.teams.get(self.team).ai_core_spawn
                && self.timer.get(1, 420.0, world.time)
                && data.has_core()
            {
                let unit_type = core_unit_type(world, units, &data.cores[0]);
                if data.count_type(unit_type) < data.cores.len() as i32 {
                    spawn_core_unit(world, units, frame, self.team, unit_type)?;
                }
            }
        }
        Ok(())
    }

    fn assign_squads(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        frame: &RtsContext<'_>,
    ) -> Result<(), RtsError> {
        let state = frame.state;
        self.assigned_targets.clear();
        self.used.clear();
        self.damaged.extend(self.damaged_set.iter().cloned());
        self.damaged_set.clear();
        let mut did_defend = false;
        for reference in &state.teams.get(self.team).unwrap().units {
            let unit = units.resolve_ref(world, reference, None);
            if !self.used.insert(unit.id) {
                continue;
            }
            let context = frame.ai(world, units);
            let Some(controller) = command_controller(world, units, reference) else {
                continue;
            };
            if controller.has_command()
                || controller.is_attacking(unit, units.unit_type(unit.type_id), &context)
            {
                continue;
            }
            let radius = 60.0 + unit.hit_size * 1.5;
            let unflagged = unit.flag == 0.0;
            let mut squad = vec![reference.clone()];
            let mut stack = vec![reference.clone()];
            while let Some(next) = stack.pop() {
                let unit = units.resolve_ref(world, &next, None);
                let nearby = units.units_in_rect(
                    world,
                    Some(self.team),
                    Rect::new(unit.x - radius / 2.0, unit.y - radius / 2.0, radius, radius),
                );
                for other in nearby {
                    let unit = units.resolve_ref(world, &other, None);
                    if let Some(controller) = command_controller(world, units, &other) {
                        if !controller.has_command()
                            && (unit.flag == 0.0) == unflagged
                            && self.used.insert(unit.id)
                        {
                            squad.push(other.clone());
                            stack.push(other);
                        }
                    }
                }
            }
            if self.handle_squad(&squad, !did_defend, world, units, frame)? {
                did_defend = true;
            }
        }
        self.damaged.clear();
        Ok(())
    }

    fn handle_squad(
        &mut self,
        squad: &[UnitRef],
        _no_defenders: bool,
        world: &mut World,
        units: &mut UnitWorld,
        frame: &RtsContext<'_>,
    ) -> Result<bool, RtsError> {
        let (state, paths, combat) = (frame.state, frame.paths, frame.combat);
        if squad.is_empty() {
            return Ok(false);
        }
        let first = units.resolve_ref(world, &squad[0], None);
        let naval = matches!(
            first.entity_kind,
            UnitEntityKind::WaterMove | UnitEntityKind::WaterCrawl
        );
        let (unflagged, air) = (first.flag == 0.0, first.is_flying());
        let (mut health, mut dps, mut x, mut y) = (0.0, 0.0, 0.0, 0.0);
        let (mut target_air, mut target_ground) = (true, true);
        for reference in squad {
            let unit = units.resolve_ref(world, reference, None);
            let definition = units.unit_type(unit.type_id);
            target_air &= definition.target_air;
            target_ground &= definition.target_ground;
            x += unit.x;
            y += unit.y;
            health += unit.health;
            dps += definition.dps_estimate.get();
        }
        x /= squad.len() as f32;
        y /= squad.len() as f32;
        let flags = i32::from(WorldLabel::FLAG_BACKGROUND | WorldLabel::FLAG_AUTOSCALE);
        if self.debug {
            WorldLabelUi::show_anonymous(
                world,
                &format!("Squad: {}", squad.len()),
                2.0,
                x,
                y,
                flags,
            );
        }
        let mut defend = None;
        let mut defending_core = false;
        if !self.damaged.is_empty() && !naval {
            let best = self
                .damaged
                .iter()
                // Seq.min(Floatf) replaces its candidate on equality.
                .rev()
                .min_by(|a, b| {
                    let cost = |handle: &BuildingRef| {
                        let building = resolve_building(world, units, handle);
                        if is_core_build(world, building) {
                            -999999.0
                        } else {
                            Mathf::dst(building.x, building.y, x, y)
                        }
                    };
                    float_compare(cost(a), cost(b))
                })
                .unwrap();
            let building = resolve_building(world, units, best);
            let core = is_core_build(world, building);
            if core
                || squad.len() as i32 >= state.rules.teams.get(self.team).rts_min_squad
                || !unflagged
                || Mathf::dst2(building.x, building.y, x, y) < 1000.0 * 1000.0
            {
                let point = Vec2::new(building.x, building.y);
                defend = Some(point);
                defending_core = core;
                if self.debug {
                    let distance = Mathf::dst(point.x, point.y, x, y) as i32;
                    WorldLabelUi::show_anonymous(
                        world,
                        &format!("Defend, dst = {distance}"),
                        8.0,
                        point.x,
                        point.y,
                        flags,
                    );
                }
            }
        }
        let mut defend_position = None;
        let mut defend_target = None;
        if let Some(position) = defend {
            let context = frame.ai(world, units);
            if let Some(target) =
                context.closest_enemy(self.team, position.x, position.y, 350.0, |unit, _| {
                    unit.check_target(target_air, target_ground)
                })
            {
                defend_position = Some(context.target(&target).position);
                defend_target = Some(CommandTarget::from_target(&target));
            } else {
                let mut distance = f32::MAX;
                for id in world
                    .block_indexer
                    .enemy_flagged(self.team, BlockFlag::Turret, state)
                {
                    let building = &world.buildings[&id];
                    let range = world
                        .defense
                        .range(building, &combat.bullet_types)
                        .ok_or(RtsError::RangedBlockUnavailable(building.block.id()))?;
                    let d = Mathf::dst2(building.x, building.y, position.x, position.y);
                    if d < range * range && d < distance {
                        distance = d;
                        defend_target = Some(CommandTarget::Building(building.reference.clone()));
                    }
                }
            }
        }
        let any_defend = defend_position.is_some() || defend_target.is_some();
        self.invalid_targets.clear();
        for reference in squad {
            if let Some(controller) = command_controller(world, units, reference) {
                self.invalid_targets
                    .extend(controller.unreachable_buildings.iter().copied());
            }
        }
        let target = if any_defend {
            None
        } else {
            self.find_target(
                x,
                y,
                squad.len() as i32,
                dps,
                health,
                unflagged,
                air,
                naval,
                world,
                units,
                state,
                combat,
            )?
            .map(|id| CommandTarget::Building(world.buildings[&id].reference.clone()))
        };
        if target.is_some() || any_defend {
            for reference in squad {
                let Some(controller) = command_controller(world, units, reference) else {
                    continue;
                };
                let unit = units.resolve_ref(world, reference, None);
                if controller.has_command() || unit.parent_segment.is_some() {
                    continue;
                }
                let mut controller = units.take_controller_ref(world, reference).unwrap();
                let ControllerState::Command(command) = controller.as_mut() else {
                    unreachable!()
                };
                let unit = units.resolve_ref(world, reference, None);
                let definition = units.unit_type(unit.type_id);
                if let Some(position) = defend_position.filter(|position| {
                    let (tx, ty) = (World::to_tile(position.x), World::to_tile(position.y));
                    definition.flying
                        || world.tile(tx, ty).is_none()
                        || ControlPathGrid::for_unit(
                            world,
                            &state.rules,
                            &paths.pathfinder.tiles,
                            unit,
                            definition,
                        )
                        .raw_cost(tx + ty * world.width())
                            != super::pathfinder::IMPASSABLE
                }) {
                    command.command_position_world(
                        position,
                        true,
                        unit,
                        world,
                        &world.unit_commands,
                    );
                } else {
                    command.command_target(
                        defend_target.as_ref().or(target.as_ref()).unwrap().clone(),
                        defend_target.is_some(),
                    );
                }
                if !defending_core {
                    units.resolve_ref_mut(world, reference, None).flag = 1.0;
                }
                units.put_controller_ref(world, reference, controller);
            }
        }
        Ok(any_defend)
    }

    fn find_target(
        &mut self,
        x: f32,
        y: f32,
        total: i32,
        dps: f32,
        health: f32,
        check_weight: bool,
        air: bool,
        naval: bool,
        world: &mut World,
        units: &mut UnitWorld,
        state: &GameState,
        combat: &CombatWorld,
    ) -> Result<Option<EntityId>, RtsError> {
        let rules = state.rules.teams.get(self.team);
        if total < rules.rts_min_squad {
            return Ok(None);
        }
        let mut targets = Vec::new();
        let flags: &[BlockFlag] = if naval {
            &[BlockFlag::Core]
        } else {
            &[
                BlockFlag::Generator,
                BlockFlag::Factory,
                BlockFlag::Core,
                BlockFlag::Battery,
                BlockFlag::Drill,
            ]
        };
        for &flag in flags {
            targets.extend(world.block_indexer.enemy_flagged(self.team, flag, state));
        }
        targets.retain(|id| {
            !self.assigned_targets.contains(id)
                && !self.invalid_targets.contains(&world.buildings[id].tile)
        });
        if targets.is_empty() {
            return Ok(None);
        }
        units.ai.rts_weights.values.clear();
        units.ai.rts_weights.debug = self.debug;
        // Arc Seq.shuffle draws even for the final single-element range.
        for i in (0..targets.len()).rev() {
            let j = world.rng.random_int_max(i as i32) as usize;
            targets.swap(i, j);
        }
        targets.truncate(15);
        for &id in &targets {
            let target = &world.buildings[&id];
            let value = self.estimate_stats(
                Vec2::new(x, y),
                Vec2::new(target.x, target.y),
                dps,
                health,
                air,
                world,
                units,
                state,
                combat,
            )?;
            units
                .ai
                .rts_weights
                .values
                .put(world.buildings[&id].reference.clone(), value);
        }
        let weight = |building: &Building| {
            *units.ai.rts_weights.values.get(&building.reference).unwrap()
        };
        let &result = targets
            .iter()
            .min_by(|a, b| {
                let first = &world.buildings[a];
                let second = &world.buildings[b];
                float_compare(
                    (1.0 - weight(first)) + Mathf::dst(first.x, first.y, x, y) / 10000.0,
                    (1.0 - weight(second)) + Mathf::dst(second.x, second.y, x, y) / 10000.0,
                )
                .then_with(|| {
                    float_compare(
                        Mathf::dst2(first.x, first.y, x, y),
                        Mathf::dst2(second.x, second.y, x, y),
                    )
                })
            })
            .unwrap();
        if check_weight
            && weight(&world.buildings[&result]) < rules.rts_min_weight
            && total < rules.rts_max_squad
            && total < units.unit_payload_cap(state, self.team)
        {
            return Ok(None);
        }
        self.assigned_targets.insert(result);
        Ok(Some(result))
    }

    pub fn estimate_stats(
        &self,
        from: Vec2,
        to: Vec2,
        self_dps: f32,
        self_health: f32,
        air: bool,
        world: &mut World,
        units: &UnitWorld,
        state: &GameState,
        combat: &CombatWorld,
    ) -> Result<f32, RtsError> {
        let (mut health, mut dps) = (0.0, 0.0);
        for id in world
            .block_indexer
            .enemy_flagged(self.team, BlockFlag::Turret, state)
        {
            let building = &world.buildings[&id];
            if !is_turret(world.resolve_block(&building.block).subclass.as_deref()) {
                continue;
            }
            let config = world
                .defense
                .turrets
                .blocks
                .get(&building.block.object_id())
                .ok_or(RtsError::TurretRuntimeUnavailable(building.block.id()))?;
            let targets = {
                let config = config.borrow();
                config.target_air && air || config.target_ground && !air
            };
            let range = world
                .defense
                .turrets
                .range(building, &combat.bullet_types)
                .unwrap();
            if targets
                && Intersector::distance_segment_point(from, to, Vec2::new(building.x, building.y))
                    <= range + 50.0
            {
                health += building.health;
                dps += world
                    .defense
                    .turrets
                    .estimate_dps(
                        building,
                        combat,
                        state.rules.teams.get(building.team).cheat,
                        &|unit| unit_dps(units, combat, unit),
                    )
                    .unwrap();
            }
        }
        let mut area = Rect::new(from.x, from.y, to.x - from.x, to.y - from.y);
        area.normalize().grow(280.0);
        for reference in units.enemy_units_in_rect(world, self.team, area, None) {
            let unit = units.resolve_ref(world, &reference, None);
            let definition = units.unit_type(unit.type_id);
            if Intersector::distance_segment_point(from, to, Vec2::new(unit.x, unit.y))
                <= definition.max_range + 50.0
            {
                health += unit.health;
                dps += definition.dps_estimate.get();
            }
        }
        let other_time = if Mathf::zero_tolerance(self_dps, 0.001) {
            f32::INFINITY
        } else {
            health / self_dps
        };
        let self_time = if Mathf::zero(dps) {
            f32::INFINITY
        } else {
            self_health / dps
        };
        if other_time.is_infinite() || Mathf::zero(self_time) {
            return Ok(0.0);
        }
        if self_time.is_infinite() || Mathf::zero(other_time) {
            return Ok(100000.0);
        }
        Ok(self_time / other_time)
    }
}

fn unit_dps(units: &UnitWorld, combat: &CombatWorld, id: ContentId) -> f32 {
    units
        .unit_type(id)
        .estimate_dps(&combat.bullet_types, &|id| unit_dps(units, combat, id))
}
fn resolve_building<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
) -> &'a Building {
    BuildingRefParts {
        buildings: &world.buildings,
        retired_buildings: &world.retired_buildings,
        payloads: &world.payloads.states,
        units: &units.units,
        block_units: &units.block_units,
        retired_units: &units.retired_units,
    }
    .resolve(reference, &[], &[], &[])
}
fn command_controller<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &UnitRef,
) -> Option<&'a super::types::command_ai::CommandAI> {
    let unit = units.resolve_ref(world, reference, None);
    if unit.controller == UnitControllerKind::Command {
        let ControllerState::Command(controller) = units.controller_ref(world, reference).unwrap()
        else {
            unreachable!()
        };
        Some(controller)
    } else {
        None
    }
}
fn is_turret(class: Option<&str>) -> bool {
    matches!(
        class,
        Some(
            "Turret"
                | "ItemTurret"
                | "LiquidTurret"
                | "PowerTurret"
                | "LaserTurret"
                | "ContinuousTurret"
                | "ContinuousLiquidTurret"
                | "PayloadAmmoTurret"
        )
    )
}
fn float_compare(a: f32, b: f32) -> std::cmp::Ordering {
    if a < b {
        return std::cmp::Ordering::Less;
    }
    if a > b {
        return std::cmp::Ordering::Greater;
    }
    let bits = |x: f32| {
        if x.is_nan() {
            0x7fc0_0000_i32
        } else {
            x.to_bits() as i32
        }
    };
    bits(a).cmp(&bits(b))
}
