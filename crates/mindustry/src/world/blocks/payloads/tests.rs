use super::*;
use crate::{
    arc::{math::Vec2, settings::Settings},
    core::{
        Logic, World,
        net_server::NetServer,
        runtime_context::{RuntimePlayerUnitResolver, RuntimeServices, UnitFrameContext},
    },
    entities::{CombatWorld, UnitWorld},
    game::{Universe, team::SHARDED},
    net::{Net, administration::Administration},
    service::AchievementContext,
    world::{
        Block, BlockClass, BlockStore, Building, BuildingRef, Definition,
        blocks::{
            distribution::runtime::{LogisticsBlock, LogisticsState},
            units::{UnitAssemblerModule, UnitDefinition, UnitState},
        },
    },
};

fn with_frame(
    run: impl FnOnce(&mut World, &mut UnitWorld, &mut CombatWorld, &mut UnitFrameContext<'_, '_>),
) {
    let mut blocks = BlockStore::new();
    blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
    let mut logic = Logic::new(World::new(blocks, 1, 1), Vec::new(), 1);
    logic.world.resize(1, 1);
    let mut settings = Settings::new();
    let mut net = Net::default();
    let mut services = RuntimeServices {
        announcements: None,
        announcement_text: None,
        events: Default::default(),
        script_runtime: None,
        script_bundle: None,
        net: &mut net,
        net_server: &mut NetServer::new(Administration::load(&settings).unwrap(), false),
        net_client: None,
        planets: &mut [],
        presets: &[],
        universe: &mut Universe::new(&settings, 0),
        registry: &Default::default(),
        settings: &mut settings,
        service: None,
        achievement: AchievementContext {
            console_shown: false,
            username: "",
        },
        regions: None,
        blocks: None,
        fog_renderer: None,
        minimap: None,
        player_units: &mut RuntimePlayerUnitResolver::new(),
        local_player_id: None,
        command_selection: None,
        headless: true,
        effect_viewport: None,
    };
    let mut frame = UnitFrameContext {
        state: &mut logic.state,
        paths: &mut logic.pathfinder,
        fog: &mut logic.fog,
        players: &mut logic.players,
        effects: &mut logic.effects,
        spawner: &mut logic.spawner,
        unit_physics: &mut logic.physics,
        services: &mut services,
    };
    run(
        &mut logic.world,
        &mut logic.units,
        &mut logic.combat,
        &mut frame,
    );
}

fn install(
    world: &mut World,
    block: Block,
    class: BlockClass,
    definition: PayloadDefinition,
) -> BuildingRef {
    let block = world.blocks.declare(block, class);
    world.payloads.definitions.insert(
        block.object_id(),
        Definition::new(block.clone(), definition),
    );
    let mut building = Building::new(world.resolve_block(&block), SHARDED, (1, 1), 0);
    building.set_id(crate::entities::entity_group::next_id());
    building.efficiency = 1.0;
    let reference = building.object_ref();
    let tile = world.tiles.getn_mut(0, 0);
    tile.block = block.clone();
    tile.build = Some(reference.clone());
    building.bind_tile_ref(tile.object_ref());
    world.payloads.install_new_state(building.id, &block, 0);
    world.buildings.insert(building.id, building);
    reference
}

fn held<'a>(world: &'a World, holder: &BuildingRef) -> &'a BuildPayload {
    let Some(Payload::Build(payload)) = world.payloads.states[&holder.id()].payload() else {
        panic!("missing building payload");
    };
    payload
}

#[test]
fn arrival_uses_squared_margin_and_strict_output_distance() {
    let mut base = Block::new(1, "holder");
    let config = PayloadBlock::new(&mut base);
    let building = Building::new(&base, SHARDED, (0, 0), 0);
    let mut state = PayloadBlockState::default();
    state.pay_vector = Vec2::new(0.06, 0.06);
    assert!(state.has_arrived());
    state.pay_vector = Vec2::new(0.08, 0.08);
    assert!(!state.has_arrived());
    let (dest, _) = state.approach_out(&building, &base, &config, 0.0);
    state.pay_vector = Vec2::new(dest.x, dest.y + 0.001);
    assert!(!state.approach_out(&building, &base, &config, 0.0).1);
    state.pay_vector = Vec2::new(dest.x, dest.y + 0.0009);
    assert!(state.approach_out(&building, &base, &config, 0.0).1);
}

