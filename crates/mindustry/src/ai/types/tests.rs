use super::*;
use crate::{
    arc::math::{Rand, Rect},
    core::Logic,
    game::{
        team::{CRUX, SHARDED},
        teams::BlockPlan,
    },
    io::type_io::Object,
    type_::{ControllerSelection, UnitEntityKind},
    world::{Block, BlockClass, BlockStore},
};
use builder_ai::{BuilderEnvironment, BuilderFallback};

fn simulation() -> Logic {
    let mut blocks = BlockStore::new();
    blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
    blocks.declare(Block::new(1, "processor"), BlockClass::Block);
    Logic::new(World::new(blocks, 0, 0), Vec::new(), 2)
}

fn view(logic: &Logic) -> AiContext<'_> {
    AiContext {
        world: &logic.world,
        state: &logic.state,
        units: &logic.units,
        combat: &logic.combat,
        paths: &logic.pathfinder,
        fog: &logic.fog,
        avoidance: None,
        spawns: &[],
        time: 120.0,
        delta: 1.0,
    }
}

#[test]
fn builder_factory_initializes_team_period_and_preserves_fallback() {
    let mut state = GameState::default();
    state.rules.waves = true;
    state.rules.teams.get_mut(CRUX).build_ai = true;
    let mut definition = UnitType::new(0, "builder");
    definition.controller = ControllerSelection::Always(ControllerFactory::Builder {
        always_flee: true,
        flee_range: 500.0,
        only_assist: false,
    });
    let mut unit = Unit::new_loaded(3, &definition, CRUX, UnitEntityKind::Unit);
    let mut rng = Rand::new(10);
    let ControllerState::Builder(mut builder) =
        AiRuntime::loaded_controller(&mut unit, &definition, &state.rules, 0.0, &mut rng).unwrap()
    else {
        panic!("the core unit must own a BuilderAI")
    };
    assert_eq!(builder.base.bound_object, Some(unit.object_id));
    assert_eq!(builder.rebuild_period, 10.0);
    assert_eq!(builder.flee_range, 500.0);
    assert!(builder.always_flee);
    assert!(BuilderAI::needs_ground_field(
        Some(&builder),
        &unit,
        &definition,
        &state
    ));
    let Some(BuilderFallback::Ground(ground)) =
        builder.prepare_fallback(&unit, &definition, &state, 0.0, &mut rng)
    else {
        panic!("ground wave unit must use GroundAI")
    };
    ground.stuck_time = 17.0;
    state.rules.teams.get_mut(CRUX).rts_ai = true;
    assert!(
        builder
            .prepare_fallback(&unit, &definition, &state, 1.0, &mut rng)
            .is_none()
    );
    state.rules.teams.get_mut(CRUX).prebuild_ai = true;
    assert!(
        matches!(builder.prepare_fallback(&unit, &definition, &state, 2.0, &mut rng),
        Some(BuilderFallback::Ground(ground)) if ground.stuck_time == 17.0)
    );
    let mut fresh = BuilderAI::new(AIController::new(3, 2.0, &mut rng), false, 370.0, false);
    assert!(matches!(
        fresh.prepare_fallback(&unit, &definition, &state, 2.0, &mut rng),
        Some(BuilderFallback::Prebuild(_))
    ));
}

#[test]
fn hold_position_rebuilds_first_reachable_plan_and_rotates_it_to_tail() {
    let logic = simulation();
    let mut definition = UnitType::new(0, "poly");
    definition.flying = true;
    definition.build_speed = 1.0;
    definition.build_range = 50.0;
    let mut unit = Unit::new_loaded(3, &definition, SHARDED, UnitEntityKind::Unit);
    let block = logic.world.block_ref(1);
    let plans = &logic.state.teams.get(SHARDED).unwrap().plans;
    for x in [10, 2, 4] {
        plans
            .borrow_mut()
            .push_back(BlockPlan::new(x, 0, 1, block.clone(), Object::Null).into());
    }
    let mut builder = BuilderAI::new(
        AIController::new(3, 0.0, &mut Rand::new(0)),
        false,
        370.0,
        false,
    );
    let environment = BuilderEnvironment {
        players: &logic.players,
        valid_place: &|_, _, x, _, _| {
            assert_eq!(x, 2);
            true
        },
    };
    builder.update_movement(&mut unit, &definition, &view(&logic), &environment, true);
    assert_eq!(unit.build_plan().unwrap().x, 2);
    let plans = plans.borrow();
    assert_eq!(
        plans.iter().map(|plan| plan.borrow().x).collect::<Vec<_>>(),
        [10, 4, 2]
    );
    assert!(builder.last_plan.as_ref().unwrap().ptr_eq(&plans[2]));
}

#[test]
fn defender_skips_privileged_logic_and_child_segments() {
    let mut logic = simulation();
    let mut rng = Rand::new(0);
    let defender = DefenderAI::new(AIController::new(1, 0.0, &mut rng));
    let definition = UnitType::new(0, "defender");
    let unit = Unit::new_loaded(1, &definition, SHARDED, UnitEntityKind::Unit);
    let ally = UnitType::new(1, "ally");
    let mut target = Unit::new_loaded(2, &ally, SHARDED, UnitEntityKind::Unit);
    target.added = true;
    let processor = Building::new(logic.world.block(1), SHARDED, (0, 0), 0);
    logic
        .units
        .ai
        .logic_mut(&mut target, processor.object_ref(), 0.0, &mut rng);
    logic.world.buildings.insert(processor.id, processor);
    logic.units.unit_types.insert(1, ally.into());
    logic.units.unit_group.add(target.unit_ref());
    logic.units.units.insert(2, target);
    logic
        .units
        .update_team_index(Rect::new(-100.0, -100.0, 200.0, 200.0), &[SHARDED]);
    let selected = |logic: &Logic| {
        defender
            .find_target(&unit, &definition, &view(logic))
            .is_some()
    };
    assert!(selected(&logic));
    logic.world.blocks.current_mut(1).privileged = true;
    assert!(!selected(&logic));
    logic.units.units.get_mut(&2).unwrap().entity_kind = UnitEntityKind::Segment;
    assert!(selected(&logic));
    logic.units.units.get_mut(&2).unwrap().parent_segment = Some(4);
    assert!(!selected(&logic));
}
