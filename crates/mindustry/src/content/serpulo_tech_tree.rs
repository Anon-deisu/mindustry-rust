// Source: core/src/mindustry/content/SerpuloTechTree.java
use super::{Blocks, Items, Liquids, SectorPresets, TechTree, TechTreeContext, UnitTypes};
use crate::{
    ctype::{ContentKey, ContentType},
    game::Objective,
    type_::ItemStack,
};

pub struct SerpuloTechTree;
impl SerpuloTechTree {
    pub fn load(tree: &mut TechTree, context: &mut dyn TechTreeContext) -> super::TechNodeId {
        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CORE_SHARD });
        let root = tree.node_root(context, "serpulo", content, false, |tree, context| {
            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CONVEYOR });
            tree.node_default(context, content, |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::JUNCTION });
                tree.node_default(context, content, |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ROUTER });
                    tree.node_default(context, content, |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ADVANCED_LAUNCH_PAD });
                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::EXTRACTION_OUTPOST }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LANDING_PAD });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::INTERPLANETARY_ACCELERATOR });
                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::PLANETARY_TERMINAL }], |_, _| {});
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DISTRIBUTOR });
                        tree.node_default(context, content, |_, _| {});
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SORTER });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::INVERTED_SORTER });
                            tree.node_default(context, content, |_, _| {});
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::OVERFLOW_GATE });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::UNDERFLOW_GATE });
                                tree.node_default(context, content, |_, _| {});
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CONTAINER });
                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::BIOMASS_FACILITY }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::UNLOADER });
                            tree.node_default(context, content, |_, _| {});
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::VAULT });
                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::STAINED_MOUNTAINS }], |_, _| {});
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ITEM_BRIDGE });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TITANIUM_CONVEYOR });
                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::CRATERED_BATTLEGROUND }], |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MASS_DRIVER });
                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::TAR_FIELDS }], |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_CONVEYOR });
                                    tree.node_default(context, content, |_, _| {});
                                });
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PAYLOAD_CONVEYOR });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PAYLOAD_ROUTER });
                                    tree.node_default(context, content, |_, _| {});
                                });
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PLASTANIUM_CONVEYOR });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ARMORED_CONVEYOR });
                                    tree.node_default(context, content, |_, _| {});
                                });
                            });
                        });
                    });
                });
            });
            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CORE_FOUNDATION });
            tree.node_default(context, content, |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CORE_NUCLEUS });
                tree.node_default(context, content, |_, _| {});
            });
            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MECHANICAL_DRILL });
            tree.node_default(context, content, |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MECHANICAL_PUMP });
                tree.node_default(context, content, |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CONDUIT });
                    tree.node_default(context, content, |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LIQUID_JUNCTION });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LIQUID_ROUTER });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LIQUID_CONTAINER });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LIQUID_TANK });
                                    tree.node_default(context, content, |_, _| {});
                                });
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BRIDGE_CONDUIT });
                                tree.node_default(context, content, |_, _| {});
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PULSE_CONDUIT });
                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }], |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_CONDUIT });
                                    tree.node_default(context, content, |_, _| {});
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PLATED_CONDUIT });
                                    tree.node_default(context, content, |_, _| {});
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ROTARY_PUMP });
                                    tree.node_default(context, content, |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::IMPULSE_PUMP });
                                        tree.node_default(context, content, |_, _| {});
                                    });
                                });
                            });
                        });
                    });
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::GRAPHITE_PRESS });
                tree.node_default(context, content, |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PNEUMATIC_DRILL });
                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::FROZEN_FOREST }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CULTIVATOR });
                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::BIOMASS_FACILITY }], |_, _| {});
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LASER_DRILL });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BLAST_DRILL });
                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::NUCLEAR_COMPLEX }], |_, _| {});
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::WATER_EXTRACTOR });
                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::SALT_FLATS }], |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::OIL_EXTRACTOR });
                                tree.node_default(context, content, |_, _| {});
                            });
                        });
                    });
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PYRATITE_MIXER });
                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::CRATERED_BATTLEGROUND }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BLAST_MIXER });
                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::FACILITY32M }], |_, _| {});
                    });
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_SMELTER });
                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::FROZEN_FOREST }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SPORE_PRESS });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::COAL_CENTRIFUGE });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MULTI_PRESS });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_CRUCIBLE });
                                    tree.node_default(context, content, |_, _| {});
                                });
                            });
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PLASTANIUM_COMPRESSOR });
                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }], |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_WEAVER });
                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::IMPACT0078 }], |_, _| {});
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::KILN });
                        tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::CRATERED_BATTLEGROUND }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PULVERIZER });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::INCINERATOR });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MELTER });
                                    tree.node_default(context, content, |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_SMELTER });
                                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::COASTLINE }], |_, _| {});
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SEPARATOR });
                                        tree.node_default(context, content, |tree, context| {
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DISASSEMBLER });
                                            tree.node_default(context, content, |_, _| {});
                                        });
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CRYOFLUID_MIXER });
                                        tree.node_default(context, content, |_, _| {});
                                    });
                                });
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MICRO_PROCESSOR });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SWITCH_BLOCK });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MESSAGE });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LOGIC_DISPLAY });
                                    tree.node_default(context, content, |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_LOGIC_DISPLAY });
                                        tree.node_default(context, content, |_, _| {});
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TILE_LOGIC_DISPLAY });
                                        tree.node_default(context, content, |_, _| {});
                                    });
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MEMORY_CELL });
                                    tree.node_default(context, content, |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MEMORY_BANK });
                                        tree.node_default(context, content, |_, _| {});
                                    });
                                });
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LOGIC_PROCESSOR });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::HYPER_PROCESSOR });
                                    tree.node_default(context, content, |_, _| {});
                                });
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ILLUMINATOR });
                        tree.node_default(context, content, |_, _| {});
                    });
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::COMBUSTION_GENERATOR });
                let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::COAL });
                tree.node_objectives(context, content, vec![Objective::Research { content: objective_content_1 }], |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::POWER_NODE });
                    tree.node_default(context, content, |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::POWER_NODE_LARGE });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DIODE });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_TOWER });
                                tree.node_default(context, content, |_, _| {});
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BATTERY });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::BATTERY_LARGE });
                            tree.node_default(context, content, |_, _| {});
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MENDER });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MEND_PROJECTOR });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::FORCE_PROJECTOR });
                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::IMPACT0078 }], |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::OVERDRIVE_PROJECTOR });
                                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::IMPACT0078 }], |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::OVERDRIVE_DOME });
                                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::DESOLATE_RIFT }], |_, _| {});
                                    });
                                });
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REPAIR_POINT });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::REPAIR_TURRET });
                                    tree.node_default(context, content, |_, _| {});
                                });
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::STEAM_GENERATOR });
                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::CRATERED_BATTLEGROUND }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::THERMAL_GENERATOR });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DIFFERENTIAL_GENERATOR });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::THORIUM_REACTOR });
                                    let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::CRYOFLUID });
                                    tree.node_objectives(context, content, vec![Objective::Research { content: objective_content_1 }, Objective::OnSector { preset: SectorPresets::NUCLEAR_COMPLEX }], |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::IMPACT_REACTOR });
                                        tree.node_default(context, content, |_, _| {});
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::RTG_GENERATOR });
                                        tree.node_default(context, content, |_, _| {});
                                    });
                                });
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SOLAR_PANEL });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_SOLAR_PANEL });
                            tree.node_default(context, content, |_, _| {});
                        });
                    });
                });
            });
            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DUO });
            tree.node_default(context, content, |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::COPPER_WALL });
                tree.node_default(context, content, |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::COPPER_WALL_LARGE });
                    tree.node_default(context, content, |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SCRAP_WALL });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SCRAP_WALL_LARGE });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SCRAP_WALL_HUGE });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SCRAP_WALL_GIGANTIC });
                                    tree.node_default(context, content, |_, _| {});
                                });
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TITANIUM_WALL });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TITANIUM_WALL_LARGE });
                            tree.node_default(context, content, |_, _| {});
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DOOR });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DOOR_LARGE });
                                tree.node_default(context, content, |_, _| {});
                            });
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PLASTANIUM_WALL });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PLASTANIUM_WALL_LARGE });
                                tree.node_default(context, content, |_, _| {});
                            });
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::THORIUM_WALL });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::THORIUM_WALL_LARGE });
                                tree.node_default(context, content, |_, _| {});
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_WALL });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_WALL_LARGE });
                                    tree.node_default(context, content, |_, _| {});
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_WALL });
                                    tree.node_default(context, content, |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_WALL_LARGE });
                                        tree.node_default(context, content, |_, _| {});
                                    });
                                });
                            });
                        });
                    });
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SCATTER });
                tree.node_default(context, content, |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::HAIL });
                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::CRATERED_BATTLEGROUND }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SALVO });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SWARMER });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CYCLONE });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SPECTRE });
                                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::NUCLEAR_COMPLEX }], |_, _| {});
                                });
                            });
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::RIPPLE });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::FUSE });
                                tree.node_default(context, content, |_, _| {});
                            });
                        });
                    });
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ARC });
                tree.node_objectives(context, content, vec![Objective::OnSector { preset: SectorPresets::FROZEN_FOREST }], |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SCORCH });
                    tree.node_default(context, content, |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::WAVE });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PARALLAX });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SEGMENT });
                                tree.node_default(context, content, |_, _| {});
                            });
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TSUNAMI });
                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::NAVAL_FORTRESS }], |_, _| {});
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LANCER });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MELTDOWN });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::FORESHADOW });
                                tree.node_default(context, content, |_, _| {});
                            });
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SHOCK_MINE });
                            tree.node_default(context, content, |_, _| {});
                        });
                    });
                });
            });
            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::GROUND_FACTORY });
            tree.node_default(context, content, |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::DAGGER });
                tree.node_default(context, content, |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::MACE });
                    tree.node_default(context, content, |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::FORTRESS });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::SCEPTER });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::REIGN });
                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::DESOLATE_RIFT }], |_, _| {});
                            });
                        });
                    });
                    let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::NOVA });
                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::FUNGAL_PASS }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::PULSAR });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::QUASAR });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::VELA });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::CORVUS });
                                    tree.node_default(context, content, |_, _| {});
                                });
                            });
                        });
                    });
                    let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::CRAWLER });
                    tree.node(context, content, vec![ItemStack::new(Items::SILICON, 400), ItemStack::new(Items::GRAPHITE, 400)], Vec::new(), |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::ATRAX });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::SPIROCT });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::ARKYID });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::TOXOPID });
                                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::MYCELIAL_BASTION }], |_, _| {});
                                });
                            });
                        });
                    });
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::AIR_FACTORY });
                tree.node_default(context, content, |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::FLARE });
                    tree.node_default(context, content, |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::HORIZON });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::ZENITH });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::ANTUMBRA });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::ECLIPSE });
                                    tree.node_default(context, content, |_, _| {});
                                });
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::MONO });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::POLY });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::MEGA });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::QUAD });
                                    tree.node_default(context, content, |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::OCT });
                                        tree.node_default(context, content, |_, _| {});
                                    });
                                });
                            });
                        });
                    });
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::NAVAL_FACTORY });
                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::RUINOUS_SHORES }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::RISSO });
                        tree.node_default(context, content, |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::MINKE });
                            tree.node_default(context, content, |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::BRYDE });
                                tree.node_default(context, content, |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::SEI });
                                    tree.node_default(context, content, |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::OMURA });
                                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::LITTORAL_SHIPYARD }], |_, _| {});
                                    });
                                });
                            });
                            let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::RETUSA });
                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }], |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::OXYNOE });
                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::COASTLINE }], |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::CYERCE });
                                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::PERILOUS_HARBOR }], |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::AEGIRES });
                                        tree.node_default(context, content, |tree, context| {
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::NAVANAX });
                                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::NAVAL_FORTRESS }], |_, _| {});
                                        });
                                    });
                                });
                            });
                        });
                    });
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ADDITIVE_RECONSTRUCTOR });
                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::FUNGAL_PASS }], |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MULTIPLICATIVE_RECONSTRUCTOR });
                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::FRONTIER }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::EXPONENTIAL_RECONSTRUCTOR });
                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::OVERGROWTH }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TETRATIVE_RECONSTRUCTOR });
                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::MYCELIAL_BASTION }], |_, _| {});
                        });
                    });
                });
            });
            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::GROUND_ZERO });
            tree.node_default(context, content, |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::FROZEN_FOREST });
                let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::JUNCTION });
                let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ROUTER });
                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::GROUND_ZERO }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }], |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::CRATERED_BATTLEGROUND });
                    let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MENDER });
                    let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::COMBUSTION_GENERATOR });
                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::FROZEN_FOREST }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }], |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::RUINOUS_SHORES });
                        let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::GRAPHITE_PRESS });
                        let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::KILN });
                        let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MECHANICAL_PUMP });
                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::CRATERED_BATTLEGROUND }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::WINDSWEPT_ISLANDS });
                            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PNEUMATIC_DRILL });
                            let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::HAIL });
                            let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_SMELTER });
                            let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::STEAM_GENERATOR });
                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::RUINOUS_SHORES }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }], |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::SALT_FLATS });
                                let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::GROUND_FACTORY });
                                let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ADDITIVE_RECONSTRUCTOR });
                                let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::AIR_FACTORY });
                                let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::DOOR });
                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }, Objective::SectorComplete { preset: SectorPresets::FUNGAL_PASS }, Objective::SectorComplete { preset: SectorPresets::FRONTIER }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }], |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::TAR_FIELDS });
                                    let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::COAL_CENTRIFUGE });
                                    let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CONDUIT });
                                    let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::WAVE });
                                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::SALT_FLATS }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }], |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::IMPACT0078 });
                                        let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::THORIUM });
                                        let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LANCER });
                                        let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SALVO });
                                        let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CORE_FOUNDATION });
                                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::TAR_FIELDS }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }], |tree, context| {
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::DESOLATE_RIFT });
                                            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::THERMAL_GENERATOR });
                                            let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::THORIUM_REACTOR });
                                            let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CORE_NUCLEUS });
                                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::IMPACT0078 }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }], |tree, context| {
                                                let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::PLANETARY_TERMINAL });
                                                let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::OMURA });
                                                let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ADVANCED_LAUNCH_PAD });
                                                let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MASS_DRIVER });
                                                let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::IMPACT_REACTOR });
                                                let objective_content_5 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::TETRATIVE_RECONSTRUCTOR });
                                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::DESOLATE_RIFT }, Objective::SectorComplete { preset: SectorPresets::NUCLEAR_COMPLEX }, Objective::SectorComplete { preset: SectorPresets::EXTRACTION_OUTPOST }, Objective::SectorComplete { preset: SectorPresets::MYCELIAL_BASTION }, Objective::SectorComplete { preset: SectorPresets::LITTORAL_SHIPYARD }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }, Objective::Research { content: objective_content_5 }], |_, _| {});
                                            });
                                        });
                                    });
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::COASTLINE });
                                    let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::NAVAL_FACTORY });
                                    let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PAYLOAD_CONVEYOR });
                                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::TAR_FIELDS }, Objective::SectorComplete { preset: SectorPresets::SALT_FLATS }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }], |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::TESTING_GROUNDS });
                                        let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CRYOFLUID_MIXER });
                                        let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::CRYOFLUID });
                                        let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::WATER_EXTRACTOR });
                                        let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::RIPPLE });
                                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::COASTLINE }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }], |_, _| {});
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::NAVAL_FORTRESS });
                                        let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CORE_NUCLEUS });
                                        let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MASS_DRIVER });
                                        let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::OXYNOE });
                                        let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::MINKE });
                                        let objective_content_5 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::BRYDE });
                                        let objective_content_6 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CYCLONE });
                                        let objective_content_7 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::RIPPLE });
                                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::COASTLINE }, Objective::SectorComplete { preset: SectorPresets::EXTRACTION_OUTPOST }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }, Objective::Research { content: objective_content_5 }, Objective::Research { content: objective_content_6 }, Objective::Research { content: objective_content_7 }], |tree, context| {
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::SUNKEN_PIER });
                                            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MULTIPLICATIVE_RECONSTRUCTOR });
                                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::NAVAL_FORTRESS }, Objective::SectorComplete { preset: SectorPresets::COASTLINE }, Objective::Research { content: objective_content_1 }], |_, _| {});
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::WEATHERED_CHANNELS });
                                            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::BRYDE });
                                            let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_SMELTER });
                                            let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::OVERDRIVE_PROJECTOR });
                                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::IMPACT0078 }, Objective::SectorComplete { preset: SectorPresets::NAVAL_FORTRESS }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }], |_, _| {});
                                        });
                                    });
                                });
                            });
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::BIOMASS_FACILITY });
                        let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::POWER_NODE });
                        let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::STEAM_GENERATOR });
                        let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SCATTER });
                        let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::GRAPHITE_PRESS });
                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::CRATERED_BATTLEGROUND }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }], |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::STAINED_MOUNTAINS });
                            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PNEUMATIC_DRILL });
                            let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_SMELTER });
                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::BIOMASS_FACILITY }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }], |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::FACILITY32M });
                                let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::PLASTANIUM_COMPRESSOR });
                                let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LANCER });
                                let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SALVO });
                                tree.node_objectives(context, content, vec![Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::SectorComplete { preset: SectorPresets::STAINED_MOUNTAINS }, Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }], |_, _| {});
                                let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::INFESTED_CANYONS });
                                let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::NAVAL_FACTORY });
                                let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::RISSO });
                                let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::MINKE });
                                let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ADDITIVE_RECONSTRUCTOR });
                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::FUNGAL_PASS }, Objective::SectorComplete { preset: SectorPresets::FRONTIER }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }], |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::NUCLEAR_COMPLEX });
                                    let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::THERMAL_GENERATOR });
                                    let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::LASER_DRILL });
                                    let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::PLASTANIUM });
                                    let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SWARMER });
                                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::INFESTED_CANYONS }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }], |_, _| {});
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::TAINTED_WOODS });
                                    let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::SPORE_POD });
                                    let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::PLASTANIUM });
                                    let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::WAVE });
                                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::INFESTED_CANYONS }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }], |_, _| {});
                                });
                            });
                            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::FUNGAL_PASS });
                            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::GROUND_FACTORY });
                            let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::DAGGER });
                            tree.node_objectives(context, content, vec![Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }], |tree, context| {
                                let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::FRONTIER });
                                let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::GROUND_FACTORY });
                                let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::AIR_FACTORY });
                                let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ADDITIVE_RECONSTRUCTOR });
                                let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::MACE });
                                let objective_content_5 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::MONO });
                                tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::BIOMASS_FACILITY }, Objective::SectorComplete { preset: SectorPresets::FUNGAL_PASS }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }, Objective::Research { content: objective_content_5 }], |tree, context| {
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::PERILOUS_HARBOR });
                                    let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::NAVAL_FACTORY });
                                    let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::RISSO });
                                    let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::RETUSA });
                                    let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::STEAM_GENERATOR });
                                    let objective_content_5 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CULTIVATOR });
                                    let objective_content_6 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::COAL_CENTRIFUGE });
                                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::BIOMASS_FACILITY }, Objective::SectorComplete { preset: SectorPresets::FRONTIER }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }, Objective::Research { content: objective_content_5 }, Objective::Research { content: objective_content_6 }], |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::EXTRACTION_OUTPOST });
                                        let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MULTIPLICATIVE_RECONSTRUCTOR });
                                        let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::RISSO });
                                        let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::MINKE });
                                        let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::FORTRESS });
                                        tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }, Objective::SectorComplete { preset: SectorPresets::PERILOUS_HARBOR }, Objective::SectorComplete { preset: SectorPresets::FACILITY32M }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }], |tree, context| {
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::ATOLLS });
                                            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::POLY });
                                            let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::MEGA });
                                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::EXTRACTION_OUTPOST }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }], |_, _| {});
                                        });
                                    });
                                    let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::OVERGROWTH });
                                    let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MULTIPLICATIVE_RECONSTRUCTOR });
                                    let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::FORTRESS });
                                    let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::RIPPLE });
                                    let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SALVO });
                                    let objective_content_5 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::CULTIVATOR });
                                    let objective_content_6 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SPORE_PRESS });
                                    tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::FRONTIER }, Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }, Objective::Research { content: objective_content_5 }, Objective::Research { content: objective_content_6 }], |tree, context| {
                                        let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::MYCELIAL_BASTION });
                                        let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::ATRAX });
                                        let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::SPIROCT });
                                        let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::ARKYID });
                                        let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::MULTIPLICATIVE_RECONSTRUCTOR });
                                        let objective_content_5 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::EXPONENTIAL_RECONSTRUCTOR });
                                        tree.node_objectives(context, content, vec![Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }, Objective::Research { content: objective_content_5 }], |tree, context| {
                                            let content = context.bind_content(ContentKey { content_type: ContentType::Sector, id: SectorPresets::LITTORAL_SHIPYARD });
                                            let objective_content_1 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::RISSO });
                                            let objective_content_2 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::MINKE });
                                            let objective_content_3 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::BRYDE });
                                            let objective_content_4 = context.bind_content(ContentKey { content_type: ContentType::Unit, id: UnitTypes::SEI });
                                            let objective_content_5 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::SPECTRE });
                                            let objective_content_6 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::ADDITIVE_RECONSTRUCTOR });
                                            let objective_content_7 = context.bind_content(ContentKey { content_type: ContentType::Block, id: Blocks::EXPONENTIAL_RECONSTRUCTOR });
                                            tree.node_objectives(context, content, vec![Objective::SectorComplete { preset: SectorPresets::DESOLATE_RIFT }, Objective::SectorComplete { preset: SectorPresets::NAVAL_FORTRESS }, Objective::SectorComplete { preset: SectorPresets::MYCELIAL_BASTION }, Objective::Research { content: objective_content_1 }, Objective::Research { content: objective_content_2 }, Objective::Research { content: objective_content_3 }, Objective::Research { content: objective_content_4 }, Objective::Research { content: objective_content_5 }, Objective::Research { content: objective_content_6 }, Objective::Research { content: objective_content_7 }], |_, _| {});
                                        });
                                    });
                                });
                            });
                        });
                    });
                });
            });
            let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::COPPER });
            tree.node_produce(context, content, Vec::new(), |tree, context| {
                let content = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::WATER });
                tree.node_produce(context, content, Vec::new(), |_, _| {});
                let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::LEAD });
                tree.node_produce(context, content, Vec::new(), |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::TITANIUM });
                    tree.node_produce(context, content, Vec::new(), |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::CRYOFLUID });
                        tree.node_produce(context, content, Vec::new(), |_, _| {});
                        let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::THORIUM });
                        tree.node_produce(context, content, Vec::new(), |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::SURGE_ALLOY });
                            tree.node_produce(context, content, Vec::new(), |_, _| {});
                            let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::PHASE_FABRIC });
                            tree.node_produce(context, content, Vec::new(), |_, _| {});
                        });
                    });
                    let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::METAGLASS });
                    tree.node_produce(context, content, Vec::new(), |_, _| {});
                });
                let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::SAND });
                tree.node_produce(context, content, Vec::new(), |tree, context| {
                    let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::SCRAP });
                    tree.node_produce(context, content, Vec::new(), |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::SLAG });
                        tree.node_produce(context, content, Vec::new(), |_, _| {});
                    });
                    let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::COAL });
                    tree.node_produce(context, content, Vec::new(), |tree, context| {
                        let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::GRAPHITE });
                        tree.node_produce(context, content, Vec::new(), |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::SILICON });
                            tree.node_produce(context, content, Vec::new(), |_, _| {});
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::PYRATITE });
                        tree.node_produce(context, content, Vec::new(), |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::BLAST_COMPOUND });
                            tree.node_produce(context, content, Vec::new(), |_, _| {});
                        });
                        let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::SPORE_POD });
                        tree.node_produce(context, content, Vec::new(), |_, _| {});
                        let content = context.bind_content(ContentKey { content_type: ContentType::Liquid, id: Liquids::OIL });
                        tree.node_produce(context, content, Vec::new(), |tree, context| {
                            let content = context.bind_content(ContentKey { content_type: ContentType::Item, id: Items::PLASTANIUM });
                            tree.node_produce(context, content, Vec::new(), |_, _| {});
                        });
                    });
                });
            });
        });
        root
    }
}
