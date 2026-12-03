// Source: core/src/mindustry/content/Blocks.java (unit production plans).
// Source: core/src/mindustry/type/UnitType.java (requirements lookup).
use super::{
    AssemblerUnitPlan, Reconstructor, UnitAssembler, UnitAssemblerModule, UnitDefinition,
    UnitFactory, UnitPlan,
};
use crate::{
    ContentId,
    content::{Blocks, Items, UnitTypes},
    ctype::{ContentKey, ContentType},
    type_::{ItemStack, PayloadStack, UnitProductionRecipe},
    world::{
        Block,
        blocks::payloads::{PayloadDefinition, PayloadRuntime},
        consumers::Consumer,
    },
};
use std::collections::BTreeMap;

/// Applies the official subtype data to the canonical content blocks before world installation.
pub fn install(
    blocks: &mut [Block],
    runtime: &mut PayloadRuntime,
    item_count: usize,
    mut initialize: impl FnMut(&mut Block),
) {
    for block in blocks {
        let mut definition = match block.name.as_str() {
            "ground-factory" => {
                let mut config = UnitFactory::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.plans = vec![
                    UnitPlan::new(
                        UnitTypes::DAGGER,
                        900.0,
                        vec![
                            ItemStack::new(Items::SILICON, 10),
                            ItemStack::new(Items::LEAD, 10),
                        ],
                    ),
                    UnitPlan::new(
                        UnitTypes::CRAWLER,
                        600.0,
                        vec![
                            ItemStack::new(Items::SILICON, 8),
                            ItemStack::new(Items::COAL, 10),
                        ],
                    ),
                    UnitPlan::new(
                        UnitTypes::NOVA,
                        2400.0,
                        vec![
                            ItemStack::new(Items::SILICON, 30),
                            ItemStack::new(Items::LEAD, 20),
                            ItemStack::new(Items::TITANIUM, 20),
                        ],
                    ),
                ];
                config.unit.payload.block.accepts_items = true;
                config.init_capacities(item_count);
                UnitDefinition::Factory(config)
            }
            "air-factory" => {
                let mut config = UnitFactory::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.plans = vec![
                    UnitPlan::new(
                        UnitTypes::FLARE,
                        900.0,
                        vec![ItemStack::new(Items::SILICON, 15)],
                    ),
                    UnitPlan::new(
                        UnitTypes::MONO,
                        2100.0,
                        vec![
                            ItemStack::new(Items::SILICON, 30),
                            ItemStack::new(Items::LEAD, 15),
                        ],
                    ),
                ];
                config.unit.payload.block.accepts_items = true;
                config.init_capacities(item_count);
                UnitDefinition::Factory(config)
            }
            "naval-factory" => {
                let mut config = UnitFactory::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.plans = vec![
                    UnitPlan::new(
                        UnitTypes::RISSO,
                        2700.0,
                        vec![
                            ItemStack::new(Items::SILICON, 20),
                            ItemStack::new(Items::METAGLASS, 35),
                        ],
                    ),
                    UnitPlan::new(
                        UnitTypes::RETUSA,
                        2100.0,
                        vec![
                            ItemStack::new(Items::SILICON, 15),
                            ItemStack::new(Items::TITANIUM, 20),
                        ],
                    ),
                ];
                config.unit.payload.block.accepts_items = true;
                config.init_capacities(item_count);
                UnitDefinition::Factory(config)
            }
            "additive-reconstructor" => {
                let mut config = Reconstructor::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.construct_time = 600.0;
                config.upgrades = vec![
                    [UnitTypes::NOVA, UnitTypes::PULSAR],
                    [UnitTypes::DAGGER, UnitTypes::MACE],
                    [UnitTypes::CRAWLER, UnitTypes::ATRAX],
                    [UnitTypes::FLARE, UnitTypes::HORIZON],
                    [UnitTypes::MONO, UnitTypes::POLY],
                    [UnitTypes::RISSO, UnitTypes::MINKE],
                    [UnitTypes::RETUSA, UnitTypes::OXYNOE],
                ];
                config.init_capacities(item_count);
                UnitDefinition::Reconstructor(config)
            }
            "multiplicative-reconstructor" => {
                let mut config = Reconstructor::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.construct_time = 1800.0;
                config.upgrades = vec![
                    [UnitTypes::HORIZON, UnitTypes::ZENITH],
                    [UnitTypes::MACE, UnitTypes::FORTRESS],
                    [UnitTypes::POLY, UnitTypes::MEGA],
                    [UnitTypes::MINKE, UnitTypes::BRYDE],
                    [UnitTypes::PULSAR, UnitTypes::QUASAR],
                    [UnitTypes::ATRAX, UnitTypes::SPIROCT],
                    [UnitTypes::OXYNOE, UnitTypes::CYERCE],
                ];
                config.init_capacities(item_count);
                UnitDefinition::Reconstructor(config)
            }
            "exponential-reconstructor" => {
                let mut config = Reconstructor::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.construct_time = 5400.0;
                config.create_sound = "unitCreateBig".into();
                config.upgrades = vec![
                    [UnitTypes::ZENITH, UnitTypes::ANTUMBRA],
                    [UnitTypes::SPIROCT, UnitTypes::ARKYID],
                    [UnitTypes::FORTRESS, UnitTypes::SCEPTER],
                    [UnitTypes::BRYDE, UnitTypes::SEI],
                    [UnitTypes::MEGA, UnitTypes::QUAD],
                    [UnitTypes::QUASAR, UnitTypes::VELA],
                    [UnitTypes::CYERCE, UnitTypes::AEGIRES],
                ];
                config.init_capacities(item_count);
                UnitDefinition::Reconstructor(config)
            }
            "tetrative-reconstructor" => {
                let mut config = Reconstructor::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.construct_time = 14400.0;
                config.create_sound = "unitCreateBig".into();
                config.upgrades = vec![
                    [UnitTypes::ANTUMBRA, UnitTypes::ECLIPSE],
                    [UnitTypes::ARKYID, UnitTypes::TOXOPID],
                    [UnitTypes::SCEPTER, UnitTypes::REIGN],
                    [UnitTypes::SEI, UnitTypes::OMURA],
                    [UnitTypes::QUAD, UnitTypes::OCT],
                    [UnitTypes::VELA, UnitTypes::CORVUS],
                    [UnitTypes::AEGIRES, UnitTypes::NAVANAX],
                ];
                config.init_capacities(item_count);
                UnitDefinition::Reconstructor(config)
            }
            "tank-fabricator" => {
                let mut config = UnitFactory::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.unit.payload.region_suffix = "-dark".into();
                config.plans = vec![UnitPlan::new(
                    UnitTypes::STELL,
                    2100.0,
                    vec![
                        ItemStack::new(Items::BERYLLIUM, 40),
                        ItemStack::new(Items::SILICON, 50),
                    ],
                )];
                config.unit.payload.block.accepts_items = true;
                config.init_capacities(item_count);
                UnitDefinition::Factory(config)
            }
            "ship-fabricator" => {
                let mut config = UnitFactory::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.unit.payload.region_suffix = "-dark".into();
                config.plans = vec![UnitPlan::new(
                    UnitTypes::ELUDE,
                    2400.0,
                    vec![
                        ItemStack::new(Items::GRAPHITE, 50),
                        ItemStack::new(Items::SILICON, 70),
                    ],
                )];
                config.unit.payload.block.accepts_items = true;
                config.init_capacities(item_count);
                UnitDefinition::Factory(config)
            }
            "mech-fabricator" => {
                let mut config = UnitFactory::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.unit.payload.region_suffix = "-dark".into();
                config.plans = vec![UnitPlan::new(
                    UnitTypes::MERUI,
                    2400.0,
                    vec![
                        ItemStack::new(Items::BERYLLIUM, 50),
                        ItemStack::new(Items::SILICON, 70),
                    ],
                )];
                config.unit.payload.block.accepts_items = true;
                config.init_capacities(item_count);
                UnitDefinition::Factory(config)
            }
            "tank-refabricator" => {
                let mut config = Reconstructor::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.unit.payload.region_suffix = "-dark".into();
                config.construct_time = 1800.0;
                config.show_all_commands = false;
                config.upgrades = vec![[UnitTypes::STELL, UnitTypes::LOCUS]];
                config.init_capacities(item_count);
                UnitDefinition::Reconstructor(config)
            }
            "ship-refabricator" => {
                let mut config = Reconstructor::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.unit.payload.region_suffix = "-dark".into();
                config.construct_time = 3000.0;
                config.show_all_commands = false;
                config.upgrades = vec![[UnitTypes::ELUDE, UnitTypes::AVERT]];
                config.init_capacities(item_count);
                UnitDefinition::Reconstructor(config)
            }
            "mech-refabricator" => {
                let mut config = Reconstructor::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.unit.payload.region_suffix = "-dark".into();
                config.construct_time = 2700.0;
                config.show_all_commands = false;
                config.upgrades = vec![[UnitTypes::MERUI, UnitTypes::CLEROI]];
                config.init_capacities(item_count);
                UnitDefinition::Reconstructor(config)
            }
            "prime-refabricator" => {
                let mut config = Reconstructor::new(block.id, block.name.clone());
                config.unit.payload.block = block.clone();
                config.unit.payload.region_suffix = "-dark".into();
                config.construct_time = 3600.0;
                config.show_all_commands = false;
                config.upgrades = vec![
                    [UnitTypes::LOCUS, UnitTypes::PRECEPT],
                    [UnitTypes::CLEROI, UnitTypes::ANTHICUS],
                    [UnitTypes::AVERT, UnitTypes::OBVIATE],
                ];
                config.init_capacities(item_count);
                UnitDefinition::Reconstructor(config)
            }
            "tank-assembler" => {
                let mut config = UnitAssembler::new(block.id, block.name.clone());
                config.payload.block = block.clone();
                config.payload.region_suffix = "-dark".into();
                config.plans = vec![
                    AssemblerUnitPlan::new(
                        UnitTypes::VANQUISH,
                        3000.0,
                        vec![
                            PayloadStack::new(
                                ContentKey {
                                    content_type: ContentType::Unit,
                                    id: UnitTypes::STELL,
                                },
                                4,
                            ),
                            PayloadStack::new(
                                ContentKey {
                                    content_type: ContentType::Block,
                                    id: Blocks::TUNGSTEN_WALL_LARGE,
                                },
                                10,
                            ),
                        ],
                    ),
                    AssemblerUnitPlan::new(
                        UnitTypes::CONQUER,
                        10800.0,
                        vec![
                            PayloadStack::new(
                                ContentKey {
                                    content_type: ContentType::Unit,
                                    id: UnitTypes::LOCUS,
                                },
                                6,
                            ),
                            PayloadStack::new(
                                ContentKey {
                                    content_type: ContentType::Block,
                                    id: Blocks::CARBIDE_WALL_LARGE,
                                },
                                20,
                            ),
                        ],
                    ),
                ];
                config.area_size = 13;
                config.payload.block.accepts_items = true;
                config.prepare_init();
                UnitDefinition::Assembler(config)
            }
            "ship-assembler" => {
                let mut config = UnitAssembler::new(block.id, block.name.clone());
                config.payload.block = block.clone();
                config.payload.region_suffix = "-dark".into();
                config.plans = vec![
                    AssemblerUnitPlan::new(
                        UnitTypes::QUELL,
                        3600.0,
                        vec![
                            PayloadStack::new(
                                ContentKey {
                                    content_type: ContentType::Unit,
                                    id: UnitTypes::ELUDE,
                                },
                                4,
                            ),
                            PayloadStack::new(
                                ContentKey {
                                    content_type: ContentType::Block,
                                    id: Blocks::BERYLLIUM_WALL_LARGE,
                                },
                                12,
                            ),
                        ],
                    ),
                    AssemblerUnitPlan::new(
                        UnitTypes::DISRUPT,
                        10800.0,
                        vec![
                            PayloadStack::new(
                                ContentKey {
                                    content_type: ContentType::Unit,
                                    id: UnitTypes::AVERT,
                                },
                                6,
                            ),
                            PayloadStack::new(
                                ContentKey {
                                    content_type: ContentType::Block,
                                    id: Blocks::CARBIDE_WALL_LARGE,
                                },
                                20,
                            ),
                        ],
                    ),
                ];
                config.area_size = 13;
                config.payload.block.accepts_items = true;
                config.prepare_init();
                UnitDefinition::Assembler(config)
            }
            "mech-assembler" => {
                let mut config = UnitAssembler::new(block.id, block.name.clone());
                config.payload.block = block.clone();
                config.payload.region_suffix = "-dark".into();
                config.plans = vec![
                    AssemblerUnitPlan::new(
                        UnitTypes::TECTA,
                        4200.0,
                        vec![
                            PayloadStack::new(
                                ContentKey {
                                    content_type: ContentType::Unit,
                                    id: UnitTypes::MERUI,
                                },
                                5,
                            ),
                            PayloadStack::new(
                                ContentKey {
                                    content_type: ContentType::Block,
                                    id: Blocks::TUNGSTEN_WALL_LARGE,
                                },
                                12,
                            ),
                        ],
                    ),
                    AssemblerUnitPlan::new(
                        UnitTypes::COLLARIS,
                        10800.0,
                        vec![
                            PayloadStack::new(
                                ContentKey {
                                    content_type: ContentType::Unit,
                                    id: UnitTypes::CLEROI,
                                },
                                6,
                            ),
                            PayloadStack::new(
                                ContentKey {
                                    content_type: ContentType::Block,
                                    id: Blocks::CARBIDE_WALL_LARGE,
                                },
                                20,
                            ),
                        ],
                    ),
                ];
                config.area_size = 13;
                config.payload.block.accepts_items = true;
                config.prepare_init();
                UnitDefinition::Assembler(config)
            }
            "basic-assembler-module" => {
                let mut config = UnitAssemblerModule::new(block.id, block.name.clone());
                config.payload.block = block.clone();
                config.payload.region_suffix = "-dark".into();
                UnitDefinition::AssemblerModule(config)
            }
            _ => continue,
        };
        initialize(definition.block_mut());
        match &mut definition {
            UnitDefinition::Assembler(config) => {
                config.init_capacities(item_count);
                config.payload.block.has_consumers = true;
            }
            UnitDefinition::Factory(config) => config.unit.payload.block.has_consumers = true,
            _ => {}
        }
        *block = definition.block().clone();
        runtime
            .definitions
            .insert(block.id, PayloadDefinition::Units(definition));
    }
}