#[test]
fn assembler_module_moves_but_does_not_tick_or_discard_its_input() {
    with_frame(|world, units, combat, frame| {
        let mut block = Block::new(1, "module");
        let config = UnitAssemblerModule::new(&mut block);
        let module = install(
            world,
            block,
            BlockClass::UnitAssemblerModule,
            PayloadDefinition::Units(UnitDefinition::AssemblerModule(config)),
        );
        let cargo = world
            .blocks
            .declare(Block::new(2, "cargo"), BlockClass::Block);
        let mut payload = BuildPayload::create(world, units, &cargo, SHARDED);
        payload.build.time_scale_duration = 12.0;
        payload.build.dead = true;
        let child = payload.build.object_ref();
        let Some(PayloadState::Units(UnitState::AssemblerModule(state))) =
            world.payloads.states.get_mut(&module.id())
        else {
            unreachable!()
        };
        state.payload.pay_vector = Vec2::new(2.0, 0.0);
        state.payload.payload = Some(Payload::Build(payload));
        PayloadRuntime::update_one_ref(world, units, combat, frame, &module, 1.0, None).unwrap();
        let payload = held(world, &module);
        assert_eq!(payload.build.object_ref(), child);
        assert_eq!(payload.build.time_scale_duration, 12.0);
        assert_eq!(payload.build.x, 2.0);
        let PayloadState::Units(UnitState::AssemblerModule(state)) =
            &world.payloads.states[&module.id()]
        else {
            unreachable!()
        };
        assert_eq!(state.payload.pay_vector.x, 1.3);
    });
}

#[test]
fn loader_fills_carried_liquid_router_on_the_arrival_tick() {
    with_frame(|world, units, combat, frame| {
        let mut block = Block::new(1, "loader");
        let config = PayloadLoader::new(&mut block);
        let loader = install(
            world,
            block,
            BlockClass::PayloadLoader,
            PayloadDefinition::Loader(config),
        );
        let mut tank = Block::new(2, "liquid-container");
        tank.liquid_capacity = 80.0;
        let tank = world.blocks.declare(tank, BlockClass::LiquidRouter);
        world.register_logistics_block(&tank, LogisticsBlock::LiquidRouter(Default::default()));
        let payload = BuildPayload::create(world, units, &tank, SHARDED);
        let child = payload.build.object_ref();
        world
            .buildings
            .get_mut(&loader.id())
            .unwrap()
            .liquids
            .as_mut()
            .unwrap()
            .add(0, 65.0);
        let Some(PayloadState::Loader(state)) = world.payloads.states.get_mut(&loader.id()) else {
            unreachable!()
        };
        state.base.pay_vector = Vec2::new(0.75, 0.0);
        state.base.payload = Some(Payload::Build(payload));
        for expected in [40.0, 65.0] {
            PayloadRuntime::update_one_ref(world, units, combat, frame, &loader, 1.0, None)
                .unwrap();
            let carried = held(world, &loader);
            assert_eq!(carried.build.object_ref(), child);
            assert_eq!(
                carried.build.liquids.as_ref().unwrap().current_amount(),
                expected
            );
            assert_eq!(
                world.buildings[&loader.id()]
                    .liquids
                    .as_ref()
                    .unwrap()
                    .current_amount(),
                65.0 - expected
            );
        }
        assert_eq!(world.buildings.len(), 1);
    });
}

#[test]
fn carried_conduit_updates_liquid_and_timer_without_a_tile_outlet() {
    with_frame(|world, units, combat, frame| {
        let mut block = Block::new(1, "holder");
        let config = PayloadBlock::new(&mut block);
        let holder = install(
            world,
            block,
            BlockClass::PayloadBlock,
            PayloadDefinition::Block(config),
        );
        let mut pipe = Block::new(2, "conduit");
        pipe.liquid_capacity = 20.0;
        let pipe = world.blocks.declare(pipe, BlockClass::Conduit);
        world.register_logistics_block(&pipe, LogisticsBlock::Conduit(Default::default()));
        let mut payload = BuildPayload::create(world, units, &pipe, SHARDED);
        payload.build.liquids.as_mut().unwrap().add(0, 10.0);
        payload.build.sleep_time = 4.0;
        world
            .payloads
            .states
            .get_mut(&holder.id())
            .unwrap()
            .put(Payload::Build(payload));
        world.time = 2.0;
        PayloadRuntime::update_one_ref(world, units, combat, frame, &holder, 1.0, None).unwrap();
        let child = held(world, &holder);
        let Some(LogisticsState::Conduit(state)) = child.logistics.as_deref() else {
            unreachable!()
        };
        assert_eq!(state.smooth_liquid, 0.025);
        assert_eq!(child.build.sleep_time, 0.0);
        assert_eq!(child.build.liquids.as_ref().unwrap().current_amount(), 10.0);
        assert_eq!(child.build.tile_ref(), &world.empty_tile_ref());
        let Some(Payload::Build(child)) = world
            .payloads
            .states
            .get_mut(&holder.id())
            .unwrap()
            .payload_mut()
        else {
            unreachable!()
        };
        child.build.dead = true;
        PayloadRuntime::update_one_ref(world, units, combat, frame, &holder, 1.0, None).unwrap();
        assert!(world.payloads.states[&holder.id()].payload().is_none());
    });
}

