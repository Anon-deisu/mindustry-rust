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
            costs.insert(context.item_reference(item), 0.9);
        }
        costs.insert(context.item_reference(Items::OXIDE), 0.5);
        costs.insert(context.item_reference(Items::SURGE_ALLOY), 0.7);
        costs.insert(context.item_reference(Items::CARBIDE), 0.3);
        costs.insert(context.item_reference(Items::PHASE_FABRIC), 0.2);
        let cost_multipliers = std::rc::Rc::new(std::cell::RefCell::new(costs));
        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CORE_BASTION });
        let root = tree.node_root(context, "erekir", content, true, |tree, context| {
            tree.get_mut(tree.context().unwrap()).research_cost_multipliers = cost_multipliers;
            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DUCT });
            tree.node_objectives(context, content, vec![Objective::OnPlanet { planet: Planets::EREKIR }], |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DUCT_ROUTER });
                tree.node_default(context, content, |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DUCT_BRIDGE });
                    tree.node_default(context, content, |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ARMORED_DUCT });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_CONVEYOR });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_ROUTER });
                                tree.node_default(context, content, |_, _| {});
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::UNIT_CARGO_LOADER });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::UNIT_CARGO_UNLOAD_POINT });
                            tree.node_default(context, content, |_, _| {});
                        });
                    });
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::OVERFLOW_DUCT });
                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::AEGIS }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::UNDERFLOW_DUCT });
                        tree.node_default(context, content, |_, _| {});
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_CONTAINER });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DUCT_UNLOADER });
                            tree.node_default(context, content, |_, _| {});
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_VAULT });
                            tree.node_default(context, content, |_, _| {});
                        });
                    });
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_MESSAGE });
                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::AEGIS }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CANVAS });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_CANVAS });
                            tree.node_default(context, content, |_, _| {});
                        });
                    });
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_PAYLOAD_CONVEYOR });
                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::ATLAS }], |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PAYLOAD_MASS_DRIVER });
                    let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_ARC_FURNACE });
                    tree.node_objectives(context, content, vec![Objective::Research { content: objective_content_1 }, Objective::OnSector { preset: SectorPresets::SPLIT }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PAYLOAD_LOADER });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PAYLOAD_UNLOADER });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_PAYLOAD_MASS_DRIVER });
                                tree.node_default(context, content, |_, _| {});
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CONSTRUCTOR });
                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::SPLIT }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SMALL_DECONSTRUCTOR });
                            tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::PEAKS }], |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_CONSTRUCTOR });
                                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::SIEGE }], |_, _| {});
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DECONSTRUCTOR });
                                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::SIEGE }], |_, _| {});
                            });
                        });
                    });
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_PAYLOAD_ROUTER });
                    tree.node_default(context, content, |_, _| {});
                });
            });
            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PLASMA_BORE });
            tree.node_default(context, content, |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::IMPACT_DRILL });
                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::AEGIS }], |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_PLASMA_BORE });
                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::CALDERA }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ERUPTION_DRILL });
                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::STRONGHOLD }], |_, _| {});
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_CLIFF_CRUSHER });
                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::STRONGHOLD }], |_, _| {});
                    });
                });
            });
            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TURBINE_CONDENSER });
            tree.node_default(context, content, |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BEAM_NODE });
                tree.node_default(context, content, |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::VENT_CONDENSER });
                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::AEGIS }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CHEMICAL_COMBUSTION_CHAMBER });
                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::BASIN }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PYROLYSIS_GENERATOR });
                            tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::CREVICE }], |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::FLUX_REACTOR });
                                let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CYANOGEN_SYNTHESIZER });
                                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::CROSSROADS }, Objective::Research { content: objective_content_1 }], |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::NEOPLASIA_REACTOR });
                                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::KARST }], |_, _| {});
                                });
                            });
                        });
                    });
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BEAM_TOWER });
                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::PEAKS }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BEAM_LINK });
                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::CROSSROADS }], |_, _| {});
                    });
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REGEN_PROJECTOR });
                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::PEAKS }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BUILD_TOWER });
                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::STRONGHOLD }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SHOCKWAVE_TOWER });
                            tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::SIEGE }], |_, _| {});
                        });
                    });
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_CONDUIT });
                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::AEGIS }], |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_PUMP });
                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::BASIN }], |_, _| {});
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_LIQUID_JUNCTION });
                    tree.node_default(context, content, |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_BRIDGE_CONDUIT });
                        tree.node_default(context, content, |_, _| {});
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_LIQUID_ROUTER });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_LIQUID_CONTAINER });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_LIQUID_TANK });
                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::INTERSECT }], |_, _| {});
                            });
                        });
                    });
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CLIFF_CRUSHER });
                tree.node_default(context, content, |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_ARC_FURNACE });
                    tree.node_default(context, content, |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ELECTROLYZER });
                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::ATLAS }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::OXIDATION_CHAMBER });
                            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TANK_REFABRICATOR });
                            tree.node_objectives(context, content, vec![Objective::Research { content: objective_content_1 }, Objective::OnSector { preset: SectorPresets::MARSH }], |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_CRUCIBLE });
                                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::RAVINE }], |_, _| {});
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::HEAT_REDIRECTOR });
                                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::RAVINE }], |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ELECTRIC_HEATER });
                                    let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::AFFLICT });
                                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::RAVINE }, Objective::Research { content: objective_content_1 }], |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SLAG_HEATER });
                                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::CALDERA }], |_, _| {});
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ATMOSPHERIC_CONCENTRATOR });
                                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::CALDERA }], |tree, context| {
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CYANOGEN_SYNTHESIZER });
                                            tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::SIEGE }], |_, _| {});
                                        });
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CARBIDE_CRUCIBLE });
                                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::CREVICE }], |tree, context| {
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_SYNTHESIZER });
                                            tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::KARST }], |tree, context| {
                                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_HEATER });
                                                let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_SYNTHESIZER });
                                                tree.node_objectives(context, content, vec![Objective::Research { content: objective_content_1 }], |_, _| {});
                                            });
                                        });
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::HEAT_ROUTER });
                                        tree.node_default(context, content, |tree, context| {
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SMALL_HEAT_REDIRECTOR });
                                            tree.node_default(context, content, |_, _| {});
                                        });
                                    });
                                });
                            });
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SLAG_INCINERATOR });
                            tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::BASIN }], |_, _| {});
                        });
                    });
                });
            });
            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BREACH });
            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_ARC_FURNACE });
            let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TANK_FABRICATOR });
            tree.node_objectives(context, content, vec![Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }], |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BERYLLIUM_WALL });
                tree.node_default(context, content, |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BERYLLIUM_WALL_LARGE });
                    tree.node_default(context, content, |_, _| {});
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TUNGSTEN_WALL });
                    tree.node_default(context, content, |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TUNGSTEN_WALL_LARGE });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BLAST_DOOR });
                            tree.node_default(context, content, |_, _| {});
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_SURGE_WALL });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_SURGE_WALL_LARGE });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SHIELDED_WALL });
                                tree.node_default(context, content, |_, _| {});
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CARBIDE_WALL });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CARBIDE_WALL_LARGE });
                            tree.node_default(context, content, |_, _| {});
                        });
                    });
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DIFFUSE });
                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::LAKE }], |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SUBLIMATE });
                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::MARSH }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::AFFLICT });
                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::RAVINE }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TITAN });
                            tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::STRONGHOLD }], |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LUSTRE });
                                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::CREVICE }], |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SMITE });
                                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::KARST }], |_, _| {});
                                });
                            });
                        });
                    });
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DISPERSE });
                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::STRONGHOLD }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SCATHE });
                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::SIEGE }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MALIGN });
                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::KARST }], |_, _| {});
                        });
                    });
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::RADAR });
                let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BEAM_NODE });
                let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TURBINE_CONDENSER });
                let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TANK_FABRICATOR });
                tree.node_objectives(context, content, vec![Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::OnSector { preset: SectorPresets::AEGIS }], |_, _| {});
            });
            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CORE_CITADEL });
            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::PEAKS }], |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CORE_ACROPOLIS });
                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::SIEGE }], |_, _| {});
            });
            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TANK_FABRICATOR });
            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_ARC_FURNACE });
            let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PLASMA_BORE });
            let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TURBINE_CONDENSER });
            tree.node_objectives(context, content, vec![Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }], |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::STELL });
                tree.node_default(context, content, |_, _| {});
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::UNIT_REPAIR_TOWER });
                let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MECH_REFABRICATOR });
                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::RAVINE }, Objective::Research { content: objective_content_1 }], |_, _| {});
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SHIP_FABRICATOR });
                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::LAKE }], |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::ELUDE });
                    tree.node_default(context, content, |_, _| {});
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MECH_FABRICATOR });
                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::INTERSECT }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::MERUI });
                        tree.node_default(context, content, |_, _| {});
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TANK_REFABRICATOR });
                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::ATLAS }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::LOCUS });
                            tree.node_default(context, content, |_, _| {});
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MECH_REFABRICATOR });
                            tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::BASIN }], |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::CLEROI });
                                tree.node_default(context, content, |_, _| {});
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SHIP_REFABRICATOR });
                                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::PEAKS }], |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::AVERT });
                                    tree.node_default(context, content, |_, _| {});
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PRIME_REFABRICATOR });
                                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::STRONGHOLD }], |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::PRECEPT });
                                        tree.node_default(context, content, |_, _| {});
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::ANTHICUS });
                                        tree.node_default(context, content, |_, _| {});
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::OBVIATE });
                                        tree.node_default(context, content, |_, _| {});
                                    });
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TANK_ASSEMBLER });
                                    let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CONSTRUCTOR });
                                    let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ATMOSPHERIC_CONCENTRATOR });
                                    tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::SIEGE }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }], |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::VANQUISH });
                                        tree.node_default(context, content, |tree, context| {
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::CONQUER });
                                            tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::KARST }], |_, _| {});
                                        });
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SHIP_ASSEMBLER });
                                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::CROSSROADS }], |tree, context| {
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::QUELL });
                                            tree.node_default(context, content, |tree, context| {
                                                let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::DISRUPT });
                                                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::KARST }], |_, _| {});
                                            });
                                        });
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MECH_ASSEMBLER });
                                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::CROSSROADS }], |tree, context| {
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::TECTA });
                                            tree.node_default(context, content, |tree, context| {
                                                let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::COLLARIS });
                                                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::KARST }], |_, _| {});
                                            });
                                        });
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BASIC_ASSEMBLER_MODULE });
                                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::KARST }], |_, _| {});
                                    });
                                });
                            });
                        });
                    });
                });
            });
            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::ONSET });
            tree.node_default(context, content, |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::AEGIS });
                let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DUCT_ROUTER });
                let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DUCT_BRIDGE });
                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::ONSET }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }], |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::LAKE });
                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::AEGIS }], |_, _| {});
                    let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::INTERSECT });
                    let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::VENT_CONDENSER });
                    let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SHIP_FABRICATOR });
                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::AEGIS }, Objective::SectorComplete { preset: SectorPresets::LAKE }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::ATLAS });
                        let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MECH_FABRICATOR });
                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::INTERSECT }, Objective::Research { content: objective_content_1 }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::SPLIT });
                            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_PAYLOAD_CONVEYOR });
                            let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REINFORCED_CONTAINER });
                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::ATLAS }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }], |_, _| {});
                            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::BASIN });
                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::ATLAS }], |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::MARSH });
                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::BASIN }], |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::RAVINE });
                                    let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::SLAG });
                                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::MARSH }, Objective::Research { content: objective_content_1 }], |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::CALDERA });
                                        let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::HEAT_REDIRECTOR });
                                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::PEAKS }, Objective::SectorComplete { preset: SectorPresets::RAVINE }, Objective::Research { content: objective_content_1 }], |tree, context| {
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::STRONGHOLD });
                                            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CORE_CITADEL });
                                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::CALDERA }, Objective::Research { content: objective_content_1 }], |tree, context| {
                                                let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::CREVICE });
                                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::STRONGHOLD }], |tree, context| {
                                                    let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::SIEGE });
                                                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::CREVICE }], |tree, context| {
                                                        let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::CROSSROADS });
                                                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::SIEGE }], |tree, context| {
                                                            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::KARST });
                                                            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CORE_ACROPOLIS });
                                                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::CROSSROADS }, Objective::Research { content: objective_content_1 }], |tree, context| {
                                                                let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::ORIGIN });
                                                                let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CORE_ACROPOLIS });
                                                                let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::VANQUISH });
                                                                let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::DISRUPT });
                                                                let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::COLLARIS });
                                                                let objective_content_5 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MALIGN });
                                                                let objective_content_6 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BASIC_ASSEMBLER_MODULE });
                                                                let objective_content_7 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::NEOPLASIA_REACTOR });
                                                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::KARST }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }, Objective::Research { content: objective_content_5 }, Objective::Research { content: objective_content_6 }, Objective::Research { content: objective_content_7 }], |_, _| {});
                                                            });
                                                        });
                                                    });
                                                });
                                            });
                                        });
                                    });
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::PEAKS });
                                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::MARSH }, Objective::SectorComplete { preset: SectorPresets::SPLIT }], |_, _| {});
                                });
                            });
                        });
                    });
                });
            });
            let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::BERYLLIUM });
            tree.node_produce(context, content, Vec::new(), |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::SAND });
                tree.node_produce(context, content, Vec::new(), |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::SILICON });
                    tree.node_produce(context, content, Vec::new(), |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::OXIDE });
                        tree.node_produce(context, content, Vec::new(), |_, _| {});
                    });
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::WATER });
                tree.node_produce(context, content, Vec::new(), |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::OZONE });
                    tree.node_produce(context, content, Vec::new(), |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::HYDROGEN });
                        tree.node_produce(context, content, Vec::new(), |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::NITROGEN });
                            tree.node_produce(context, content, Vec::new(), |_, _| {});
                            let content = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::CYANOGEN });
                            tree.node_produce(context, content, Vec::new(), |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::NEOPLASM });
                                tree.node_produce(context, content, Vec::new(), |_, _| {});
                            });
                        });
                    });
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::GRAPHITE });
                tree.node_produce(context, content, Vec::new(), |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::TUNGSTEN });
                    tree.node_produce(context, content, Vec::new(), |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::SLAG });
                        tree.node_produce(context, content, Vec::new(), |_, _| {});
                        let content = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::ARKYCITE });
                        tree.node_produce(context, content, Vec::new(), |_, _| {});
                        let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::THORIUM });
                        tree.node_produce(context, content, Vec::new(), |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::CARBIDE });
                            tree.node_produce(context, content, Vec::new(), |_, _| {});
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::SURGE_ALLOY });
                        tree.node_produce(context, content, Vec::new(), |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::PHASE_FABRIC });
                            tree.node_produce(context, content, Vec::new(), |_, _| {});
                        });
                    });
                });
            });
        });
        root
    }
}
