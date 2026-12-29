use super::*;
use crate::{
    arc::math::{Rand, Rect},
    core::Logic,
    entities::units::BuildPlan,
    game::{
        team::{CRUX, SHARDED},
        teams::BlockPlan,
    },
    io::type_io::Object,
    type_::{ControllerSelection, UnitEntityKind},
    world::{
        Block, BlockClass, BlockStore, Definition,
        blocks::environment::{AirBlock, EnvironmentBlock},
    },
};
use builder_ai::{BuilderEnvironment, BuilderFallback};

fn simulation() -> Logic {
    let mut blocks = BlockStore::new();
    let mut air = Block::new(0, "air");
    let floor = AirBlock::new(&mut air);
    let air = blocks.declare(air, BlockClass::AirBlock);
    blocks.declare(Block::new(1, "processor"), BlockClass::Block);
    let mut world = World::new(blocks, 0, 0);
    world.environment.definitions.insert(
        air.object_id(),
        Definition::new(air, EnvironmentBlock::Air(floor)),
    );
    Logic::new(world, Vec::new(), 2)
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
    assert!(BuilderAI::use_fallback(&unit, &state));
    assert_eq!(
        BuilderAI::fallback_kind(&unit, &definition, &state),
        builder_ai::BuilderFallbackKind::Ground
    );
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

fn offset_build_plan() -> (Logic, UnitType, Unit) {
    let mut logic = simulation();
    logic.world.resize(4, 2);
    let block = logic.world.blocks.current_mut(1);
    block.size = 2;
    block.offset = 4.0;
    let mut definition = UnitType::new(0, "builder");
    definition.can_boost = true;
    definition.boost_when_building = false;
    definition.build_speed = 1.0;
    definition.build_range = definition.hit_size * 2.0 + 18.0;
    let mut unit = Unit::new_loaded(3, &definition, SHARDED, UnitEntityKind::Unit);
    let plan = BuildPlan::new(2, 0, 0, logic.world.block(1));
    unit.add_build(plan, true, &definition, &logic.world);
    (logic, definition, unit)
}

#[test]
fn builder_approaches_live_tile_center_not_plan_or_anchor() {
    let (mut logic, definition, mut unit) = offset_build_plan();
    let mut builder = BuilderAI::new(
        AIController::new(3, 0.0, &mut Rand::new(0)),
        false,
        370.0,
        false,
    );
    let environment = BuilderEnvironment {
        players: &logic.players,
        valid_place: &|_, _, _, _, _| true,
    };
    // Empty tile at (16, 0) is in range, even though the plan has an offset.
    builder.update_movement(&mut unit, &definition, &view(&logic), &environment, false);
    assert_eq!(unit.vel.len2(), 0.0);
    assert_eq!(unit.elevation, 0.0);

    // Once occupied, the same tile's Position is (20, 4), outside the range.
    logic.world.tiles.getn_mut(2, 0).block = logic.world.block_ref(1);
    builder.update_movement(&mut unit, &definition, &view(&logic), &environment, false);
    assert!(unit.vel.x > 0.0 && unit.vel.y > 0.0);
    assert!(unit.elevation > 0.0);
}

#[test]
fn prebuild_approaches_live_tile_center_and_boosts_outside_range() {
    let (mut logic, mut definition, mut unit) = offset_build_plan();
    definition.build_range = 38.0;
    let mut prebuild = PrebuildAI::new(AIController::new(3, 0.0, &mut Rand::new(0)));
    let environment = BuilderEnvironment {
        players: &logic.players,
        valid_place: &|_, _, _, _, _| true,
    };
    // The unit approaches to within 8 but boosts only beyond 18.
    prebuild.update_movement(&mut unit, &definition, &view(&logic), &environment);
    assert!(unit.vel.x > 0.0);
    assert_eq!(unit.vel.y, 0.0);
    assert_eq!(unit.elevation, 0.0);

    logic.world.tiles.getn_mut(2, 0).block = logic.world.block_ref(1);
    prebuild.update_movement(&mut unit, &definition, &view(&logic), &environment);
    assert!(unit.vel.y > 0.0);
    assert!(unit.elevation > 0.0);
}

#[test]
fn prebuild_mines_only_within_live_wall_center_and_anchor_range() {
    use crate::{
        arc::graphics::Color,
        type_::{Item, ItemStack},
        world::blocks::{distribution::runtime::LogisticsState, storage::CoreBuild},
    };

    let mut logic = simulation();
    let world = &mut logic.world;
    world.resize(6, 2);
    world.item_count = 1;
    world.items.push(Item::new(0, "ore", Color::WHITE));
    let mut wall = Block::new(2, "wall-ore");
    wall.size = 2;
    wall.offset = 4.0;
    wall.solid = true;
    wall.item_drop = Some(0);
    world.tiles.getn_mut(2, 0).block = world.blocks.declare(wall, BlockClass::Block);
    world
        .blocks
        .current_mut(1)
        .requirements
        .push(ItemStack::new(0, 1));
    let mut storage = Block::new(3, "core");
    storage.has_items = true;
    world.tiles.getn_mut(0, 0).block = world.blocks.declare(storage, BlockClass::Block);
    let mut core = Building::new(world.block(3), SHARDED, (1, 0), 0);
    core.set_id(1);
    core.set_tile(world.tile(0, 0).unwrap(), world.block(3), 0);
    core.added = true;
    world.tiles.getn_mut(0, 0).build = Some(core.object_ref());
    world.logistics.states.insert_for(
        &core.reference,
        core.tile,
        LogisticsState::Core(CoreBuild::new(100)),
    );
    logic
        .state
        .teams
        .register_core(SHARDED, core.object_ref(), &logic.state.rules);
    world.buildings.insert(core.id, core);
    let mut indexer = std::mem::take(&mut world.block_indexer);
    indexer.world_loaded(world, &logic.combat.bullet_types);
    world.block_indexer = indexer;
    logic
        .state
        .teams
        .get(SHARDED)
        .unwrap()
        .plans
        .borrow_mut()
        .push_back(BlockPlan::new(4, 0, 0, world.block_ref(1), Object::Null).into());
    let mut definition = UnitType::new(0, "miner");
    definition.flying = true;
    definition.build_speed = 1.0;
    definition.mine_floor = false;
    definition.mine_walls = true;
    definition.mine_tier = 0;
    definition.mine_range = 18.0;
    definition.item_capacity = 10;
    let mut unit = Unit::new_loaded(3, &definition, SHARDED, UnitEntityKind::Unit);
    let mut prebuild = PrebuildAI::new(AIController::new(3, 0.0, &mut Rand::new(0)));
    let environment = BuilderEnvironment {
        players: &logic.players,
        valid_place: &|_, _, _, _, _| true,
    };
    let mut context = view(&logic);
    // Choose the plan, start mining, then let the ore search timer expire.
    for time in [2.0, 3.0, 62.0] {
        context.time = time;
        prebuild.update_movement(&mut unit, &definition, &context, &environment);
    }
    let ore = logic.world.tile(2, 0).unwrap();
    assert!(unit.valid_mine(Some(ore), true, &definition, &logic.world));
    assert!(unit.vel.y > 0.0);
    assert_eq!(unit.mine_tile, None);
    unit.x = 4.0;
    context.time += 1.0;
    prebuild.update_movement(&mut unit, &definition, &context, &environment);
    assert_eq!(unit.mine_tile, Some(ore.pos()));
}

#[test]
fn command_edge_compares_and_returns_live_tile_centers() {
    let mut logic = simulation();
    logic.world.resize(3, 2);
    let target = Building::new(logic.world.block(1), CRUX, (0, 0), 0);
    let mut passable = Block::new(2, "passable");
    passable.size = 2;
    passable.offset = 4.0;
    logic.world.tiles.getn_mut(1, 0).block =
        logic.world.blocks.declare(passable, BlockClass::Block);
    let mut unit = Unit::new(3, &UnitType::new(0, "ground"), SHARDED);
    unit.x = 4.0;
    unit.y = 2.0;
    // East's anchor is nearer, but its offset makes north's center nearer.
    assert_eq!(
        command_ai::closest_edge(&logic.world, &target, &unit),
        Some(Vec2::new(0.0, 8.0))
    );
    unit.x = 12.0;
    assert_eq!(
        command_ai::closest_edge(&logic.world, &target, &unit),
        Some(Vec2::new(12.0, 4.0))
    );
}

fn change_team_before_tree_refresh(logic: &mut Logic, mut support: UnitType) -> Unit {
    support.flying = true;
    support.targetable = false;
    logic.units.unit_types.insert(0, support.into());
    logic
        .units
        .unit_types
        .insert(1, UnitType::new(1, "enemy").into());
    for (id, kind) in [(3, 0), (4, 1)] {
        let mut unit =
            Unit::new_loaded(id, logic.units.unit_type(kind), CRUX, UnitEntityKind::Unit);
        unit.added = true;
        logic.units.unit_group.add(unit.unit_ref());
        logic.units.units.insert(id, unit);
    }
    logic
        .units
        .update_team_index(Rect::new(-100.0, -100.0, 200.0, 200.0), &[CRUX, SHARDED]);

    // The old team's tree still contains this unit until the next updateTeamStats.
    // UnitWorld temporarily removes it from the live map for the controller tick.
    let mut unit = logic.units.units.remove(&3).unwrap();
    unit.team = SHARDED;
    unit
}

#[test]
fn targeting_queries_resolve_changed_team_before_tree_refresh() {
    use crate::entities::units::ai_controller::{AITargeting, DefaultTargeting};
    use command_ai::CommandTargeting;
    use flying_ai::FlyingTargeting;

    let mut logic = simulation();
    let unit = change_team_before_tree_refresh(&mut logic, UnitType::new(0, "support"));
    let target = Some(WeaponTargetRef::Unit(logic.units.units[&4].unit_ref()));
    let command = CommandTargeting {
        attack_target: None,
        target_pos: None,
        stances: &Default::default(),
    };
    let definition = logic.units.unit_type(0);
    let context = view(&logic);
    assert_eq!(
        DefaultTargeting.find_target(&unit, definition, &context, 0.0, 0.0, 40.0, true, true),
        target
    );
    assert_eq!(
        command.find_main_target(&unit, definition, &context, 0.0, 0.0, 40.0, true, true),
        target
    );
    for random in [true, false] {
        logic.state.rules.random_wave_ai = random;
        assert_eq!(
            FlyingTargeting.find_main_target(
                &unit,
                definition,
                &view(&logic),
                0.0,
                0.0,
                40.0,
                true,
                true
            ),
            target
        );
    }
    // No eligible main flag: each mount still searches locally.
    logic
        .units
        .canonical_unit_type_mut(0)
        .unwrap()
        .target_flags
        .clear();
    let definition = logic.units.unit_type(0);
    assert_eq!(
        FlyingTargeting.find_target(&unit, definition, &view(&logic), 0.0, 0.0, 40.0, true, true),
        target
    );
}

#[test]
fn missile_and_suicide_queries_resolve_changed_team_before_tree_refresh() {
    let mut logic = simulation();
    let mut decoy = UnitType::new(2, "decoy");
    decoy.target_priority = 1.0;
    let mut projectile = Unit::new_loaded(5, &decoy, CRUX, UnitEntityKind::TimedKill);
    projectile.added = true;
    let projectile_target = Some(WeaponTargetRef::Unit(projectile.unit_ref()));
    logic.units.unit_types.insert(2, decoy.into());
    logic.units.unit_group.add(projectile.unit_ref());
    logic.units.units.insert(5, projectile);

    let mut attacker = UnitType::new(0, "attacker");
    attacker.max_range = 40.0;
    attacker
        .weapons
        .push(crate::type_::Weapon::new("explosion"));
    let mut bullet = crate::entities::bullet::BulletType::default();
    bullet.range = 40.0;
    logic.combat.bullet_types.push(bullet.into());
    let mut unit = change_team_before_tree_refresh(&mut logic, attacker);
    // Patching the constructor does not make the existing enemy a TimedKillc.
    logic.units.canonical_unit_type_mut(1).unwrap().constructor = UnitEntityKind::TimedKill;
    let target = Some(WeaponTargetRef::Unit(logic.units.units[&4].unit_ref()));
    let definition = logic.units.unit_type(0);
    let context = view(&logic);
    let mut missile = MissileAI::new(unit.id, context.time);
    missile.update_targeting(&mut unit, definition, &context);
    assert_eq!(missile.base.target, target);
    assert_eq!(unit.mounts[0].borrow().target, target);

    let mut suicide = SuicideAI::new(AIController::new(unit.id, 0.0, &mut Rand::new(0)));
    suicide.update_unit(&mut unit, definition, &context);
    assert_eq!(suicide.base.target, projectile_target);
    assert!(unit.is_rotate && unit.is_shooting);
}

#[test]
fn missile_acceleration_uses_loaded_entity_kind() {
    let logic = simulation();
    let mut definition = UnitType::new(0, "missile");
    definition.speed = 8.0;
    definition.accel = 2.0;
    definition.missile_accel_time = 20.0;
    let mut unit = Unit::new_loaded(3, &definition, SHARDED, UnitEntityKind::TimedKill);
    unit.time = 10.0;
    // At 225 degrees Vec2.trns and the degree-based lookup hit different table entries.
    unit.rotation = 225.0;
    MissileAI::new(unit.id, 0.0).update_movement(&mut unit, &definition, &view(&logic));
    let mut expected = Vec2::ZERO;
    expected.trns(225.0, 2.0);
    assert_eq!(unit.vel, expected);
}

#[test]
fn bomber_query_resolves_changed_team_before_tree_refresh() {
    let mut logic = simulation();
    let mut bomber = UnitType::new(0, "bomber");
    bomber.auto_drop_bombs = true;
    bomber.single_target = true;
    bomber.max_range = 50.0;
    let mut weapon = crate::type_::Weapon::new("bomb");
    weapon.x = 40.0;
    bomber.weapons.push(weapon);
    let mut bullet = crate::entities::bullet::BulletType::default();
    bullet.range = 8.0;
    logic.combat.bullet_types.push(bullet.into());
    let mut unit = change_team_before_tree_refresh(&mut logic, bomber);
    let mut base = AIController::new(3, 0.0, &mut Rand::new(0));
    base.update_targeting(&mut unit, logic.units.unit_type(0), &view(&logic));
    assert_eq!(
        base.bomber_target,
        Some(WeaponTargetRef::Unit(logic.units.units[&4].unit_ref()))
    );
    assert!(unit.is_shooting);
}

#[test]
fn retreat_queries_resolve_changed_team_before_tree_refresh() {
    let mut logic = simulation();
    let mut unit = change_team_before_tree_refresh(&mut logic, UnitType::new(0, "support"));
    let definition = logic.units.unit_type(0);
    let context = view(&logic);
    let target = Some(WeaponTargetRef::Unit(logic.units.units[&4].unit_ref()));
    let mut rng = Rand::new(0);
    let mut repair = RepairAI::new(AIController::new(3, 0.0, &mut rng));
    repair.update_movement(&mut unit, definition, &context, false);
    assert_eq!(repair.avoid, target);

    let mut builder = BuilderAI::new(AIController::new(3, 0.0, &mut rng), false, 370.0, false);
    let environment = BuilderEnvironment {
        players: &logic.players,
        valid_place: &|_, _, _, _, _| unreachable!(),
    };
    builder.update_movement(&mut unit, definition, &context, &environment, false);
    assert_eq!(builder.enemy, target);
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
    let head = Unit::new_loaded(4, &definition, SHARDED, UnitEntityKind::Segment);
    logic.units.units.get_mut(&2).unwrap().parent_segment = Some(head.unit_ref());
    assert!(!selected(&logic));
}