pub fn production_recipe(
    definitions: &BTreeMap<ContentId, PayloadDefinition>,
    unit: ContentId,
) -> Option<UnitProductionRecipe<'_>> {
    for definition in definitions.values() {
        if let PayloadDefinition::Units(UnitDefinition::Reconstructor(config)) = definition {
            if let Some(upgrade) = config.upgrades.iter().find(|pair| pair[1] == unit) {
                if let Some(Consumer::Items(items)) = config
                    .unit
                    .payload
                    .block
                    .consumers
                    .iter()
                    .find(|consumer| matches!(consumer, Consumer::Items(_)))
                {
                    return Some(UnitProductionRecipe::Reconstructor {
                        previous: upgrade[0],
                        requirements: &items.items,
                        time: config.construct_time,
                    });
                }
                break;
            }
        }
    }
    for definition in definitions.values() {
        if let PayloadDefinition::Units(UnitDefinition::Factory(config)) = definition {
            if let Some(plan) = config.plans.iter().find(|plan| plan.unit == unit) {
                return Some(UnitProductionRecipe::Factory {
                    requirements: &plan.requirements,
                    time: plan.time,
                });
            }
        }
    }
    for definition in definitions.values() {
        if let PayloadDefinition::Units(UnitDefinition::Assembler(config)) = definition {
            if let Some(plan) = config.plans.iter().find(|plan| plan.unit == unit) {
                return Some(UnitProductionRecipe::Assembler {
                    requirements: &plan.requirements,
                    time: plan.time,
                });
            }
        }
    }
    None
}
pub fn reconstructor_dependencies(
    definitions: &BTreeMap<ContentId, PayloadDefinition>,
    unit: ContentId,
) -> Vec<ContentId> {
    definitions
        .iter()
        .flat_map(|(&block, definition)| match definition {
            PayloadDefinition::Units(UnitDefinition::Reconstructor(config)) => config
                .upgrades
                .iter()
                .filter(move |pair| pair[1] == unit)
                .map(move |_| block)
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        })
        .collect()
}
