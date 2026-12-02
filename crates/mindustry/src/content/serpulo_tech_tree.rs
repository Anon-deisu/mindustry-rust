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
        let root = tree.node_root(context, "serpulo", ContentKey { content_type: ContentType::Block, id: Blocks::CORE_SHARD }, false, |tree, context| {
            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::CONVEYOR }, |tree, context| {
                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::JUNCTION }, |tree, context| {
                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::ROUTER }, |tree, context| {
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::ADVANCED_LAUNCH_PAD }, vec![Objective::SectorComplete { preset: SectorPresets::EXTRACTION_OUTPOST }], |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::LANDING_PAD }, |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::INTERPLANETARY_ACCELERATOR }, vec![Objective::SectorComplete { preset: SectorPresets::PLANETARY_TERMINAL }], |_, _| {});
                            });
                        });
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::DISTRIBUTOR }, |_, _| {});
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SORTER }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::INVERTED_SORTER }, |_, _| {});
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::OVERFLOW_GATE }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::UNDERFLOW_GATE }, |_, _| {});
                            });
                        });
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::CONTAINER }, vec![Objective::SectorComplete { preset: SectorPresets::BIOMASS_FACILITY }], |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::UNLOADER }, |_, _| {});
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::VAULT }, vec![Objective::SectorComplete { preset: SectorPresets::STAINED_MOUNTAINS }], |_, _| {});
                        });
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::ITEM_BRIDGE }, |tree, context| {
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::TITANIUM_CONVEYOR }, vec![Objective::SectorComplete { preset: SectorPresets::CRATERED_BATTLEGROUND }], |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::MASS_DRIVER }, vec![Objective::SectorComplete { preset: SectorPresets::TAR_FIELDS }], |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_CONVEYOR }, |_, _| {});
                                });
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PAYLOAD_CONVEYOR }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PAYLOAD_ROUTER }, |_, _| {});
                                });
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PLASTANIUM_CONVEYOR }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::ARMORED_CONVEYOR }, |_, _| {});
                                });
                            });
                        });
                    });
                });
            });
            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::CORE_FOUNDATION }, |tree, context| {
                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::CORE_NUCLEUS }, |_, _| {});
            });
            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::MECHANICAL_DRILL }, |tree, context| {
                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::MECHANICAL_PUMP }, |tree, context| {
                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::CONDUIT }, |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::LIQUID_JUNCTION }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::LIQUID_ROUTER }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::LIQUID_CONTAINER }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::LIQUID_TANK }, |_, _| {});
                                });
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::BRIDGE_CONDUIT }, |_, _| {});
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::PULSE_CONDUIT }, vec![Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }], |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_CONDUIT }, |_, _| {});
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PLATED_CONDUIT }, |_, _| {});
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::ROTARY_PUMP }, |tree, context| {
                                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::IMPULSE_PUMP }, |_, _| {});
                                    });
                                });
                            });
                        });
                    });
                });
                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::GRAPHITE_PRESS }, |tree, context| {
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::PNEUMATIC_DRILL }, vec![Objective::SectorComplete { preset: SectorPresets::FROZEN_FOREST }], |tree, context| {
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::CULTIVATOR }, vec![Objective::SectorComplete { preset: SectorPresets::BIOMASS_FACILITY }], |_, _| {});
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::LASER_DRILL }, |tree, context| {
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::BLAST_DRILL }, vec![Objective::SectorComplete { preset: SectorPresets::NUCLEAR_COMPLEX }], |_, _| {});
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::WATER_EXTRACTOR }, vec![Objective::SectorComplete { preset: SectorPresets::SALT_FLATS }], |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::OIL_EXTRACTOR }, |_, _| {});
                            });
                        });
                    });
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::PYRATITE_MIXER }, vec![Objective::SectorComplete { preset: SectorPresets::CRATERED_BATTLEGROUND }], |tree, context| {
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::BLAST_MIXER }, vec![Objective::SectorComplete { preset: SectorPresets::FACILITY32M }], |_, _| {});
                    });
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_SMELTER }, vec![Objective::SectorComplete { preset: SectorPresets::FROZEN_FOREST }], |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SPORE_PRESS }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::COAL_CENTRIFUGE }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::MULTI_PRESS }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_CRUCIBLE }, |_, _| {});
                                });
                            });
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::PLASTANIUM_COMPRESSOR }, vec![Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }], |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_WEAVER }, vec![Objective::SectorComplete { preset: SectorPresets::IMPACT0078 }], |_, _| {});
                            });
                        });
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::KILN }, vec![Objective::OnSector { preset: SectorPresets::CRATERED_BATTLEGROUND }], |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PULVERIZER }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::INCINERATOR }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::MELTER }, |tree, context| {
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_SMELTER }, vec![Objective::SectorComplete { preset: SectorPresets::COASTLINE }], |_, _| {});
                                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SEPARATOR }, |tree, context| {
                                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::DISASSEMBLER }, |_, _| {});
                                        });
                                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::CRYOFLUID_MIXER }, |_, _| {});
                                    });
                                });
                            });
                        });
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::MICRO_PROCESSOR }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SWITCH_BLOCK }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::MESSAGE }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::LOGIC_DISPLAY }, |tree, context| {
                                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_LOGIC_DISPLAY }, |_, _| {});
                                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::TILE_LOGIC_DISPLAY }, |_, _| {});
                                    });
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::MEMORY_CELL }, |tree, context| {
                                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::MEMORY_BANK }, |_, _| {});
                                    });
                                });
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::LOGIC_PROCESSOR }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::HYPER_PROCESSOR }, |_, _| {});
                                });
                            });
                        });
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::ILLUMINATOR }, |_, _| {});
                    });
                });
                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::COMBUSTION_GENERATOR }, vec![Objective::Research { content: ContentKey { content_type: ContentType::Item, id: Items::COAL } }], |tree, context| {
                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::POWER_NODE }, |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::POWER_NODE_LARGE }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::DIODE }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_TOWER }, |_, _| {});
                            });
                        });
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::BATTERY }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::BATTERY_LARGE }, |_, _| {});
                        });
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::MENDER }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::MEND_PROJECTOR }, |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::FORCE_PROJECTOR }, vec![Objective::SectorComplete { preset: SectorPresets::IMPACT0078 }], |tree, context| {
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::OVERDRIVE_PROJECTOR }, vec![Objective::SectorComplete { preset: SectorPresets::IMPACT0078 }], |tree, context| {
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::OVERDRIVE_DOME }, vec![Objective::SectorComplete { preset: SectorPresets::DESOLATE_RIFT }], |_, _| {});
                                    });
                                });
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::REPAIR_POINT }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::REPAIR_TURRET }, |_, _| {});
                                });
                            });
                        });
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::STEAM_GENERATOR }, vec![Objective::SectorComplete { preset: SectorPresets::CRATERED_BATTLEGROUND }], |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::THERMAL_GENERATOR }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::DIFFERENTIAL_GENERATOR }, |tree, context| {
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::THORIUM_REACTOR }, vec![Objective::Research { content: ContentKey { content_type: ContentType::Liquid, id: Liquids::CRYOFLUID } }, Objective::OnSector { preset: SectorPresets::NUCLEAR_COMPLEX }], |tree, context| {
                                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::IMPACT_REACTOR }, |_, _| {});
                                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::RTG_GENERATOR }, |_, _| {});
                                    });
                                });
                            });
                        });
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SOLAR_PANEL }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::LARGE_SOLAR_PANEL }, |_, _| {});
                        });
                    });
                });
            });
            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::DUO }, |tree, context| {
                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::COPPER_WALL }, |tree, context| {
                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::COPPER_WALL_LARGE }, |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SCRAP_WALL }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SCRAP_WALL_LARGE }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SCRAP_WALL_HUGE }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SCRAP_WALL_GIGANTIC }, |_, _| {});
                                });
                            });
                        });
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::TITANIUM_WALL }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::TITANIUM_WALL_LARGE }, |_, _| {});
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::DOOR }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::DOOR_LARGE }, |_, _| {});
                            });
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PLASTANIUM_WALL }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PLASTANIUM_WALL_LARGE }, |_, _| {});
                            });
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::THORIUM_WALL }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::THORIUM_WALL_LARGE }, |_, _| {});
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_WALL }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_WALL_LARGE }, |_, _| {});
                                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_WALL }, |tree, context| {
                                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PHASE_WALL_LARGE }, |_, _| {});
                                    });
                                });
                            });
                        });
                    });
                });
                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SCATTER }, |tree, context| {
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::HAIL }, vec![Objective::SectorComplete { preset: SectorPresets::CRATERED_BATTLEGROUND }], |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SALVO }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SWARMER }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::CYCLONE }, |tree, context| {
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::SPECTRE }, vec![Objective::SectorComplete { preset: SectorPresets::NUCLEAR_COMPLEX }], |_, _| {});
                                });
                            });
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::RIPPLE }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::FUSE }, |_, _| {});
                            });
                        });
                    });
                });
                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::ARC }, vec![Objective::OnSector { preset: SectorPresets::FROZEN_FOREST }], |tree, context| {
                    tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SCORCH }, |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::WAVE }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::PARALLAX }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SEGMENT }, |_, _| {});
                            });
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::TSUNAMI }, vec![Objective::SectorComplete { preset: SectorPresets::NAVAL_FORTRESS }], |_, _| {});
                        });
                        tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::LANCER }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::MELTDOWN }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::FORESHADOW }, |_, _| {});
                            });
                            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::SHOCK_MINE }, |_, _| {});
                        });
                    });
                });
            });
            tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::GROUND_FACTORY }, |tree, context| {
                tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::DAGGER }, |tree, context| {
                    tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::MACE }, |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::FORTRESS }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::SCEPTER }, |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::REIGN }, vec![Objective::SectorComplete { preset: SectorPresets::DESOLATE_RIFT }], |_, _| {});
                            });
                        });
                    });
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::NOVA }, vec![Objective::SectorComplete { preset: SectorPresets::FUNGAL_PASS }], |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::PULSAR }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::QUASAR }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::VELA }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::CORVUS }, |_, _| {});
                                });
                            });
                        });
                    });
                    tree.node(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::CRAWLER }, vec![ItemStack::new(Items::SILICON, 400), ItemStack::new(Items::GRAPHITE, 400)], Vec::new(), |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::ATRAX }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::SPIROCT }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::ARKYID }, |tree, context| {
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::TOXOPID }, vec![Objective::SectorComplete { preset: SectorPresets::MYCELIAL_BASTION }], |_, _| {});
                                });
                            });
                        });
                    });
                });
                tree.node_default(context, ContentKey { content_type: ContentType::Block, id: Blocks::AIR_FACTORY }, |tree, context| {
                    tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::FLARE }, |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::HORIZON }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::ZENITH }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::ANTUMBRA }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::ECLIPSE }, |_, _| {});
                                });
                            });
                        });
                        tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::MONO }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::POLY }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::MEGA }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::QUAD }, |tree, context| {
                                        tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::OCT }, |_, _| {});
                                    });
                                });
                            });
                        });
                    });
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::NAVAL_FACTORY }, vec![Objective::SectorComplete { preset: SectorPresets::RUINOUS_SHORES }], |tree, context| {
                        tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::RISSO }, |tree, context| {
                            tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::MINKE }, |tree, context| {
                                tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::BRYDE }, |tree, context| {
                                    tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::SEI }, |tree, context| {
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::OMURA }, vec![Objective::SectorComplete { preset: SectorPresets::LITTORAL_SHIPYARD }], |_, _| {});
                                    });
                                });
                            });
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::RETUSA }, vec![Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }], |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::OXYNOE }, vec![Objective::SectorComplete { preset: SectorPresets::COASTLINE }], |tree, context| {
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::CYERCE }, vec![Objective::SectorComplete { preset: SectorPresets::PERILOUS_HARBOR }], |tree, context| {
                                        tree.node_default(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::AEGIRES }, |tree, context| {
                                            tree.node_objectives(context, ContentKey { content_type: ContentType::Unit, id: UnitTypes::NAVANAX }, vec![Objective::SectorComplete { preset: SectorPresets::NAVAL_FORTRESS }], |_, _| {});
                                        });
                                    });
                                });
                            });
                        });
                    });
                });
                tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::ADDITIVE_RECONSTRUCTOR }, vec![Objective::SectorComplete { preset: SectorPresets::FUNGAL_PASS }], |tree, context| {
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::MULTIPLICATIVE_RECONSTRUCTOR }, vec![Objective::SectorComplete { preset: SectorPresets::FRONTIER }], |tree, context| {
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::EXPONENTIAL_RECONSTRUCTOR }, vec![Objective::SectorComplete { preset: SectorPresets::OVERGROWTH }], |tree, context| {
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Block, id: Blocks::TETRATIVE_RECONSTRUCTOR }, vec![Objective::SectorComplete { preset: SectorPresets::MYCELIAL_BASTION }], |_, _| {});
                        });
                    });
                });
            });
            tree.node_default(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::GROUND_ZERO }, |tree, context| {
                tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::FROZEN_FOREST }, vec![Objective::SectorComplete { preset: SectorPresets::GROUND_ZERO }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::JUNCTION } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::ROUTER } }], |tree, context| {
                    tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::CRATERED_BATTLEGROUND }, vec![Objective::SectorComplete { preset: SectorPresets::FROZEN_FOREST }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::MENDER } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::COMBUSTION_GENERATOR } }], |tree, context| {
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::RUINOUS_SHORES }, vec![Objective::SectorComplete { preset: SectorPresets::CRATERED_BATTLEGROUND }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::GRAPHITE_PRESS } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::KILN } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::MECHANICAL_PUMP } }], |tree, context| {
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::WINDSWEPT_ISLANDS }, vec![Objective::SectorComplete { preset: SectorPresets::RUINOUS_SHORES }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::PNEUMATIC_DRILL } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::HAIL } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_SMELTER } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::STEAM_GENERATOR } }], |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::SALT_FLATS }, vec![Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }, Objective::SectorComplete { preset: SectorPresets::FUNGAL_PASS }, Objective::SectorComplete { preset: SectorPresets::FRONTIER }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::GROUND_FACTORY } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::ADDITIVE_RECONSTRUCTOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::AIR_FACTORY } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::DOOR } }], |tree, context| {
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::TAR_FIELDS }, vec![Objective::SectorComplete { preset: SectorPresets::SALT_FLATS }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::COAL_CENTRIFUGE } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::CONDUIT } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::WAVE } }], |tree, context| {
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::IMPACT0078 }, vec![Objective::SectorComplete { preset: SectorPresets::TAR_FIELDS }, Objective::Research { content: ContentKey { content_type: ContentType::Item, id: Items::THORIUM } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::LANCER } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SALVO } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::CORE_FOUNDATION } }], |tree, context| {
                                            tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::DESOLATE_RIFT }, vec![Objective::SectorComplete { preset: SectorPresets::IMPACT0078 }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::THERMAL_GENERATOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::THORIUM_REACTOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::CORE_NUCLEUS } }], |tree, context| {
                                                tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::PLANETARY_TERMINAL }, vec![Objective::SectorComplete { preset: SectorPresets::DESOLATE_RIFT }, Objective::SectorComplete { preset: SectorPresets::NUCLEAR_COMPLEX }, Objective::SectorComplete { preset: SectorPresets::EXTRACTION_OUTPOST }, Objective::SectorComplete { preset: SectorPresets::MYCELIAL_BASTION }, Objective::SectorComplete { preset: SectorPresets::LITTORAL_SHIPYARD }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::OMURA } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::ADVANCED_LAUNCH_PAD } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::MASS_DRIVER } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::IMPACT_REACTOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::TETRATIVE_RECONSTRUCTOR } }], |_, _| {});
                                            });
                                        });
                                    });
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::COASTLINE }, vec![Objective::SectorComplete { preset: SectorPresets::TAR_FIELDS }, Objective::SectorComplete { preset: SectorPresets::SALT_FLATS }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::NAVAL_FACTORY } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::PAYLOAD_CONVEYOR } }], |tree, context| {
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::TESTING_GROUNDS }, vec![Objective::SectorComplete { preset: SectorPresets::COASTLINE }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::CRYOFLUID_MIXER } }, Objective::Research { content: ContentKey { content_type: ContentType::Liquid, id: Liquids::CRYOFLUID } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::WATER_EXTRACTOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::RIPPLE } }], |_, _| {});
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::NAVAL_FORTRESS }, vec![Objective::SectorComplete { preset: SectorPresets::COASTLINE }, Objective::SectorComplete { preset: SectorPresets::EXTRACTION_OUTPOST }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::CORE_NUCLEUS } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::MASS_DRIVER } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::OXYNOE } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::MINKE } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::BRYDE } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::CYCLONE } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::RIPPLE } }], |tree, context| {
                                            tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::SUNKEN_PIER }, vec![Objective::SectorComplete { preset: SectorPresets::NAVAL_FORTRESS }, Objective::SectorComplete { preset: SectorPresets::COASTLINE }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::MULTIPLICATIVE_RECONSTRUCTOR } }], |_, _| {});
                                            tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::WEATHERED_CHANNELS }, vec![Objective::SectorComplete { preset: SectorPresets::IMPACT0078 }, Objective::SectorComplete { preset: SectorPresets::NAVAL_FORTRESS }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::BRYDE } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SURGE_SMELTER } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::OVERDRIVE_PROJECTOR } }], |_, _| {});
                                        });
                                    });
                                });
                            });
                        });
                        tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::BIOMASS_FACILITY }, vec![Objective::SectorComplete { preset: SectorPresets::CRATERED_BATTLEGROUND }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::POWER_NODE } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::STEAM_GENERATOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SCATTER } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::GRAPHITE_PRESS } }], |tree, context| {
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::STAINED_MOUNTAINS }, vec![Objective::SectorComplete { preset: SectorPresets::BIOMASS_FACILITY }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::PNEUMATIC_DRILL } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SILICON_SMELTER } }], |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::FACILITY32M }, vec![Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::PLASTANIUM_COMPRESSOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::LANCER } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SALVO } }, Objective::SectorComplete { preset: SectorPresets::STAINED_MOUNTAINS }, Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }], |_, _| {});
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::INFESTED_CANYONS }, vec![Objective::SectorComplete { preset: SectorPresets::FUNGAL_PASS }, Objective::SectorComplete { preset: SectorPresets::FRONTIER }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::NAVAL_FACTORY } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::RISSO } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::MINKE } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::ADDITIVE_RECONSTRUCTOR } }], |tree, context| {
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::NUCLEAR_COMPLEX }, vec![Objective::SectorComplete { preset: SectorPresets::INFESTED_CANYONS }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::THERMAL_GENERATOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::LASER_DRILL } }, Objective::Research { content: ContentKey { content_type: ContentType::Item, id: Items::PLASTANIUM } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SWARMER } }], |_, _| {});
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::TAINTED_WOODS }, vec![Objective::SectorComplete { preset: SectorPresets::INFESTED_CANYONS }, Objective::Research { content: ContentKey { content_type: ContentType::Item, id: Items::SPORE_POD } }, Objective::Research { content: ContentKey { content_type: ContentType::Item, id: Items::PLASTANIUM } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::WAVE } }], |_, _| {});
                                });
                            });
                            tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::FUNGAL_PASS }, vec![Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::GROUND_FACTORY } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::DAGGER } }], |tree, context| {
                                tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::FRONTIER }, vec![Objective::SectorComplete { preset: SectorPresets::BIOMASS_FACILITY }, Objective::SectorComplete { preset: SectorPresets::FUNGAL_PASS }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::GROUND_FACTORY } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::AIR_FACTORY } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::ADDITIVE_RECONSTRUCTOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::MACE } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::MONO } }], |tree, context| {
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::PERILOUS_HARBOR }, vec![Objective::SectorComplete { preset: SectorPresets::BIOMASS_FACILITY }, Objective::SectorComplete { preset: SectorPresets::FRONTIER }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::NAVAL_FACTORY } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::RISSO } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::RETUSA } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::STEAM_GENERATOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::CULTIVATOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::COAL_CENTRIFUGE } }], |tree, context| {
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::EXTRACTION_OUTPOST }, vec![Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }, Objective::SectorComplete { preset: SectorPresets::PERILOUS_HARBOR }, Objective::SectorComplete { preset: SectorPresets::FACILITY32M }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::MULTIPLICATIVE_RECONSTRUCTOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::RISSO } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::MINKE } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::FORTRESS } }], |tree, context| {
                                            tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::ATOLLS }, vec![Objective::SectorComplete { preset: SectorPresets::EXTRACTION_OUTPOST }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::POLY } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::MEGA } }], |_, _| {});
                                        });
                                    });
                                    tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::OVERGROWTH }, vec![Objective::SectorComplete { preset: SectorPresets::FRONTIER }, Objective::SectorComplete { preset: SectorPresets::WINDSWEPT_ISLANDS }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::MULTIPLICATIVE_RECONSTRUCTOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::FORTRESS } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::RIPPLE } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SALVO } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::CULTIVATOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SPORE_PRESS } }], |tree, context| {
                                        tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::MYCELIAL_BASTION }, vec![Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::ATRAX } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::SPIROCT } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::ARKYID } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::MULTIPLICATIVE_RECONSTRUCTOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::EXPONENTIAL_RECONSTRUCTOR } }], |tree, context| {
                                            tree.node_objectives(context, ContentKey { content_type: ContentType::Sector, id: SectorPresets::LITTORAL_SHIPYARD }, vec![Objective::SectorComplete { preset: SectorPresets::DESOLATE_RIFT }, Objective::SectorComplete { preset: SectorPresets::NAVAL_FORTRESS }, Objective::SectorComplete { preset: SectorPresets::MYCELIAL_BASTION }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::RISSO } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::MINKE } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::BRYDE } }, Objective::Research { content: ContentKey { content_type: ContentType::Unit, id: UnitTypes::SEI } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::SPECTRE } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::ADDITIVE_RECONSTRUCTOR } }, Objective::Research { content: ContentKey { content_type: ContentType::Block, id: Blocks::EXPONENTIAL_RECONSTRUCTOR } }], |_, _| {});
                                        });
                                    });
                                });
                            });
                        });
                    });
                });
            });
            tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::COPPER }, Vec::new(), |tree, context| {
                tree.node_produce(context, ContentKey { content_type: ContentType::Liquid, id: Liquids::WATER }, Vec::new(), |_, _| {});
                tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::LEAD }, Vec::new(), |tree, context| {
                    tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::TITANIUM }, Vec::new(), |tree, context| {
                        tree.node_produce(context, ContentKey { content_type: ContentType::Liquid, id: Liquids::CRYOFLUID }, Vec::new(), |_, _| {});
                        tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::THORIUM }, Vec::new(), |tree, context| {
                            tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::SURGE_ALLOY }, Vec::new(), |_, _| {});
                            tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::PHASE_FABRIC }, Vec::new(), |_, _| {});
                        });
                    });
                    tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::METAGLASS }, Vec::new(), |_, _| {});
                });
                tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::SAND }, Vec::new(), |tree, context| {
                    tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::SCRAP }, Vec::new(), |tree, context| {
                        tree.node_produce(context, ContentKey { content_type: ContentType::Liquid, id: Liquids::SLAG }, Vec::new(), |_, _| {});
                    });
                    tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::COAL }, Vec::new(), |tree, context| {
                        tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::GRAPHITE }, Vec::new(), |tree, context| {
                            tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::SILICON }, Vec::new(), |_, _| {});
                        });
                        tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::PYRATITE }, Vec::new(), |tree, context| {
                            tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::BLAST_COMPOUND }, Vec::new(), |_, _| {});
                        });
                        tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::SPORE_POD }, Vec::new(), |_, _| {});
                        tree.node_produce(context, ContentKey { content_type: ContentType::Liquid, id: Liquids::OIL }, Vec::new(), |tree, context| {
                            tree.node_produce(context, ContentKey { content_type: ContentType::Item, id: Items::PLASTANIUM }, Vec::new(), |_, _| {});
                        });
                    });
                });
            });
        });
        root
    }
}
