// Source: core/src/mindustry/content/Blocks.java (unit production plans).
// Source: core/src/mindustry/type/UnitType.java (requirements lookup).
use super::{AssemblerUnitPlan, UnitDefinition, UnitPlan};
use crate::{
    ContentId,
    content::{Blocks, ContentRegistry, Items, UnitTypes},
    ctype::ContentRef,
    type_::{ItemStackRef, ItemStackArrayRef, PayloadStack, UnitProductionRecipe},
    world::{
        Block, BlockStore, Definition,
        blocks::payloads::{PayloadContent, PayloadDefinition, PayloadRuntime},
        consumers::Consumer,
    },
};
use std::collections::BTreeMap;

/// Applies the official subtype data to the canonical content blocks before world installation.
pub fn install(
    blocks: &mut BlockStore,
    runtime: &mut PayloadRuntime,
    item_store: &crate::type_::ItemStore,
    registry: &ContentRegistry,
    mut initialize: impl FnMut(&mut Block),
) {
    let beryllium_wall = blocks.current_ref(Blocks::BERYLLIUM_WALL_LARGE);
    let tungsten_wall = blocks.current_ref(Blocks::TUNGSTEN_WALL_LARGE);
    let carbide_wall = blocks.current_ref(Blocks::CARBIDE_WALL_LARGE);
    for reference in blocks.snapshot_membership() {
        let Some(handle) = runtime.definitions.get(&reference.object_id()) else {
            continue;
        };
        let mut stored = handle.borrow_mut();
        let PayloadDefinition::Units(definition) = &mut *stored else {
            continue;
        };
        let block = blocks.resolve_mut(&reference);
        match block.name.as_str() {
            "ground-factory" => {
                let UnitDefinition::Factory(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.plans = vec![
                    UnitPlan::new(
                        registry.unit_reference(UnitTypes::DAGGER),
                        900.0,
                        ItemStackArrayRef::from_stacks(vec![
                            ItemStackRef::from_item(registry.item_reference(Items::SILICON), 10),
                            ItemStackRef::from_item(registry.item_reference(Items::LEAD), 10),
                        ]),
                    ),
                    UnitPlan::new(
                        registry.unit_reference(UnitTypes::CRAWLER),
                        600.0,
                        ItemStackArrayRef::from_stacks(vec![
                            ItemStackRef::from_item(registry.item_reference(Items::SILICON), 8),
                            ItemStackRef::from_item(registry.item_reference(Items::COAL), 10),
                        ]),
                    ),
                    UnitPlan::new(
                        registry.unit_reference(UnitTypes::NOVA),
                        2400.0,
                        ItemStackArrayRef::from_stacks(vec![
                            ItemStackRef::from_item(registry.item_reference(Items::SILICON), 30),
                            ItemStackRef::from_item(registry.item_reference(Items::LEAD), 20),
                            ItemStackRef::from_item(registry.item_reference(Items::TITANIUM), 20),
                        ]),
                    ),
                ];
                block.accepts_items = true;
                config.init_capacities(block, item_store);
            }
            "air-factory" => {
                let UnitDefinition::Factory(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.plans = vec![
                    UnitPlan::new(
                        registry.unit_reference(UnitTypes::FLARE),
                        900.0,
                        ItemStackArrayRef::from_stacks(vec![ItemStackRef::from_item(registry.item_reference(Items::SILICON), 15)]),
                    ),
                    UnitPlan::new(
                        registry.unit_reference(UnitTypes::MONO),
                        2100.0,
                        ItemStackArrayRef::from_stacks(vec![
                            ItemStackRef::from_item(registry.item_reference(Items::SILICON), 30),
                            ItemStackRef::from_item(registry.item_reference(Items::LEAD), 15),
                        ]),
                    ),
                ];
                block.accepts_items = true;
                config.init_capacities(block, item_store);
            }
            "naval-factory" => {
                let UnitDefinition::Factory(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.plans = vec![
                    UnitPlan::new(
                        registry.unit_reference(UnitTypes::RISSO),
                        2700.0,
                        ItemStackArrayRef::from_stacks(vec![
                            ItemStackRef::from_item(registry.item_reference(Items::SILICON), 20),
                            ItemStackRef::from_item(registry.item_reference(Items::METAGLASS), 35),
                        ]),
                    ),
                    UnitPlan::new(
                        registry.unit_reference(UnitTypes::RETUSA),
                        2100.0,
                        ItemStackArrayRef::from_stacks(vec![
                            ItemStackRef::from_item(registry.item_reference(Items::SILICON), 15),
                            ItemStackRef::from_item(registry.item_reference(Items::TITANIUM), 20),
                        ]),
                    ),
                ];
                block.accepts_items = true;
                config.init_capacities(block, item_store);
            }
            "additive-reconstructor" => {
                let UnitDefinition::Reconstructor(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.construct_time = 600.0;
                config.upgrades = vec![
                    [registry.unit_reference(UnitTypes::NOVA), registry.unit_reference(UnitTypes::PULSAR)],
                    [registry.unit_reference(UnitTypes::DAGGER), registry.unit_reference(UnitTypes::MACE)],
                    [registry.unit_reference(UnitTypes::CRAWLER), registry.unit_reference(UnitTypes::ATRAX)],
                    [registry.unit_reference(UnitTypes::FLARE), registry.unit_reference(UnitTypes::HORIZON)],
                    [registry.unit_reference(UnitTypes::MONO), registry.unit_reference(UnitTypes::POLY)],
                    [registry.unit_reference(UnitTypes::RISSO), registry.unit_reference(UnitTypes::MINKE)],
                    [registry.unit_reference(UnitTypes::RETUSA), registry.unit_reference(UnitTypes::OXYNOE)],
                ];
                config.init_capacities(block, item_store);
            }
            "multiplicative-reconstructor" => {
                let UnitDefinition::Reconstructor(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.construct_time = 1800.0;
                config.upgrades = vec![
                    [registry.unit_reference(UnitTypes::HORIZON), registry.unit_reference(UnitTypes::ZENITH)],
                    [registry.unit_reference(UnitTypes::MACE), registry.unit_reference(UnitTypes::FORTRESS)],
                    [registry.unit_reference(UnitTypes::POLY), registry.unit_reference(UnitTypes::MEGA)],
                    [registry.unit_reference(UnitTypes::MINKE), registry.unit_reference(UnitTypes::BRYDE)],
                    [registry.unit_reference(UnitTypes::PULSAR), registry.unit_reference(UnitTypes::QUASAR)],
                    [registry.unit_reference(UnitTypes::ATRAX), registry.unit_reference(UnitTypes::SPIROCT)],
                    [registry.unit_reference(UnitTypes::OXYNOE), registry.unit_reference(UnitTypes::CYERCE)],
                ];
                config.init_capacities(block, item_store);
            }
            "exponential-reconstructor" => {
                let UnitDefinition::Reconstructor(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.construct_time = 5400.0;
                config.create_sound = "unitCreateBig".into();
                config.upgrades = vec![
                    [registry.unit_reference(UnitTypes::ZENITH), registry.unit_reference(UnitTypes::ANTUMBRA)],
                    [registry.unit_reference(UnitTypes::SPIROCT), registry.unit_reference(UnitTypes::ARKYID)],
                    [registry.unit_reference(UnitTypes::FORTRESS), registry.unit_reference(UnitTypes::SCEPTER)],
                    [registry.unit_reference(UnitTypes::BRYDE), registry.unit_reference(UnitTypes::SEI)],
                    [registry.unit_reference(UnitTypes::MEGA), registry.unit_reference(UnitTypes::QUAD)],
                    [registry.unit_reference(UnitTypes::QUASAR), registry.unit_reference(UnitTypes::VELA)],
                    [registry.unit_reference(UnitTypes::CYERCE), registry.unit_reference(UnitTypes::AEGIRES)],
                ];
                config.init_capacities(block, item_store);
            }
            "tetrative-reconstructor" => {
                let UnitDefinition::Reconstructor(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.construct_time = 14400.0;
                config.create_sound = "unitCreateBig".into();
                config.upgrades = vec![
                    [registry.unit_reference(UnitTypes::ANTUMBRA), registry.unit_reference(UnitTypes::ECLIPSE)],
                    [registry.unit_reference(UnitTypes::ARKYID), registry.unit_reference(UnitTypes::TOXOPID)],
                    [registry.unit_reference(UnitTypes::SCEPTER), registry.unit_reference(UnitTypes::REIGN)],
                    [registry.unit_reference(UnitTypes::SEI), registry.unit_reference(UnitTypes::OMURA)],
                    [registry.unit_reference(UnitTypes::QUAD), registry.unit_reference(UnitTypes::OCT)],
                    [registry.unit_reference(UnitTypes::VELA), registry.unit_reference(UnitTypes::CORVUS)],
                    [registry.unit_reference(UnitTypes::AEGIRES), registry.unit_reference(UnitTypes::NAVANAX)],
                ];
                config.init_capacities(block, item_store);
            }
            "tank-fabricator" => {
                let UnitDefinition::Factory(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.unit.payload.region_suffix = "-dark".into();
                config.plans = vec![UnitPlan::new(
                    registry.unit_reference(UnitTypes::STELL),
                    2100.0,
                    ItemStackArrayRef::from_stacks(vec![
                        ItemStackRef::from_item(registry.item_reference(Items::BERYLLIUM), 40),
                        ItemStackRef::from_item(registry.item_reference(Items::SILICON), 50),
                    ]),
                )];
                block.accepts_items = true;
                config.init_capacities(block, item_store);
            }
            "ship-fabricator" => {
                let UnitDefinition::Factory(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.unit.payload.region_suffix = "-dark".into();
                config.plans = vec![UnitPlan::new(
                    registry.unit_reference(UnitTypes::ELUDE),
                    2400.0,
                    ItemStackArrayRef::from_stacks(vec![
                        ItemStackRef::from_item(registry.item_reference(Items::GRAPHITE), 50),
                        ItemStackRef::from_item(registry.item_reference(Items::SILICON), 70),
                    ]),
                )];
                block.accepts_items = true;
                config.init_capacities(block, item_store);
            }
            "mech-fabricator" => {
                let UnitDefinition::Factory(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.unit.payload.region_suffix = "-dark".into();
                config.plans = vec![UnitPlan::new(
                    registry.unit_reference(UnitTypes::MERUI),
                    2400.0,
                    ItemStackArrayRef::from_stacks(vec![
                        ItemStackRef::from_item(registry.item_reference(Items::BERYLLIUM), 50),
                        ItemStackRef::from_item(registry.item_reference(Items::SILICON), 70),
                    ]),
                )];
                block.accepts_items = true;
                config.init_capacities(block, item_store);
            }
            "tank-refabricator" => {
                let UnitDefinition::Reconstructor(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.unit.payload.region_suffix = "-dark".into();
                config.construct_time = 1800.0;
                config.show_all_commands = false;
                config.upgrades = vec![[registry.unit_reference(UnitTypes::STELL), registry.unit_reference(UnitTypes::LOCUS)]];
                config.init_capacities(block, item_store);
            }
            "ship-refabricator" => {
                let UnitDefinition::Reconstructor(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.unit.payload.region_suffix = "-dark".into();
                config.construct_time = 3000.0;
                config.show_all_commands = false;
                config.upgrades = vec![[registry.unit_reference(UnitTypes::ELUDE), registry.unit_reference(UnitTypes::AVERT)]];
                config.init_capacities(block, item_store);
            }
            "mech-refabricator" => {
                let UnitDefinition::Reconstructor(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.unit.payload.region_suffix = "-dark".into();
                config.construct_time = 2700.0;
                config.show_all_commands = false;
                config.upgrades = vec![[registry.unit_reference(UnitTypes::MERUI), registry.unit_reference(UnitTypes::CLEROI)]];
                config.init_capacities(block, item_store);
            }
            "prime-refabricator" => {
                let UnitDefinition::Reconstructor(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.unit.payload.region_suffix = "-dark".into();
                config.construct_time = 3600.0;
                config.show_all_commands = false;
                config.upgrades = vec![
                    [registry.unit_reference(UnitTypes::LOCUS), registry.unit_reference(UnitTypes::PRECEPT)],
                    [registry.unit_reference(UnitTypes::CLEROI), registry.unit_reference(UnitTypes::ANTHICUS)],
                    [registry.unit_reference(UnitTypes::AVERT), registry.unit_reference(UnitTypes::OBVIATE)],
                ];
                config.init_capacities(block, item_store);
            }
            "tank-assembler" => {
                let UnitDefinition::Assembler(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.payload.region_suffix = "-dark".into();
                config.plans = vec![
                    AssemblerUnitPlan::new(
                        registry.unit_reference(UnitTypes::VANQUISH),
                        3000.0,
                        vec![
                            PayloadStack::new(PayloadContent::Unit(registry.unit_reference(UnitTypes::STELL)), 4),
                            PayloadStack::new(PayloadContent::Block(tungsten_wall.clone()), 10),
                        ],
                    ),
                    AssemblerUnitPlan::new(
                        registry.unit_reference(UnitTypes::CONQUER),
                        10800.0,
                        vec![
                            PayloadStack::new(PayloadContent::Unit(registry.unit_reference(UnitTypes::LOCUS)), 6),
                            PayloadStack::new(PayloadContent::Block(carbide_wall.clone()), 20),
                        ],
                    ),
                ];
                config.area_size = 13;
                block.accepts_items = true;
                config.prepare_init(block);
            }
            "ship-assembler" => {
                let UnitDefinition::Assembler(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.payload.region_suffix = "-dark".into();
                config.plans = vec![
                    AssemblerUnitPlan::new(
                        registry.unit_reference(UnitTypes::QUELL),
                        3600.0,
                        vec![
                            PayloadStack::new(PayloadContent::Unit(registry.unit_reference(UnitTypes::ELUDE)), 4),
                            PayloadStack::new(PayloadContent::Block(beryllium_wall.clone()), 12),
                        ],
                    ),
                    AssemblerUnitPlan::new(
                        registry.unit_reference(UnitTypes::DISRUPT),
                        10800.0,
                        vec![
                            PayloadStack::new(PayloadContent::Unit(registry.unit_reference(UnitTypes::AVERT)), 6),
                            PayloadStack::new(PayloadContent::Block(carbide_wall.clone()), 20),
                        ],
                    ),
                ];
                config.area_size = 13;
                block.accepts_items = true;
                config.prepare_init(block);
            }
            "mech-assembler" => {
                let UnitDefinition::Assembler(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.payload.region_suffix = "-dark".into();
                config.plans = vec![
                    AssemblerUnitPlan::new(
                        registry.unit_reference(UnitTypes::TECTA),
                        4200.0,
                        vec![
                            PayloadStack::new(PayloadContent::Unit(registry.unit_reference(UnitTypes::MERUI)), 5),
                            PayloadStack::new(PayloadContent::Block(tungsten_wall.clone()), 12),
                        ],
                    ),
                    AssemblerUnitPlan::new(
                        registry.unit_reference(UnitTypes::COLLARIS),
                        10800.0,
                        vec![
                            PayloadStack::new(PayloadContent::Unit(registry.unit_reference(UnitTypes::CLEROI)), 6),
                            PayloadStack::new(PayloadContent::Block(carbide_wall.clone()), 20),
                        ],
                    ),
                ];
                config.area_size = 13;
                block.accepts_items = true;
                config.prepare_init(block);
            }
            "basic-assembler-module" => {
                let UnitDefinition::AssemblerModule(config) = &mut *definition else {
                    unreachable!("registered unit-production subclass")
                };
                config.payload.region_suffix = "-dark".into();
            }
            _ => continue,
        };
        initialize(block);
        match definition {
            UnitDefinition::Assembler(config) => {
                config.init_capacities(block, item_store);
                block.has_consumers = true;
            }
            UnitDefinition::Factory(_) => block.has_consumers = true,
            _ => {}
        }
    }
}

pub fn production_recipe(
    blocks: &BlockStore,
    definitions: &BTreeMap<u64, Definition<PayloadDefinition>>,
    unit: &ContentRef,
) -> Option<UnitProductionRecipe> {
    // UnitType searches the current content.blocks sequence, not retired
    // definitions and not the configuration store's object-id ordering.
    for block in blocks.active() {
        let Some(definition) = definitions.get(&block.object_id()) else {
            continue;
        };
        if let PayloadDefinition::Units(UnitDefinition::Reconstructor(config)) =
            &*definition.borrow()
        {
            if let Some(upgrade) = config.upgrades.iter().find(|pair| &pair[1] == unit) {
                if let Some(consumer) = block.find_consumer(|consumer| matches!(consumer, Consumer::Items(_))) {
                    let requirements = {
                        let consumer = consumer.borrow();
                        let Consumer::Items(items) = &*consumer else { unreachable!() };
                        items.items.clone()
                    };
                    return Some(UnitProductionRecipe::Reconstructor {
                        previous: upgrade[0].clone(),
                        requirements,
                        time: config.construct_time,
                    });
                }
                // The original find stops at the first matching reconstructor,
                // even when it has no ConsumeItems; then it tries factories.
                break;
            }
        }
    }
    for block in blocks.active() {
        let Some(definition) = definitions.get(&block.object_id()) else {
            continue;
        };
        if let PayloadDefinition::Units(UnitDefinition::Factory(config)) = &*definition.borrow() {
            if let Some(plan) = config.plans.iter().find(|plan| &plan.unit == unit) {
                return Some(UnitProductionRecipe::Factory {
                    requirements: plan.requirements.clone(),
                    time: plan.time,
                });
            }
        }
    }
    for block in blocks.active() {
        let Some(definition) = definitions.get(&block.object_id()) else {
            continue;
        };
        if let PayloadDefinition::Units(UnitDefinition::Assembler(config)) = &*definition.borrow() {
            if let Some(plan) = config.plans.iter().find(|plan| &plan.unit == unit) {
                return Some(UnitProductionRecipe::Assembler {
                    requirements: plan.requirements.clone(),
                    time: plan.time,
                });
            }
        }
    }
    None
}

pub fn reconstructor_dependencies(
    blocks: &BlockStore,
    definitions: &BTreeMap<u64, Definition<PayloadDefinition>>,
    unit: &ContentRef,
) -> Vec<ContentRef> {
    let mut dependencies = Vec::new();
    for block in blocks.active() {
        let Some(definition) = definitions.get(&block.object_id()) else {
            continue;
        };
        if let PayloadDefinition::Units(UnitDefinition::Reconstructor(config)) =
            &*definition.borrow()
        {
            for upgrade in &config.upgrades {
                if &upgrade[1] == unit {
                    dependencies.push(block.reference());
                }
            }
        }
    }
    dependencies
}
