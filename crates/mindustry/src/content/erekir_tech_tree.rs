// Source: core/src/mindustry/content/ErekirTechTree.java
use super::{Blocks, Items, Liquids, Planets, SectorPresets, TechTree, TechTreeContext, UnitTypes};
use crate::{
    ctype::{ContentKey, ContentType},
    game::Objective,
};

pub struct ErekirTechTree;
impl ErekirTechTree {
    /// Builds the tree after the caller executes the source rebalance pass.
    pub fn load_tree(
        tree: &mut TechTree,
        context: &mut dyn TechTreeContext,
        item_ids: impl Iterator<Item = crate::ContentId>,
    ) -> super::TechNodeId {
        let mut costs = std::collections::HashMap::new();
        for item in item_ids {
            costs.insert(item, 0.9);
        }
        costs.insert(Items::OXIDE, 0.5);
        costs.insert(Items::SURGE_ALLOY, 0.7);
        costs.insert(Items::CARBIDE, 0.3);
        costs.insert(Items::PHASE_FABRIC, 0.2);
        let cost_multipliers = std::rc::Rc::new(std::cell::RefCell::new(costs));
        let root = tree.node_root(context, "erekir", ContentKey { content_type: ContentType::Block, id: Blocks::CORE_BASTION }, true, |tree, context| {
            tree.get_mut(tree.context().unwrap()).research_cost_multipliers = cost_multipliers;
            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::DUCT }, vec![Objective::OnPlanet { planet: Planets::EREKIR }], |tree, context| {
                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::DUCT_ROUTER }, |tree, context| {
                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::DUCT_BRIDGE }, |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::ARMORED_DUCT }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_CONVEYOR }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_ROUTER }, |_, _| {});
                            });
                        });
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::UNIT_CARGO_LOADER }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::UNIT_CARGO_UNLOAD_POINT }, |_, _| {});
                        });
                    });
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::OVERFLOW_DUCT }, vec![Objective::OnSector { preset: SectorPresets::AEGIS }], |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::UNDERFLOW_DUCT }, |_, _| {});
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_CONTAINER }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::DUCT_UNLOADER }, |_, _| {});
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_VAULT }, |_, _| {});
                        });
                    });
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_MESSAGE }, vec![Objective::OnSector { preset: SectorPresets::AEGIS }], |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::CANVAS }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_CANVAS }, |_, _| {});
                        });
                    });
                });
                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_PAYLOAD_CONVEYOR }, vec![Objective::OnSector { preset: SectorPresets::ATLAS }], |tree, context| {
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::PAYLOAD_MASS_DRIVER }, vec![Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_ARC_FURNACE } }, Objective::OnSector { preset: SectorPresets::SPLIT }], |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PAYLOAD_LOADER }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PAYLOAD_UNLOADER }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_PAYLOAD_MASS_DRIVER }, |_, _| {});
                            });
                        });
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::CONSTRUCTOR }, vec![Objective::OnSector { preset: SectorPresets::SPLIT }], |tree, context| {
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SMALL_DECONSTRUCTOR }, vec![Objective::OnSector { preset: SectorPresets::PEAKS }], |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_CONSTRUCTOR }, vec![Objective::OnSector { preset: SectorPresets::SIEGE }], |_, _| {});
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::DECONSTRUCTOR }, vec![Objective::OnSector { preset: SectorPresets::SIEGE }], |_, _| {});
                            });
                        });
                    });
                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_PAYLOAD_ROUTER }, |_, _| {});
                });
            });
            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PLASMA_BORE }, |tree, context| {
                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::IMPACT_DRILL }, vec![Objective::OnSector { preset: SectorPresets::AEGIS }], |tree, context| {
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_PLASMA_BORE }, vec![Objective::OnSector { preset: SectorPresets::CALDERA }], |tree, context| {
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::ERUPTION_DRILL }, vec![Objective::OnSector { preset: SectorPresets::STRONGHOLD }], |_, _| {});
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_CLIFF_CRUSHER }, vec![Objective::OnSector { preset: SectorPresets::STRONGHOLD }], |_, _| {});
                    });
                });
            });
            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::TURBINE_CONDENSER }, |tree, context| {
                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::BEAM_NODE }, |tree, context| {
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::VENT_CONDENSER }, vec![Objective::OnSector { preset: SectorPresets::AEGIS }], |tree, context| {
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::CHEMICAL_COMBUSTION_CHAMBER }, vec![Objective::OnSector { preset: SectorPresets::BASIN }], |tree, context| {
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::PYROLYSIS_GENERATOR }, vec![Objective::OnSector { preset: SectorPresets::CREVICE }], |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::FLUX_REACTOR }, vec![Objective::OnSector { preset: SectorPresets::CROSSROADS }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::CYANOGEN_SYNTHESIZER } }], |tree, context| {
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::NEOPLASIA_REACTOR }, vec![Objective::OnSector { preset: SectorPresets::KARST }], |_, _| {});
                                });
                            });
                        });
                    });
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::BEAM_TOWER }, vec![Objective::OnSector { preset: SectorPresets::PEAKS }], |tree, context| {
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::BEAM_LINK }, vec![Objective::OnSector { preset: SectorPresets::CROSSROADS }], |_, _| {});
                    });
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::REGEN_PROJECTOR }, vec![Objective::OnSector { preset: SectorPresets::PEAKS }], |tree, context| {
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::BUILD_TOWER }, vec![Objective::OnSector { preset: SectorPresets::STRONGHOLD }], |tree, context| {
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SHOCKWAVE_TOWER }, vec![Objective::OnSector { preset: SectorPresets::SIEGE }], |_, _| {});
                        });
                    });
                });
                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_CONDUIT }, vec![Objective::OnSector { preset: SectorPresets::AEGIS }], |tree, context| {
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_PUMP }, vec![Objective::OnSector { preset: SectorPresets::BASIN }], |_, _| {});
                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_LIQUID_JUNCTION }, |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_BRIDGE_CONDUIT }, |_, _| {});
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_LIQUID_ROUTER }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_LIQUID_CONTAINER }, |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_LIQUID_TANK }, vec![Objective::SectorComplete { preset: SectorPresets::INTERSECT }], |_, _| {});
                            });
                        });
                    });
                });
                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::CLIFF_CRUSHER }, |tree, context| {
                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_ARC_FURNACE }, |tree, context| {
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::ELECTROLYZER }, vec![Objective::OnSector { preset: SectorPresets::ATLAS }], |tree, context| {
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::OXIDATION_CHAMBER }, vec![Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::TANK_REFABRICATOR } }, Objective::OnSector { preset: SectorPresets::MARSH }], |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_CRUCIBLE }, vec![Objective::OnSector { preset: SectorPresets::RAVINE }], |_, _| {});
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::HEAT_REDIRECTOR }, vec![Objective::OnSector { preset: SectorPresets::RAVINE }], |tree, context| {
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::ELECTRIC_HEATER }, vec![Objective::OnSector { preset: SectorPresets::RAVINE }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::AFFLICT } }], |tree, context| {
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SLAG_HEATER }, vec![Objective::OnSector { preset: SectorPresets::CALDERA }], |_, _| {});
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::ATMOSPHERIC_CONCENTRATOR }, vec![Objective::OnSector { preset: SectorPresets::CALDERA }], |tree, context| {
                                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::CYANOGEN_SYNTHESIZER }, vec![Objective::OnSector { preset: SectorPresets::SIEGE }], |_, _| {});
                                        });
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::CARBIDE_CRUCIBLE }, vec![Objective::OnSector { preset: SectorPresets::CREVICE }], |tree, context| {
                                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_SYNTHESIZER }, vec![Objective::OnSector { preset: SectorPresets::KARST }], |tree, context| {
                                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_HEATER }, vec![Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_SYNTHESIZER } }], |_, _| {});
                                            });
                                        });
                                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::HEAT_ROUTER }, |tree, context| {
                                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SMALL_HEAT_REDIRECTOR }, |_, _| {});
                                        });
                                    });
                                });
                            });
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SLAG_INCINERATOR }, vec![Objective::OnSector { preset: SectorPresets::BASIN }], |_, _| {});
                        });
                    });
                });
            });
            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::BREACH }, vec![Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_ARC_FURNACE } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::TANK_FABRICATOR } }], |tree, context| {
                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::BERYLLIUM_WALL }, |tree, context| {
                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::BERYLLIUM_WALL_LARGE }, |_, _| {});
                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::TUNGSTEN_WALL }, |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::TUNGSTEN_WALL_LARGE }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::BLAST_DOOR }, |_, _| {});
                        });
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_SURGE_WALL }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_SURGE_WALL_LARGE }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SHIELDED_WALL }, |_, _| {});
                            });
                        });
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::CARBIDE_WALL }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::CARBIDE_WALL_LARGE }, |_, _| {});
                        });
                    });
                });
                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::DIFFUSE }, vec![Objective::OnSector { preset: SectorPresets::LAKE }], |tree, context| {
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SUBLIMATE }, vec![Objective::OnSector { preset: SectorPresets::MARSH }], |tree, context| {
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::AFFLICT }, vec![Objective::OnSector { preset: SectorPresets::RAVINE }], |tree, context| {
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::TITAN }, vec![Objective::OnSector { preset: SectorPresets::STRONGHOLD }], |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::LUSTRE }, vec![Objective::OnSector { preset: SectorPresets::CREVICE }], |tree, context| {
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SMITE }, vec![Objective::OnSector { preset: SectorPresets::KARST }], |_, _| {});
                                });
                            });
                        });
                    });
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::DISPERSE }, vec![Objective::OnSector { preset: SectorPresets::STRONGHOLD }], |tree, context| {
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SCATHE }, vec![Objective::OnSector { preset: SectorPresets::SIEGE }], |tree, context| {
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::MALIGN }, vec![Objective::SectorComplete { preset: SectorPresets::KARST }], |_, _| {});
                        });
                    });
                });
                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::RADAR }, vec![Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::BEAM_NODE } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::TURBINE_CONDENSER } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::TANK_FABRICATOR } }, Objective::OnSector { preset: SectorPresets::AEGIS }], |_, _| {});
            });
            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::CORE_CITADEL }, vec![Objective::SectorComplete { preset: SectorPresets::PEAKS }], |tree, context| {
                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::CORE_ACROPOLIS }, vec![Objective::SectorComplete { preset: SectorPresets::SIEGE }], |_, _| {});
            });
            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::TANK_FABRICATOR }, vec![Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_ARC_FURNACE } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::PLASMA_BORE } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::TURBINE_CONDENSER } }], |tree, context| {
                tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::STELL }, |_, _| {});
                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::UNIT_REPAIR_TOWER }, vec![Objective::OnSector { preset: SectorPresets::RAVINE }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::MECH_REFABRICATOR } }], |_, _| {});
                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SHIP_FABRICATOR }, vec![Objective::OnSector { preset: SectorPresets::LAKE }], |tree, context| {
                    tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::ELUDE }, |_, _| {});
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::MECH_FABRICATOR }, vec![Objective::OnSector { preset: SectorPresets::INTERSECT }], |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::MERUI }, |_, _| {});
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::TANK_REFABRICATOR }, vec![Objective::OnSector { preset: SectorPresets::ATLAS }], |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::LOCUS }, |_, _| {});
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::MECH_REFABRICATOR }, vec![Objective::OnSector { preset: SectorPresets::BASIN }], |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::CLEROI }, |_, _| {});
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SHIP_REFABRICATOR }, vec![Objective::OnSector { preset: SectorPresets::PEAKS }], |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::AVERT }, |_, _| {});
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::PRIME_REFABRICATOR }, vec![Objective::OnSector { preset: SectorPresets::STRONGHOLD }], |tree, context| {
                                        tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::PRECEPT }, |_, _| {});
                                        tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::ANTHICUS }, |_, _| {});
                                        tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::OBVIATE }, |_, _| {});
                                    });
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::TANK_ASSEMBLER }, vec![Objective::OnSector { preset: SectorPresets::SIEGE }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::CONSTRUCTOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::ATMOSPHERIC_CONCENTRATOR } }], |tree, context| {
                                        tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::VANQUISH }, |tree, context| {
                                            tree.node_objectives(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::CONQUER }, vec![Objective::OnSector { preset: SectorPresets::KARST }], |_, _| {});
                                        });
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SHIP_ASSEMBLER }, vec![Objective::OnSector { preset: SectorPresets::CROSSROADS }], |tree, context| {
                                            tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::QUELL }, |tree, context| {
                                                tree.node_objectives(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::DISRUPT }, vec![Objective::OnSector { preset: SectorPresets::KARST }], |_, _| {});
                                            });
                                        });
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::MECH_ASSEMBLER }, vec![Objective::OnSector { preset: SectorPresets::CROSSROADS }], |tree, context| {
                                            tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::TECTA }, |tree, context| {
                                                tree.node_objectives(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::COLLARIS }, vec![Objective::OnSector { preset: SectorPresets::KARST }], |_, _| {});
                                            });
                                        });
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::BASIC_ASSEMBLER_MODULE }, vec![Objective::SectorComplete { preset: SectorPresets::KARST }], |_, _| {});
                                    });
                                });
                            });
                        });
                    });
                });
            });
            tree.node_default(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::ONSET }, |tree, context| {
                tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::AEGIS }, vec![Objective::SectorComplete { preset: SectorPresets::ONSET }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::DUCT_ROUTER } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::DUCT_BRIDGE } }], |tree, context| {
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::LAKE }, vec![Objective::SectorComplete { preset: SectorPresets::AEGIS }], |_, _| {});
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::INTERSECT }, vec![Objective::SectorComplete { preset: SectorPresets::AEGIS }, Objective::SectorComplete { preset: SectorPresets::LAKE }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::VENT_CONDENSER } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SHIP_FABRICATOR } }], |tree, context| {
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::ATLAS }, vec![Objective::SectorComplete { preset: SectorPresets::INTERSECT }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::MECH_FABRICATOR } }], |tree, context| {
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::SPLIT }, vec![Objective::SectorComplete { preset: SectorPresets::ATLAS }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_PAYLOAD_CONVEYOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_CONTAINER } }], |_, _| {});
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::BASIN }, vec![Objective::SectorComplete { preset: SectorPresets::ATLAS }], |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::MARSH }, vec![Objective::SectorComplete { preset: SectorPresets::BASIN }], |tree, context| {
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::RAVINE }, vec![Objective::SectorComplete { preset: SectorPresets::MARSH }, Objective::Research { content: ContentKey { content_type: ContentType::Liquid, id: Liquids::SLAG } }], |tree, context| {
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::CALDERA }, vec![Objective::SectorComplete { preset: SectorPresets::PEAKS }, Objective::SectorComplete { preset: SectorPresets::RAVINE }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::HEAT_REDIRECTOR } }], |tree, context| {
                                            tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::STRONGHOLD }, vec![Objective::SectorComplete { preset: SectorPresets::CALDERA }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::CORE_CITADEL } }], |tree, context| {
                                                tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::CREVICE }, vec![Objective::SectorComplete { preset: SectorPresets::STRONGHOLD }], |tree, context| {
                                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::SIEGE }, vec![Objective::SectorComplete { preset: SectorPresets::CREVICE }], |tree, context| {
                                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::CROSSROADS }, vec![Objective::SectorComplete { preset: SectorPresets::SIEGE }], |tree, context| {
                                                            tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::KARST }, vec![Objective::SectorComplete { preset: SectorPresets::CROSSROADS }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::CORE_ACROPOLIS } }], |tree, context| {
                                                                tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::ORIGIN }, vec![Objective::SectorComplete { preset: SectorPresets::KARST }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::CORE_ACROPOLIS } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::VANQUISH } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::DISRUPT } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::COLLARIS } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::MALIGN } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::BASIC_ASSEMBLER_MODULE } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::NEOPLASIA_REACTOR } }], |_, _| {});
                                                            });
                                                        });
                                                    });
                                                });
                                            });
                                        });
                                    });
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::PEAKS }, vec![Objective::SectorComplete { preset: SectorPresets::MARSH }, Objective::SectorComplete { preset: SectorPresets::SPLIT }], |_, _| {});
                                });
                            });
                        });
                    });
                });
            });
            tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::BERYLLIUM }, Vec::new(), |tree, context| {
                tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::SAND }, Vec::new(), |tree, context| {
                    tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::SILICON }, Vec::new(), |tree, context| {
                        tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::OXIDE }, Vec::new(), |_, _| {});
                    });
                });
                tree.node_produce(context, ContentKey { content_type: ContentType::Liquid, id: Liquids::WATER }, Vec::new(), |tree, context| {
                    tree.node_produce(context, ContentKey { content_type: ContentType::Liquid, id: Liquids::OZONE }, Vec::new(), |tree, context| {
                        tree.node_produce(context, ContentKey { content_type: ContentType::Liquid, id: Liquids::HYDROGEN }, Vec::new(), |tree, context| {
                            tree.node_produce(context, ContentKey { content_type: ContentType::Liquid, id: Liquids::NITROGEN }, Vec::new(), |_, _| {});
                            tree.node_produce(context, ContentKey { content_type: ContentType::Liquid, id: Liquids::CYANOGEN }, Vec::new(), |tree, context| {
                                tree.node_produce(context, ContentKey { content_type: ContentType::Liquid, id: Liquids::NEOPLASM }, Vec::new(), |_, _| {});
                            });
                        });
                    });
                });
                tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::GRAPHITE }, Vec::new(), |tree, context| {
                    tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::TUNGSTEN }, Vec::new(), |tree, context| {
                        tree.node_produce(context, ContentKey { content_type: ContentType::Liquid, id: Liquids::SLAG }, Vec::new(), |_, _| {});
                        tree.node_produce(context, ContentKey { content_type: ContentType::Liquid, id: Liquids::ARKYCITE }, Vec::new(), |_, _| {});
                        tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::THORIUM }, Vec::new(), |tree, context| {
                            tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::CARBIDE }, Vec::new(), |_, _| {});
                        });
                        tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::SURGE_ALLOY }, Vec::new(), |tree, context| {
                            tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::PHASE_FABRIC }, Vec::new(), |_, _| {});
                        });
                    });
                });
            });
        });
        root
    }
}