#[test]
fn block_snapshot_keeps_conveyor_links_steps_and_manual_router_control() {
    use crate::io::{
        building_sync::read_building_sync, entity_save::EntityReader, save_version::ContentHeader,
    };
    for router in [false, true] {
        with_frame(|world, units, _, frame| {
            let mut block = Block::new(1, "payload-transport");
            let (class, config) = if router {
                (
                    BlockClass::PayloadRouter,
                    PayloadDefinition::Router(PayloadRouter::new(&mut block)),
                )
            } else {
                (
                    BlockClass::PayloadConveyor,
                    PayloadDefinition::Conveyor(PayloadConveyor::new(&mut block)),
                )
            };
            let holder = install(world, block, class, config);
            let id = holder.id();
            let next = Building::new(
                world.resolve_block(&world.buildings[&id].block),
                SHARDED,
                (1, 1),
                0,
            )
            .object_ref();
            let state = world.payloads.states.get_mut(&id).unwrap();
            let belt = state.conveyor_mut();
            belt.next = Some(next.clone());
            belt.blocked = true;
            belt.step = 8;
            belt.step_accepted = 7;
            belt.animation = 0.9;
            belt.cur_interp = 0.25;
            belt.last_interp = 0.15;
            if let PayloadState::Router(router) = state {
                router.control_time = 56.0;
                router.smooth_rot = 84.0;
                router.matches = true;
            }
            let mut bytes = Vec::new();
            world.buildings[&id]
                .write_base(&mut bytes, false, world, |disabler| {
                    world.resolve_building_ref(units, disabler, None)
                })
                .unwrap();
            bytes.extend(12.5f32.to_be_bytes());
            bytes.extend(270.0f32.to_be_bytes());
            bytes.push(0);
            if router {
                bytes.extend([255, 255, 255, 3]);
            }
            let header = ContentHeader {
                entries: Vec::new(),
                mapped: None,
            };
            let mut reader = EntityReader {
                time: world.time,
                world,
                units,
                weathers: &[],
                registry: frame.services.registry,
                frame,
                header: &header,
            };
            let mut input = bytes.as_slice();
            read_building_sync(&mut input, &mut reader, id).unwrap();
            assert!(input.is_empty());
            let state = &world.payloads.states[&id];
            let belt = state.conveyor();
            assert_eq!((belt.progress, belt.item_rotation), (12.5, 270.0));
            assert_eq!(belt.next.as_ref(), Some(&next));
            assert!(belt.blocked);
            assert_eq!((belt.step, belt.step_accepted), (8, 7));
            assert_eq!(
                (belt.animation, belt.cur_interp, belt.last_interp),
                (0.9, 0.25, 0.15)
            );
            if let PayloadState::Router(router) = state {
                assert_eq!(router.rec_dir, 3);
                assert!(!router.matches);
                assert_eq!((router.control_time, router.smooth_rot), (56.0, 84.0));
            }
        });
    }
}

#[test]
fn legacy_router_read_keeps_revision_one_fields_on_an_existing_building() {
    with_frame(|world, _, _, _| {
        let mut block = Block::new(1, "payload-router");
        let config = PayloadRouter::new(&mut block);
        let holder = install(
            world,
            block,
            BlockClass::PayloadRouter,
            PayloadDefinition::Router(config),
        );
        let block = world.buildings[&holder.id()].block.clone();
        let Some(PayloadState::Router(state)) = world.payloads.states.get_mut(&holder.id()) else {
            unreachable!()
        };
        state.sorted = Some(PayloadContent::Block(block.clone()));
        state.matches = true;
        state.rec_dir = 2;
        world.payloads.on_added(holder.id(), 3);
        let mut bytes = Vec::new();
        bytes.extend(9.0f32.to_be_bytes());
        bytes.extend(45.0f32.to_be_bytes());
        let mut input = bytes.as_slice();
        world
            .payloads
            .read_state(
                holder.id(),
                &block,
                1,
                &mut input,
                0,
                &mut |_| Ok(None),
                &mut |_, _| panic!("old routers have no filter field"),
            )
            .unwrap();
        let PayloadState::Router(state) = &world.payloads.states[&holder.id()] else {
            unreachable!()
        };
        assert_eq!(
            (state.conveyor.progress, state.conveyor.item_rotation),
            (9.0, 45.0)
        );
        assert_eq!(state.rec_dir, 2);
        assert!(state.matches);
        assert!(matches!(&state.sorted, Some(PayloadContent::Block(filter)) if filter == &block));
        assert_eq!(state.smooth_rot, 270.0);
        assert!(input.is_empty());
    });
}

#[test]
fn assembler_snapshot_updates_inventory_in_place_and_keeps_module_links() {
    use crate::{
        io::{
            building_sync::read_building_sync, entity_save::EntityReader,
            save_version::ContentHeader,
        },
        world::blocks::units::UnitAssembler,
    };
    with_frame(|world, units, _, frame| {
        let mut block = Block::new(1, "assembler");
        let assembler = UnitAssembler::new(&mut block);
        let holder = install(
            world,
            block,
            BlockClass::UnitAssembler,
            PayloadDefinition::Units(UnitDefinition::Assembler(assembler)),
        );
        let mut module_block = Block::new(2, "module");
        let config = UnitAssemblerModule::new(&mut module_block);
        let module = install(
            world,
            module_block,
            BlockClass::UnitAssemblerModule,
            PayloadDefinition::Units(UnitDefinition::AssemblerModule(config)),
        );
        let Some(PayloadState::Units(UnitState::Assembler(state))) =
            world.payloads.states.get_mut(&holder.id())
        else {
            unreachable!()
        };
        state.modules.push(module.clone());
        state.current_tier = 1;
        state.warmup = 0.875;
        state.read_units.push(11);
        state.when_synced_units.push(12);
        let inventory = state.blocks.clone();
        state.blocks.add(
            PayloadContent::Block(world.buildings[&holder.id()].block.clone()),
            2,
        );
        let Some(PayloadState::Units(UnitState::AssemblerModule(state))) =
            world.payloads.states.get_mut(&module.id())
        else {
            unreachable!()
        };
        state.link = Some(holder.clone());
        state.last_change = 53;
        let mut registry = crate::content::ContentRegistry::new();
        for name in ["air", "assembler", "module"] {
            let id = registry
                .register(crate::ctype::ContentType::Block, name)
                .unwrap();
            registry.bind_block(world.block_ref(id));
        }
        let header = ContentHeader {
            entries: vec![],
            mapped: None,
        };
        for id in [holder.id(), module.id()] {
            let mut bytes = Vec::new();
            world.buildings[&id]
                .write_base(&mut bytes, false, world, |disabler| {
                    world.resolve_building_ref(units, disabler, None)
                })
                .unwrap();
            // PayloadBlockBuild: offset, rotation, no incoming payload.
            for v in [1.0f32, 2.0, 90.0] {
                bytes.extend(v.to_be_bytes());
            }
            bytes.push(0);
            if id == holder.id() {
                // UnitAssemblerBuild revision 1: progress, drone IDs, blocks, command position.
                bytes.extend(0.625f32.to_be_bytes());
                bytes.push(1);
                bytes.extend(91i32.to_be_bytes());
                bytes.extend((-1i16).to_be_bytes());
                bytes.push(crate::ctype::ContentType::Block as u8);
                bytes.extend(2i16.to_be_bytes());
                bytes.extend(3i32.to_be_bytes());
                bytes.extend(24f32.to_be_bytes());
                bytes.extend(56f32.to_be_bytes());
            }
            let mut input = bytes.as_slice();
            let mut reader = EntityReader {
                time: world.time,
                world,
                units,
                weathers: &[],
                frame,
                registry: &registry,
                header: &header,
            };
            read_building_sync(&mut input, &mut reader, id).unwrap();
            assert!(input.is_empty());
        }
        let PayloadState::Units(UnitState::Assembler(state)) = &world.payloads.states[&holder.id()]
        else {
            unreachable!()
        };
        assert_eq!(state.modules, [module.clone()]);
        assert_eq!((state.current_tier, state.warmup), (1, 0.875));
        assert_eq!(state.read_units, [91]);
        assert!(state.when_synced_units.is_empty());
        assert_eq!(state.progress, 0.625);
        assert!(inventory.ptr_eq(&state.blocks));
        assert_eq!(inventory.total(), 3);
        assert_eq!(
            *state.command_position.as_ref().unwrap().borrow(),
            Vec2::new(24.0, 56.0)
        );
        assert_eq!(
            inventory.get(&PayloadContent::Block(
                world.buildings[&module.id()].block.clone()
            )),
            3
        );
        let PayloadState::Units(UnitState::AssemblerModule(state)) =
            &world.payloads.states[&module.id()]
        else {
            unreachable!()
        };
        assert_eq!(state.link.as_ref(), Some(&holder));
        assert_eq!(state.last_change, 53);
        assert_eq!(state.payload.pay_vector, Vec2::new(1.0, 2.0));
    });
}
