// Source: core/src/mindustry/content/Blocks.java
// Upstream: 19a0f40d44514f4802a8b79770456e7e32e34da0
use super::{ContentRegistry, DuplicateContentName, Items, Liquids, StatusEffects, UnitTypes};
use crate::graphics::building_cache_layer::BuildingCacheLayer;
use crate::world::blocks::environment::{
    AirBlock, CharacterOverlay, Cliff, EmptyFloor, EnvironmentBlock, EnvironmentRuntime,
    OverlayFloor, RemoveOre, RemoveWall, RuneOverlay, SeaBush, Seaweed, SpawnBlock, StaticTree,
    StaticWall, TallBlock, TreeBlock, WobbleProp,
};
use crate::world::blocks::logic::{
    LogicBlock, LogicDisplay, MemoryBlock, MessageBlock, runtime::LogicDefinition,
};
use crate::world::blocks::payloads::{
    BlockProducer, Constructor, PayloadBlock, PayloadConveyor, PayloadDefinition, PayloadLoader,
    PayloadRouter, PayloadRuntime, PayloadUnloader, PayloadVoid,
};
use crate::world::blocks::power::{
    Battery, ConsumeGenerator, PowerDiode, PowerNode, SolarGenerator, ThermalGenerator,
};
use crate::world::blocks::storage::{CoreBlock, StorageBlock, Unloader};
use crate::world::blocks::{
    heat::{HeatConductor, HeatProducer},
    production::{
        AttributeCrafter, BeamDrill, BurstDrill, Fracker, HeatCrafter, Incinerator,
        ItemIncinerator, SolidPump, WallCrafter,
    },
};
use crate::{
    ContentId,
    ctype::ContentType,
    type_::{Category, Item, ItemStack, Liquid, LiquidStack},
    world::{
        Block, BlockKind,
        blocks::{
            defense::{
                ForceProjector, MendProjector, OverdriveProjector, ShieldWall, Wall,
                runtime::{DefenseBlock, DefenseRuntime},
            },
            distribution::{
                BufferedItemBridge, Conveyor, DirectionLiquidBridge, DirectionalUnloader, Duct,
                DuctBridge, DuctJunction, DuctRouter, ItemBridge, Junction, OverflowDuct,
                OverflowGate, Router, Sorter, StackRouter,
                runtime::{LogisticsBlock, LogisticsRuntime},
            },
            environment::Floor,
            liquid::{Conduit, LiquidBridge, LiquidRouter},
            production::{
                Drill, GenericCrafter, Pump, Separator,
                runtime::{ProductionBlock, ProductionRuntime},
            },
        },
        consumers::{
            ConsumeCoolant, ConsumeItemExplosive, ConsumeItemFlammable, ConsumeItemRadioactive,
            ConsumeItems, ConsumeLiquid, ConsumeLiquidFlammable, ConsumeLiquids, ConsumePower,
            Consumer,
        },
        meta::{Attribute, BlockFlag, BlockGroup, BuildVisibility, env},
    },
};
use crate::{arc::graphics::Color, graphics::pal::Pal};
use crate::{
    entities::{CombatWorld, bullet::*, part::*, pattern::*},
    world::blocks::defense::turrets::{
        ItemTurret, LiquidTurret, PointDefenseTurret, PowerTurret, TurretCoolant, TurretDefinition,
    },
};
use crate::{graphics::layer::Layer, world::draw::*};
use std::collections::BTreeMap;

pub struct Blocks {
    pub all: Vec<Block>,
    pub floors: BTreeMap<ContentId, Floor>,
    pub static_walls: BTreeMap<ContentId, StaticWall>,
    pub environment: EnvironmentRuntime,
    pub logic_definitions: BTreeMap<ContentId, LogicDefinition>,
    pub payloads: PayloadRuntime,
    pub logistics: LogisticsRuntime,
    pub production: ProductionRuntime,
    pub defense: DefenseRuntime,
}
impl Blocks {
    pub const COUNT: usize = 447;
    pub const AIR: ContentId = 0;
    pub const SPAWN: ContentId = 1;
    pub const REMOVE_WALL: ContentId = 2;
    pub const REMOVE_ORE: ContentId = 3;
    pub const CLIFF: ContentId = 4;
    pub const BUILD1: ContentId = 5;
    pub const BUILD2: ContentId = 6;
    pub const BUILD3: ContentId = 7;
    pub const BUILD4: ContentId = 8;
    pub const BUILD5: ContentId = 9;
    pub const BUILD6: ContentId = 10;
    pub const BUILD7: ContentId = 11;
    pub const BUILD8: ContentId = 12;
    pub const BUILD9: ContentId = 13;
    pub const BUILD10: ContentId = 14;
    pub const BUILD11: ContentId = 15;
    pub const BUILD12: ContentId = 16;
    pub const BUILD13: ContentId = 17;
    pub const BUILD14: ContentId = 18;
    pub const BUILD15: ContentId = 19;
    pub const BUILD16: ContentId = 20;
    pub const DEEPWATER: ContentId = 21;
    pub const WATER: ContentId = 22;
    pub const TAINTED_WATER: ContentId = 23;
    pub const DEEP_TAINTED_WATER: ContentId = 24;
    pub const DARKSAND_TAINTED_WATER: ContentId = 25;
    pub const SAND_WATER: ContentId = 26;
    pub const DARKSAND_WATER: ContentId = 27;
    pub const TAR: ContentId = 28;
    pub const CRYOFLUID: ContentId = 29;
    pub const SLAG: ContentId = 30;
    pub const SPACE: ContentId = 31;
    pub const EMPTY: ContentId = 32;
    pub const STONE: ContentId = 33;
    pub const CRATERS: ContentId = 34;
    pub const CHARR: ContentId = 35;
    pub const BASALT: ContentId = 36;
    pub const HOTROCK: ContentId = 37;
    pub const MAGMAROCK: ContentId = 38;
    pub const SAND: ContentId = 39;
    pub const DARKSAND: ContentId = 40;
    pub const DIRT: ContentId = 41;
    pub const MUD: ContentId = 42;
    pub const DACITE: ContentId = 43;
    pub const RHYOLITE: ContentId = 44;
    pub const RHYOLITE_CRATER: ContentId = 45;
    pub const ROUGH_RHYOLITE: ContentId = 46;
    pub const REGOLITH: ContentId = 47;
    pub const YELLOW_STONE: ContentId = 48;
    pub const CARBON_STONE: ContentId = 49;
    pub const FERRIC_STONE: ContentId = 50;
    pub const FERRIC_CRATERS: ContentId = 51;
    pub const BERYLLIC_STONE: ContentId = 52;
    pub const CRYSTALLINE_STONE: ContentId = 53;
    pub const CRYSTAL_FLOOR: ContentId = 54;
    pub const YELLOW_STONE_PLATES: ContentId = 55;
    pub const RED_STONE: ContentId = 56;
    pub const DENSE_RED_STONE: ContentId = 57;
    pub const RED_ICE: ContentId = 58;
    pub const ARKYCITE_FLOOR: ContentId = 59;
    pub const ARKYIC_STONE: ContentId = 60;
    pub const RHYOLITE_VENT: ContentId = 61;
    pub const CARBON_VENT: ContentId = 62;
    pub const ARKYIC_VENT: ContentId = 63;
    pub const YELLOW_STONE_VENT: ContentId = 64;
    pub const RED_STONE_VENT: ContentId = 65;
    pub const CRYSTALLINE_VENT: ContentId = 66;
    pub const STONE_VENT: ContentId = 67;
    pub const BASALT_VENT: ContentId = 68;
    pub const REDMAT: ContentId = 69;
    pub const BLUEMAT: ContentId = 70;
    pub const GRASS: ContentId = 71;
    pub const SALT: ContentId = 72;
    pub const SNOW: ContentId = 73;
    pub const ICE: ContentId = 74;
    pub const ICE_SNOW: ContentId = 75;
    pub const SHALE: ContentId = 76;
    pub const MOSS: ContentId = 77;
    pub const CORE_ZONE: ContentId = 78;
    pub const SPORE_MOSS: ContentId = 79;
    pub const STONE_WALL: ContentId = 80;
    pub const SPORE_WALL: ContentId = 81;
    pub const DIRT_WALL: ContentId = 82;
    pub const DACITE_WALL: ContentId = 83;
    pub const ICE_WALL: ContentId = 84;
    pub const SNOW_WALL: ContentId = 85;
    pub const DUNE_WALL: ContentId = 86;
    pub const REGOLITH_WALL: ContentId = 87;
    pub const YELLOW_STONE_WALL: ContentId = 88;
    pub const RHYOLITE_WALL: ContentId = 89;
    pub const CARBON_WALL: ContentId = 90;
    pub const FERRIC_STONE_WALL: ContentId = 91;
    pub const BERYLLIC_STONE_WALL: ContentId = 92;
    pub const ARKYIC_WALL: ContentId = 93;
    pub const CRYSTALLINE_STONE_WALL: ContentId = 94;
    pub const RED_ICE_WALL: ContentId = 95;
    pub const RED_STONE_WALL: ContentId = 96;
    pub const RED_DIAMOND_WALL: ContentId = 97;
    pub const SAND_WALL: ContentId = 98;
    pub const SALT_WALL: ContentId = 99;
    pub const SHRUBS: ContentId = 100;
    pub const SHALE_WALL: ContentId = 101;
    pub const SPORE_PINE: ContentId = 102;
    pub const SNOW_PINE: ContentId = 103;
    pub const PINE: ContentId = 104;
    pub const WHITE_TREE_DEAD: ContentId = 105;
    pub const WHITE_TREE: ContentId = 106;
    pub const SPORE_CLUSTER: ContentId = 107;
    pub const REDWEED: ContentId = 108;
    pub const PURBUSH: ContentId = 109;
    pub const YELLOW_CORAL: ContentId = 110;
    pub const BOULDER: ContentId = 111;
    pub const SNOW_BOULDER: ContentId = 112;
    pub const SHALE_BOULDER: ContentId = 113;
    pub const SAND_BOULDER: ContentId = 114;
    pub const DACITE_BOULDER: ContentId = 115;
    pub const BASALT_BOULDER: ContentId = 116;
    pub const CARBON_BOULDER: ContentId = 117;
    pub const FERRIC_BOULDER: ContentId = 118;
    pub const BERYLLIC_BOULDER: ContentId = 119;
    pub const YELLOW_STONE_BOULDER: ContentId = 120;
    pub const ARKYIC_BOULDER: ContentId = 121;
    pub const CRYSTAL_CLUSTER: ContentId = 122;
    pub const VIBRANT_CRYSTAL_CLUSTER: ContentId = 123;
    pub const CRYSTAL_BLOCKS: ContentId = 124;
    pub const CRYSTAL_ORBS: ContentId = 125;
    pub const CRYSTALLINE_BOULDER: ContentId = 126;
    pub const RED_ICE_BOULDER: ContentId = 127;
    pub const RHYOLITE_BOULDER: ContentId = 128;
    pub const RED_STONE_BOULDER: ContentId = 129;
    pub const METAL_FLOOR: ContentId = 130;
    pub const METAL_FLOOR_DAMAGED: ContentId = 131;
    pub const METAL_FLOOR2: ContentId = 132;
    pub const METAL_FLOOR3: ContentId = 133;
    pub const METAL_FLOOR4: ContentId = 134;
    pub const METAL_FLOOR5: ContentId = 135;
    pub const DARK_PANEL1: ContentId = 136;
    pub const DARK_PANEL2: ContentId = 137;
    pub const DARK_PANEL3: ContentId = 138;
    pub const DARK_PANEL4: ContentId = 139;
    pub const DARK_PANEL5: ContentId = 140;
    pub const DARK_PANEL6: ContentId = 141;
    pub const DARK_METAL: ContentId = 142;
    pub const METAL_TILES1: ContentId = 143;
    pub const METAL_TILES2: ContentId = 144;
    pub const METAL_TILES3: ContentId = 145;
    pub const METAL_TILES4: ContentId = 146;
    pub const METAL_TILES5: ContentId = 147;
    pub const METAL_TILES6: ContentId = 148;
    pub const METAL_TILES7: ContentId = 149;
    pub const METAL_TILES8: ContentId = 150;
    pub const METAL_TILES9: ContentId = 151;
    pub const METAL_TILES10: ContentId = 152;
    pub const METAL_TILES11: ContentId = 153;
    pub const METAL_TILES12: ContentId = 154;
    pub const METAL_TILES13: ContentId = 155;
    pub const METAL_WALL1: ContentId = 156;
    pub const METAL_WALL2: ContentId = 157;
    pub const METAL_WALL3: ContentId = 158;
    pub const COLORED_FLOOR: ContentId = 159;
    pub const COLORED_WALL: ContentId = 160;
    pub const CHARACTER_OVERLAY_GRAY: ContentId = 161;
    pub const CHARACTER_OVERLAY_WHITE: ContentId = 162;
    pub const RUNE_OVERLAY: ContentId = 163;
    pub const CRUX_RUNE_OVERLAY: ContentId = 164;
    pub const PEBBLES: ContentId = 165;
    pub const TENDRILS: ContentId = 166;
    pub const ORE_COPPER: ContentId = 167;
    pub const ORE_LEAD: ContentId = 168;
    pub const ORE_SCRAP: ContentId = 169;
    pub const ORE_COAL: ContentId = 170;
    pub const ORE_TITANIUM: ContentId = 171;
    pub const ORE_THORIUM: ContentId = 172;
    pub const ORE_BERYLLIUM: ContentId = 173;
    pub const ORE_TUNGSTEN: ContentId = 174;
    pub const ORE_CRYSTAL_THORIUM: ContentId = 175;
    pub const WALL_ORE_THORIUM: ContentId = 176;
    pub const WALL_ORE_BERYLLIUM: ContentId = 177;
    pub const GRAPHITIC_WALL: ContentId = 178;
    pub const WALL_ORE_GRAPHITE: ContentId = 179;
    pub const WALL_ORE_TUNGSTEN: ContentId = 180;
    pub const GRAPHITE_PRESS: ContentId = 181;
    pub const MULTI_PRESS: ContentId = 182;
    pub const SILICON_SMELTER: ContentId = 183;
    pub const SILICON_CRUCIBLE: ContentId = 184;
    pub const KILN: ContentId = 185;
    pub const PLASTANIUM_COMPRESSOR: ContentId = 186;
    pub const PHASE_WEAVER: ContentId = 187;
    pub const SURGE_SMELTER: ContentId = 188;
    pub const CRYOFLUID_MIXER: ContentId = 189;
    pub const PYRATITE_MIXER: ContentId = 190;
    pub const BLAST_MIXER: ContentId = 191;
    pub const MELTER: ContentId = 192;
    pub const SEPARATOR: ContentId = 193;
    pub const DISASSEMBLER: ContentId = 194;
    pub const SPORE_PRESS: ContentId = 195;
    pub const PULVERIZER: ContentId = 196;
    pub const COAL_CENTRIFUGE: ContentId = 197;
    pub const INCINERATOR: ContentId = 198;
    pub const SILICON_ARC_FURNACE: ContentId = 199;
    pub const ELECTROLYZER: ContentId = 200;
    pub const ATMOSPHERIC_CONCENTRATOR: ContentId = 201;
    pub const OXIDATION_CHAMBER: ContentId = 202;
    pub const ELECTRIC_HEATER: ContentId = 203;
    pub const SLAG_HEATER: ContentId = 204;
    pub const PHASE_HEATER: ContentId = 205;
    pub const HEAT_REDIRECTOR: ContentId = 206;
    pub const SMALL_HEAT_REDIRECTOR: ContentId = 207;
    pub const HEAT_ROUTER: ContentId = 208;
    pub const SLAG_INCINERATOR: ContentId = 209;
    pub const CARBIDE_CRUCIBLE: ContentId = 210;
    pub const SLAG_CENTRIFUGE: ContentId = 211;
    pub const SURGE_CRUCIBLE: ContentId = 212;
    pub const CYANOGEN_SYNTHESIZER: ContentId = 213;
    pub const PHASE_SYNTHESIZER: ContentId = 214;
    pub const HEAT_REACTOR: ContentId = 215;
    pub const COPPER_WALL: ContentId = 216;
    pub const COPPER_WALL_LARGE: ContentId = 217;
    pub const TITANIUM_WALL: ContentId = 218;
    pub const TITANIUM_WALL_LARGE: ContentId = 219;
    pub const PLASTANIUM_WALL: ContentId = 220;
    pub const PLASTANIUM_WALL_LARGE: ContentId = 221;
    pub const THORIUM_WALL: ContentId = 222;
    pub const THORIUM_WALL_LARGE: ContentId = 223;
    pub const PHASE_WALL: ContentId = 224;
    pub const PHASE_WALL_LARGE: ContentId = 225;
    pub const SURGE_WALL: ContentId = 226;
    pub const SURGE_WALL_LARGE: ContentId = 227;
    pub const DOOR: ContentId = 228;
    pub const DOOR_LARGE: ContentId = 229;
    pub const SCRAP_WALL: ContentId = 230;
    pub const SCRAP_WALL_LARGE: ContentId = 231;
    pub const SCRAP_WALL_HUGE: ContentId = 232;
    pub const SCRAP_WALL_GIGANTIC: ContentId = 233;
    pub const THRUSTER: ContentId = 234;
    pub const BERYLLIUM_WALL: ContentId = 235;
    pub const BERYLLIUM_WALL_LARGE: ContentId = 236;
    pub const TUNGSTEN_WALL: ContentId = 237;
    pub const TUNGSTEN_WALL_LARGE: ContentId = 238;
    pub const BLAST_DOOR: ContentId = 239;
    pub const REINFORCED_SURGE_WALL: ContentId = 240;
    pub const REINFORCED_SURGE_WALL_LARGE: ContentId = 241;
    pub const CARBIDE_WALL: ContentId = 242;
    pub const CARBIDE_WALL_LARGE: ContentId = 243;
    pub const SHIELDED_WALL: ContentId = 244;
    pub const MENDER: ContentId = 245;
    pub const MEND_PROJECTOR: ContentId = 246;
    pub const OVERDRIVE_PROJECTOR: ContentId = 247;
    pub const OVERDRIVE_DOME: ContentId = 248;
    pub const FORCE_PROJECTOR: ContentId = 249;
    pub const SHOCK_MINE: ContentId = 250;
    pub const RADAR: ContentId = 251;
    pub const BUILD_TOWER: ContentId = 252;
    pub const REGEN_PROJECTOR: ContentId = 253;
    pub const SHOCKWAVE_TOWER: ContentId = 254;
    pub const SHIELD_PROJECTOR: ContentId = 255;
    pub const LARGE_SHIELD_PROJECTOR: ContentId = 256;
    pub const CONVEYOR: ContentId = 257;
    pub const TITANIUM_CONVEYOR: ContentId = 258;
    pub const PLASTANIUM_CONVEYOR: ContentId = 259;
    pub const ARMORED_CONVEYOR: ContentId = 260;
    pub const JUNCTION: ContentId = 261;
    pub const ITEM_BRIDGE: ContentId = 262;
    pub const PHASE_CONVEYOR: ContentId = 263;
    pub const SORTER: ContentId = 264;
    pub const INVERTED_SORTER: ContentId = 265;
    pub const ROUTER: ContentId = 266;
    pub const DISTRIBUTOR: ContentId = 267;
    pub const OVERFLOW_GATE: ContentId = 268;
    pub const UNDERFLOW_GATE: ContentId = 269;
    pub const UNLOADER: ContentId = 270;
    pub const MASS_DRIVER: ContentId = 271;
    pub const DUCT: ContentId = 272;
    pub const ARMORED_DUCT: ContentId = 273;
    pub const DUCT_ROUTER: ContentId = 274;
    pub const OVERFLOW_DUCT: ContentId = 275;
    pub const UNDERFLOW_DUCT: ContentId = 276;
    pub const DUCT_BRIDGE: ContentId = 277;
    pub const DUCT_UNLOADER: ContentId = 278;
    pub const SURGE_CONVEYOR: ContentId = 279;
    pub const SURGE_ROUTER: ContentId = 280;
    pub const UNIT_CARGO_LOADER: ContentId = 281;
    pub const UNIT_CARGO_UNLOAD_POINT: ContentId = 282;
    pub const MECHANICAL_PUMP: ContentId = 283;
    pub const ROTARY_PUMP: ContentId = 284;
    pub const IMPULSE_PUMP: ContentId = 285;
    pub const CONDUIT: ContentId = 286;
    pub const PULSE_CONDUIT: ContentId = 287;
    pub const PLATED_CONDUIT: ContentId = 288;
    pub const LIQUID_ROUTER: ContentId = 289;
    pub const LIQUID_CONTAINER: ContentId = 290;
    pub const LIQUID_TANK: ContentId = 291;
    pub const LIQUID_JUNCTION: ContentId = 292;
    pub const BRIDGE_CONDUIT: ContentId = 293;
    pub const PHASE_CONDUIT: ContentId = 294;
    pub const REINFORCED_PUMP: ContentId = 295;
    pub const REINFORCED_CONDUIT: ContentId = 296;
    pub const REINFORCED_LIQUID_JUNCTION: ContentId = 297;
    pub const REINFORCED_BRIDGE_CONDUIT: ContentId = 298;
    pub const REINFORCED_LIQUID_ROUTER: ContentId = 299;
    pub const REINFORCED_LIQUID_CONTAINER: ContentId = 300;
    pub const REINFORCED_LIQUID_TANK: ContentId = 301;
    pub const POWER_NODE: ContentId = 302;
    pub const POWER_NODE_LARGE: ContentId = 303;
    pub const SURGE_TOWER: ContentId = 304;
    pub const DIODE: ContentId = 305;
    pub const BATTERY: ContentId = 306;
    pub const BATTERY_LARGE: ContentId = 307;
    pub const COMBUSTION_GENERATOR: ContentId = 308;
    pub const THERMAL_GENERATOR: ContentId = 309;
    pub const STEAM_GENERATOR: ContentId = 310;
    pub const DIFFERENTIAL_GENERATOR: ContentId = 311;
    pub const RTG_GENERATOR: ContentId = 312;
    pub const SOLAR_PANEL: ContentId = 313;
    pub const LARGE_SOLAR_PANEL: ContentId = 314;
    pub const THORIUM_REACTOR: ContentId = 315;
    pub const IMPACT_REACTOR: ContentId = 316;
    pub const BEAM_NODE: ContentId = 317;
    pub const BEAM_TOWER: ContentId = 318;
    pub const BEAM_LINK: ContentId = 319;
    pub const TURBINE_CONDENSER: ContentId = 320;
    pub const CHEMICAL_COMBUSTION_CHAMBER: ContentId = 321;
    pub const PYROLYSIS_GENERATOR: ContentId = 322;
    pub const FLUX_REACTOR: ContentId = 323;
    pub const NEOPLASIA_REACTOR: ContentId = 324;
    pub const MECHANICAL_DRILL: ContentId = 325;
    pub const PNEUMATIC_DRILL: ContentId = 326;
    pub const LASER_DRILL: ContentId = 327;
    pub const BLAST_DRILL: ContentId = 328;
    pub const WATER_EXTRACTOR: ContentId = 329;
    pub const CULTIVATOR: ContentId = 330;
    pub const OIL_EXTRACTOR: ContentId = 331;
    pub const VENT_CONDENSER: ContentId = 332;
    pub const CLIFF_CRUSHER: ContentId = 333;
    pub const LARGE_CLIFF_CRUSHER: ContentId = 334;
    pub const PLASMA_BORE: ContentId = 335;
    pub const LARGE_PLASMA_BORE: ContentId = 336;
    pub const IMPACT_DRILL: ContentId = 337;
    pub const ERUPTION_DRILL: ContentId = 338;
    pub const CORE_SHARD: ContentId = 339;
    pub const CORE_FOUNDATION: ContentId = 340;
    pub const CORE_NUCLEUS: ContentId = 341;
    pub const CORE_BASTION: ContentId = 342;
    pub const CORE_CITADEL: ContentId = 343;
    pub const CORE_ACROPOLIS: ContentId = 344;
    pub const CONTAINER: ContentId = 345;
    pub const VAULT: ContentId = 346;
    pub const REINFORCED_CONTAINER: ContentId = 347;
    pub const REINFORCED_VAULT: ContentId = 348;
    pub const DUO: ContentId = 349;
    pub const SCATTER: ContentId = 350;
    pub const SCORCH: ContentId = 351;
    pub const HAIL: ContentId = 352;
    pub const WAVE: ContentId = 353;
    pub const LANCER: ContentId = 354;
    pub const ARC: ContentId = 355;
    pub const PARALLAX: ContentId = 356;
    pub const SWARMER: ContentId = 357;
    pub const SALVO: ContentId = 358;
    pub const SEGMENT: ContentId = 359;
    pub const TSUNAMI: ContentId = 360;
    pub const FUSE: ContentId = 361;
    pub const RIPPLE: ContentId = 362;
    pub const CYCLONE: ContentId = 363;
    pub const FORESHADOW: ContentId = 364;
    pub const SPECTRE: ContentId = 365;
    pub const MELTDOWN: ContentId = 366;
    pub const BREACH: ContentId = 367;
    pub const DIFFUSE: ContentId = 368;
    pub const SUBLIMATE: ContentId = 369;
    pub const TITAN: ContentId = 370;
    pub const DISPERSE: ContentId = 371;
    pub const AFFLICT: ContentId = 372;
    pub const LUSTRE: ContentId = 373;
    pub const SCATHE: ContentId = 374;
    pub const SMITE: ContentId = 375;
    pub const MALIGN: ContentId = 376;
    pub const GROUND_FACTORY: ContentId = 377;
    pub const AIR_FACTORY: ContentId = 378;
    pub const NAVAL_FACTORY: ContentId = 379;
    pub const ADDITIVE_RECONSTRUCTOR: ContentId = 380;
    pub const MULTIPLICATIVE_RECONSTRUCTOR: ContentId = 381;
    pub const EXPONENTIAL_RECONSTRUCTOR: ContentId = 382;
    pub const TETRATIVE_RECONSTRUCTOR: ContentId = 383;
    pub const REPAIR_POINT: ContentId = 384;
    pub const REPAIR_TURRET: ContentId = 385;
    pub const TANK_FABRICATOR: ContentId = 386;
    pub const SHIP_FABRICATOR: ContentId = 387;
    pub const MECH_FABRICATOR: ContentId = 388;
    pub const TANK_REFABRICATOR: ContentId = 389;
    pub const SHIP_REFABRICATOR: ContentId = 390;
    pub const MECH_REFABRICATOR: ContentId = 391;
    pub const PRIME_REFABRICATOR: ContentId = 392;
    pub const TANK_ASSEMBLER: ContentId = 393;
    pub const SHIP_ASSEMBLER: ContentId = 394;
    pub const MECH_ASSEMBLER: ContentId = 395;
    pub const BASIC_ASSEMBLER_MODULE: ContentId = 396;
    pub const UNIT_REPAIR_TOWER: ContentId = 397;
    pub const PAYLOAD_CONVEYOR: ContentId = 398;
    pub const PAYLOAD_ROUTER: ContentId = 399;
    pub const REINFORCED_PAYLOAD_CONVEYOR: ContentId = 400;
    pub const REINFORCED_PAYLOAD_ROUTER: ContentId = 401;
    pub const PAYLOAD_MASS_DRIVER: ContentId = 402;
    pub const LARGE_PAYLOAD_MASS_DRIVER: ContentId = 403;
    pub const SMALL_DECONSTRUCTOR: ContentId = 404;
    pub const DECONSTRUCTOR: ContentId = 405;
    pub const CONSTRUCTOR: ContentId = 406;
    pub const LARGE_CONSTRUCTOR: ContentId = 407;
    pub const PAYLOAD_LOADER: ContentId = 408;
    pub const PAYLOAD_UNLOADER: ContentId = 409;
    pub const POWER_SOURCE: ContentId = 410;
    pub const POWER_VOID: ContentId = 411;
    pub const ITEM_SOURCE: ContentId = 412;
    pub const ITEM_VOID: ContentId = 413;
    pub const LIQUID_SOURCE: ContentId = 414;
    pub const LIQUID_VOID: ContentId = 415;
    pub const PAYLOAD_SOURCE: ContentId = 416;
    pub const PAYLOAD_VOID: ContentId = 417;
    pub const HEAT_SOURCE: ContentId = 418;
    pub const TARGET_DUMMY: ContentId = 419;
    pub const ILLUMINATOR: ContentId = 420;
    pub const LEGACY_MECH_PAD: ContentId = 421;
    pub const LEGACY_UNIT_FACTORY: ContentId = 422;
    pub const LEGACY_UNIT_FACTORY_AIR: ContentId = 423;
    pub const LEGACY_UNIT_FACTORY_GROUND: ContentId = 424;
    pub const COMMAND_CENTER: ContentId = 425;
    pub const LAUNCH_PAD: ContentId = 426;
    pub const ADVANCED_LAUNCH_PAD: ContentId = 427;
    pub const LANDING_PAD: ContentId = 428;
    pub const INTERPLANETARY_ACCELERATOR: ContentId = 429;
    pub const MESSAGE: ContentId = 430;
    pub const SWITCH_BLOCK: ContentId = 431;
    pub const MICRO_PROCESSOR: ContentId = 432;
    pub const LOGIC_PROCESSOR: ContentId = 433;
    pub const HYPER_PROCESSOR: ContentId = 434;
    pub const MEMORY_CELL: ContentId = 435;
    pub const MEMORY_BANK: ContentId = 436;
    pub const LOGIC_DISPLAY: ContentId = 437;
    pub const LARGE_LOGIC_DISPLAY: ContentId = 438;
    pub const TILE_LOGIC_DISPLAY: ContentId = 439;
    pub const CANVAS: ContentId = 440;
    pub const LARGE_CANVAS: ContentId = 441;
    pub const REINFORCED_MESSAGE: ContentId = 442;
    pub const WORLD_PROCESSOR: ContentId = 443;
    pub const WORLD_CELL: ContentId = 444;
    pub const WORLD_MESSAGE: ContentId = 445;
    pub const WORLD_SWITCH: ContentId = 446;
    pub fn load(
        registry: &mut ContentRegistry,
        items: &[Item],
        liquids: &[Liquid],
    ) -> Result<Self, DuplicateContentName> {
        let mut all = Vec::with_capacity(Self::COUNT);
        let mut floors: BTreeMap<ContentId, Floor> = BTreeMap::new();
        let mut static_walls: BTreeMap<ContentId, StaticWall> = BTreeMap::new();
        let mut environment = EnvironmentRuntime::default();
        let mut logic_definitions = BTreeMap::new();
        let mut payloads = PayloadRuntime::default();
        let mut logistics = LogisticsRuntime::default();
        let mut production = ProductionRuntime::default();
        let mut defense = DefenseRuntime::default();

        // Blocks.java:191 — AirBlock
        {
            let id = registry.register(ContentType::Block, "air")?;
            let mut config = AirBlock::new(id, "air").floor;
            config.block.always_replace = true;
            config.block.has_shadow = false;
            config.block.use_color = false;
            config.block.generate_icons = false;
            config.block.draw_cached = false;
            config.block.draw_dynamic = false;
            config.block.subclass = Some("AirBlock".into());
            config.needs_surface = false;
            config.can_shadow = false;
            config.decoration = Some(id);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:193 — SpawnBlock
        {
            let id = registry.register(ContentType::Block, "spawn")?;
            let mut config = SpawnBlock::new(id, "spawn").overlay.floor;
            config.block.kind = BlockKind::OverlayFloor;
            config.block.use_color = false;
            config.block.variants = 0;
            config.block.subclass = Some("SpawnBlock".into());
            config.needs_surface = false;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:195 — RemoveWall
        {
            let id = registry.register(ContentType::Block, "remove-wall")?;
            let mut config = RemoveWall::new(id, "remove-wall");
            config.block.allow_rectangle_placement = true;
            config.block.place_effect = "rotateBlock".into();
            config.block.instant_build = true;
            config.block.ignore_build_darkness = true;
            config.block.placeable_liquid = true;
            config.block.in_editor = false;
            config.block.subclass = Some("RemoveWall".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::RemoveWall(config));
        }

        // Blocks.java:197 — RemoveOre
        {
            let id = registry.register(ContentType::Block, "remove-ore")?;
            let mut config = RemoveOre::new(id, "remove-ore");
            config.overlay.floor.block.use_color = false;
            config.overlay.floor.block.allow_rectangle_placement = true;
            config.overlay.floor.block.place_effect = "rotateBlock".into();
            config.overlay.floor.block.instant_build = true;
            config.overlay.floor.block.ignore_build_darkness = true;
            config.overlay.floor.block.placeable_liquid = true;
            config.overlay.floor.block.in_editor = false;
            config.overlay.floor.block.variants = 0;
            config.overlay.floor.block.subclass = Some("RemoveOre".into());
            initialize(&mut config.overlay.floor.block, items, liquids);
            all.push(config.overlay.floor.block.clone());
            floors.insert(id, config.overlay.floor.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::RemoveOre(config));
        }

        // Blocks.java:199 — Cliff
        {
            let id = registry.register(ContentType::Block, "cliff")?;
            let mut config = Cliff::new(id, "cliff");
            config.block.breakable = false;
            config.block.always_replace = false;
            config.block.solid = true;
            config.block.cache_layer = 8;
            config.block.fills_tile = false;
            config.block.has_shadow = false;
            config.block.in_editor = false;
            config.block.save_data = true;
            config.block.subclass = Some("Cliff".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::Cliff(config));
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build1")?;
            let mut b = Block::new(id, "build1");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 1;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build2")?;
            let mut b = Block::new(id, "build2");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 2;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build3")?;
            let mut b = Block::new(id, "build3");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 3;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build4")?;
            let mut b = Block::new(id, "build4");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 4;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build5")?;
            let mut b = Block::new(id, "build5");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 5;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build6")?;
            let mut b = Block::new(id, "build6");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 6;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build7")?;
            let mut b = Block::new(id, "build7");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 7;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build8")?;
            let mut b = Block::new(id, "build8");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 8;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build9")?;
            let mut b = Block::new(id, "build9");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 9;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build10")?;
            let mut b = Block::new(id, "build10");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 10;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build11")?;
            let mut b = Block::new(id, "build11");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 11;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build12")?;
            let mut b = Block::new(id, "build12");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 12;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build13")?;
            let mut b = Block::new(id, "build13");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 13;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build14")?;
            let mut b = Block::new(id, "build14");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 14;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build15")?;
            let mut b = Block::new(id, "build15");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 15;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:207 — ConstructBlock
        {
            let id = registry.register(ContentType::Block, "build16")?;
            let mut b = Block::new(id, "build16");
            b.update = true;
            b.health = 10;
            b.consumes_tap = true;
            b.solidifes = true;
            b.generate_icons = false;
            b.in_editor = false;
            b.sync = true;
            b.size = 16;
            b.subclass = Some("ConstructBlock".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:210 — Floor
        {
            let id = registry.register(ContentType::Block, "deep-water")?;
            let mut config = Floor::with_variants(id, "deep-water", 3);
            config.block.variants = 0;
            config.block.cache_layer = 0;
            config.block.albedo = 0.9;
            config.block.subclass = Some("Floor".into());
            config.speed_multiplier = 0.2;
            config.liquid_drop = Some(Liquids::WATER);
            config.liquid_multiplier = 1.5;
            config.is_liquid = true;
            config.status = Some(StatusEffects::WET);
            config.status_duration = 120.0;
            config.drown_time = 200.0;
            config.supports_overlay = true;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:224 — Floor
        {
            let id = registry.register(ContentType::Block, "shallow-water")?;
            let mut config = Floor::with_variants(id, "shallow-water", 3);
            config.block.variants = 0;
            config.block.cache_layer = 0;
            config.block.albedo = 0.9;
            config.block.subclass = Some("Floor".into());
            config.speed_multiplier = 0.5;
            config.status = Some(StatusEffects::WET);
            config.status_duration = 90.0;
            config.liquid_drop = Some(Liquids::WATER);
            config.is_liquid = true;
            config.supports_overlay = true;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:236 — Floor
        {
            let id = registry.register(ContentType::Block, "tainted-water")?;
            let mut config = Floor::with_variants(id, "tainted-water", 3);
            config.block.variants = 0;
            config.block.cache_layer = 0;
            config.block.albedo = 0.9;
            config.block.subclass = Some("Floor".into());
            config.speed_multiplier = 0.5;
            config.status = Some(StatusEffects::WET);
            config.status_duration = 90.0;
            config.liquid_drop = Some(Liquids::WATER);
            config.is_liquid = true;
            config.supports_overlay = true;
            config.block.attributes.set(Attribute::SPORES, 0.15);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:249 — Floor
        {
            let id = registry.register(ContentType::Block, "deep-tainted-water")?;
            let mut config = Floor::with_variants(id, "deep-tainted-water", 3);
            config.block.variants = 0;
            config.block.cache_layer = 0;
            config.block.albedo = 0.9;
            config.block.subclass = Some("Floor".into());
            config.speed_multiplier = 0.18;
            config.status = Some(StatusEffects::WET);
            config.status_duration = 140.0;
            config.drown_time = 200.0;
            config.liquid_drop = Some(Liquids::WATER);
            config.liquid_multiplier = 1.5;
            config.is_liquid = true;
            config.supports_overlay = true;
            config.block.attributes.set(Attribute::SPORES, 0.15);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:264 — ShallowLiquid
        {
            let id = registry.register(ContentType::Block, "darksand-tainted-water")?;
            let mut config = Floor::with_variants(id, "darksand-tainted-water", 3);
            config.block.albedo = 0.9;
            config.block.subclass = Some("ShallowLiquid".into());
            config.speed_multiplier = 0.75;
            config.status_duration = 60.0;
            config.supports_overlay = true;
            config.block.attributes.set(Attribute::SPORES, 0.1);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:272 — ShallowLiquid
        {
            let id = registry.register(ContentType::Block, "sand-water")?;
            let mut config = Floor::with_variants(id, "sand-water", 3);
            config.block.albedo = 0.9;
            config.block.subclass = Some("ShallowLiquid".into());
            config.speed_multiplier = 0.8;
            config.status_duration = 50.0;
            config.supports_overlay = true;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:279 — ShallowLiquid
        {
            let id = registry.register(ContentType::Block, "darksand-water")?;
            let mut config = Floor::with_variants(id, "darksand-water", 3);
            config.block.albedo = 0.9;
            config.block.subclass = Some("ShallowLiquid".into());
            config.speed_multiplier = 0.8;
            config.status_duration = 50.0;
            config.supports_overlay = true;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:286 — Floor
        {
            let id = registry.register(ContentType::Block, "tar")?;
            let mut config = Floor::with_variants(id, "tar", 3);
            config.block.variants = 0;
            config.block.cache_layer = 2;
            config.block.obstructs_light = true;
            config.block.subclass = Some("Floor".into());
            config.drown_time = 230.0;
            config.status = Some(StatusEffects::TARRED);
            config.status_duration = 240.0;
            config.speed_multiplier = 0.19;
            config.liquid_drop = Some(Liquids::OIL);
            config.is_liquid = true;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:298 — Floor
        {
            let id = registry.register(ContentType::Block, "pooled-cryofluid")?;
            let mut config = Floor::with_variants(id, "pooled-cryofluid", 3);
            config.block.variants = 0;
            config.block.cache_layer = 5;
            config.block.emit_light = true;
            config.block.light_radius = 25.0;
            config.block.light_color = {
                let mut color = Color::CYAN;
                color.a(0.19);
                color
            };
            config.block.obstructs_light = true;
            config.block.subclass = Some("Floor".into());
            config.supports_overlay = true;
            config.overlay_alpha = 0.35;
            config.drown_time = 150.0;
            config.status = Some(StatusEffects::FREEZING);
            config.status_duration = 240.0;
            config.speed_multiplier = 0.5;
            config.liquid_drop = Some(Liquids::CRYOFLUID);
            config.liquid_multiplier = 0.5;
            config.is_liquid = true;
            config.force_draw_light = true;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:318 — Floor
        {
            let id = registry.register(ContentType::Block, "molten-slag")?;
            let mut config = Floor::with_variants(id, "molten-slag", 3);
            config.block.variants = 0;
            config.block.cache_layer = 3;
            config.block.emit_light = true;
            config.block.light_radius = 40.0;
            config.block.light_color = {
                let mut color = Color::ORANGE;
                color.a(0.38);
                color
            };
            config.block.obstructs_light = true;
            config.block.subclass = Some("Floor".into());
            config.drown_time = 230.0;
            config.status = Some(StatusEffects::MELTING);
            config.status_duration = 240.0;
            config.speed_multiplier = 0.19;
            config.liquid_drop = Some(Liquids::SLAG);
            config.is_liquid = true;
            config.force_draw_light = true;
            config.block.attributes.set(Attribute::HEAT, 0.85);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:336 — Floor
        {
            let id = registry.register(ContentType::Block, "space")?;
            let mut config = Floor::with_variants(id, "space", 3);
            config.block.cache_layer = 6;
            config.block.placeable_on = false;
            config.block.solid = true;
            config.block.variants = 0;
            config.block.subclass = Some("Floor".into());
            config.can_shadow = false;
            config.draw_edge_out = false;
            config.supports_being_overlaid = false;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:346 — EmptyFloor
        {
            let id = registry.register(ContentType::Block, "empty")?;
            let mut config = EmptyFloor::new(id, "empty").floor;
            config.block.variants = 0;
            config.block.placeable_on = false;
            config.block.solid = true;
            config.block.subclass = Some("EmptyFloor".into());
            config.can_shadow = false;
            config.draw_edge_out = false;
            config.supports_being_overlaid = false;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:348 — Floor
        {
            let id = registry.register(ContentType::Block, "stone")?;
            let mut config = Floor::with_variants(id, "stone", 3);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:350 — Floor
        {
            let id = registry.register(ContentType::Block, "crater-stone")?;
            let mut config = Floor::with_variants(id, "crater-stone", 3);
            config.block.variants = 3;
            config.block.subclass = Some("Floor".into());
            config.blend_group = Self::STONE;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:355 — Floor
        {
            let id = registry.register(ContentType::Block, "char")?;
            let mut config = Floor::with_variants(id, "char", 3);
            config.block.subclass = Some("Floor".into());
            config.blend_group = Self::STONE;
            config.block.attributes.set(Attribute::WATER, -0.25);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:360 — Floor
        {
            let id = registry.register(ContentType::Block, "basalt")?;
            let mut config = Floor::with_variants(id, "basalt", 3);
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::WATER, -0.25);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:364 — Floor
        {
            let id = registry.register(ContentType::Block, "hotrock")?;
            let mut config = Floor::with_variants(id, "hotrock", 3);
            config.block.emit_light = true;
            config.block.light_radius = 30.0;
            config.block.light_color = {
                let mut color = Color::ORANGE;
                color.a(0.15);
                color
            };
            config.block.subclass = Some("Floor".into());
            config.blend_group = Self::BASALT;
            config.block.attributes.set(Attribute::HEAT, 0.5);
            config.block.attributes.set(Attribute::WATER, -0.5);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:374 — Floor
        {
            let id = registry.register(ContentType::Block, "magmarock")?;
            let mut config = Floor::with_variants(id, "magmarock", 3);
            config.block.emit_light = true;
            config.block.light_radius = 50.0;
            config.block.light_color = {
                let mut color = Color::ORANGE;
                color.a(0.3);
                color
            };
            config.block.subclass = Some("Floor".into());
            config.blend_group = Self::BASALT;
            config.block.attributes.set(Attribute::HEAT, 0.75);
            config.block.attributes.set(Attribute::WATER, -0.75);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:384 — Floor
        {
            let id = registry.register(ContentType::Block, "sand-floor")?;
            let mut config = Floor::with_variants(id, "sand-floor", 3);
            config.block.item_drop = Some(Items::SAND);
            config.block.player_unmineable = true;
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::OIL, 0.7);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:390 — Floor
        {
            let id = registry.register(ContentType::Block, "darksand")?;
            let mut config = Floor::with_variants(id, "darksand", 3);
            config.block.item_drop = Some(Items::SAND);
            config.block.player_unmineable = true;
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::OIL, 1.5);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:396 — Floor
        {
            let id = registry.register(ContentType::Block, "dirt")?;
            let mut config = Floor::with_variants(id, "dirt", 3);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:398 — Floor
        {
            let id = registry.register(ContentType::Block, "mud")?;
            let mut config = Floor::with_variants(id, "mud", 3);
            config.block.variants = 3;
            config.block.cache_layer = 1;
            config.block.subclass = Some("Floor".into());
            config.speed_multiplier = 0.6;
            config.status = Some(StatusEffects::MUDDY);
            config.status_duration = 30.0;
            config.walk_sound = "stepMud".into();
            config.walk_sound_volume = 0.08;
            config.walk_sound_pitch_min = 0.4;
            config.walk_sound_pitch_max = 0.5;
            config.block.attributes.set(Attribute::WATER, 1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:415 — Floor
        {
            let id = registry.register(ContentType::Block, "dacite")?;
            let mut config = Floor::with_variants(id, "dacite", 3);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:417 — Floor
        {
            let id = registry.register(ContentType::Block, "rhyolite")?;
            let mut config = Floor::with_variants(id, "rhyolite", 3);
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::WATER, -1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:421 — Floor
        {
            let id = registry.register(ContentType::Block, "rhyolite-crater")?;
            let mut config = Floor::with_variants(id, "rhyolite-crater", 3);
            config.block.subclass = Some("Floor".into());
            config.blend_group = Self::RHYOLITE;
            config.block.attributes.set(Attribute::WATER, -1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:426 — Floor
        {
            let id = registry.register(ContentType::Block, "rough-rhyolite")?;
            let mut config = Floor::with_variants(id, "rough-rhyolite", 3);
            config.block.variants = 3;
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::WATER, -1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:431 — Floor
        {
            let id = registry.register(ContentType::Block, "regolith")?;
            let mut config = Floor::with_variants(id, "regolith", 3);
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::WATER, -1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:435 — Floor
        {
            let id = registry.register(ContentType::Block, "yellow-stone")?;
            let mut config = Floor::with_variants(id, "yellow-stone", 3);
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::WATER, -1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:439 — Floor
        {
            let id = registry.register(ContentType::Block, "carbon-stone")?;
            let mut config = Floor::with_variants(id, "carbon-stone", 3);
            config.block.variants = 4;
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::WATER, -1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:444 — Floor
        {
            let id = registry.register(ContentType::Block, "ferric-stone")?;
            let mut config = Floor::with_variants(id, "ferric-stone", 3);
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::WATER, -1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:448 — Floor
        {
            let id = registry.register(ContentType::Block, "ferric-craters")?;
            let mut config = Floor::with_variants(id, "ferric-craters", 3);
            config.block.variants = 3;
            config.block.subclass = Some("Floor".into());
            config.blend_group = Self::FERRIC_STONE;
            config.block.attributes.set(Attribute::WATER, -1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:454 — Floor
        {
            let id = registry.register(ContentType::Block, "beryllic-stone")?;
            let mut config = Floor::with_variants(id, "beryllic-stone", 3);
            config.block.variants = 4;
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:458 — Floor
        {
            let id = registry.register(ContentType::Block, "crystalline-stone")?;
            let mut config = Floor::with_variants(id, "crystalline-stone", 3);
            config.block.variants = 5;
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:462 — Floor
        {
            let id = registry.register(ContentType::Block, "crystal-floor")?;
            let mut config = Floor::with_variants(id, "crystal-floor", 3);
            config.block.variants = 4;
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:466 — Floor
        {
            let id = registry.register(ContentType::Block, "yellow-stone-plates")?;
            let mut config = Floor::with_variants(id, "yellow-stone-plates", 3);
            config.block.variants = 3;
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:470 — Floor
        {
            let id = registry.register(ContentType::Block, "red-stone")?;
            let mut config = Floor::with_variants(id, "red-stone", 3);
            config.block.variants = 4;
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::WATER, -1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:475 — Floor
        {
            let id = registry.register(ContentType::Block, "dense-red-stone")?;
            let mut config = Floor::with_variants(id, "dense-red-stone", 3);
            config.block.variants = 4;
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::WATER, -1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:480 — Floor
        {
            let id = registry.register(ContentType::Block, "red-ice")?;
            let mut config = Floor::with_variants(id, "red-ice", 3);
            config.block.subclass = Some("Floor".into());
            config.drag_multiplier = 0.4;
            config.speed_multiplier = 0.9;
            config.block.attributes.set(Attribute::WATER, 0.4);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:486 — Floor
        {
            let id = registry.register(ContentType::Block, "arkycite-floor")?;
            let mut config = Floor::with_variants(id, "arkycite-floor", 3);
            config.block.variants = 0;
            config.block.cache_layer = 4;
            config.block.albedo = 0.9;
            config.block.obstructs_light = true;
            config.block.subclass = Some("Floor".into());
            config.speed_multiplier = 0.3;
            config.liquid_drop = Some(Liquids::ARKYCITE);
            config.is_liquid = true;
            config.drown_time = 200.0;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:500 — Floor
        {
            let id = registry.register(ContentType::Block, "arkyic-stone")?;
            let mut config = Floor::with_variants(id, "arkyic-stone", 3);
            config.block.variants = 3;
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:504 — SteamVent
        {
            let id = registry.register(ContentType::Block, "rhyolite-vent")?;
            let mut config = Floor::with_variants(id, "rhyolite-vent", 3);
            config.block.variants = 2;
            config.block.flags = vec![BlockFlag::SteamVent];
            config.block.subclass = Some("SteamVent".into());
            config.blend_group = Self::RHYOLITE;
            config.block.attributes.set(Attribute::STEAM, 1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:509 — SteamVent
        {
            let id = registry.register(ContentType::Block, "carbon-vent")?;
            let mut config = Floor::with_variants(id, "carbon-vent", 3);
            config.block.variants = 2;
            config.block.flags = vec![BlockFlag::SteamVent];
            config.block.subclass = Some("SteamVent".into());
            config.blend_group = Self::CARBON_STONE;
            config.block.attributes.set(Attribute::STEAM, 1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:514 — SteamVent
        {
            let id = registry.register(ContentType::Block, "arkyic-vent")?;
            let mut config = Floor::with_variants(id, "arkyic-vent", 3);
            config.block.variants = 2;
            config.block.flags = vec![BlockFlag::SteamVent];
            config.block.subclass = Some("SteamVent".into());
            config.blend_group = Self::ARKYIC_STONE;
            config.block.attributes.set(Attribute::STEAM, 1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:519 — SteamVent
        {
            let id = registry.register(ContentType::Block, "yellow-stone-vent")?;
            let mut config = Floor::with_variants(id, "yellow-stone-vent", 3);
            config.block.variants = 2;
            config.block.flags = vec![BlockFlag::SteamVent];
            config.block.subclass = Some("SteamVent".into());
            config.blend_group = Self::YELLOW_STONE;
            config.block.attributes.set(Attribute::STEAM, 1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:524 — SteamVent
        {
            let id = registry.register(ContentType::Block, "red-stone-vent")?;
            let mut config = Floor::with_variants(id, "red-stone-vent", 3);
            config.block.variants = 2;
            config.block.flags = vec![BlockFlag::SteamVent];
            config.block.subclass = Some("SteamVent".into());
            config.blend_group = Self::DENSE_RED_STONE;
            config.block.attributes.set(Attribute::STEAM, 1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:529 — SteamVent
        {
            let id = registry.register(ContentType::Block, "crystalline-vent")?;
            let mut config = Floor::with_variants(id, "crystalline-vent", 3);
            config.block.variants = 2;
            config.block.flags = vec![BlockFlag::SteamVent];
            config.block.subclass = Some("SteamVent".into());
            config.blend_group = Self::CRYSTALLINE_STONE;
            config.block.attributes.set(Attribute::STEAM, 1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:534 — SteamVent
        {
            let id = registry.register(ContentType::Block, "stone-vent")?;
            let mut config = Floor::with_variants(id, "stone-vent", 3);
            config.block.variants = 2;
            config.block.flags = vec![BlockFlag::SteamVent];
            config.block.subclass = Some("SteamVent".into());
            config.blend_group = Self::STONE;
            config.block.attributes.set(Attribute::STEAM, 1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:539 — SteamVent
        {
            let id = registry.register(ContentType::Block, "basalt-vent")?;
            let mut config = Floor::with_variants(id, "basalt-vent", 3);
            config.block.variants = 2;
            config.block.flags = vec![BlockFlag::SteamVent];
            config.block.subclass = Some("SteamVent".into());
            config.blend_group = Self::BASALT;
            config.block.attributes.set(Attribute::STEAM, 1.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:544 — Floor
        {
            let id = registry.register(ContentType::Block, "redmat")?;
            let mut config = Floor::with_variants(id, "redmat", 3);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:545 — Floor
        {
            let id = registry.register(ContentType::Block, "bluemat")?;
            let mut config = Floor::with_variants(id, "bluemat", 3);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:547 — Floor
        {
            let id = registry.register(ContentType::Block, "grass")?;
            let mut config = Floor::with_variants(id, "grass", 3);
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::WATER, 0.1);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:552 — Floor
        {
            let id = registry.register(ContentType::Block, "salt")?;
            let mut config = Floor::with_variants(id, "salt", 3);
            config.block.variants = 0;
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::WATER, -0.3);
            config.block.attributes.set(Attribute::OIL, 0.3);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:558 — Floor
        {
            let id = registry.register(ContentType::Block, "snow")?;
            let mut config = Floor::with_variants(id, "snow", 3);
            config.block.albedo = 0.7;
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::WATER, 0.2);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:563 — Floor
        {
            let id = registry.register(ContentType::Block, "ice")?;
            let mut config = Floor::with_variants(id, "ice", 3);
            config.block.albedo = 0.65;
            config.block.subclass = Some("Floor".into());
            config.drag_multiplier = 0.35;
            config.speed_multiplier = 0.9;
            config.block.attributes.set(Attribute::WATER, 0.4);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:570 — Floor
        {
            let id = registry.register(ContentType::Block, "ice-snow")?;
            let mut config = Floor::with_variants(id, "ice-snow", 3);
            config.block.variants = 3;
            config.block.albedo = 0.6;
            config.block.subclass = Some("Floor".into());
            config.drag_multiplier = 0.6;
            config.block.attributes.set(Attribute::WATER, 0.3);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:577 — Floor
        {
            let id = registry.register(ContentType::Block, "shale")?;
            let mut config = Floor::with_variants(id, "shale", 3);
            config.block.variants = 3;
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::OIL, 2.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:582 — Floor
        {
            let id = registry.register(ContentType::Block, "moss")?;
            let mut config = Floor::with_variants(id, "moss", 3);
            config.block.variants = 3;
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::SPORES, 0.15);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:587 — Floor
        {
            let id = registry.register(ContentType::Block, "core-zone")?;
            let mut config = Floor::with_variants(id, "core-zone", 3);
            config.block.variants = 0;
            config.block.subclass = Some("Floor".into());
            config.allow_core_placement = true;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:592 — Floor
        {
            let id = registry.register(ContentType::Block, "spore-moss")?;
            let mut config = Floor::with_variants(id, "spore-moss", 3);
            config.block.variants = 3;
            config.block.subclass = Some("Floor".into());
            config.block.attributes.set(Attribute::SPORES, 0.3);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:597 — StaticWall
        {
            let id = registry.register(ContentType::Block, "stone-wall")?;
            let mut config = StaticWall::new(id, "stone-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            config.prop.block.attributes.set(Attribute::SAND, 1.0);
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:601 — StaticWall
        {
            let id = registry.register(ContentType::Block, "spore-wall")?;
            let mut config = StaticWall::new(id, "spore-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::TAINTED_WATER).unwrap().wall = id;
            floors.get_mut(&Self::DEEP_TAINTED_WATER).unwrap().wall = id;
            floors.get_mut(&Self::SPORE_MOSS).unwrap().wall = id;
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:605 — StaticWall
        {
            let id = registry.register(ContentType::Block, "dirt-wall")?;
            let mut config = StaticWall::new(id, "dirt-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:607 — StaticWall
        {
            let id = registry.register(ContentType::Block, "dacite-wall")?;
            let mut config = StaticWall::new(id, "dacite-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:609 — StaticWall
        {
            let id = registry.register(ContentType::Block, "ice-wall")?;
            let mut config = StaticWall::new(id, "ice-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.albedo = 0.6;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::ICE_SNOW).unwrap().wall = id;
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:614 — StaticWall
        {
            let id = registry.register(ContentType::Block, "snow-wall")?;
            let mut config = StaticWall::new(id, "snow-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:616 — StaticWall
        {
            let id = registry.register(ContentType::Block, "dune-wall")?;
            let mut config = StaticWall::new(id, "dune-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::HOTROCK).unwrap().wall = id;
            floors.get_mut(&Self::MAGMAROCK).unwrap().wall = id;
            floors.get_mut(&Self::BASALT).unwrap().wall = id;
            floors.get_mut(&Self::DARKSAND_WATER).unwrap().wall = id;
            floors.get_mut(&Self::DARKSAND_TAINTED_WATER).unwrap().wall = id;
            config.prop.block.attributes.set(Attribute::SAND, 2.0);
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:621 — StaticWall
        {
            let id = registry.register(ContentType::Block, "regolith-wall")?;
            let mut config = StaticWall::new(id, "regolith-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::REGOLITH).unwrap().wall = id;
            config.prop.block.attributes.set(Attribute::SAND, 1.0);
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:626 — StaticWall
        {
            let id = registry.register(ContentType::Block, "yellow-stone-wall")?;
            let mut config = StaticWall::new(id, "yellow-stone-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::YELLOW_STONE).unwrap().wall = id;
            floors.get_mut(&Self::SLAG).unwrap().wall = id;
            floors.get_mut(&Self::YELLOW_STONE_PLATES).unwrap().wall = id;
            config.prop.block.attributes.set(Attribute::SAND, 1.5);
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:631 — StaticWall
        {
            let id = registry.register(ContentType::Block, "rhyolite-wall")?;
            let mut config = StaticWall::new(id, "rhyolite-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::RHYOLITE).unwrap().wall = id;
            floors.get_mut(&Self::RHYOLITE_CRATER).unwrap().wall = id;
            floors.get_mut(&Self::ROUGH_RHYOLITE).unwrap().wall = id;
            config.prop.block.attributes.set(Attribute::SAND, 1.0);
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:636 — StaticWall
        {
            let id = registry.register(ContentType::Block, "carbon-wall")?;
            let mut config = StaticWall::new(id, "carbon-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::CARBON_STONE).unwrap().wall = id;
            config.prop.block.attributes.set(Attribute::SAND, 0.7);
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:641 — StaticWall
        {
            let id = registry.register(ContentType::Block, "ferric-stone-wall")?;
            let mut config = StaticWall::new(id, "ferric-stone-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::FERRIC_STONE).unwrap().wall = id;
            config.prop.block.attributes.set(Attribute::SAND, 0.5);
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:646 — StaticWall
        {
            let id = registry.register(ContentType::Block, "beryllic-stone-wall")?;
            let mut config = StaticWall::new(id, "beryllic-stone-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::BERYLLIC_STONE).unwrap().wall = id;
            config.prop.block.attributes.set(Attribute::SAND, 1.2);
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:651 — StaticWall
        {
            let id = registry.register(ContentType::Block, "arkyic-wall")?;
            let mut config = StaticWall::new(id, "arkyic-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.variants = 3;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::ARKYCITE_FLOOR).unwrap().wall = id;
            floors.get_mut(&Self::ARKYIC_STONE).unwrap().wall = id;
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:656 — StaticWall
        {
            let id = registry.register(ContentType::Block, "crystalline-stone-wall")?;
            let mut config = StaticWall::new(id, "crystalline-stone-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.variants = 4;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::CRYSTALLINE_STONE).unwrap().wall = id;
            floors.get_mut(&Self::CRYSTAL_FLOOR).unwrap().wall = id;
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:661 — StaticWall
        {
            let id = registry.register(ContentType::Block, "red-ice-wall")?;
            let mut config = StaticWall::new(id, "red-ice-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::RED_ICE).unwrap().wall = id;
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:665 — StaticWall
        {
            let id = registry.register(ContentType::Block, "red-stone-wall")?;
            let mut config = StaticWall::new(id, "red-stone-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::RED_STONE).unwrap().wall = id;
            floors.get_mut(&Self::DENSE_RED_STONE).unwrap().wall = id;
            config.prop.block.attributes.set(Attribute::SAND, 1.5);
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:670 — StaticTree
        {
            let id = registry.register(ContentType::Block, "red-diamond-wall")?;
            let mut config = StaticTree::new(id, "red-diamond-wall");
            config.wall.prop.block.breakable = true;
            config.wall.prop.block.always_replace = true;
            config.wall.prop.block.instant_deconstruct = true;
            config.wall.prop.block.unit_move_breakable = true;
            config.wall.prop.block.break_effect = "breakProp".into();
            config.wall.prop.block.break_sound = "rockBreak".into();
            config.wall.prop.block.breakable = false;
            config.wall.prop.block.always_replace = false;
            config.wall.prop.block.unit_move_breakable = false;
            config.wall.prop.block.solid = true;
            config.wall.prop.block.variants = 2;
            config.wall.prop.block.cache_layer = 8;
            config.wall.prop.block.allow_rectangle_placement = true;
            config.wall.prop.block.place_effect = "rotateBlock".into();
            config.wall.prop.block.instant_build = true;
            config.wall.prop.block.ignore_build_darkness = true;
            config.wall.prop.block.placeable_liquid = true;
            config.wall.prop.block.variants = 0;
            config.wall.prop.block.variants = 3;
            config.wall.prop.block.subclass = Some("StaticTree".into());
            initialize(&mut config.wall.prop.block, items, liquids);
            all.push(config.wall.prop.block.clone());
            static_walls.insert(id, config.wall.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::StaticTree(config));
        }

        // Blocks.java:674 — StaticWall
        {
            let id = registry.register(ContentType::Block, "sand-wall")?;
            let mut config = StaticWall::new(id, "sand-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            floors.get_mut(&Self::SAND_WATER).unwrap().wall = id;
            floors.get_mut(&Self::WATER).unwrap().wall = id;
            floors.get_mut(&Self::DEEPWATER).unwrap().wall = id;
            floors.get_mut(&Self::SAND).unwrap().wall = id;
            config.prop.block.attributes.set(Attribute::SAND, 2.0);
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:679 — StaticWall
        {
            let id = registry.register(ContentType::Block, "salt-wall")?;
            let mut config = StaticWall::new(id, "salt-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:681 — StaticWall
        {
            let id = registry.register(ContentType::Block, "shrubs")?;
            let mut config = StaticWall::new(id, "shrubs");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:683 — StaticWall
        {
            let id = registry.register(ContentType::Block, "shale-wall")?;
            let mut config = StaticWall::new(id, "shale-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:685 — StaticTree
        {
            let id = registry.register(ContentType::Block, "spore-pine")?;
            let mut config = StaticTree::new(id, "spore-pine");
            config.wall.prop.block.breakable = true;
            config.wall.prop.block.always_replace = true;
            config.wall.prop.block.instant_deconstruct = true;
            config.wall.prop.block.unit_move_breakable = true;
            config.wall.prop.block.break_effect = "breakProp".into();
            config.wall.prop.block.break_sound = "rockBreak".into();
            config.wall.prop.block.breakable = false;
            config.wall.prop.block.always_replace = false;
            config.wall.prop.block.unit_move_breakable = false;
            config.wall.prop.block.solid = true;
            config.wall.prop.block.variants = 2;
            config.wall.prop.block.cache_layer = 8;
            config.wall.prop.block.allow_rectangle_placement = true;
            config.wall.prop.block.place_effect = "rotateBlock".into();
            config.wall.prop.block.instant_build = true;
            config.wall.prop.block.ignore_build_darkness = true;
            config.wall.prop.block.placeable_liquid = true;
            config.wall.prop.block.variants = 0;
            config.wall.prop.block.subclass = Some("StaticTree".into());
            floors.get_mut(&Self::MOSS).unwrap().wall = id;
            initialize(&mut config.wall.prop.block, items, liquids);
            all.push(config.wall.prop.block.clone());
            static_walls.insert(id, config.wall.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::StaticTree(config));
        }

        // Blocks.java:689 — StaticTree
        {
            let id = registry.register(ContentType::Block, "snow-pine")?;
            let mut config = StaticTree::new(id, "snow-pine");
            config.wall.prop.block.breakable = true;
            config.wall.prop.block.always_replace = true;
            config.wall.prop.block.instant_deconstruct = true;
            config.wall.prop.block.unit_move_breakable = true;
            config.wall.prop.block.break_effect = "breakProp".into();
            config.wall.prop.block.break_sound = "rockBreak".into();
            config.wall.prop.block.breakable = false;
            config.wall.prop.block.always_replace = false;
            config.wall.prop.block.unit_move_breakable = false;
            config.wall.prop.block.solid = true;
            config.wall.prop.block.variants = 2;
            config.wall.prop.block.cache_layer = 8;
            config.wall.prop.block.allow_rectangle_placement = true;
            config.wall.prop.block.place_effect = "rotateBlock".into();
            config.wall.prop.block.instant_build = true;
            config.wall.prop.block.ignore_build_darkness = true;
            config.wall.prop.block.placeable_liquid = true;
            config.wall.prop.block.variants = 0;
            config.wall.prop.block.subclass = Some("StaticTree".into());
            initialize(&mut config.wall.prop.block, items, liquids);
            all.push(config.wall.prop.block.clone());
            static_walls.insert(id, config.wall.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::StaticTree(config));
        }

        // Blocks.java:691 — StaticTree
        {
            let id = registry.register(ContentType::Block, "pine")?;
            let mut config = StaticTree::new(id, "pine");
            config.wall.prop.block.breakable = true;
            config.wall.prop.block.always_replace = true;
            config.wall.prop.block.instant_deconstruct = true;
            config.wall.prop.block.unit_move_breakable = true;
            config.wall.prop.block.break_effect = "breakProp".into();
            config.wall.prop.block.break_sound = "rockBreak".into();
            config.wall.prop.block.breakable = false;
            config.wall.prop.block.always_replace = false;
            config.wall.prop.block.unit_move_breakable = false;
            config.wall.prop.block.solid = true;
            config.wall.prop.block.variants = 2;
            config.wall.prop.block.cache_layer = 8;
            config.wall.prop.block.allow_rectangle_placement = true;
            config.wall.prop.block.place_effect = "rotateBlock".into();
            config.wall.prop.block.instant_build = true;
            config.wall.prop.block.ignore_build_darkness = true;
            config.wall.prop.block.placeable_liquid = true;
            config.wall.prop.block.variants = 0;
            config.wall.prop.block.subclass = Some("StaticTree".into());
            initialize(&mut config.wall.prop.block, items, liquids);
            all.push(config.wall.prop.block.clone());
            static_walls.insert(id, config.wall.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::StaticTree(config));
        }

        // Blocks.java:693 — TreeBlock
        {
            let id = registry.register(ContentType::Block, "white-tree-dead")?;
            let mut config = TreeBlock::new(id, "white-tree-dead");
            config.block.solid = true;
            config.block.clip_size = 90.0;
            config.block.custom_shadow = true;
            config.block.subclass = Some("TreeBlock".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::TreeBlock(config));
        }

        // Blocks.java:695 — TreeBlock
        {
            let id = registry.register(ContentType::Block, "white-tree")?;
            let mut config = TreeBlock::new(id, "white-tree");
            config.block.solid = true;
            config.block.clip_size = 90.0;
            config.block.custom_shadow = true;
            config.block.subclass = Some("TreeBlock".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::TreeBlock(config));
        }

        // Blocks.java:697 — Prop
        {
            let id = registry.register(ContentType::Block, "spore-cluster")?;
            let mut b = Block::new(id, "spore-cluster");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.variants = 3;
            b.break_sound = "plantBreak".into();
            b.obstructs_light = false;
            b.subclass = Some("Prop".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:703 — Seaweed
        {
            let id = registry.register(ContentType::Block, "redweed")?;
            let mut config = Seaweed::new(id, "redweed");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.obstructs_light = false;
            config.prop.block.variants = 3;
            config.prop.block.subclass = Some("Seaweed".into());
            floors.get_mut(&Self::REDMAT).unwrap().decoration = Some(id);
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::Seaweed(config));
        }

        // Blocks.java:708 — SeaBush
        {
            let id = registry.register(ContentType::Block, "pur-bush")?;
            let mut config = SeaBush::new(id, "pur-bush");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.variants = 0;
            config.prop.block.obstructs_light = false;
            config.prop.block.subclass = Some("SeaBush".into());
            floors.get_mut(&Self::BLUEMAT).unwrap().decoration = Some(id);
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::SeaBush(config));
        }

        // Blocks.java:712 — SeaBush
        {
            let id = registry.register(ContentType::Block, "yellowcoral")?;
            let mut config = SeaBush::new(id, "yellowcoral");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.variants = 0;
            config.prop.block.obstructs_light = false;
            config.prop.block.subclass = Some("SeaBush".into());
            config.lobes_min = 2;
            config.lobes_max = 3;
            config.mag_max = 8.0;
            config.mag_min = 2.0;
            config.origin = 0.3;
            config.spread = 40.0;
            config.scl_min = 60.0;
            config.scl_max = 100.0;
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::SeaBush(config));
        }

        // Blocks.java:723 — StaticProp
        {
            let id = registry.register(ContentType::Block, "boulder")?;
            let mut b = Block::new(id, "boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 2;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::STONE).unwrap().decoration = Some(id);
            floors.get_mut(&Self::CRATERS).unwrap().decoration = Some(id);
            floors.get_mut(&Self::CHARR).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:728 — StaticProp
        {
            let id = registry.register(ContentType::Block, "snow-boulder")?;
            let mut b = Block::new(id, "snow-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 2;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::SNOW).unwrap().decoration = Some(id);
            floors.get_mut(&Self::ICE).unwrap().decoration = Some(id);
            floors.get_mut(&Self::ICE_SNOW).unwrap().decoration = Some(id);
            floors.get_mut(&Self::SALT).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:733 — StaticProp
        {
            let id = registry.register(ContentType::Block, "shale-boulder")?;
            let mut b = Block::new(id, "shale-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 2;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::SHALE).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:738 — StaticProp
        {
            let id = registry.register(ContentType::Block, "sand-boulder")?;
            let mut b = Block::new(id, "sand-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 2;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::SAND).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:743 — StaticProp
        {
            let id = registry.register(ContentType::Block, "dacite-boulder")?;
            let mut b = Block::new(id, "dacite-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 2;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::DACITE).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:748 — StaticProp
        {
            let id = registry.register(ContentType::Block, "basalt-boulder")?;
            let mut b = Block::new(id, "basalt-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 2;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::BASALT).unwrap().decoration = Some(id);
            floors.get_mut(&Self::HOTROCK).unwrap().decoration = Some(id);
            floors.get_mut(&Self::DARKSAND).unwrap().decoration = Some(id);
            floors.get_mut(&Self::MAGMAROCK).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:753 — StaticProp
        {
            let id = registry.register(ContentType::Block, "carbon-boulder")?;
            let mut b = Block::new(id, "carbon-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 2;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::CARBON_STONE).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:758 — StaticProp
        {
            let id = registry.register(ContentType::Block, "ferric-boulder")?;
            let mut b = Block::new(id, "ferric-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 2;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::FERRIC_STONE).unwrap().decoration = Some(id);
            floors.get_mut(&Self::FERRIC_CRATERS).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:763 — StaticProp
        {
            let id = registry.register(ContentType::Block, "beryllic-boulder")?;
            let mut b = Block::new(id, "beryllic-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 2;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::BERYLLIC_STONE).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:768 — StaticProp
        {
            let id = registry.register(ContentType::Block, "yellow-stone-boulder")?;
            let mut b = Block::new(id, "yellow-stone-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 2;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::YELLOW_STONE).unwrap().decoration = Some(id);
            floors.get_mut(&Self::REGOLITH).unwrap().decoration = Some(id);
            floors
                .get_mut(&Self::YELLOW_STONE_PLATES)
                .unwrap()
                .decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:774 — Prop
        {
            let id = registry.register(ContentType::Block, "arkyic-boulder")?;
            let mut b = Block::new(id, "arkyic-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.variants = 3;
            b.custom_shadow = true;
            b.obstructs_light = false;
            b.subclass = Some("Prop".into());
            floors.get_mut(&Self::ARKYIC_STONE).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:781 — TallBlock
        {
            let id = registry.register(ContentType::Block, "crystal-cluster")?;
            let mut config = TallBlock::new(id, "crystal-cluster");
            config.block.solid = true;
            config.block.clip_size = 90.0;
            config.block.custom_shadow = true;
            config.block.variants = 3;
            config.block.clip_size = 128.0;
            config.block.subclass = Some("TallBlock".into());
            initialize(&mut config.block, items, liquids);
            config.init();
            all.push(config.block.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::TallBlock(config));
        }

        // Blocks.java:786 — TallBlock
        {
            let id = registry.register(ContentType::Block, "vibrant-crystal-cluster")?;
            let mut config = TallBlock::new(id, "vibrant-crystal-cluster");
            config.block.solid = true;
            config.block.clip_size = 90.0;
            config.block.custom_shadow = true;
            config.block.variants = 3;
            config.block.clip_size = 128.0;
            config.block.subclass = Some("TallBlock".into());
            initialize(&mut config.block, items, liquids);
            config.init();
            all.push(config.block.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::TallBlock(config));
        }

        // Blocks.java:791 — TallBlock
        {
            let id = registry.register(ContentType::Block, "crystal-blocks")?;
            let mut config = TallBlock::new(id, "crystal-blocks");
            config.block.solid = true;
            config.block.clip_size = 90.0;
            config.block.custom_shadow = true;
            config.block.variants = 3;
            config.block.clip_size = 128.0;
            config.block.subclass = Some("TallBlock".into());
            config.shadow_alpha = 0.5;
            config.shadow_offset = -2.5;
            initialize(&mut config.block, items, liquids);
            config.init();
            all.push(config.block.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::TallBlock(config));
        }

        // Blocks.java:798 — TallBlock
        {
            let id = registry.register(ContentType::Block, "crystal-orbs")?;
            let mut config = TallBlock::new(id, "crystal-orbs");
            config.block.solid = true;
            config.block.clip_size = 90.0;
            config.block.custom_shadow = true;
            config.block.variants = 3;
            config.block.clip_size = 128.0;
            config.block.subclass = Some("TallBlock".into());
            config.shadow_alpha = 0.5;
            config.shadow_offset = -2.5;
            initialize(&mut config.block, items, liquids);
            config.init();
            all.push(config.block.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::TallBlock(config));
        }

        // Blocks.java:805 — StaticProp
        {
            let id = registry.register(ContentType::Block, "crystalline-boulder")?;
            let mut b = Block::new(id, "crystalline-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 2;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::CRYSTALLINE_STONE).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:810 — StaticProp
        {
            let id = registry.register(ContentType::Block, "red-ice-boulder")?;
            let mut b = Block::new(id, "red-ice-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 3;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::RED_ICE).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:815 — StaticProp
        {
            let id = registry.register(ContentType::Block, "rhyolite-boulder")?;
            let mut b = Block::new(id, "rhyolite-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 3;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::RHYOLITE).unwrap().decoration = Some(id);
            floors.get_mut(&Self::ROUGH_RHYOLITE).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:820 — StaticProp
        {
            let id = registry.register(ContentType::Block, "red-stone-boulder")?;
            let mut b = Block::new(id, "red-stone-boulder");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.draw_dynamic = false;
            b.draw_cached = true;
            b.variants = 4;
            b.subclass = Some("StaticProp".into());
            floors.get_mut(&Self::DENSE_RED_STONE).unwrap().decoration = Some(id);
            floors.get_mut(&Self::RED_STONE).unwrap().decoration = Some(id);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:825 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-floor")?;
            let mut config = Floor::with_variants(id, "metal-floor", 0);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:826 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-floor-damaged")?;
            let mut config = Floor::with_variants(id, "metal-floor-damaged", 3);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:828 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-floor-2")?;
            let mut config = Floor::with_variants(id, "metal-floor-2", 0);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:829 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-floor-3")?;
            let mut config = Floor::with_variants(id, "metal-floor-3", 0);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:830 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-floor-4")?;
            let mut config = Floor::with_variants(id, "metal-floor-4", 0);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:831 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-floor-5")?;
            let mut config = Floor::with_variants(id, "metal-floor-5", 0);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:833 — Floor
        {
            let id = registry.register(ContentType::Block, "dark-panel-1")?;
            let mut config = Floor::with_variants(id, "dark-panel-1", 0);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:834 — Floor
        {
            let id = registry.register(ContentType::Block, "dark-panel-2")?;
            let mut config = Floor::with_variants(id, "dark-panel-2", 0);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:835 — Floor
        {
            let id = registry.register(ContentType::Block, "dark-panel-3")?;
            let mut config = Floor::with_variants(id, "dark-panel-3", 0);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:836 — Floor
        {
            let id = registry.register(ContentType::Block, "dark-panel-4")?;
            let mut config = Floor::with_variants(id, "dark-panel-4", 0);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:837 — Floor
        {
            let id = registry.register(ContentType::Block, "dark-panel-5")?;
            let mut config = Floor::with_variants(id, "dark-panel-5", 0);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:838 — Floor
        {
            let id = registry.register(ContentType::Block, "dark-panel-6")?;
            let mut config = Floor::with_variants(id, "dark-panel-6", 0);
            config.block.subclass = Some("Floor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:840 — StaticWall
        {
            let id = registry.register(ContentType::Block, "dark-metal")?;
            let mut config = StaticWall::new(id, "dark-metal");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:842 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-tiles-1")?;
            let mut config = Floor::with_variants(id, "metal-tiles-1", 3);
            config.block.subclass = Some("Floor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:848 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-tiles-2")?;
            let mut config = Floor::with_variants(id, "metal-tiles-2", 3);
            config.block.subclass = Some("Floor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:854 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-tiles-3")?;
            let mut config = Floor::with_variants(id, "metal-tiles-3", 3);
            config.block.subclass = Some("Floor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:860 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-tiles-4")?;
            let mut config = Floor::with_variants(id, "metal-tiles-4", 3);
            config.block.subclass = Some("Floor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:866 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-tiles-5")?;
            let mut config = Floor::with_variants(id, "metal-tiles-5", 3);
            config.block.subclass = Some("Floor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:872 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-tiles-6")?;
            let mut config = Floor::with_variants(id, "metal-tiles-6", 3);
            config.block.emit_light = true;
            config.block.light_radius = 30.0;
            config.block.light_color = {
                let mut color = crate::game::Team::get(2).color;
                color.a(0.3);
                color
            };
            config.block.subclass = Some("Floor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:882 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-tiles-7")?;
            let mut config = Floor::with_variants(id, "metal-tiles-7", 3);
            config.block.subclass = Some("Floor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            config.autotile_mid_variants = 9;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:889 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-tiles-8")?;
            let mut config = Floor::with_variants(id, "metal-tiles-8", 3);
            config.block.subclass = Some("Floor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            config.autotile_mid_variants = 2;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:896 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-tiles-9")?;
            let mut config = Floor::with_variants(id, "metal-tiles-9", 3);
            config.block.subclass = Some("Floor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:902 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-tiles-10")?;
            let mut config = Floor::with_variants(id, "metal-tiles-10", 3);
            config.block.subclass = Some("Floor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:908 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-tiles-11")?;
            let mut config = Floor::with_variants(id, "metal-tiles-11", 3);
            config.block.subclass = Some("Floor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            config.autotile_variants = 3;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:915 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-tiles-12")?;
            let mut config = Floor::with_variants(id, "metal-tiles-12", 3);
            config.block.emit_light = true;
            config.block.light_radius = 30.0;
            config.block.light_color = {
                let mut color = crate::game::Team::get(2).color;
                color.a(0.3);
                color
            };
            config.block.subclass = Some("Floor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            config.autotile_variants = 4;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:925 — Floor
        {
            let id = registry.register(ContentType::Block, "metal-tiles-13")?;
            let mut config = Floor::with_variants(id, "metal-tiles-13", 3);
            config.block.subclass = Some("Floor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            config.autotile_mid_variants = 6;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:932 — StaticWall
        {
            let id = registry.register(ContentType::Block, "metal-wall-1")?;
            let mut config = StaticWall::new(id, "metal-wall-1");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            config.autotile = true;
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:936 — StaticWall
        {
            let id = registry.register(ContentType::Block, "metal-wall-2")?;
            let mut config = StaticWall::new(id, "metal-wall-2");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            config.autotile = true;
            config.autotile_mid_variants = 2;
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:941 — StaticWall
        {
            let id = registry.register(ContentType::Block, "metal-wall-3")?;
            let mut config = StaticWall::new(id, "metal-wall-3");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.subclass = Some("StaticWall".into());
            config.autotile = true;
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:945 — ColoredFloor
        {
            let id = registry.register(ContentType::Block, "colored-floor")?;
            let mut config = Floor::with_variants(id, "colored-floor", 3);
            config.block.save_data = true;
            config.block.editor_configurable = true;
            config.block.save_config = true;
            config.block.subclass = Some("ColoredFloor".into());
            config.autotile = true;
            config.draw_edge_out = false;
            config.draw_edge_in = false;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:951 — ColoredWall
        {
            let id = registry.register(ContentType::Block, "colored-wall")?;
            let mut b = Block::new(id, "colored-wall");
            b.breakable = true;
            b.always_replace = true;
            b.instant_deconstruct = true;
            b.unit_move_breakable = true;
            b.break_effect = "breakProp".into();
            b.break_sound = "rockBreak".into();
            b.breakable = false;
            b.always_replace = false;
            b.unit_move_breakable = false;
            b.solid = true;
            b.variants = 2;
            b.cache_layer = 8;
            b.allow_rectangle_placement = true;
            b.place_effect = "rotateBlock".into();
            b.instant_build = true;
            b.ignore_build_darkness = true;
            b.placeable_liquid = true;
            b.save_data = true;
            b.editor_configurable = true;
            b.save_config = true;
            b.subclass = Some("ColoredWall".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:955 — CharacterOverlay
        {
            let id = registry.register(ContentType::Block, "character-overlay")?;
            let mut config = CharacterOverlay::new(id, "character-overlay");
            config.overlay.floor.block.use_color = false;
            config.overlay.floor.block.save_data = true;
            config.overlay.floor.block.variants = 0;
            config.overlay.floor.block.rotate = true;
            config.overlay.floor.block.draw_arrow = false;
            config.overlay.floor.block.save_config = true;
            config.overlay.floor.block.editor_configurable = true;
            config.overlay.floor.block.subclass = Some("CharacterOverlay".into());
            config.color = Pal::METAL_GRAY_DARK;
            initialize(&mut config.overlay.floor.block, items, liquids);
            all.push(config.overlay.floor.block.clone());
            floors.insert(id, config.overlay.floor.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::CharacterOverlay(config));
        }

        // Blocks.java:959 — CharacterOverlay
        {
            let id = registry.register(ContentType::Block, "character-overlay-white")?;
            let mut config = CharacterOverlay::new(id, "character-overlay-white");
            config.overlay.floor.block.use_color = false;
            config.overlay.floor.block.save_data = true;
            config.overlay.floor.block.variants = 0;
            config.overlay.floor.block.rotate = true;
            config.overlay.floor.block.draw_arrow = false;
            config.overlay.floor.block.save_config = true;
            config.overlay.floor.block.editor_configurable = true;
            config.overlay.floor.block.subclass = Some("CharacterOverlay".into());
            config.color = Color::WHITE;
            initialize(&mut config.overlay.floor.block, items, liquids);
            all.push(config.overlay.floor.block.clone());
            floors.insert(id, config.overlay.floor.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::CharacterOverlay(config));
        }

        // Blocks.java:963 — RuneOverlay
        {
            let id = registry.register(ContentType::Block, "rune-overlay")?;
            let mut config = RuneOverlay::new(id, "rune-overlay");
            config.overlay.floor.block.use_color = false;
            config.overlay.floor.block.save_data = true;
            config.overlay.floor.block.variants = 0;
            config.overlay.floor.block.save_config = true;
            config.overlay.floor.block.editor_configurable = true;
            config.overlay.floor.block.subclass = Some("RuneOverlay".into());
            config.color = Color::rgba8888(0x3f4049ff);
            initialize(&mut config.overlay.floor.block, items, liquids);
            all.push(config.overlay.floor.block.clone());
            floors.insert(id, config.overlay.floor.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::RuneOverlay(config));
        }

        // Blocks.java:967 — RuneOverlay
        {
            let id = registry.register(ContentType::Block, "rune-overlay-crux")?;
            let mut config = RuneOverlay::new(id, "rune-overlay-crux");
            config.overlay.floor.block.use_color = false;
            config.overlay.floor.block.save_data = true;
            config.overlay.floor.block.variants = 0;
            config.overlay.floor.block.save_config = true;
            config.overlay.floor.block.editor_configurable = true;
            config.overlay.floor.block.subclass = Some("RuneOverlay".into());
            initialize(&mut config.overlay.floor.block, items, liquids);
            all.push(config.overlay.floor.block.clone());
            floors.insert(id, config.overlay.floor.clone());
            environment
                .definitions
                .insert(id, EnvironmentBlock::RuneOverlay(config));
        }

        // Blocks.java:972 — OverlayFloor
        {
            let id = registry.register(ContentType::Block, "pebbles")?;
            let mut config = OverlayFloor::new(id, "pebbles").floor;
            config.block.kind = BlockKind::OverlayFloor;
            config.block.use_color = false;
            config.block.subclass = Some("OverlayFloor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:974 — OverlayFloor
        {
            let id = registry.register(ContentType::Block, "tendrils")?;
            let mut config = OverlayFloor::new(id, "tendrils").floor;
            config.block.kind = BlockKind::OverlayFloor;
            config.block.use_color = false;
            config.block.subclass = Some("OverlayFloor".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:979 — OreBlock
        {
            let id = registry.register(ContentType::Block, "ore-copper")?;
            let mut config = Floor::with_variants(id, "ore-copper", 3);
            config.block.kind = BlockKind::OverlayFloor;
            config.block.kind = BlockKind::OreBlock;
            config.block.item_drop = Some(Items::COPPER);
            config.block.use_color = false;
            config.block.use_color = true;
            config.block.variants = 3;
            config.block.subclass = Some("OreBlock".into());
            config.ore_default = true;
            config.ore_threshold = 0.81;
            config.ore_scale = 23.47619;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:985 — OreBlock
        {
            let id = registry.register(ContentType::Block, "ore-lead")?;
            let mut config = Floor::with_variants(id, "ore-lead", 3);
            config.block.kind = BlockKind::OverlayFloor;
            config.block.kind = BlockKind::OreBlock;
            config.block.item_drop = Some(Items::LEAD);
            config.block.use_color = false;
            config.block.use_color = true;
            config.block.variants = 3;
            config.block.subclass = Some("OreBlock".into());
            config.ore_default = true;
            config.ore_threshold = 0.828;
            config.ore_scale = 23.952381;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:991 — OreBlock
        {
            let id = registry.register(ContentType::Block, "ore-scrap")?;
            let mut config = Floor::with_variants(id, "ore-scrap", 3);
            config.block.kind = BlockKind::OverlayFloor;
            config.block.kind = BlockKind::OreBlock;
            config.block.item_drop = Some(Items::SCRAP);
            config.block.use_color = false;
            config.block.use_color = true;
            config.block.variants = 3;
            config.block.subclass = Some("OreBlock".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:993 — OreBlock
        {
            let id = registry.register(ContentType::Block, "ore-coal")?;
            let mut config = Floor::with_variants(id, "ore-coal", 3);
            config.block.kind = BlockKind::OverlayFloor;
            config.block.kind = BlockKind::OreBlock;
            config.block.item_drop = Some(Items::COAL);
            config.block.use_color = false;
            config.block.use_color = true;
            config.block.variants = 3;
            config.block.subclass = Some("OreBlock".into());
            config.ore_default = true;
            config.ore_threshold = 0.846;
            config.ore_scale = 24.428572;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:999 — OreBlock
        {
            let id = registry.register(ContentType::Block, "ore-titanium")?;
            let mut config = Floor::with_variants(id, "ore-titanium", 3);
            config.block.kind = BlockKind::OverlayFloor;
            config.block.kind = BlockKind::OreBlock;
            config.block.item_drop = Some(Items::TITANIUM);
            config.block.use_color = false;
            config.block.use_color = true;
            config.block.variants = 3;
            config.block.subclass = Some("OreBlock".into());
            config.ore_default = true;
            config.ore_threshold = 0.864;
            config.ore_scale = 24.904762;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:1005 — OreBlock
        {
            let id = registry.register(ContentType::Block, "ore-thorium")?;
            let mut config = Floor::with_variants(id, "ore-thorium", 3);
            config.block.kind = BlockKind::OverlayFloor;
            config.block.kind = BlockKind::OreBlock;
            config.block.item_drop = Some(Items::THORIUM);
            config.block.use_color = false;
            config.block.use_color = true;
            config.block.variants = 3;
            config.block.subclass = Some("OreBlock".into());
            config.ore_default = true;
            config.ore_threshold = 0.882;
            config.ore_scale = 25.380953;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:1011 — OreBlock
        {
            let id = registry.register(ContentType::Block, "ore-beryllium")?;
            let mut config = Floor::with_variants(id, "ore-beryllium", 3);
            config.block.kind = BlockKind::OverlayFloor;
            config.block.kind = BlockKind::OreBlock;
            config.block.item_drop = Some(Items::BERYLLIUM);
            config.block.use_color = false;
            config.block.use_color = true;
            config.block.variants = 3;
            config.block.subclass = Some("OreBlock".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:1013 — OreBlock
        {
            let id = registry.register(ContentType::Block, "ore-tungsten")?;
            let mut config = Floor::with_variants(id, "ore-tungsten", 3);
            config.block.kind = BlockKind::OverlayFloor;
            config.block.kind = BlockKind::OreBlock;
            config.block.item_drop = Some(Items::TUNGSTEN);
            config.block.use_color = false;
            config.block.use_color = true;
            config.block.variants = 3;
            config.block.subclass = Some("OreBlock".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:1015 — OreBlock
        {
            let id = registry.register(ContentType::Block, "ore-crystal-thorium")?;
            let mut config = Floor::with_variants(id, "ore-crystal-thorium", 3);
            config.block.kind = BlockKind::OverlayFloor;
            config.block.kind = BlockKind::OreBlock;
            config.block.item_drop = Some(Items::THORIUM);
            config.block.use_color = false;
            config.block.use_color = true;
            config.block.variants = 3;
            config.block.subclass = Some("OreBlock".into());
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:1017 — OreBlock
        {
            let id = registry.register(ContentType::Block, "ore-wall-thorium")?;
            let mut config = Floor::with_variants(id, "ore-wall-thorium", 3);
            config.block.kind = BlockKind::OverlayFloor;
            config.block.kind = BlockKind::OreBlock;
            config.block.item_drop = Some(Items::THORIUM);
            config.block.use_color = false;
            config.block.use_color = true;
            config.block.variants = 3;
            config.block.subclass = Some("OreBlock".into());
            config.wall_ore = true;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:1021 — OreBlock
        {
            let id = registry.register(ContentType::Block, "ore-wall-beryllium")?;
            let mut config = Floor::with_variants(id, "ore-wall-beryllium", 3);
            config.block.kind = BlockKind::OverlayFloor;
            config.block.kind = BlockKind::OreBlock;
            config.block.item_drop = Some(Items::BERYLLIUM);
            config.block.use_color = false;
            config.block.use_color = true;
            config.block.variants = 3;
            config.block.subclass = Some("OreBlock".into());
            config.wall_ore = true;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:1025 — StaticWall
        {
            let id = registry.register(ContentType::Block, "graphitic-wall")?;
            let mut config = StaticWall::new(id, "graphitic-wall");
            config.prop.block.breakable = true;
            config.prop.block.always_replace = true;
            config.prop.block.instant_deconstruct = true;
            config.prop.block.unit_move_breakable = true;
            config.prop.block.break_effect = "breakProp".into();
            config.prop.block.break_sound = "rockBreak".into();
            config.prop.block.breakable = false;
            config.prop.block.always_replace = false;
            config.prop.block.unit_move_breakable = false;
            config.prop.block.solid = true;
            config.prop.block.variants = 2;
            config.prop.block.cache_layer = 8;
            config.prop.block.allow_rectangle_placement = true;
            config.prop.block.place_effect = "rotateBlock".into();
            config.prop.block.instant_build = true;
            config.prop.block.ignore_build_darkness = true;
            config.prop.block.placeable_liquid = true;
            config.prop.block.item_drop = Some(Items::GRAPHITE);
            config.prop.block.variants = 3;
            config.prop.block.subclass = Some("StaticWall".into());
            initialize(&mut config.prop.block, items, liquids);
            all.push(config.prop.block.clone());
            static_walls.insert(id, config);
        }

        // Blocks.java:1030 — OreBlock
        {
            let id = registry.register(ContentType::Block, "ore-wall-graphite")?;
            let mut config = Floor::with_variants(id, "ore-wall-graphite", 3);
            config.block.kind = BlockKind::OverlayFloor;
            config.block.kind = BlockKind::OreBlock;
            config.block.item_drop = Some(Items::GRAPHITE);
            config.block.use_color = false;
            config.block.use_color = true;
            config.block.variants = 3;
            config.block.subclass = Some("OreBlock".into());
            config.wall_ore = true;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:1034 — OreBlock
        {
            let id = registry.register(ContentType::Block, "ore-wall-tungsten")?;
            let mut config = Floor::with_variants(id, "ore-wall-tungsten", 3);
            config.block.kind = BlockKind::OverlayFloor;
            config.block.kind = BlockKind::OreBlock;
            config.block.item_drop = Some(Items::TUNGSTEN);
            config.block.use_color = false;
            config.block.use_color = true;
            config.block.variants = 3;
            config.block.subclass = Some("OreBlock".into());
            config.wall_ore = true;
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            floors.insert(id, config);
        }

        // Blocks.java:1041 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "graphite-press")?;
            let mut config = GenericCrafter::new(id, "graphite-press");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.size = 2;
            config.block.has_items = true;
            config.block.subclass = Some("GenericCrafter".into());
            config.craft_effect = "pulverizeMedium".into();
            config.output_items = Some(vec![ItemStack::new(Items::GRAPHITE, 1)]);
            config.craft_time = 90.0;
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::COPPER, 75),
                ItemStack::new(Items::LEAD, 30),
            ];
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::COAL,
                    2,
                )])));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1053 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "multi-press")?;
            let mut config = GenericCrafter::new(id, "multi-press");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.item_capacity = 20;
            config.block.size = 3;
            config.block.has_items = true;
            config.block.has_liquids = true;
            config.block.has_power = true;
            config.block.subclass = Some("GenericCrafter".into());
            config.craft_effect = "pulverizeMedium".into();
            config.output_items = Some(vec![ItemStack::new(Items::GRAPHITE, 2)]);
            config.craft_time = 30.0;
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::TITANIUM, 100),
                ItemStack::new(Items::SILICON, 25),
                ItemStack::new(Items::LEAD, 100),
                ItemStack::new(Items::GRAPHITE, 50),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(1.8, 0.0, false)));
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::COAL,
                    3,
                )])));
            config
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(Liquids::WATER, 0.1)));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1070 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "silicon-smelter")?;
            let mut config = GenericCrafter::new(id, "silicon-smelter");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.size = 2;
            config.block.has_power = true;
            config.block.has_liquids = false;
            config.block.ambient_sound = "loopSmelter".into();
            config.block.ambient_sound_volume = 0.07;
            config.block.subclass = Some("GenericCrafter".into());
            config.craft_effect = "smeltsmoke".into();
            config.output_items = Some(vec![ItemStack::new(Items::SILICON, 1)]);
            config.craft_time = 40.0;
            config.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawFlame::new(Color::rgba8888(0xffef99ff)).into(),
            ]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::COPPER, 30),
                ItemStack::new(Items::LEAD, 25),
            ];
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![
                    ItemStack::new(Items::COAL, 1),
                    ItemStack::new(Items::SAND, 2),
                ])));
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.50, 0.0, false)));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1086 — AttributeCrafter
        {
            let id = registry.register(ContentType::Block, "silicon-crucible")?;
            let mut config = AttributeCrafter::new(GenericCrafter::new(id, "silicon-crucible"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.size = 3;
            config.crafter.block.has_power = true;
            config.crafter.block.has_liquids = false;
            config.crafter.block.item_capacity = 30;
            config.crafter.block.ambient_sound = "loopSmelter".into();
            config.crafter.block.ambient_sound_volume = 0.07;
            config.crafter.block.subclass = Some("AttributeCrafter".into());
            config.crafter.craft_effect = "smeltsmoke".into();
            config.crafter.output_items = Some(vec![ItemStack::new(Items::SILICON, 8)]);
            config.crafter.craft_time = 90.0;
            config.boost_scale = 0.15;
            config.output_scale = 0.15;
            config.crafter.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawFlame::new(Color::rgba8888(0xffef99ff)).into(),
            ]);
            config.crafter.block.category = Category::Crafting;
            config.crafter.block.build_visibility = BuildVisibility::Shown;
            config.crafter.block.requirements = vec![
                ItemStack::new(Items::TITANIUM, 120),
                ItemStack::new(Items::METAGLASS, 80),
                ItemStack::new(Items::PLASTANIUM, 35),
                ItemStack::new(Items::SILICON, 60),
            ];
            config
                .crafter
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![
                    ItemStack::new(Items::COAL, 4),
                    ItemStack::new(Items::SAND, 6),
                    ItemStack::new(Items::PYRATITE, 1),
                ])));
            config
                .crafter
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(4.0, 0.0, false)));
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::AttributeCrafter(config));
        }

        // Blocks.java:1105 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "kiln")?;
            let mut config = GenericCrafter::new(id, "kiln");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.size = 2;
            config.block.has_power = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopSmelter".into();
            config.block.ambient_sound_volume = 0.07;
            config.block.subclass = Some("GenericCrafter".into());
            config.craft_effect = "smeltsmoke".into();
            config.output_items = Some(vec![ItemStack::new(Items::METAGLASS, 1)]);
            config.craft_time = 30.0;
            config.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawFlame::new(Color::rgba8888(0xffc099ff)).into(),
            ]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::COPPER, 60),
                ItemStack::new(Items::GRAPHITE, 30),
                ItemStack::new(Items::LEAD, 30),
            ];
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![
                    ItemStack::new(Items::LEAD, 1),
                    ItemStack::new(Items::SAND, 1),
                ])));
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.60, 0.0, false)));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1120 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "plastanium-compressor")?;
            let mut config = GenericCrafter::new(id, "plastanium-compressor");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.has_items = true;
            config.block.liquid_capacity = 60.0;
            config.block.size = 2;
            config.block.health = 320;
            config.block.has_power = true;
            config.block.has_liquids = true;
            config.block.subclass = Some("GenericCrafter".into());
            config.craft_time = 60.0;
            config.output_items = Some(vec![ItemStack::new(Items::PLASTANIUM, 1)]);
            config.craft_effect = "formsmoke".into();
            config.update_effect = "plasticburn".into();
            config.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawFade::default().into(),
            ]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::SILICON, 80),
                ItemStack::new(Items::LEAD, 115),
                ItemStack::new(Items::GRAPHITE, 60),
                ItemStack::new(Items::TITANIUM, 80),
            ];
            config
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(Liquids::OIL, 0.25)));
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(3.0, 0.0, false)));
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::TITANIUM,
                    2,
                )])));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1138 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "phase-weaver")?;
            let mut config = GenericCrafter::new(id, "phase-weaver");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.size = 2;
            config.block.has_power = true;
            config.block.env_enabled |= env::SPACE;
            config.block.ambient_sound = "loopTech".into();
            config.block.ambient_sound_volume = 0.02;
            config.block.item_capacity = 30;
            config.block.subclass = Some("GenericCrafter".into());
            config.craft_effect = "smeltsmoke".into();
            config.output_items = Some(vec![ItemStack::new(Items::PHASE_FABRIC, 1)]);
            config.craft_time = 120.0;
            config.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                DrawWeave::default().into(),
                DrawDefault::default().into(),
            ]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::SILICON, 130),
                ItemStack::new(Items::LEAD, 120),
                ItemStack::new(Items::THORIUM, 75),
            ];
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![
                    ItemStack::new(Items::THORIUM, 4),
                    ItemStack::new(Items::SAND, 10),
                ])));
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(5.0, 0.0, false)));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1156 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "surge-smelter")?;
            let mut config = GenericCrafter::new(id, "surge-smelter");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.size = 3;
            config.block.has_power = true;
            config.block.item_capacity = 20;
            config.block.subclass = Some("GenericCrafter".into());
            config.craft_effect = "smeltsmoke".into();
            config.output_items = Some(vec![ItemStack::new(Items::SURGE_ALLOY, 1)]);
            config.craft_time = 75.0;
            config.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawFlame::default().into(),
            ]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::SILICON, 80),
                ItemStack::new(Items::LEAD, 80),
                ItemStack::new(Items::THORIUM, 70),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(4.0, 0.0, false)));
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![
                    ItemStack::new(Items::COPPER, 3),
                    ItemStack::new(Items::LEAD, 4),
                    ItemStack::new(Items::TITANIUM, 2),
                    ItemStack::new(Items::SILICON, 3),
                ])));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1170 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "cryofluid-mixer")?;
            let mut config = GenericCrafter::new(id, "cryofluid-mixer");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.size = 2;
            config.block.has_power = true;
            config.block.has_items = true;
            config.block.has_liquids = true;
            config.block.rotate = false;
            config.block.solid = true;
            config.block.outputs_liquid = true;
            config.block.env_enabled = env::ANY;
            config.block.draw_liquid_light = true;
            config.block.liquid_capacity = 36.0;
            config.block.subclass = Some("GenericCrafter".into());
            config.output_liquids = Some(vec![LiquidStack::new(Liquids::CRYOFLUID, 12.0 / 60.0)]);
            config.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                DrawLiquidTile::new(Liquids::WATER).into(),
                DrawLiquidTile::new(Liquids::CRYOFLUID).into(),
                DrawDefault::default().into(),
            ]);
            config.craft_time = 120.0;
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::LEAD, 65),
                ItemStack::new(Items::SILICON, 40),
                ItemStack::new(Items::TITANIUM, 60),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(1.0, 0.0, false)));
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::TITANIUM,
                    1,
                )])));
            config
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::WATER,
                    12.0 / 60.0,
                )));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1191 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "pyratite-mixer")?;
            let mut config = GenericCrafter::new(id, "pyratite-mixer");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.has_items = true;
            config.block.has_power = true;
            config.block.env_enabled |= env::SPACE;
            config.block.size = 2;
            config.block.ambient_sound = "loopMachineSpin".into();
            config.block.ambient_sound_volume = 0.1;
            config.block.subclass = Some("GenericCrafter".into());
            config.output_items = Some(vec![ItemStack::new(Items::PYRATITE, 1)]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::COPPER, 50),
                ItemStack::new(Items::LEAD, 25),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.20, 0.0, false)));
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![
                    ItemStack::new(Items::COAL, 1),
                    ItemStack::new(Items::LEAD, 2),
                    ItemStack::new(Items::SAND, 2),
                ])));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1206 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "blast-mixer")?;
            let mut config = GenericCrafter::new(id, "blast-mixer");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.has_items = true;
            config.block.has_power = true;
            config.block.size = 2;
            config.block.env_enabled |= env::SPACE;
            config.block.ambient_sound = "loopMachineSpin".into();
            config.block.ambient_sound_volume = 0.12;
            config.block.subclass = Some("GenericCrafter".into());
            config.output_items = Some(vec![ItemStack::new(Items::BLAST_COMPOUND, 1)]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::LEAD, 30),
                ItemStack::new(Items::TITANIUM, 20),
            ];
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![
                    ItemStack::new(Items::PYRATITE, 1),
                    ItemStack::new(Items::SPORE_POD, 1),
                ])));
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.40, 0.0, false)));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1220 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "melter")?;
            let mut config = GenericCrafter::new(id, "melter");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.health = 200;
            config.block.has_liquids = true;
            config.block.has_power = true;
            config.block.subclass = Some("GenericCrafter".into());
            config.output_liquids = Some(vec![LiquidStack::new(Liquids::SLAG, 12.0 / 60.0)]);
            config.craft_time = 10.0;
            config.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                DrawLiquidTile::default().into(),
                DrawDefault::default().into(),
            ]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::COPPER, 30),
                ItemStack::new(Items::LEAD, 35),
                ItemStack::new(Items::GRAPHITE, 45),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(1.0, 0.0, false)));
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::SCRAP,
                    1,
                )])));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1233 — Separator
        {
            let id = registry.register(ContentType::Block, "separator")?;
            let mut config = Separator::new(id, "separator");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.has_liquids = true;
            config.block.sync = true;
            config.block.has_power = true;
            config.block.size = 2;
            config.block.subclass = Some("Separator".into());
            config.results = vec![
                ItemStack::new(Items::COPPER, 5),
                ItemStack::new(Items::LEAD, 3),
                ItemStack::new(Items::GRAPHITE, 2),
                ItemStack::new(Items::TITANIUM, 2),
            ];
            config.craft_time = 35.0;
            config.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                DrawLiquidTile::default().into(),
                {
                    let mut draw = DrawRegion::new("-spinner");
                    draw.rotate_speed = 3.0;
                    draw.spin_sprite = true;
                    draw.into()
                },
                DrawDefault::default().into(),
            ]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::COPPER, 30),
                ItemStack::new(Items::TITANIUM, 25),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(1.1, 0.0, false)));
            config
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::SLAG,
                    4.0 / 60.0,
                )));
            config.consumed_items = config
                .block
                .consumers
                .iter()
                .filter_map(|c| {
                    if let Consumer::Items(c) = c {
                        Some(c.items.iter().copied())
                    } else {
                        None
                    }
                })
                .flatten()
                .collect();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Separator(config));
        }

        // Blocks.java:1251 — Separator
        {
            let id = registry.register(ContentType::Block, "disassembler")?;
            let mut config = Separator::new(id, "disassembler");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.has_liquids = true;
            config.block.sync = true;
            config.block.has_power = true;
            config.block.size = 3;
            config.block.item_capacity = 20;
            config.block.subclass = Some("Separator".into());
            config.results = vec![
                ItemStack::new(Items::SAND, 2),
                ItemStack::new(Items::GRAPHITE, 1),
                ItemStack::new(Items::TITANIUM, 1),
                ItemStack::new(Items::THORIUM, 1),
            ];
            config.craft_time = 15.0;
            config.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                DrawLiquidTile::default().into(),
                {
                    let mut draw = DrawRegion::new("-spinner");
                    draw.rotate_speed = 3.0;
                    draw.spin_sprite = true;
                    draw.into()
                },
                DrawDefault::default().into(),
            ]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::PLASTANIUM, 40),
                ItemStack::new(Items::TITANIUM, 100),
                ItemStack::new(Items::SILICON, 150),
                ItemStack::new(Items::THORIUM, 80),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(4.0, 0.0, false)));
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::SCRAP,
                    1,
                )])));
            config
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(Liquids::SLAG, 0.12)));
            config.consumed_items = config
                .block
                .consumers
                .iter()
                .filter_map(|c| {
                    if let Consumer::Items(c) = c {
                        Some(c.items.iter().copied())
                    } else {
                        None
                    }
                })
                .flatten()
                .collect();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Separator(config));
        }

        // Blocks.java:1271 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "spore-press")?;
            let mut config = GenericCrafter::new(id, "spore-press");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.liquid_capacity = 60.0;
            config.block.size = 2;
            config.block.health = 320;
            config.block.has_liquids = true;
            config.block.has_power = true;
            config.block.subclass = Some("GenericCrafter".into());
            config.craft_time = 20.0;
            config.output_liquids = Some(vec![LiquidStack::new(Liquids::OIL, 18.0 / 60.0)]);
            config.craft_effect = "none".into();
            config.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                {
                    let mut draw = DrawPistons::default();
                    draw.sin_mag = 1.0;
                    draw.into()
                },
                DrawDefault::default().into(),
                DrawLiquidRegion::default().into(),
                DrawRegion::new("-top").into(),
            ]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::LEAD, 35),
                ItemStack::new(Items::SILICON, 30),
            ];
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::SPORE_POD,
                    1,
                )])));
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.7, 0.0, false)));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1295 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "pulverizer")?;
            let mut config = GenericCrafter::new(id, "pulverizer");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.has_items = true;
            config.block.has_power = true;
            config.block.ambient_sound = "loopGrind".into();
            config.block.ambient_sound_volume = 0.025;
            config.block.subclass = Some("GenericCrafter".into());
            config.output_items = Some(vec![ItemStack::new(Items::SAND, 1)]);
            config.craft_effect = "pulverize".into();
            config.craft_time = 40.0;
            config.update_effect = "pulverizeSmall".into();
            config.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                {
                    let mut draw = DrawRegion::new("-rotator");
                    draw.spin_sprite = true;
                    draw.rotate_speed = 2.0;
                    draw.into()
                },
                DrawRegion::new("-top").into(),
            ]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::COPPER, 30),
                ItemStack::new(Items::LEAD, 25),
            ];
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::SCRAP,
                    1,
                )])));
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.50, 0.0, false)));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1313 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "coal-centrifuge")?;
            let mut config = GenericCrafter::new(id, "coal-centrifuge");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.size = 2;
            config.block.has_power = true;
            config.block.has_items = true;
            config.block.has_liquids = true;
            config.block.rotate_draw = false;
            config.block.subclass = Some("GenericCrafter".into());
            config.craft_effect = "coalSmeltsmoke".into();
            config.output_items = Some(vec![ItemStack::new(Items::COAL, 1)]);
            config.craft_time = 30.0;
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::TITANIUM, 20),
                ItemStack::new(Items::GRAPHITE, 40),
                ItemStack::new(Items::LEAD, 30),
            ];
            config
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(Liquids::OIL, 0.1)));
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.7, 0.0, false)));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1326 — Incinerator
        {
            let id = registry.register(ContentType::Block, "incinerator")?;
            let mut config = Incinerator::new(id, "incinerator");
            config.block.has_power = true;
            config.block.has_liquids = true;
            config.block.update = true;
            config.block.solid = true;
            config.block.health = 90;
            config.block.env_enabled |= env::SPACE;
            config.block.subclass = Some("Incinerator".into());
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 5),
                ItemStack::new(Items::LEAD, 15),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.50, 0.0, false)));
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Incinerator(config));
        }

        // Blocks.java:1335 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "silicon-arc-furnace")?;
            let mut config = GenericCrafter::new(id, "silicon-arc-furnace");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.size = 3;
            config.block.has_power = true;
            config.block.has_liquids = false;
            config.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.block.env_disabled = env::NONE;
            config.block.item_capacity = 30;
            config.block.fog_radius = 3;
            config.block.research_cost = Some(vec![
                ItemStack::new(Items::BERYLLIUM, 150),
                ItemStack::new(Items::GRAPHITE, 50),
            ]);
            config.block.ambient_sound = "loopSmelter".into();
            config.block.ambient_sound_volume = 0.12;
            config.block.subclass = Some("GenericCrafter".into());
            config.craft_effect = "none".into();
            config.output_items = Some(vec![ItemStack::new(Items::SILICON, 4)]);
            config.craft_time = 50.0;
            config.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                DrawArcSmelt::default().into(),
                DrawDefault::default().into(),
            ]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::BERYLLIUM, 70),
                ItemStack::new(Items::GRAPHITE, 80),
            ];
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![
                    ItemStack::new(Items::GRAPHITE, 1),
                    ItemStack::new(Items::SAND, 4),
                ])));
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(5.0, 0.0, false)));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1356 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "electrolyzer")?;
            let mut config = GenericCrafter::new(id, "electrolyzer");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.size = 3;
            config.block.research_cost_multiplier = 1.2;
            config.block.rotate = true;
            config.block.invert_flip = true;
            config.block.group = BlockGroup::Liquids;
            config.block.item_capacity = 0;
            config.block.liquid_capacity = 50.0;
            config.block.ambient_sound = "loopElectricHum".into();
            config.block.ambient_sound_volume = 0.08;
            config.block.region_rotated1 = 3;
            config.block.subclass = Some("GenericCrafter".into());
            config.craft_time = 10.0;
            config.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                {
                    let mut draw = DrawLiquidTile::new(Liquids::WATER);
                    draw.padding = 2.0;
                    draw.into()
                },
                {
                    let mut draw = DrawBubbles::default();
                    draw.color = Color::rgba8888(0x7693e3ff);
                    draw.sides = 10;
                    draw.recurrence = 3.0;
                    draw.spread = 6.0;
                    draw.radius = 1.5;
                    draw.amount = 20;
                    draw.into()
                },
                DrawRegion::default().into(),
                DrawLiquidOutputs::default().into(),
                {
                    let mut draw = DrawGlowRegion::default();
                    draw.alpha = 0.7;
                    draw.color = Color::rgba8888(0xc4bdf3ff);
                    draw.glow_intensity = 0.3;
                    draw.glow_scale = 6.0;
                    draw.into()
                },
            ]);
            config.output_liquids = Some(vec![
                LiquidStack::new(Liquids::OZONE, 4.0 / 60.0),
                LiquidStack::new(Liquids::HYDROGEN, 6.0 / 60.0),
            ]);
            config.liquid_output_directions = vec![1, 3];
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::SILICON, 50),
                ItemStack::new(Items::GRAPHITE, 40),
                ItemStack::new(Items::BERYLLIUM, 130),
                ItemStack::new(Items::TUNGSTEN, 80),
            ];
            config
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::WATER,
                    10.0 / 60.0,
                )));
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(1.0, 0.0, false)));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1400 — HeatCrafter
        {
            let id = registry.register(ContentType::Block, "atmospheric-concentrator")?;
            let mut config = HeatCrafter::new(GenericCrafter::new(id, "atmospheric-concentrator"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.size = 3;
            config.crafter.block.has_liquids = true;
            config.crafter.block.research_cost_multiplier = 1.1;
            config.crafter.block.item_capacity = 0;
            config.crafter.block.liquid_capacity = 60.0;
            config.crafter.block.ambient_sound = "loopExtract".into();
            config.crafter.block.ambient_sound_volume = 0.06;
            config.crafter.block.research_cost = Some(vec![
                ItemStack::new(Items::SILICON, 2000),
                ItemStack::new(Items::OXIDE, 900),
                ItemStack::new(Items::BERYLLIUM, 2400),
            ]);
            config.crafter.block.subclass = Some("HeatCrafter".into());
            config.crafter.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                {
                    let mut draw = DrawLiquidTile::new(Liquids::NITROGEN);
                    draw.padding = 4.1;
                    draw.into()
                },
                DrawDefault::default().into(),
                DrawHeatInput::default().into(),
                {
                    let mut draw = DrawParticles::default();
                    draw.color = Color::rgba8888(0xd4f0ffff);
                    draw.alpha = 0.6;
                    draw.particle_size = 4.0;
                    draw.particles = 10;
                    draw.particle_rad = 12.0;
                    draw.particle_life = 140.0;
                    draw.into()
                },
            ]);
            config.max_efficiency = 1.0;
            config.heat_requirement = 24.0;
            config.crafter.output_liquids =
                Some(vec![LiquidStack::new(Liquids::NITROGEN, 16.0 / 60.0)]);
            config.crafter.block.category = Category::Crafting;
            config.crafter.block.build_visibility = BuildVisibility::Shown;
            config.crafter.block.requirements = vec![
                ItemStack::new(Items::OXIDE, 60),
                ItemStack::new(Items::BERYLLIUM, 180),
                ItemStack::new(Items::SILICON, 150),
            ];
            config
                .crafter
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(2.0, 0.0, false)));
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatCrafter(config));
        }

        // Blocks.java:1429 — HeatProducer
        {
            let id = registry.register(ContentType::Block, "oxidation-chamber")?;
            let mut config = HeatProducer::new(GenericCrafter::new(id, "oxidation-chamber"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.rotate_draw = false;
            config.crafter.block.rotate = true;
            config.crafter.block.can_overdrive = false;
            config.crafter.block.draw_arrow = true;
            config.crafter.block.flags = vec![];
            config.crafter.block.size = 3;
            config.crafter.block.research_cost_multiplier = 1.1;
            config.crafter.block.rotate_draw = false;
            config.crafter.block.ambient_sound = "loopExtract".into();
            config.crafter.block.ambient_sound_volume = 0.08;
            config.crafter.block.region_rotated1 = 2;
            config.crafter.block.liquid_capacity = 30.0;
            config.crafter.block.subclass = Some("HeatProducer".into());
            config.crafter.output_items = Some(vec![ItemStack::new(Items::OXIDE, 1)]);
            config.crafter.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                DrawLiquidRegion::default().into(),
                DrawDefault::default().into(),
                DrawHeatOutput::default().into(),
            ]);
            config.crafter.craft_time = 60.0 * 2.0;
            config.heat_output = 5.0;
            config.crafter.block.category = Category::Crafting;
            config.crafter.block.build_visibility = BuildVisibility::Shown;
            config.crafter.block.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 120),
                ItemStack::new(Items::GRAPHITE, 80),
                ItemStack::new(Items::SILICON, 100),
                ItemStack::new(Items::BERYLLIUM, 120),
            ];
            config
                .crafter
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::OZONE,
                    2.0 / 60.0,
                )));
            config
                .crafter
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::BERYLLIUM,
                    1,
                )])));
            config
                .crafter
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.5, 0.0, false)));
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatProducer(config));
        }

        // Blocks.java:1452 — HeatProducer
        {
            let id = registry.register(ContentType::Block, "electric-heater")?;
            let mut config = HeatProducer::new(GenericCrafter::new(id, "electric-heater"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.rotate_draw = false;
            config.crafter.block.rotate = true;
            config.crafter.block.can_overdrive = false;
            config.crafter.block.draw_arrow = true;
            config.crafter.block.flags = vec![];
            config.crafter.block.research_cost_multiplier = 4.0;
            config.crafter.block.rotate_draw = false;
            config.crafter.block.size = 2;
            config.crafter.block.region_rotated1 = 1;
            config.crafter.block.ambient_sound = "loopHum".into();
            config.crafter.block.item_capacity = 0;
            config.crafter.block.subclass = Some("HeatProducer".into());
            config.crafter.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawHeatOutput::default().into(),
            ]);
            config.crafter.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawHeatOutput::default().into(),
            ]);
            config.heat_output = 3.0;
            config.crafter.block.category = Category::Crafting;
            config.crafter.block.build_visibility = BuildVisibility::Shown;
            config.crafter.block.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 30),
                ItemStack::new(Items::OXIDE, 30),
                ItemStack::new(Items::BERYLLIUM, 30),
            ];
            config
                .crafter
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(100.0 / 60.0, 0.0, false)));
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatProducer(config));
        }

        // Blocks.java:1467 — HeatProducer
        {
            let id = registry.register(ContentType::Block, "slag-heater")?;
            let mut config = HeatProducer::new(GenericCrafter::new(id, "slag-heater"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.rotate_draw = false;
            config.crafter.block.rotate = true;
            config.crafter.block.can_overdrive = false;
            config.crafter.block.draw_arrow = true;
            config.crafter.block.flags = vec![];
            config.crafter.block.research_cost_multiplier = 4.0;
            config.crafter.block.size = 3;
            config.crafter.block.item_capacity = 0;
            config.crafter.block.liquid_capacity = 120.0;
            config.crafter.block.rotate_draw = false;
            config.crafter.block.region_rotated1 = 1;
            config.crafter.block.ambient_sound = "loopHum".into();
            config.crafter.block.research_cost = Some(vec![
                ItemStack::new(Items::TUNGSTEN, 1200),
                ItemStack::new(Items::OXIDE, 900),
                ItemStack::new(Items::BERYLLIUM, 2400),
            ]);
            config.crafter.block.subclass = Some("HeatProducer".into());
            config.crafter.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                DrawLiquidTile::new(Liquids::SLAG).into(),
                DrawDefault::default().into(),
                DrawHeatOutput::default().into(),
            ]);
            config.heat_output = 8.0;
            config.crafter.block.category = Category::Crafting;
            config.crafter.block.build_visibility = BuildVisibility::Shown;
            config.crafter.block.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 50),
                ItemStack::new(Items::OXIDE, 20),
                ItemStack::new(Items::BERYLLIUM, 20),
            ];
            config
                .crafter
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::SLAG,
                    40.0 / 60.0,
                )));
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatProducer(config));
        }

        // Blocks.java:1485 — HeatProducer
        {
            let id = registry.register(ContentType::Block, "phase-heater")?;
            let mut config = HeatProducer::new(GenericCrafter::new(id, "phase-heater"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.rotate_draw = false;
            config.crafter.block.rotate = true;
            config.crafter.block.can_overdrive = false;
            config.crafter.block.draw_arrow = true;
            config.crafter.block.flags = vec![];
            config.crafter.block.size = 2;
            config.crafter.block.ambient_sound = "loopHum".into();
            config.crafter.block.subclass = Some("HeatProducer".into());
            config.crafter.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawHeatOutput::default().into(),
            ]);
            config.crafter.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawHeatOutput::default().into(),
            ]);
            config.heat_output = 15.0;
            config.crafter.craft_time = 60.0 * 8.0;
            config.crafter.block.category = Category::Crafting;
            config.crafter.block.build_visibility = BuildVisibility::Shown;
            config.crafter.block.requirements = vec![
                ItemStack::new(Items::OXIDE, 30),
                ItemStack::new(Items::CARBIDE, 30),
                ItemStack::new(Items::BERYLLIUM, 30),
            ];
            config
                .crafter
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::PHASE_FABRIC,
                    1,
                )])));
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatProducer(config));
        }

        // Blocks.java:1496 — HeatConductor
        {
            let id = registry.register(ContentType::Block, "heat-redirector")?;
            let mut config = HeatConductor::new(id, "heat-redirector");
            config.block.update = true;
            config.block.solid = true;
            config.block.rotate = true;
            config.block.rotate_draw = false;
            config.block.size = 3;
            config.block.no_update_disabled = true;
            config.block.research_cost_multiplier = 10.0;
            config.block.group = BlockGroup::Heat;
            config.block.size = 3;
            config.block.region_rotated1 = 1;
            config.block.subclass = Some("HeatConductor".into());
            config.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawHeatOutput::default().into(),
                DrawHeatInput::new("-heat").into(),
            ]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 10),
                ItemStack::new(Items::GRAPHITE, 10),
            ];
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatConductor(config));
        }

        // Blocks.java:1507 — HeatConductor
        {
            let id = registry.register(ContentType::Block, "small-heat-redirector")?;
            let mut config = HeatConductor::new(id, "small-heat-redirector");
            config.block.update = true;
            config.block.solid = true;
            config.block.rotate = true;
            config.block.rotate_draw = false;
            config.block.size = 3;
            config.block.no_update_disabled = true;
            config.block.research_cost_multiplier = 2.0;
            config.block.group = BlockGroup::Heat;
            config.block.size = 2;
            config.block.region_rotated1 = 1;
            config.block.subclass = Some("HeatConductor".into());
            config.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawHeatOutput::default().into(),
                DrawHeatInput::new("-heat").into(),
            ]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::SURGE_ALLOY, 3),
                ItemStack::new(Items::GRAPHITE, 8),
            ];
            config
                .block
                .research_cost_multipliers
                .insert(Items::GRAPHITE, 7.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatConductor(config));
        }

        // Blocks.java:1519 — HeatConductor
        {
            let id = registry.register(ContentType::Block, "heat-router")?;
            let mut config = HeatConductor::new(id, "heat-router");
            config.block.update = true;
            config.block.solid = true;
            config.block.rotate = true;
            config.block.rotate_draw = false;
            config.block.size = 3;
            config.block.no_update_disabled = true;
            config.block.research_cost_multiplier = 10.0;
            config.block.group = BlockGroup::Heat;
            config.block.size = 3;
            config.block.region_rotated1 = 1;
            config.block.subclass = Some("HeatConductor".into());
            config.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                {
                    let mut draw = DrawHeatOutput::default();
                    draw.rot_offset = -1;
                    draw.draw_glow = false;
                    draw.into()
                },
                DrawHeatOutput::default().into(),
                {
                    let mut draw = DrawHeatOutput::default();
                    draw.rot_offset = 1;
                    draw.draw_glow = false;
                    draw.into()
                },
                DrawHeatInput::new("-heat").into(),
            ]);
            config.split_heat = true;
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 15),
                ItemStack::new(Items::GRAPHITE, 10),
            ];
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatConductor(config));
        }

        // Blocks.java:1531 — ItemIncinerator
        {
            let id = registry.register(ContentType::Block, "slag-incinerator")?;
            let mut config = ItemIncinerator::new(id, "slag-incinerator");
            config.block.update = true;
            config.block.solid = true;
            config.block.size = 1;
            config.block.subclass = Some("ItemIncinerator".into());
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![ItemStack::new(Items::TUNGSTEN, 15)];
            config
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(Liquids::SLAG, 0.0)));
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::ItemIncinerator(config));
        }

        // Blocks.java:1537 — HeatCrafter
        {
            let id = registry.register(ContentType::Block, "carbide-crucible")?;
            let mut config = HeatCrafter::new(GenericCrafter::new(id, "carbide-crucible"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.size = 3;
            config.crafter.block.item_capacity = 20;
            config.crafter.block.has_power = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopSmelter".into();
            config.crafter.block.ambient_sound_volume = 0.09;
            config.crafter.block.subclass = Some("HeatCrafter".into());
            config.crafter.craft_effect = "none".into();
            config.crafter.output_items = Some(vec![ItemStack::new(Items::CARBIDE, 1)]);
            config.crafter.craft_time = 60.0 * 2.25 / 4.0;
            config.crafter.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                DrawCrucibleFlame::default().into(),
                DrawDefault::default().into(),
                DrawHeatInput::default().into(),
            ]);
            config.heat_requirement = 40.0;
            config.max_efficiency = 1.0;
            config.crafter.block.category = Category::Crafting;
            config.crafter.block.build_visibility = BuildVisibility::Shown;
            config.crafter.block.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 110),
                ItemStack::new(Items::THORIUM, 150),
                ItemStack::new(Items::OXIDE, 60),
            ];
            config
                .crafter
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![
                    ItemStack::new(Items::TUNGSTEN, 2),
                    ItemStack::new(Items::GRAPHITE, 3),
                ])));
            config
                .crafter
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(2.0, 0.0, false)));
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatCrafter(config));
        }

        // Blocks.java:1556 — GenericCrafter
        {
            let id = registry.register(ContentType::Block, "slag-centrifuge")?;
            let mut config = GenericCrafter::new(id, "slag-centrifuge");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopMachine".into();
            config.block.sync = true;
            config.block.ambient_sound_volume = 0.03;
            config.block.flags = vec![BlockFlag::Factory];
            config.block.draw_arrow = false;
            config.block.size = 3;
            config.block.liquid_capacity = 80.0;
            config.block.subclass = Some("GenericCrafter".into());
            config.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                {
                    let mut draw = DrawLiquidRegion::new(Liquids::SLAG);
                    draw.alpha = 0.7;
                    draw.into()
                },
                {
                    let mut draw = DrawGlowRegion::default();
                    draw.layer = -1.0;
                    draw.glow_intensity = 0.3;
                    draw.rotate_speed = 3.0 / (1.0 + 0.0 / 1.4);
                    draw.alpha = 0.4;
                    draw.color = Color::new(1.0, 0.5, 0.5, 1.0);
                    draw.into()
                },
                {
                    let mut draw = DrawGlowRegion::default();
                    draw.layer = -1.0;
                    draw.glow_intensity = 0.3;
                    draw.rotate_speed = 3.0 / (1.0 + 1.0 / 1.4);
                    draw.alpha = 0.4;
                    draw.color = Color::new(1.0, 0.5, 0.5, 1.0);
                    draw.into()
                },
                {
                    let mut draw = DrawGlowRegion::default();
                    draw.layer = -1.0;
                    draw.glow_intensity = 0.3;
                    draw.rotate_speed = 3.0 / (1.0 + 2.0 / 1.4);
                    draw.alpha = 0.4;
                    draw.color = Color::new(1.0, 0.5, 0.5, 1.0);
                    draw.into()
                },
                {
                    let mut draw = DrawGlowRegion::default();
                    draw.layer = -1.0;
                    draw.glow_intensity = 0.3;
                    draw.rotate_speed = 3.0 / (1.0 + 3.0 / 1.4);
                    draw.alpha = 0.4;
                    draw.color = Color::new(1.0, 0.5, 0.5, 1.0);
                    draw.into()
                },
                {
                    let mut draw = DrawGlowRegion::default();
                    draw.layer = -1.0;
                    draw.glow_intensity = 0.3;
                    draw.rotate_speed = 3.0 / (1.0 + 4.0 / 1.4);
                    draw.alpha = 0.4;
                    draw.color = Color::new(1.0, 0.5, 0.5, 1.0);
                    draw.into()
                },
                DrawDefault::default().into(),
            ]);
            config.craft_time = 60.0 * 2.0;
            config.output_liquids = Some(vec![LiquidStack::new(Liquids::GALLIUM, 1.0 / 60.0)]);
            config.block.category = Category::Crafting;
            config.block.build_visibility = BuildVisibility::DebugOnly;
            config.block.requirements = vec![
                ItemStack::new(Items::CARBIDE, 70),
                ItemStack::new(Items::GRAPHITE, 60),
                ItemStack::new(Items::SILICON, 40),
                ItemStack::new(Items::OXIDE, 40),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(2.0 / 60.0, 0.0, false)));
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::SAND,
                    1,
                )])));
            config
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::SLAG,
                    40.0 / 60.0,
                )));
            config.init(None, None);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Crafter(config));
        }

        // Blocks.java:1587 — HeatCrafter
        {
            let id = registry.register(ContentType::Block, "surge-crucible")?;
            let mut config = HeatCrafter::new(GenericCrafter::new(id, "surge-crucible"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.size = 3;
            config.crafter.block.item_capacity = 20;
            config.crafter.block.liquid_capacity = 80.0 * 5.0;
            config.crafter.block.ambient_sound = "loopSmelter".into();
            config.crafter.block.ambient_sound_volume = 0.9;
            config.crafter.block.subclass = Some("HeatCrafter".into());
            config.heat_requirement = 40.0;
            config.max_efficiency = 1.0;
            config.crafter.craft_time = 60.0 * 3.0 / 4.0;
            config.crafter.output_items = Some(vec![ItemStack::new(Items::SURGE_ALLOY, 1)]);
            config.crafter.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                {
                    let mut draw = DrawCircles::default();
                    draw.color = {
                        let mut color = Color::rgba8888(0xffc073ff);
                        color.a(0.24);
                        color
                    };
                    draw.stroke_max = 2.5;
                    draw.radius = 10.0;
                    draw.amount = 3;
                    draw.into()
                },
                DrawLiquidRegion::new(Liquids::SLAG).into(),
                DrawDefault::default().into(),
                DrawHeatInput::default().into(),
                {
                    let mut draw = DrawHeatRegion::default();
                    draw.color = Color::rgba8888(0xff6060ff);
                    draw.into()
                },
                {
                    let mut draw = DrawHeatRegion::default();
                    draw.suffix = "-vents".into();
                    draw.color.a = 1.0;
                    draw.into()
                },
            ]);
            config.crafter.block.category = Category::Crafting;
            config.crafter.block.build_visibility = BuildVisibility::Shown;
            config.crafter.block.requirements = vec![
                ItemStack::new(Items::SILICON, 100),
                ItemStack::new(Items::GRAPHITE, 80),
                ItemStack::new(Items::TUNGSTEN, 80),
                ItemStack::new(Items::OXIDE, 80),
            ];
            config
                .crafter
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::SILICON,
                    3,
                )])));
            config
                .crafter
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::SLAG,
                    160.0 / 60.0,
                )));
            config
                .crafter
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(1.5, 0.0, false)));
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatCrafter(config));
        }

        // Blocks.java:1623 — HeatCrafter
        {
            let id = registry.register(ContentType::Block, "cyanogen-synthesizer")?;
            let mut config = HeatCrafter::new(GenericCrafter::new(id, "cyanogen-synthesizer"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.size = 3;
            config.crafter.block.ambient_sound = "loopExtract".into();
            config.crafter.block.ambient_sound_volume = 0.08;
            config.crafter.block.liquid_capacity = 80.0;
            config.crafter.block.subclass = Some("HeatCrafter".into());
            config.heat_requirement = 20.0;
            config.max_efficiency = 1.0;
            config.crafter.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                DrawLiquidTile::new(Liquids::CYANOGEN).into(),
                {
                    let mut draw = DrawParticles::default();
                    draw.color = Color::rgba8888(0x89e8b6ff);
                    draw.alpha = 0.5;
                    draw.particle_size = 3.0;
                    draw.particles = 10;
                    draw.particle_rad = 9.0;
                    draw.particle_life = 200.0;
                    draw.reverse = true;
                    draw.particle_size_interp = DrawInterp::One;
                    draw.into()
                },
                DrawDefault::default().into(),
                DrawHeatInput::default().into(),
                {
                    let mut draw = DrawHeatRegion::default();
                    draw.suffix = "-heat-top".into();
                    draw.into()
                },
            ]);
            config.crafter.output_liquids =
                Some(vec![LiquidStack::new(Liquids::CYANOGEN, 12.0 / 60.0)]);
            config.crafter.craft_time = 80.0 / 4.0;
            config.crafter.block.category = Category::Crafting;
            config.crafter.block.build_visibility = BuildVisibility::Shown;
            config.crafter.block.requirements = vec![
                ItemStack::new(Items::CARBIDE, 80),
                ItemStack::new(Items::SILICON, 120),
                ItemStack::new(Items::BERYLLIUM, 140),
                ItemStack::new(Items::OXIDE, 40),
            ];
            config
                .crafter
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::ARKYCITE,
                    160.0 / 60.0,
                )));
            config
                .crafter
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::GRAPHITE,
                    1,
                )])));
            config
                .crafter
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(2.0, 0.0, false)));
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatCrafter(config));
        }

        // Blocks.java:1655 — HeatCrafter
        {
            let id = registry.register(ContentType::Block, "phase-synthesizer")?;
            let mut config = HeatCrafter::new(GenericCrafter::new(id, "phase-synthesizer"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.size = 3;
            config.crafter.block.item_capacity = 40;
            config.crafter.block.liquid_capacity = 10.0 * 4.0;
            config.crafter.block.ambient_sound = "loopTech".into();
            config.crafter.block.ambient_sound_volume = 0.04;
            config.crafter.block.subclass = Some("HeatCrafter".into());
            config.heat_requirement = 32.0;
            config.max_efficiency = 1.0;
            config.crafter.craft_time = 60.0 * 2.0 / 4.0;
            config.crafter.output_items = Some(vec![ItemStack::new(Items::PHASE_FABRIC, 1)]);
            config.crafter.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                {
                    let mut draw = DrawSpikes::default();
                    draw.color = Color::rgba8888(0xffd59eff);
                    draw.stroke = 1.5;
                    draw.layers = 2;
                    draw.amount = 12;
                    draw.rotate_speed = 0.5;
                    draw.layer_speed = -0.9;
                    draw.into()
                },
                {
                    let mut draw = DrawMultiWeave::default();
                    draw.glow_color = Color::new(1.0, 0.4, 0.4, 0.8);
                    draw.into()
                },
                DrawDefault::default().into(),
                DrawHeatInput::default().into(),
                {
                    let mut draw = DrawHeatRegion::default();
                    draw.suffix = "-vents".into();
                    draw.color = Color::new(1.0, 0.4, 0.3, 1.0);
                    draw.into()
                },
            ]);
            config.crafter.block.category = Category::Crafting;
            config.crafter.block.build_visibility = BuildVisibility::Shown;
            config.crafter.block.requirements = vec![
                ItemStack::new(Items::CARBIDE, 90),
                ItemStack::new(Items::SILICON, 100),
                ItemStack::new(Items::THORIUM, 100),
                ItemStack::new(Items::TUNGSTEN, 200),
            ];
            config
                .crafter
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![
                    ItemStack::new(Items::THORIUM, 2),
                    ItemStack::new(Items::SAND, 6),
                ])));
            config
                .crafter
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::OZONE,
                    8.0 / 60.0,
                )));
            config
                .crafter
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(8.0, 0.0, false)));
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatCrafter(config));
        }

        // Blocks.java:1689 — HeatProducer
        {
            let id = registry.register(ContentType::Block, "heat-reactor")?;
            let mut config = HeatProducer::new(GenericCrafter::new(id, "heat-reactor"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.rotate_draw = false;
            config.crafter.block.rotate = true;
            config.crafter.block.can_overdrive = false;
            config.crafter.block.draw_arrow = true;
            config.crafter.block.flags = vec![];
            config.crafter.block.size = 3;
            config.crafter.block.item_capacity = 20;
            config.crafter.block.subclass = Some("HeatProducer".into());
            config.crafter.craft_time = 60.0 * 10.0;
            config.crafter.output_items = Some(vec![ItemStack::new(Items::FISSILE_MATTER, 1)]);
            config.crafter.block.category = Category::Crafting;
            config.crafter.block.build_visibility = BuildVisibility::DebugOnly;
            config.crafter.block.requirements = vec![
                ItemStack::new(Items::OXIDE, 70),
                ItemStack::new(Items::GRAPHITE, 20),
                ItemStack::new(Items::CARBIDE, 10),
                ItemStack::new(Items::THORIUM, 80),
            ];
            config
                .crafter
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::THORIUM,
                    3,
                )])));
            config
                .crafter
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::NITROGEN,
                    1.0 / 60.0,
                )));
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatProducer(config));
        }

        // Blocks.java:1708 — Wall
        {
            let id = registry.register(ContentType::Block, "copper-wall")?;
            let mut config = Wall::new(id, "copper-wall");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 80 * 4;
            config.block.research_cost_multiplier = 0.1;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![ItemStack::new(Items::COPPER, 6)];
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1714 — Wall
        {
            let id = registry.register(ContentType::Block, "copper-wall-large")?;
            let mut config = Wall::new(id, "copper-wall-large");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 80 * 4 * 4;
            config.block.size = 2;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements =
                ItemStack::mult(&all[Self::COPPER_WALL as usize].requirements, 4.0);
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1720 — Wall
        {
            let id = registry.register(ContentType::Block, "titanium-wall")?;
            let mut config = Wall::new(id, "titanium-wall");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 110 * 4;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![ItemStack::new(Items::TITANIUM, 6)];
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1725 — Wall
        {
            let id = registry.register(ContentType::Block, "titanium-wall-large")?;
            let mut config = Wall::new(id, "titanium-wall-large");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 110 * 4 * 4;
            config.block.size = 2;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements =
                ItemStack::mult(&all[Self::TITANIUM_WALL as usize].requirements, 4.0);
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1731 — Wall
        {
            let id = registry.register(ContentType::Block, "plastanium-wall")?;
            let mut config = Wall::new(id, "plastanium-wall");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 125 * 4;
            config.block.insulated = true;
            config.block.absorb_lasers = true;
            config.block.schematic_priority = 10;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::PLASTANIUM, 5),
                ItemStack::new(Items::METAGLASS, 2),
            ];
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1739 — Wall
        {
            let id = registry.register(ContentType::Block, "plastanium-wall-large")?;
            let mut config = Wall::new(id, "plastanium-wall-large");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 125 * 4 * 4;
            config.block.size = 2;
            config.block.insulated = true;
            config.block.absorb_lasers = true;
            config.block.schematic_priority = 10;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements =
                ItemStack::mult(&all[Self::PLASTANIUM_WALL as usize].requirements, 4.0);
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1748 — Wall
        {
            let id = registry.register(ContentType::Block, "thorium-wall")?;
            let mut config = Wall::new(id, "thorium-wall");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 200 * 4;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![ItemStack::new(Items::THORIUM, 6)];
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1753 — Wall
        {
            let id = registry.register(ContentType::Block, "thorium-wall-large")?;
            let mut config = Wall::new(id, "thorium-wall-large");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 200 * 4 * 4;
            config.block.size = 2;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements =
                ItemStack::mult(&all[Self::THORIUM_WALL as usize].requirements, 4.0);
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1759 — Wall
        {
            let id = registry.register(ContentType::Block, "phase-wall")?;
            let mut config = Wall::new(id, "phase-wall");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 150 * 4;
            config.block.subclass = Some("Wall".into());
            config.chance_deflect = 10.0;
            config.flash_hit = true;
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![ItemStack::new(Items::PHASE_FABRIC, 6)];
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1766 — Wall
        {
            let id = registry.register(ContentType::Block, "phase-wall-large")?;
            let mut config = Wall::new(id, "phase-wall-large");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 150 * 4 * 4;
            config.block.size = 2;
            config.block.subclass = Some("Wall".into());
            config.chance_deflect = 10.0;
            config.flash_hit = true;
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements =
                ItemStack::mult(&all[Self::PHASE_WALL as usize].requirements, 4.0);
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1774 — Wall
        {
            let id = registry.register(ContentType::Block, "surge-wall")?;
            let mut config = Wall::new(id, "surge-wall");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 230 * 4;
            config.block.subclass = Some("Wall".into());
            config.lightning_chance = 0.05;
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![ItemStack::new(Items::SURGE_ALLOY, 6)];
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1780 — Wall
        {
            let id = registry.register(ContentType::Block, "surge-wall-large")?;
            let mut config = Wall::new(id, "surge-wall-large");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 230 * 4 * 4;
            config.block.size = 2;
            config.block.subclass = Some("Wall".into());
            config.lightning_chance = 0.05;
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements =
                ItemStack::mult(&all[Self::SURGE_WALL as usize].requirements, 4.0);
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1787 — Door
        {
            let id = registry.register(ContentType::Block, "door")?;
            let mut b = Block::new(id, "door");
            b.solid = true;
            b.destructible = true;
            b.group = BlockGroup::Walls;
            b.build_cost_multiplier = 6.0;
            b.can_overdrive = false;
            b.draw_disabled = false;
            b.crush_damage_multiplier = 5.0;
            b.env_enabled = env::ANY;
            b.solid = false;
            b.solidifes = true;
            b.consumes_tap = true;
            b.health = 100 * 4;
            b.subclass = Some("Door".into());
            b.category = Category::Defense;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TITANIUM, 6),
                ItemStack::new(Items::SILICON, 4),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:1792 — Door
        {
            let id = registry.register(ContentType::Block, "door-large")?;
            let mut b = Block::new(id, "door-large");
            b.solid = true;
            b.destructible = true;
            b.group = BlockGroup::Walls;
            b.build_cost_multiplier = 6.0;
            b.can_overdrive = false;
            b.draw_disabled = false;
            b.crush_damage_multiplier = 5.0;
            b.env_enabled = env::ANY;
            b.solid = false;
            b.solidifes = true;
            b.consumes_tap = true;
            b.health = 100 * 4 * 4;
            b.size = 2;
            b.subclass = Some("Door".into());
            b.category = Category::Defense;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = ItemStack::mult(&all[Self::DOOR as usize].requirements, 4.0);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:1800 — Wall
        {
            let id = registry.register(ContentType::Block, "scrap-wall")?;
            let mut config = Wall::new(id, "scrap-wall");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 60 * 4;
            config.block.variants = 5;
            config.block.build_cost_multiplier = 4.0;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![ItemStack::new(Items::SCRAP, 6)];
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1807 — Wall
        {
            let id = registry.register(ContentType::Block, "scrap-wall-large")?;
            let mut config = Wall::new(id, "scrap-wall-large");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 60 * 4 * 4;
            config.block.size = 2;
            config.block.variants = 4;
            config.block.build_cost_multiplier = 4.0;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements =
                ItemStack::mult(&all[Self::SCRAP_WALL as usize].requirements, 4.0);
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1815 — Wall
        {
            let id = registry.register(ContentType::Block, "scrap-wall-huge")?;
            let mut config = Wall::new(id, "scrap-wall-huge");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 60 * 9 * 4;
            config.block.size = 3;
            config.block.variants = 3;
            config.block.build_cost_multiplier = 4.0;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements =
                ItemStack::mult(&all[Self::SCRAP_WALL as usize].requirements, 9.0);
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1823 — Wall
        {
            let id = registry.register(ContentType::Block, "scrap-wall-gigantic")?;
            let mut config = Wall::new(id, "scrap-wall-gigantic");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 60 * 16 * 4;
            config.block.size = 4;
            config.block.build_cost_multiplier = 4.0;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements =
                ItemStack::mult(&all[Self::SCRAP_WALL as usize].requirements, 16.0);
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1830 — Thruster
        {
            let id = registry.register(ContentType::Block, "thruster")?;
            let mut b = Block::new(id, "thruster");
            b.solid = true;
            b.destructible = true;
            b.group = BlockGroup::Walls;
            b.build_cost_multiplier = 6.0;
            b.can_overdrive = false;
            b.draw_disabled = false;
            b.crush_damage_multiplier = 5.0;
            b.env_enabled = env::ANY;
            b.rotate = true;
            b.quick_rotate = false;
            b.health = 55 * 16 * 4;
            b.size = 4;
            b.subclass = Some("Thruster".into());
            b.category = Category::Defense;
            b.build_visibility = BuildVisibility::SandboxOnly;
            b.requirements = vec![ItemStack::new(Items::SCRAP, 96)];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:1836 — Wall
        {
            let id = registry.register(ContentType::Block, "beryllium-wall")?;
            let mut config = Wall::new(id, "beryllium-wall");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 130 * 4;
            config.block.armor = 2.0;
            config.block.build_cost_multiplier = 8.0;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![ItemStack::new(Items::BERYLLIUM, 6)];
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1843 — Wall
        {
            let id = registry.register(ContentType::Block, "beryllium-wall-large")?;
            let mut config = Wall::new(id, "beryllium-wall-large");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 130 * 4 * 4;
            config.block.armor = 2.0;
            config.block.build_cost_multiplier = 5.0;
            config.block.size = 2;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements =
                ItemStack::mult(&all[Self::BERYLLIUM_WALL as usize].requirements, 4.0);
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1851 — Wall
        {
            let id = registry.register(ContentType::Block, "tungsten-wall")?;
            let mut config = Wall::new(id, "tungsten-wall");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 180 * 4;
            config.block.armor = 14.0;
            config.block.build_cost_multiplier = 8.0;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![ItemStack::new(Items::TUNGSTEN, 6)];
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1858 — Wall
        {
            let id = registry.register(ContentType::Block, "tungsten-wall-large")?;
            let mut config = Wall::new(id, "tungsten-wall-large");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 180 * 4 * 4;
            config.block.armor = 14.0;
            config.block.build_cost_multiplier = 5.0;
            config.block.size = 2;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements =
                ItemStack::mult(&all[Self::TUNGSTEN_WALL as usize].requirements, 4.0);
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1866 — AutoDoor
        {
            let id = registry.register(ContentType::Block, "blast-door")?;
            let mut b = Block::new(id, "blast-door");
            b.solid = true;
            b.destructible = true;
            b.group = BlockGroup::Walls;
            b.build_cost_multiplier = 6.0;
            b.can_overdrive = false;
            b.draw_disabled = false;
            b.crush_damage_multiplier = 5.0;
            b.env_enabled = env::ANY;
            b.solid = false;
            b.solidifes = true;
            b.update = true;
            b.team_passable = true;
            b.no_update_disabled = true;
            b.draw_disabled = true;
            b.health = 175 * 4 * 4;
            b.armor = 14.0;
            b.size = 2;
            b.subclass = Some("AutoDoor".into());
            b.category = Category::Defense;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 24),
                ItemStack::new(Items::SILICON, 24),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:1873 — Wall
        {
            let id = registry.register(ContentType::Block, "reinforced-surge-wall")?;
            let mut config = Wall::new(id, "reinforced-surge-wall");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 250 * 4;
            config.block.armor = 20.0;
            config.block.research_cost = Some(vec![
                ItemStack::new(Items::SURGE_ALLOY, 20),
                ItemStack::new(Items::TUNGSTEN, 100),
            ]);
            config.block.subclass = Some("Wall".into());
            config.lightning_chance = 0.05;
            config.lightning_damage = 30.0;
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::SURGE_ALLOY, 6),
                ItemStack::new(Items::TUNGSTEN, 2),
            ];
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1882 — Wall
        {
            let id = registry.register(ContentType::Block, "reinforced-surge-wall-large")?;
            let mut config = Wall::new(id, "reinforced-surge-wall-large");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 250 * 4 * 4;
            config.block.armor = 20.0;
            config.block.size = 2;
            config.block.research_cost = Some(vec![
                ItemStack::new(Items::SURGE_ALLOY, 40),
                ItemStack::new(Items::TUNGSTEN, 200),
            ]);
            config.block.subclass = Some("Wall".into());
            config.lightning_chance = 0.05;
            config.lightning_damage = 30.0;
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements =
                ItemStack::mult(&all[Self::REINFORCED_SURGE_WALL as usize].requirements, 4.0);
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1892 — Wall
        {
            let id = registry.register(ContentType::Block, "carbide-wall")?;
            let mut config = Wall::new(id, "carbide-wall");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 270 * 4;
            config.block.armor = 16.0;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::THORIUM, 6),
                ItemStack::new(Items::CARBIDE, 6),
            ];
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1898 — Wall
        {
            let id = registry.register(ContentType::Block, "carbide-wall-large")?;
            let mut config = Wall::new(id, "carbide-wall-large");
            config.block.solid = true;
            config.block.destructible = true;
            config.block.group = BlockGroup::Walls;
            config.block.build_cost_multiplier = 6.0;
            config.block.can_overdrive = false;
            config.block.draw_disabled = false;
            config.block.crush_damage_multiplier = 5.0;
            config.block.env_enabled = env::ANY;
            config.block.health = 270 * 4 * 4;
            config.block.armor = 16.0;
            config.block.size = 2;
            config.block.subclass = Some("Wall".into());
            config.block.category = Category::Defense;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements =
                ItemStack::mult(&all[Self::CARBIDE_WALL as usize].requirements, 4.0);
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Wall(config));
        }

        // Blocks.java:1905 — ShieldWall
        {
            let id = registry.register(ContentType::Block, "shielded-wall")?;
            let mut config = ShieldWall::new(id, "shielded-wall");
            config.wall.block.solid = true;
            config.wall.block.destructible = true;
            config.wall.block.group = BlockGroup::Walls;
            config.wall.block.build_cost_multiplier = 6.0;
            config.wall.block.can_overdrive = false;
            config.wall.block.draw_disabled = false;
            config.wall.block.crush_damage_multiplier = 5.0;
            config.wall.block.env_enabled = env::ANY;
            config.wall.block.update = true;
            config.wall.block.outputs_power = false;
            config.wall.block.has_power = true;
            config.wall.block.consumes_power = true;
            config.wall.block.conductive_power = true;
            config.wall.block.health = 260 * 4 * 4;
            config.wall.block.armor = 15.0;
            config.wall.block.size = 2;
            config.wall.block.subclass = Some("ShieldWall".into());
            config.wall.chance_deflect = 8.0;
            config.wall.block.category = Category::Defense;
            config.wall.block.build_visibility = BuildVisibility::Shown;
            config.wall.block.requirements = vec![
                ItemStack::new(Items::PHASE_FABRIC, 20),
                ItemStack::new(Items::SURGE_ALLOY, 12),
                ItemStack::new(Items::BERYLLIUM, 12),
            ];
            config
                .wall
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(3.0 / 60.0, 0.0, false)));
            config.init();
            initialize(&mut config.wall.block, items, liquids);
            all.push(config.wall.block.clone());
            defense.register(DefenseBlock::ShieldWall(config));
        }

        // Blocks.java:1921 — MendProjector
        {
            let id = registry.register(ContentType::Block, "mender")?;
            let mut config = MendProjector::new(id, "mender");
            config.block.solid = true;
            config.block.update = true;
            config.block.group = BlockGroup::Projectors;
            config.block.has_power = true;
            config.block.has_items = true;
            config.block.emit_light = true;
            config.block.light_radius = 50.0;
            config.block.suppressable = true;
            config.block.env_enabled |= env::SPACE;
            config.block.flags = vec![BlockFlag::BlockRepair];
            config.block.draw_cached = true;
            config.block.size = 1;
            config.block.health = 80;
            config.block.subclass = Some("MendProjector".into());
            config.reload = 200.0;
            config.range = 40.0;
            config.heal_percent = 4.0;
            config.phase_boost = 4.0;
            config.phase_range_boost = 20.0;
            config.block.category = Category::Effect;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::LEAD, 30),
                ItemStack::new(Items::COPPER, 25),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.3, 0.0, false)));
            {
                let mut c = ConsumeItems::new(vec![ItemStack::new(Items::SILICON, 1)]);
                c.base = c.base.boost();
                config.block.add_consumer(Consumer::Items(c));
            }
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Mend(config));
        }

        // Blocks.java:1934 — MendProjector
        {
            let id = registry.register(ContentType::Block, "mend-projector")?;
            let mut config = MendProjector::new(id, "mend-projector");
            config.block.solid = true;
            config.block.update = true;
            config.block.group = BlockGroup::Projectors;
            config.block.has_power = true;
            config.block.has_items = true;
            config.block.emit_light = true;
            config.block.light_radius = 50.0;
            config.block.suppressable = true;
            config.block.env_enabled |= env::SPACE;
            config.block.flags = vec![BlockFlag::BlockRepair];
            config.block.draw_cached = true;
            config.block.size = 2;
            config.block.scaled_health = 80.0;
            config.block.subclass = Some("MendProjector".into());
            config.reload = 250.0;
            config.range = 85.0;
            config.heal_percent = 11.0;
            config.phase_boost = 15.0;
            config.block.category = Category::Effect;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::LEAD, 100),
                ItemStack::new(Items::TITANIUM, 25),
                ItemStack::new(Items::SILICON, 40),
                ItemStack::new(Items::COPPER, 50),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(1.5, 0.0, false)));
            {
                let mut c = ConsumeItems::new(vec![ItemStack::new(Items::PHASE_FABRIC, 1)]);
                c.base = c.base.boost();
                config.block.add_consumer(Consumer::Items(c));
            }
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Mend(config));
        }

        // Blocks.java:1946 — OverdriveProjector
        {
            let id = registry.register(ContentType::Block, "overdrive-projector")?;
            let mut config = OverdriveProjector::new(id, "overdrive-projector");
            config.block.solid = true;
            config.block.update = true;
            config.block.group = BlockGroup::Projectors;
            config.block.has_power = true;
            config.block.has_items = true;
            config.block.can_overdrive = false;
            config.block.emit_light = true;
            config.block.light_radius = 50.0;
            config.block.env_enabled |= env::SPACE;
            config.block.ambient_sound = "loopCircuit".into();
            config.block.ambient_sound_volume = 0.13;
            config.block.size = 2;
            config.block.ambient_sound_volume = 0.08;
            config.block.subclass = Some("OverdriveProjector".into());
            config.block.category = Category::Effect;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::LEAD, 100),
                ItemStack::new(Items::TITANIUM, 75),
                ItemStack::new(Items::SILICON, 75),
                ItemStack::new(Items::PLASTANIUM, 30),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(3.50, 0.0, false)));
            {
                let mut c = ConsumeItems::new(vec![ItemStack::new(Items::PHASE_FABRIC, 1)]);
                c.base = c.base.boost();
                config.block.add_consumer(Consumer::Items(c));
            }
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Overdrive(config));
        }

        // Blocks.java:1954 — OverdriveProjector
        {
            let id = registry.register(ContentType::Block, "overdrive-dome")?;
            let mut config = OverdriveProjector::new(id, "overdrive-dome");
            config.block.solid = true;
            config.block.update = true;
            config.block.group = BlockGroup::Projectors;
            config.block.has_power = true;
            config.block.has_items = true;
            config.block.can_overdrive = false;
            config.block.emit_light = true;
            config.block.light_radius = 50.0;
            config.block.env_enabled |= env::SPACE;
            config.block.ambient_sound = "loopCircuit".into();
            config.block.ambient_sound_volume = 0.13;
            config.block.size = 3;
            config.block.ambient_sound_volume = 0.12;
            config.block.subclass = Some("OverdriveProjector".into());
            config.range = 200.0;
            config.speed_boost = 2.5;
            config.use_time = 300.0;
            config.has_boost = false;
            config.block.category = Category::Effect;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::LEAD, 200),
                ItemStack::new(Items::TITANIUM, 130),
                ItemStack::new(Items::SILICON, 130),
                ItemStack::new(Items::PLASTANIUM, 80),
                ItemStack::new(Items::SURGE_ALLOY, 120),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(10.0, 0.0, false)));
            config
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![
                    ItemStack::new(Items::PHASE_FABRIC, 1),
                    ItemStack::new(Items::SILICON, 1),
                ])));
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Overdrive(config));
        }

        // Blocks.java:1966 — ForceProjector
        {
            let id = registry.register(ContentType::Block, "force-projector")?;
            let mut config = ForceProjector::new(id, "force-projector");
            config.block.update = true;
            config.block.solid = true;
            config.block.group = BlockGroup::Projectors;
            config.block.has_power = true;
            config.block.has_liquids = true;
            config.block.has_items = true;
            config.block.env_enabled |= env::SPACE;
            config.block.ambient_sound = "loopShield".into();
            config.block.ambient_sound_volume = 0.1;
            config.block.flags = vec![BlockFlag::Shield];
            config.block.size = 3;
            config.block.subclass = Some("ForceProjector".into());
            config.phase_radius_boost = 80.0;
            config.radius = 101.7;
            config.shield_health = 750.0;
            config.cooldown_normal = 1.5;
            config.cooldown_liquid = 1.2;
            config.cooldown_broken_base = 0.35;
            {
                let mut c = ConsumeItems::new(vec![ItemStack::new(Items::PHASE_FABRIC, 1)]);
                c.base = c.base.boost();
                config.item_consumer = Some(Consumer::Items(c.clone()));
                config.block.add_consumer(Consumer::Items(c));
            }
            config.block.category = Category::Effect;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::LEAD, 100),
                ItemStack::new(Items::TITANIUM, 75),
                ItemStack::new(Items::SILICON, 125),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(4.0, 0.0, false)));
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            defense.register(DefenseBlock::Force(config));
        }

        // Blocks.java:1980 — ShockMine
        {
            let id = registry.register(ContentType::Block, "shock-mine")?;
            let mut b = Block::new(id, "shock-mine");
            b.update = false;
            b.destructible = true;
            b.solid = false;
            b.targetable = false;
            b.has_shadow = false;
            b.health = 50;
            b.subclass = Some("ShockMine".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 25),
                ItemStack::new(Items::SILICON, 12),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:1990 — Radar
        {
            let id = registry.register(ContentType::Block, "radar")?;
            let mut b = Block::new(id, "radar");
            b.update = true;
            b.solid = true;
            b.flags = vec![BlockFlag::HasFogRadius];
            b.outline_icon = true;
            b.fog_radius = 10;
            b.outline_color = Color::rgba8888(0x4a4b53ff);
            b.fog_radius = 34;
            b.research_cost = Some(vec![
                ItemStack::new(Items::SILICON, 70),
                ItemStack::new(Items::GRAPHITE, 70),
            ]);
            b.subclass = Some("Radar".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::FogOnly;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 60),
                ItemStack::new(Items::GRAPHITE, 50),
                ItemStack::new(Items::BERYLLIUM, 10),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(0.6, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:1999 — BuildTurret
        {
            let id = registry.register(ContentType::Block, "build-tower")?;
            let mut b = Block::new(id, "build-tower");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.group = BlockGroup::Turrets;
            b.sync = false;
            b.suppressable = true;
            b.outline_color = Pal::DARK_OUTLINE;
            b.size = 3;
            b.subclass = Some("BuildTurret".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 150),
                ItemStack::new(Items::OXIDE, 40),
                ItemStack::new(Items::THORIUM, 60),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(3.0, 0.0, false)));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::NITROGEN,
                3.0 / 60.0,
            )));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2011 — RegenProjector
        {
            let id = registry.register(ContentType::Block, "regen-projector")?;
            let mut b = Block::new(id, "regen-projector");
            b.solid = true;
            b.update = true;
            b.group = BlockGroup::Projectors;
            b.has_power = true;
            b.has_items = true;
            b.emit_light = true;
            b.suppressable = true;
            b.env_enabled |= env::SPACE;
            b.rotate_draw = false;
            b.flags = vec![BlockFlag::BlockRepair];
            b.ambient_sound = "loopRegen".into();
            b.ambient_sound_volume = 0.45;
            b.size = 3;
            b.subclass = Some("RegenProjector".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 80),
                ItemStack::new(Items::TUNGSTEN, 60),
                ItemStack::new(Items::OXIDE, 40),
                ItemStack::new(Items::BERYLLIUM, 80),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(1.0, 0.0, false)));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::HYDROGEN,
                1.0 / 60.0,
            )));
            {
                let mut c = ConsumeItems::new(vec![ItemStack::new(Items::PHASE_FABRIC, 1)]);
                c.base = c.base.boost();
                b.add_consumer(Consumer::Items(c));
            }
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2040 — ShockwaveTower
        {
            let id = registry.register(ContentType::Block, "shockwave-tower")?;
            let mut b = Block::new(id, "shockwave-tower");
            b.update = true;
            b.solid = true;
            b.size = 3;
            b.subclass = Some("ShockwaveTower".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SURGE_ALLOY, 50),
                ItemStack::new(Items::SILICON, 150),
                ItemStack::new(Items::OXIDE, 30),
                ItemStack::new(Items::TUNGSTEN, 100),
            ];
            b.add_consumer(Consumer::Liquids(ConsumeLiquids::new(vec![
                LiquidStack::new(Liquids::CYANOGEN, 1.5 / 60.0),
            ])));
            b.add_consumer(Consumer::Power(ConsumePower::new(100.0 / 60.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2050 — BaseShield
        {
            let id = registry.register(ContentType::Block, "shield-projector")?;
            let mut b = Block::new(id, "shield-projector");
            b.has_power = true;
            b.update = true;
            b.solid = true;
            b.rebuildable = false;
            b.allowed_in_payloads = false;
            b.size = 3;
            b.subclass = Some("BaseShield".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::EditorOnly;
            b.requirements = vec![];
            b.add_consumer(Consumer::Power(ConsumePower::new(5.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2058 — BaseShield
        {
            let id = registry.register(ContentType::Block, "large-shield-projector")?;
            let mut b = Block::new(id, "large-shield-projector");
            b.has_power = true;
            b.update = true;
            b.solid = true;
            b.rebuildable = false;
            b.allowed_in_payloads = false;
            b.size = 4;
            b.subclass = Some("BaseShield".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::EditorOnly;
            b.requirements = vec![];
            b.add_consumer(Consumer::Power(ConsumePower::new(5.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2070 — Conveyor
        {
            let id = registry.register(ContentType::Block, "conveyor")?;
            let mut b = Block::new(id, "conveyor");
            let mut config = Conveyor::default();
            b.rotate = true;
            b.update = true;
            b.group = BlockGroup::Transportation;
            b.has_items = true;
            b.conveyor_placement = true;
            b.under_bullets = true;
            b.ambient_sound = "loopConveyor".into();
            b.ambient_sound_volume = 0.0022;
            b.unloadable = false;
            b.no_update_disabled = false;
            b.health = 45;
            b.research_cost = Some(vec![ItemStack::new(Items::COPPER, 5)]);
            b.subclass = Some("Conveyor".into());
            config.speed = 0.035;
            config.displayed_speed = 5.0;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![ItemStack::new(Items::COPPER, 1)];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Conveyor(config));
        }

        // Blocks.java:2078 — Conveyor
        {
            let id = registry.register(ContentType::Block, "titanium-conveyor")?;
            let mut b = Block::new(id, "titanium-conveyor");
            let mut config = Conveyor::default();
            b.rotate = true;
            b.update = true;
            b.group = BlockGroup::Transportation;
            b.has_items = true;
            b.conveyor_placement = true;
            b.under_bullets = true;
            b.ambient_sound = "loopConveyor".into();
            b.ambient_sound_volume = 0.0022;
            b.unloadable = false;
            b.no_update_disabled = false;
            b.health = 65;
            b.subclass = Some("Conveyor".into());
            config.speed = 0.0801;
            config.displayed_speed = 10.0;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 1),
                ItemStack::new(Items::LEAD, 1),
                ItemStack::new(Items::TITANIUM, 1),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Conveyor(config));
        }

        // Blocks.java:2085 — StackConveyor
        {
            let id = registry.register(ContentType::Block, "plastanium-conveyor")?;
            let mut b = Block::new(id, "plastanium-conveyor");
            b.rotate = true;
            b.update = true;
            b.group = BlockGroup::Transportation;
            b.has_items = true;
            b.item_capacity = 10;
            b.conveyor_placement = true;
            b.under_bullets = true;
            b.draw_cached = true;
            b.building_cache_layer = BuildingCacheLayer::Under;
            b.ambient_sound = "loopConveyor".into();
            b.ambient_sound_volume = 0.004;
            b.health = 90;
            b.item_capacity = 10;
            b.subclass = Some("StackConveyor".into());
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::PLASTANIUM, 1),
                ItemStack::new(Items::SILICON, 1),
                ItemStack::new(Items::GRAPHITE, 1),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2092 — ArmoredConveyor
        {
            let id = registry.register(ContentType::Block, "armored-conveyor")?;
            let mut b = Block::new(id, "armored-conveyor");
            let mut config = Conveyor::default();
            b.rotate = true;
            b.update = true;
            b.group = BlockGroup::Transportation;
            b.has_items = true;
            b.conveyor_placement = true;
            b.under_bullets = true;
            b.ambient_sound = "loopConveyor".into();
            b.ambient_sound_volume = 0.0022;
            b.unloadable = false;
            b.no_update_disabled = false;
            b.no_side_blend = true;
            b.health = 280;
            b.subclass = Some("ArmoredConveyor".into());
            config.speed = 0.08;
            config.displayed_speed = 10.0;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::PLASTANIUM, 1),
                ItemStack::new(Items::THORIUM, 1),
                ItemStack::new(Items::METAGLASS, 1),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::ArmoredConveyor(config));
        }

        // Blocks.java:2099 — Junction
        {
            let id = registry.register(ContentType::Block, "junction")?;
            let mut b = Block::new(id, "junction");
            let mut config = Junction::default();
            b.update = true;
            b.solid = false;
            b.under_bullets = true;
            b.group = BlockGroup::Transportation;
            b.unloadable = false;
            b.no_update_disabled = true;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.health = 30;
            b.build_cost_multiplier = 3.0;
            b.subclass = Some("Junction".into());
            config.speed = 26.0;
            config.capacity = 6;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![ItemStack::new(Items::COPPER, 3)];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Junction(config));
        }

        // Blocks.java:2107 — BufferedItemBridge
        {
            let id = registry.register(ContentType::Block, "bridge-conveyor")?;
            let mut b = Block::new(id, "bridge-conveyor");
            let mut config = BufferedItemBridge::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.under_bullets = true;
            b.has_power = true;
            b.item_capacity = 10;
            b.configurable = true;
            b.has_items = true;
            b.unloadable = false;
            b.group = BlockGroup::Transportation;
            b.no_update_disabled = true;
            b.allow_diagonal = false;
            b.copy_config = false;
            b.ignore_resize_config = true;
            b.diagonal_config_inventory = true;
            b.delay_landing_config = true;
            b.has_power = false;
            b.has_items = true;
            b.can_overdrive = true;
            b.crush_fragile = true;
            b.subclass = Some("BufferedItemBridge".into());
            config.bridge.fade_in = false;
            config.bridge.move_arrows = false;
            config.bridge.range = 4;
            config.speed = 74.0;
            config.bridge.arrow_spacing = 6.0;
            config.buffer_capacity = 14;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 6),
                ItemStack::new(Items::COPPER, 6),
            ];
            config.bridge.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::BufferedItemBridge(config));
        }

        // Blocks.java:2117 — ItemBridge
        {
            let id = registry.register(ContentType::Block, "phase-conveyor")?;
            let mut b = Block::new(id, "phase-conveyor");
            let mut config = ItemBridge::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.under_bullets = true;
            b.has_power = true;
            b.item_capacity = 10;
            b.configurable = true;
            b.has_items = true;
            b.unloadable = false;
            b.group = BlockGroup::Transportation;
            b.no_update_disabled = true;
            b.allow_diagonal = false;
            b.copy_config = false;
            b.ignore_resize_config = true;
            b.diagonal_config_inventory = true;
            b.delay_landing_config = true;
            b.has_power = true;
            b.env_enabled |= env::SPACE;
            b.subclass = Some("ItemBridge".into());
            config.range = 12;
            config.transport_time = 2.0;
            config.arrow_period = 0.9;
            config.arrow_time_scale = 2.75;
            config.pulse = true;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::PHASE_FABRIC, 5),
                ItemStack::new(Items::SILICON, 7),
                ItemStack::new(Items::LEAD, 10),
                ItemStack::new(Items::GRAPHITE, 10),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(0.30, 0.0, false)));
            config.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::ItemBridge(config));
        }

        // Blocks.java:2129 — Sorter
        {
            let id = registry.register(ContentType::Block, "sorter")?;
            let mut b = Block::new(id, "sorter");
            let mut config = Sorter::default();
            b.update = false;
            b.destructible = true;
            b.under_bullets = true;
            b.instant_transfer = true;
            b.group = BlockGroup::Transportation;
            b.configurable = true;
            b.unloadable = false;
            b.save_config = true;
            b.clear_on_double_tap = true;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.build_cost_multiplier = 3.0;
            b.subclass = Some("Sorter".into());
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 2),
                ItemStack::new(Items::COPPER, 2),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Sorter(config));
        }

        // Blocks.java:2134 — Sorter
        {
            let id = registry.register(ContentType::Block, "inverted-sorter")?;
            let mut b = Block::new(id, "inverted-sorter");
            let mut config = Sorter::default();
            b.update = false;
            b.destructible = true;
            b.under_bullets = true;
            b.instant_transfer = true;
            b.group = BlockGroup::Transportation;
            b.configurable = true;
            b.unloadable = false;
            b.save_config = true;
            b.clear_on_double_tap = true;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.build_cost_multiplier = 3.0;
            b.subclass = Some("Sorter".into());
            config.invert = true;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 2),
                ItemStack::new(Items::COPPER, 2),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Sorter(config));
        }

        // Blocks.java:2140 — Router
        {
            let id = registry.register(ContentType::Block, "router")?;
            let mut b = Block::new(id, "router");
            let mut config = Router::default();
            b.solid = false;
            b.under_bullets = true;
            b.update = true;
            b.has_items = true;
            b.item_capacity = 1;
            b.group = BlockGroup::Transportation;
            b.unloadable = false;
            b.no_update_disabled = true;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.build_cost_multiplier = 4.0;
            b.subclass = Some("Router".into());
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![ItemStack::new(Items::COPPER, 3)];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Router(config));
        }

        // Blocks.java:2145 — Router
        {
            let id = registry.register(ContentType::Block, "distributor")?;
            let mut b = Block::new(id, "distributor");
            let mut config = Router::default();
            b.solid = false;
            b.under_bullets = true;
            b.update = true;
            b.has_items = true;
            b.item_capacity = 1;
            b.group = BlockGroup::Transportation;
            b.unloadable = false;
            b.no_update_disabled = true;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.build_cost_multiplier = 3.0;
            b.size = 2;
            b.subclass = Some("Router".into());
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 4),
                ItemStack::new(Items::COPPER, 4),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Router(config));
        }

        // Blocks.java:2151 — OverflowGate
        {
            let id = registry.register(ContentType::Block, "overflow-gate")?;
            let mut b = Block::new(id, "overflow-gate");
            let mut config = OverflowGate::default();
            b.has_items = true;
            b.under_bullets = true;
            b.update = false;
            b.destructible = true;
            b.group = BlockGroup::Transportation;
            b.instant_transfer = true;
            b.unloadable = false;
            b.can_overdrive = false;
            b.item_capacity = 0;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.build_cost_multiplier = 3.0;
            b.subclass = Some("OverflowGate".into());
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 2),
                ItemStack::new(Items::COPPER, 4),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::OverflowGate(config));
        }

        // Blocks.java:2156 — OverflowGate
        {
            let id = registry.register(ContentType::Block, "underflow-gate")?;
            let mut b = Block::new(id, "underflow-gate");
            let mut config = OverflowGate::default();
            b.has_items = true;
            b.under_bullets = true;
            b.update = false;
            b.destructible = true;
            b.group = BlockGroup::Transportation;
            b.instant_transfer = true;
            b.unloadable = false;
            b.can_overdrive = false;
            b.item_capacity = 0;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.build_cost_multiplier = 3.0;
            b.subclass = Some("OverflowGate".into());
            config.invert = true;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 2),
                ItemStack::new(Items::COPPER, 4),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::OverflowGate(config));
        }

        // Blocks.java:2162 — Unloader
        {
            let id = registry.register(ContentType::Block, "unloader")?;
            let mut b = Block::new(id, "unloader");
            let mut config = Unloader::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.health = 70;
            b.has_items = true;
            b.configurable = true;
            b.save_config = true;
            b.item_capacity = 0;
            b.no_update_disabled = true;
            b.clear_on_double_tap = true;
            b.unloadable = false;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.group = BlockGroup::Transportation;
            b.subclass = Some("Unloader".into());
            config.speed = 60.0 / 11.0;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TITANIUM, 25),
                ItemStack::new(Items::SILICON, 30),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Unloader(config));
        }

        // Blocks.java:2168 — MassDriver
        {
            let id = registry.register(ContentType::Block, "mass-driver")?;
            let mut b = Block::new(id, "mass-driver");
            b.update = true;
            b.solid = true;
            b.configurable = true;
            b.has_items = true;
            b.has_power = true;
            b.outline_icon = true;
            b.sync = true;
            b.env_enabled |= env::SPACE;
            b.size = 3;
            b.item_capacity = 120;
            b.subclass = Some("MassDriver".into());
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TITANIUM, 125),
                ItemStack::new(Items::SILICON, 75),
                ItemStack::new(Items::LEAD, 125),
                ItemStack::new(Items::THORIUM, 50),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(1.75, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2179 — Duct
        {
            let id = registry.register(ContentType::Block, "duct")?;
            let mut b = Block::new(id, "duct");
            let mut config = Duct::default();
            config.apply(&mut b);
            b.group = BlockGroup::Transportation;
            b.update = true;
            b.solid = false;
            b.has_items = true;
            b.conveyor_placement = true;
            b.unloadable = false;
            b.item_capacity = 1;
            b.no_update_disabled = true;
            b.under_bullets = true;
            b.rotate = true;
            b.no_side_blend = true;
            b.is_duct = true;
            b.env_enabled = env::SPACE | env::TERRESTRIAL | env::UNDERWATER;
            b.draw_cached = true;
            b.building_cache_layer = BuildingCacheLayer::Under;
            b.health = 90;
            b.research_cost = Some(vec![ItemStack::new(Items::BERYLLIUM, 5)]);
            b.subclass = Some("Duct".into());
            config.speed = 4.0;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![ItemStack::new(Items::BERYLLIUM, 1)];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Duct(config));
        }

        // Blocks.java:2186 — Duct
        {
            let id = registry.register(ContentType::Block, "armored-duct")?;
            let mut b = Block::new(id, "armored-duct");
            let mut config = Duct::default();
            config.apply(&mut b);
            b.group = BlockGroup::Transportation;
            b.update = true;
            b.solid = false;
            b.has_items = true;
            b.conveyor_placement = true;
            b.unloadable = false;
            b.item_capacity = 1;
            b.no_update_disabled = true;
            b.under_bullets = true;
            b.rotate = true;
            b.no_side_blend = true;
            b.is_duct = true;
            b.env_enabled = env::SPACE | env::TERRESTRIAL | env::UNDERWATER;
            b.draw_cached = true;
            b.building_cache_layer = BuildingCacheLayer::Under;
            b.health = 140;
            b.research_cost = Some(vec![
                ItemStack::new(Items::BERYLLIUM, 300),
                ItemStack::new(Items::TUNGSTEN, 100),
            ]);
            b.subclass = Some("Duct".into());
            config.speed = 4.0;
            config.armored = true;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::BERYLLIUM, 2),
                ItemStack::new(Items::TUNGSTEN, 1),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Duct(config));
        }

        // Blocks.java:2194 — DuctRouter
        {
            let id = registry.register(ContentType::Block, "duct-router")?;
            let mut b = Block::new(id, "duct-router");
            let mut config = DuctRouter::default();
            config.apply(&mut b);
            b.group = BlockGroup::Transportation;
            b.update = true;
            b.solid = false;
            b.has_items = true;
            b.unloadable = false;
            b.item_capacity = 1;
            b.no_update_disabled = true;
            b.configurable = true;
            b.save_config = true;
            b.rotate = true;
            b.clear_on_double_tap = true;
            b.under_bullets = true;
            b.env_enabled = env::SPACE | env::TERRESTRIAL | env::UNDERWATER;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.health = 90;
            b.region_rotated1 = 1;
            b.solid = false;
            b.research_cost = Some(vec![ItemStack::new(Items::BERYLLIUM, 30)]);
            b.subclass = Some("DuctRouter".into());
            config.speed = 4.0;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![ItemStack::new(Items::BERYLLIUM, 10)];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::DuctRouter(config));
        }

        // Blocks.java:2203 — OverflowDuct
        {
            let id = registry.register(ContentType::Block, "overflow-duct")?;
            let mut b = Block::new(id, "overflow-duct");
            let mut config = OverflowDuct::default();
            config.apply(&mut b);
            b.group = BlockGroup::Transportation;
            b.update = true;
            b.solid = false;
            b.has_items = true;
            b.conveyor_placement = true;
            b.unloadable = false;
            b.item_capacity = 1;
            b.no_update_disabled = true;
            b.rotate = true;
            b.under_bullets = true;
            b.env_enabled = env::SPACE | env::TERRESTRIAL | env::UNDERWATER;
            b.region_rotated1 = 1;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.health = 90;
            b.solid = false;
            b.research_cost_multiplier = 1.5;
            b.subclass = Some("OverflowDuct".into());
            config.speed = 4.0;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 8),
                ItemStack::new(Items::BERYLLIUM, 8),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::OverflowDuct(config));
        }

        // Blocks.java:2211 — OverflowDuct
        {
            let id = registry.register(ContentType::Block, "underflow-duct")?;
            let mut b = Block::new(id, "underflow-duct");
            let mut config = OverflowDuct::default();
            config.apply(&mut b);
            b.group = BlockGroup::Transportation;
            b.update = true;
            b.solid = false;
            b.has_items = true;
            b.conveyor_placement = true;
            b.unloadable = false;
            b.item_capacity = 1;
            b.no_update_disabled = true;
            b.rotate = true;
            b.under_bullets = true;
            b.env_enabled = env::SPACE | env::TERRESTRIAL | env::UNDERWATER;
            b.region_rotated1 = 1;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.health = 90;
            b.solid = false;
            b.research_cost_multiplier = 1.5;
            b.subclass = Some("OverflowDuct".into());
            config.speed = 4.0;
            config.invert = true;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 8),
                ItemStack::new(Items::BERYLLIUM, 8),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::OverflowDuct(config));
        }

        // Blocks.java:2220 — DuctBridge
        {
            let id = registry.register(ContentType::Block, "duct-bridge")?;
            let mut b = Block::new(id, "duct-bridge");
            let mut config = DuctBridge::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.rotate = true;
            b.group = BlockGroup::Transportation;
            b.no_update_disabled = true;
            b.env_enabled = env::SPACE | env::TERRESTRIAL | env::UNDERWATER;
            b.draw_arrow = false;
            b.allow_diagonal = false;
            b.region_rotated1 = 1;
            b.draw_cached = true;
            b.item_capacity = 4;
            b.has_items = true;
            b.under_bullets = true;
            b.is_duct = true;
            b.health = 90;
            b.build_cost_multiplier = 2.0;
            b.research_cost_multiplier = 0.3;
            b.crush_fragile = true;
            b.subclass = Some("DuctBridge".into());
            config.speed = 4.0;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![ItemStack::new(Items::BERYLLIUM, 15)];
            config.bridge.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::DuctBridge(config));
        }

        // Blocks.java:2229 — DirectionalUnloader
        {
            let id = registry.register(ContentType::Block, "duct-unloader")?;
            let mut b = Block::new(id, "duct-unloader");
            let mut config = DirectionalUnloader::default();
            config.apply(&mut b);
            b.group = BlockGroup::Transportation;
            b.update = true;
            b.solid = true;
            b.has_items = true;
            b.configurable = true;
            b.save_config = true;
            b.rotate = true;
            b.item_capacity = 0;
            b.no_update_disabled = true;
            b.unloadable = false;
            b.is_duct = true;
            b.env_disabled = env::NONE;
            b.clear_on_double_tap = true;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.health = 120;
            b.solid = false;
            b.under_bullets = true;
            b.region_rotated1 = 1;
            b.subclass = Some("DirectionalUnloader".into());
            config.speed = 4.0;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 20),
                ItemStack::new(Items::SILICON, 20),
                ItemStack::new(Items::TUNGSTEN, 10),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::DirectionalUnloader(config));
        }

        // Blocks.java:2238 — StackConveyor
        {
            let id = registry.register(ContentType::Block, "surge-conveyor")?;
            let mut b = Block::new(id, "surge-conveyor");
            b.rotate = true;
            b.update = true;
            b.group = BlockGroup::Transportation;
            b.has_items = true;
            b.item_capacity = 10;
            b.conveyor_placement = true;
            b.under_bullets = true;
            b.draw_cached = true;
            b.building_cache_layer = BuildingCacheLayer::Under;
            b.ambient_sound = "loopConveyor".into();
            b.ambient_sound_volume = 0.004;
            b.health = 130;
            b.item_capacity = 10;
            b.has_power = true;
            b.consumes_power = true;
            b.conductive_power = true;
            b.under_bullets = true;
            b.research_cost = Some(vec![
                ItemStack::new(Items::SURGE_ALLOY, 30),
                ItemStack::new(Items::TUNGSTEN, 80),
            ]);
            b.subclass = Some("StackConveyor".into());
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SURGE_ALLOY, 1),
                ItemStack::new(Items::TUNGSTEN, 1),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(1.0 / 60.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2256 — StackRouter
        {
            let id = registry.register(ContentType::Block, "surge-router")?;
            let mut b = Block::new(id, "surge-router");
            let mut config = StackRouter::default();
            config.apply(&mut b);
            b.group = BlockGroup::Transportation;
            b.update = true;
            b.solid = false;
            b.has_items = true;
            b.unloadable = false;
            b.item_capacity = 1;
            b.no_update_disabled = true;
            b.configurable = true;
            b.save_config = true;
            b.rotate = true;
            b.clear_on_double_tap = true;
            b.under_bullets = true;
            b.env_enabled = env::SPACE | env::TERRESTRIAL | env::UNDERWATER;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.item_capacity = 10;
            b.draw_dynamic = true;
            b.health = 130;
            b.has_power = true;
            b.consumes_power = true;
            b.conductive_power = true;
            b.under_bullets = true;
            b.solid = false;
            b.subclass = Some("StackRouter".into());
            config.router.speed = 6.0;
            config.base_efficiency = 1.0;
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SURGE_ALLOY, 5),
                ItemStack::new(Items::TUNGSTEN, 1),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(3.0 / 60.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::StackRouter(config));
        }

        // Blocks.java:2271 — UnitCargoLoader
        {
            let id = registry.register(ContentType::Block, "unit-cargo-loader")?;
            let mut b = Block::new(id, "unit-cargo-loader");
            b.solid = true;
            b.update = true;
            b.has_items = true;
            b.item_capacity = 200;
            b.ambient_sound = "loopUnitBuilding".into();
            b.size = 3;
            b.item_capacity = 200;
            b.research_cost = Some(vec![
                ItemStack::new(Items::SILICON, 2500),
                ItemStack::new(Items::SURGE_ALLOY, 20),
                ItemStack::new(Items::OXIDE, 30),
            ]);
            b.subclass = Some("UnitCargoLoader".into());
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 80),
                ItemStack::new(Items::SURGE_ALLOY, 50),
                ItemStack::new(Items::OXIDE, 20),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(8.0 / 60.0, 0.0, false)));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::NITROGEN,
                10.0 / 60.0,
            )));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2286 — UnitCargoUnloadPoint
        {
            let id = registry.register(ContentType::Block, "unit-cargo-unload-point")?;
            let mut b = Block::new(id, "unit-cargo-unload-point");
            b.update = true;
            b.solid = true;
            b.has_items = true;
            b.configurable = true;
            b.save_config = true;
            b.clear_on_double_tap = true;
            b.flags = vec![BlockFlag::UnitCargoUnloadPoint];
            b.size = 2;
            b.item_capacity = 100;
            b.research_cost = Some(vec![
                ItemStack::new(Items::SILICON, 3000),
                ItemStack::new(Items::OXIDE, 20),
            ]);
            b.subclass = Some("UnitCargoUnloadPoint".into());
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 60),
                ItemStack::new(Items::TUNGSTEN, 60),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2299 — Pump
        {
            let id = registry.register(ContentType::Block, "mechanical-pump")?;
            let mut config = Pump::new(id, "mechanical-pump");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_liquids = true;
            config.block.group = BlockGroup::Liquids;
            config.block.outputs_liquid = true;
            config.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.block.group = BlockGroup::Liquids;
            config.block.floating = true;
            config.block.env_enabled = env::TERRESTRIAL;
            config.block.liquid_capacity = 20.0;
            config.block.subclass = Some("Pump".into());
            config.pump_amount = 7.0 / 60.0;
            config.block.category = Category::Liquid;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::COPPER, 15),
                ItemStack::new(Items::METAGLASS, 10),
            ];
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production.blocks.insert(id, ProductionBlock::Pump(config));
        }

        // Blocks.java:2305 — Pump
        {
            let id = registry.register(ContentType::Block, "rotary-pump")?;
            let mut config = Pump::new(id, "rotary-pump");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_liquids = true;
            config.block.group = BlockGroup::Liquids;
            config.block.outputs_liquid = true;
            config.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.block.group = BlockGroup::Liquids;
            config.block.floating = true;
            config.block.env_enabled = env::TERRESTRIAL;
            config.block.liquid_capacity = 80.0;
            config.block.has_power = true;
            config.block.size = 2;
            config.block.subclass = Some("Pump".into());
            config.pump_amount = 0.2;
            config.block.category = Category::Liquid;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::COPPER, 70),
                ItemStack::new(Items::METAGLASS, 50),
                ItemStack::new(Items::SILICON, 20),
                ItemStack::new(Items::TITANIUM, 35),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.3, 0.0, false)));
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production.blocks.insert(id, ProductionBlock::Pump(config));
        }

        // Blocks.java:2314 — Pump
        {
            let id = registry.register(ContentType::Block, "impulse-pump")?;
            let mut config = Pump::new(id, "impulse-pump");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_liquids = true;
            config.block.group = BlockGroup::Liquids;
            config.block.outputs_liquid = true;
            config.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.block.group = BlockGroup::Liquids;
            config.block.floating = true;
            config.block.env_enabled = env::TERRESTRIAL;
            config.block.liquid_capacity = 200.0;
            config.block.has_power = true;
            config.block.size = 3;
            config.block.subclass = Some("Pump".into());
            config.pump_amount = 0.22;
            config.block.category = Category::Liquid;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::COPPER, 80),
                ItemStack::new(Items::METAGLASS, 90),
                ItemStack::new(Items::SILICON, 30),
                ItemStack::new(Items::TITANIUM, 40),
                ItemStack::new(Items::THORIUM, 35),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(1.3, 0.0, false)));
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production.blocks.insert(id, ProductionBlock::Pump(config));
        }

        // Blocks.java:2323 — Conduit
        {
            let id = registry.register(ContentType::Block, "conduit")?;
            let mut b = Block::new(id, "conduit");
            let mut config = Conduit::default();
            b.update = true;
            b.solid = true;
            b.has_liquids = true;
            b.group = BlockGroup::Liquids;
            b.outputs_liquid = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.rotate = true;
            b.solid = false;
            b.floating = true;
            b.under_bullets = true;
            b.conveyor_placement = true;
            b.no_update_disabled = true;
            b.can_overdrive = false;
            b.draw_cached = true;
            b.building_cache_layer = BuildingCacheLayer::Under;
            b.liquid_capacity = 20.0;
            b.health = 45;
            b.explosiveness_scale = 10.0 / 20.0;
            b.flammability_scale = 10.0 / 20.0;
            b.subclass = Some("Conduit".into());
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![ItemStack::new(Items::METAGLASS, 1)];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Conduit(config));
        }

        // Blocks.java:2330 — Conduit
        {
            let id = registry.register(ContentType::Block, "pulse-conduit")?;
            let mut b = Block::new(id, "pulse-conduit");
            let mut config = Conduit::default();
            b.update = true;
            b.solid = true;
            b.has_liquids = true;
            b.group = BlockGroup::Liquids;
            b.outputs_liquid = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.rotate = true;
            b.solid = false;
            b.floating = true;
            b.under_bullets = true;
            b.conveyor_placement = true;
            b.no_update_disabled = true;
            b.can_overdrive = false;
            b.draw_cached = true;
            b.building_cache_layer = BuildingCacheLayer::Under;
            b.liquid_capacity = 40.0;
            b.liquid_pressure = 1.025;
            b.health = 90;
            b.explosiveness_scale = 16.0 / 40.0;
            b.flammability_scale = 16.0 / 40.0;
            b.subclass = Some("Conduit".into());
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TITANIUM, 2),
                ItemStack::new(Items::METAGLASS, 1),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Conduit(config));
        }

        // Blocks.java:2338 — ArmoredConduit
        {
            let id = registry.register(ContentType::Block, "plated-conduit")?;
            let mut b = Block::new(id, "plated-conduit");
            let mut config = Conduit::default();
            b.update = true;
            b.solid = true;
            b.has_liquids = true;
            b.group = BlockGroup::Liquids;
            b.outputs_liquid = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.rotate = true;
            b.solid = false;
            b.floating = true;
            b.under_bullets = true;
            b.conveyor_placement = true;
            b.no_update_disabled = true;
            b.can_overdrive = false;
            b.draw_cached = true;
            b.building_cache_layer = BuildingCacheLayer::Under;
            b.liquid_capacity = 50.0;
            b.liquid_pressure = 1.025;
            b.health = 220;
            b.explosiveness_scale = 16.0 / 50.0;
            b.flammability_scale = 16.0 / 50.0;
            b.subclass = Some("ArmoredConduit".into());
            config.leaks = false;
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::THORIUM, 2),
                ItemStack::new(Items::METAGLASS, 1),
                ItemStack::new(Items::PLASTANIUM, 1),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::ArmoredConduit(config));
        }

        // Blocks.java:2346 — LiquidRouter
        {
            let id = registry.register(ContentType::Block, "liquid-router")?;
            let mut b = Block::new(id, "liquid-router");
            let mut config = LiquidRouter::default();
            b.update = true;
            b.solid = true;
            b.has_liquids = true;
            b.group = BlockGroup::Liquids;
            b.outputs_liquid = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.solid = true;
            b.no_update_disabled = true;
            b.can_overdrive = false;
            b.floating = true;
            b.liquid_capacity = 120.0;
            b.under_bullets = true;
            b.solid = false;
            b.explosiveness_scale = 20.0 / 120.0;
            b.flammability_scale = 20.0 / 120.0;
            b.subclass = Some("LiquidRouter".into());
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 4),
                ItemStack::new(Items::METAGLASS, 2),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::LiquidRouter(config));
        }

        // Blocks.java:2355 — LiquidRouter
        {
            let id = registry.register(ContentType::Block, "liquid-container")?;
            let mut b = Block::new(id, "liquid-container");
            let mut config = LiquidRouter::default();
            b.update = true;
            b.solid = true;
            b.has_liquids = true;
            b.group = BlockGroup::Liquids;
            b.outputs_liquid = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.solid = true;
            b.no_update_disabled = true;
            b.can_overdrive = false;
            b.floating = true;
            b.liquid_capacity = 700.0;
            b.size = 2;
            b.solid = true;
            b.subclass = Some("LiquidRouter".into());
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TITANIUM, 10),
                ItemStack::new(Items::METAGLASS, 15),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::LiquidRouter(config));
        }

        // Blocks.java:2362 — LiquidRouter
        {
            let id = registry.register(ContentType::Block, "liquid-tank")?;
            let mut b = Block::new(id, "liquid-tank");
            let mut config = LiquidRouter::default();
            b.update = true;
            b.solid = true;
            b.has_liquids = true;
            b.group = BlockGroup::Liquids;
            b.outputs_liquid = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.solid = true;
            b.no_update_disabled = true;
            b.can_overdrive = false;
            b.floating = true;
            b.size = 3;
            b.solid = true;
            b.liquid_capacity = 1800.0;
            b.health = 500;
            b.subclass = Some("LiquidRouter".into());
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TITANIUM, 30),
                ItemStack::new(Items::METAGLASS, 40),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::LiquidRouter(config));
        }

        // Blocks.java:2370 — LiquidJunction
        {
            let id = registry.register(ContentType::Block, "liquid-junction")?;
            let mut b = Block::new(id, "liquid-junction");
            b.update = true;
            b.solid = true;
            b.has_liquids = true;
            b.group = BlockGroup::Liquids;
            b.outputs_liquid = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.floating = true;
            b.destructible = true;
            b.update = false;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.solid = false;
            b.subclass = Some("LiquidJunction".into());
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 4),
                ItemStack::new(Items::METAGLASS, 8),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::LiquidJunction);
        }

        // Blocks.java:2375 — LiquidBridge
        {
            let id = registry.register(ContentType::Block, "bridge-conduit")?;
            let mut b = Block::new(id, "bridge-conduit");
            let mut config = LiquidBridge::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.under_bullets = true;
            b.has_power = true;
            b.item_capacity = 10;
            b.configurable = true;
            b.has_items = true;
            b.unloadable = false;
            b.group = BlockGroup::Transportation;
            b.no_update_disabled = true;
            b.allow_diagonal = false;
            b.copy_config = false;
            b.ignore_resize_config = true;
            b.diagonal_config_inventory = true;
            b.delay_landing_config = true;
            b.has_items = false;
            b.has_liquids = true;
            b.outputs_liquid = true;
            b.can_overdrive = false;
            b.group = BlockGroup::Liquids;
            b.env_enabled = env::ANY;
            b.floating = true;
            b.has_power = false;
            b.liquid_capacity = 100.0;
            b.explosiveness_scale = 20.0 / 100.0;
            b.flammability_scale = 20.0 / 100.0;
            b.subclass = Some("LiquidBridge".into());
            config.bridge.fade_in = false;
            config.bridge.move_arrows = false;
            config.bridge.arrow_spacing = 6.0;
            config.bridge.range = 4;
            config.bridge.no_accept_disabled = true;
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 4),
                ItemStack::new(Items::METAGLASS, 8),
            ];
            config.bridge.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::LiquidBridge(config));
        }

        // Blocks.java:2387 — LiquidBridge
        {
            let id = registry.register(ContentType::Block, "phase-conduit")?;
            let mut b = Block::new(id, "phase-conduit");
            let mut config = LiquidBridge::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.under_bullets = true;
            b.has_power = true;
            b.item_capacity = 10;
            b.configurable = true;
            b.has_items = true;
            b.unloadable = false;
            b.group = BlockGroup::Transportation;
            b.no_update_disabled = true;
            b.allow_diagonal = false;
            b.copy_config = false;
            b.ignore_resize_config = true;
            b.diagonal_config_inventory = true;
            b.delay_landing_config = true;
            b.has_items = false;
            b.has_liquids = true;
            b.outputs_liquid = true;
            b.can_overdrive = false;
            b.group = BlockGroup::Liquids;
            b.env_enabled = env::ANY;
            b.floating = true;
            b.has_power = true;
            b.can_overdrive = false;
            b.explosiveness_scale = 20.0 / 100.0;
            b.flammability_scale = 20.0 / 100.0;
            b.liquid_capacity = 100.0;
            b.subclass = Some("LiquidBridge".into());
            config.bridge.range = 12;
            config.bridge.arrow_period = 0.9;
            config.bridge.arrow_time_scale = 2.75;
            config.bridge.pulse = true;
            config.bridge.no_accept_disabled = true;
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::PHASE_FABRIC, 5),
                ItemStack::new(Items::SILICON, 7),
                ItemStack::new(Items::METAGLASS, 20),
                ItemStack::new(Items::TITANIUM, 10),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(0.30, 0.0, false)));
            config.bridge.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::LiquidBridge(config));
        }

        // Blocks.java:2404 — Pump
        {
            let id = registry.register(ContentType::Block, "reinforced-pump")?;
            let mut config = Pump::new(id, "reinforced-pump");
            config.block.update = true;
            config.block.solid = true;
            config.block.has_liquids = true;
            config.block.group = BlockGroup::Liquids;
            config.block.outputs_liquid = true;
            config.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.block.group = BlockGroup::Liquids;
            config.block.floating = true;
            config.block.env_enabled = env::TERRESTRIAL;
            config.block.liquid_capacity = 160.0;
            config.block.size = 2;
            config.block.subclass = Some("Pump".into());
            config.pump_amount = 80.0 / 60.0 / 4.0;
            config.block.category = Category::Liquid;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::BERYLLIUM, 40),
                ItemStack::new(Items::TUNGSTEN, 30),
                ItemStack::new(Items::SILICON, 20),
            ];
            config
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::HYDROGEN,
                    1.5 / 60.0,
                )));
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production.blocks.insert(id, ProductionBlock::Pump(config));
        }

        // Blocks.java:2413 — ArmoredConduit
        {
            let id = registry.register(ContentType::Block, "reinforced-conduit")?;
            let mut b = Block::new(id, "reinforced-conduit");
            let mut config = Conduit::default();
            b.update = true;
            b.solid = true;
            b.has_liquids = true;
            b.group = BlockGroup::Liquids;
            b.outputs_liquid = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.rotate = true;
            b.solid = false;
            b.floating = true;
            b.under_bullets = true;
            b.conveyor_placement = true;
            b.no_update_disabled = true;
            b.can_overdrive = false;
            b.draw_cached = true;
            b.building_cache_layer = BuildingCacheLayer::Under;
            b.liquid_capacity = 50.0;
            b.liquid_pressure = 1.03;
            b.health = 250;
            b.research_cost_multiplier = 3.0;
            b.under_bullets = true;
            b.explosiveness_scale = 20.0 / 50.0;
            b.flammability_scale = 20.0 / 50.0;
            b.subclass = Some("ArmoredConduit".into());
            config.leaks = false;
            config.bottom_color = Pal::DARKEST_METAL;
            config.leaks = true;
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![ItemStack::new(Items::BERYLLIUM, 2)];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::ArmoredConduit(config));
        }

        // Blocks.java:2425 — LiquidJunction
        {
            let id = registry.register(ContentType::Block, "reinforced-liquid-junction")?;
            let mut b = Block::new(id, "reinforced-liquid-junction");
            b.update = true;
            b.solid = true;
            b.has_liquids = true;
            b.group = BlockGroup::Liquids;
            b.outputs_liquid = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.floating = true;
            b.destructible = true;
            b.update = false;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.build_cost_multiplier = 3.0;
            b.health = 250;
            b.research_cost_multiplier = 1.0;
            b.solid = false;
            b.under_bullets = true;
            b.subclass = Some("LiquidJunction".into());
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 4),
                ItemStack::new(Items::BERYLLIUM, 8),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::LiquidJunction);
        }

        // Blocks.java:2435 — DirectionLiquidBridge
        {
            let id = registry.register(ContentType::Block, "reinforced-bridge-conduit")?;
            let mut b = Block::new(id, "reinforced-bridge-conduit");
            let mut config = DirectionLiquidBridge::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.rotate = true;
            b.group = BlockGroup::Transportation;
            b.no_update_disabled = true;
            b.env_enabled = env::SPACE | env::TERRESTRIAL | env::UNDERWATER;
            b.draw_arrow = false;
            b.allow_diagonal = false;
            b.region_rotated1 = 1;
            b.draw_cached = true;
            b.outputs_liquid = true;
            b.group = BlockGroup::Liquids;
            b.can_overdrive = false;
            b.liquid_capacity = 20.0;
            b.has_liquids = true;
            b.region_rotated1 = 2;
            b.has_power = false;
            b.liquid_capacity = 120.0;
            b.research_cost_multiplier = 1.0;
            b.under_bullets = true;
            b.health = 250;
            b.explosiveness_scale = 20.0 / 120.0;
            b.flammability_scale = 20.0 / 120.0;
            b.floating = true;
            b.subclass = Some("DirectionLiquidBridge".into());
            config.bridge.range = 4;
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 8),
                ItemStack::new(Items::BERYLLIUM, 20),
            ];
            config.bridge.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::DirectionLiquidBridge(config));
        }

        // Blocks.java:2449 — LiquidRouter
        {
            let id = registry.register(ContentType::Block, "reinforced-liquid-router")?;
            let mut b = Block::new(id, "reinforced-liquid-router");
            let mut config = LiquidRouter::default();
            b.update = true;
            b.solid = true;
            b.has_liquids = true;
            b.group = BlockGroup::Liquids;
            b.outputs_liquid = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.solid = true;
            b.no_update_disabled = true;
            b.can_overdrive = false;
            b.floating = true;
            b.liquid_capacity = 150.0;
            b.research_cost_multiplier = 3.0;
            b.under_bullets = true;
            b.solid = false;
            b.health = 250;
            b.explosiveness_scale = 40.0 / 150.0;
            b.flammability_scale = 40.0 / 150.0;
            b.subclass = Some("LiquidRouter".into());
            config.liquid_padding = 3.0 / 4.0;
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 8),
                ItemStack::new(Items::BERYLLIUM, 4),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::LiquidRouter(config));
        }

        // Blocks.java:2461 — LiquidRouter
        {
            let id = registry.register(ContentType::Block, "reinforced-liquid-container")?;
            let mut b = Block::new(id, "reinforced-liquid-container");
            let mut config = LiquidRouter::default();
            b.update = true;
            b.solid = true;
            b.has_liquids = true;
            b.group = BlockGroup::Liquids;
            b.outputs_liquid = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.solid = true;
            b.no_update_disabled = true;
            b.can_overdrive = false;
            b.floating = true;
            b.liquid_capacity = 1000.0;
            b.size = 2;
            b.research_cost_multiplier = 4.0;
            b.solid = true;
            b.health = 400;
            b.subclass = Some("LiquidRouter".into());
            config.liquid_padding = 6.0 / 4.0;
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 10),
                ItemStack::new(Items::BERYLLIUM, 16),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::LiquidRouter(config));
        }

        // Blocks.java:2471 — LiquidRouter
        {
            let id = registry.register(ContentType::Block, "reinforced-liquid-tank")?;
            let mut b = Block::new(id, "reinforced-liquid-tank");
            let mut config = LiquidRouter::default();
            b.update = true;
            b.solid = true;
            b.has_liquids = true;
            b.group = BlockGroup::Liquids;
            b.outputs_liquid = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.solid = true;
            b.no_update_disabled = true;
            b.can_overdrive = false;
            b.floating = true;
            b.size = 3;
            b.solid = true;
            b.liquid_capacity = 2700.0;
            b.health = 900;
            b.subclass = Some("LiquidRouter".into());
            config.liquid_padding = 2.0;
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 40),
                ItemStack::new(Items::BERYLLIUM, 50),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::LiquidRouter(config));
        }

        // Blocks.java:2483 — PowerNode
        {
            let id = registry.register(ContentType::Block, "power-node")?;
            let mut b = Block::new(id, "power-node");
            let mut config = PowerNode::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.configurable = true;
            b.ignore_resize_config = true;
            b.consumes_power = false;
            b.outputs_power = false;
            b.can_overdrive = false;
            b.swap_diagonal_placement = true;
            b.schematic_priority = -10;
            b.draw_disabled = false;
            b.env_enabled |= env::SPACE;
            b.destructible = true;
            b.delay_landing_config = true;
            b.draw_cached = true;
            b.update = false;
            b.under_bullets = true;
            b.crush_fragile = true;
            b.subclass = Some("PowerNode".into());
            config.max_nodes = 10;
            config.laser_range = 6.0;
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 2),
                ItemStack::new(Items::LEAD, 6),
            ];
            config.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::PowerNode(config));
        }

        // Blocks.java:2491 — PowerNode
        {
            let id = registry.register(ContentType::Block, "power-node-large")?;
            let mut b = Block::new(id, "power-node-large");
            let mut config = PowerNode::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.configurable = true;
            b.ignore_resize_config = true;
            b.consumes_power = false;
            b.outputs_power = false;
            b.can_overdrive = false;
            b.swap_diagonal_placement = true;
            b.schematic_priority = -10;
            b.draw_disabled = false;
            b.env_enabled |= env::SPACE;
            b.destructible = true;
            b.delay_landing_config = true;
            b.draw_cached = true;
            b.update = false;
            b.size = 2;
            b.subclass = Some("PowerNode".into());
            config.max_nodes = 15;
            config.laser_range = 15.0;
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TITANIUM, 5),
                ItemStack::new(Items::LEAD, 10),
                ItemStack::new(Items::SILICON, 3),
            ];
            config.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::PowerNode(config));
        }

        // Blocks.java:2498 — PowerNode
        {
            let id = registry.register(ContentType::Block, "surge-tower")?;
            let mut b = Block::new(id, "surge-tower");
            let mut config = PowerNode::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.configurable = true;
            b.ignore_resize_config = true;
            b.consumes_power = false;
            b.outputs_power = false;
            b.can_overdrive = false;
            b.swap_diagonal_placement = true;
            b.schematic_priority = -10;
            b.draw_disabled = false;
            b.env_enabled |= env::SPACE;
            b.destructible = true;
            b.delay_landing_config = true;
            b.draw_cached = true;
            b.update = false;
            b.size = 2;
            b.schematic_priority = -15;
            b.subclass = Some("PowerNode".into());
            config.max_nodes = 2;
            config.laser_range = 40.0;
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TITANIUM, 7),
                ItemStack::new(Items::LEAD, 10),
                ItemStack::new(Items::SILICON, 15),
                ItemStack::new(Items::SURGE_ALLOY, 15),
            ];
            config.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::PowerNode(config));
        }

        // Blocks.java:2506 — PowerDiode
        {
            let id = registry.register(ContentType::Block, "diode")?;
            let mut b = Block::new(id, "diode");
            let mut config = PowerDiode::default();
            config.apply(&mut b);
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.insulated = true;
            b.group = BlockGroup::Power;
            b.no_update_disabled = true;
            b.schematic_priority = 10;
            b.env_enabled |= env::SPACE;
            b.subclass = Some("PowerDiode".into());
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 10),
                ItemStack::new(Items::PLASTANIUM, 5),
                ItemStack::new(Items::METAGLASS, 10),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::PowerDiode(config));
        }

        // Blocks.java:2510 — Battery
        {
            let id = registry.register(ContentType::Block, "battery")?;
            let mut b = Block::new(id, "battery");
            let mut config = Battery::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.outputs_power = true;
            b.consumes_power = true;
            b.can_overdrive = false;
            b.flags = vec![BlockFlag::Battery];
            b.env_enabled |= env::SPACE;
            b.destructible = true;
            b.update = false;
            b.base_explosiveness = 1.0;
            b.subclass = Some("Battery".into());
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 5),
                ItemStack::new(Items::LEAD, 20),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(0.0, 4000.0, true)));
            config.init();
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Battery(config));
        }

        // Blocks.java:2516 — Battery
        {
            let id = registry.register(ContentType::Block, "battery-large")?;
            let mut b = Block::new(id, "battery-large");
            let mut config = Battery::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.outputs_power = true;
            b.consumes_power = true;
            b.can_overdrive = false;
            b.flags = vec![BlockFlag::Battery];
            b.env_enabled |= env::SPACE;
            b.destructible = true;
            b.update = false;
            b.size = 3;
            b.base_explosiveness = 5.0;
            b.subclass = Some("Battery".into());
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TITANIUM, 20),
                ItemStack::new(Items::LEAD, 50),
                ItemStack::new(Items::SILICON, 30),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(0.0, 50000.0, true)));
            config.init();
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Battery(config));
        }

        // Blocks.java:2523 — ConsumeGenerator
        {
            let id = registry.register(ContentType::Block, "combustion-generator")?;
            let mut b = Block::new(id, "combustion-generator");
            let mut config = ConsumeGenerator::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.ambient_sound = "loopSmelter".into();
            b.ambient_sound_volume = 0.03;
            b.subclass = Some("ConsumeGenerator".into());
            config.generator.power_production = 1.0;
            config.item_duration = 120.0;
            config.generate_effect = "generatespark".into();
            config.generator.explosion_shake = 1.0;
            config.generator.explosion_scorch_size = 1;
            config.generator.explosion_fireballs = 3;
            config
                .item_duration_multipliers
                .insert(Items::PYRATITE, 3.0);
            config.generator.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawWarmupRegion::default().into(),
            ]);
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 25),
                ItemStack::new(Items::LEAD, 15),
            ];
            b.add_consumer(Consumer::ItemFlammable(ConsumeItemFlammable::default()));
            config.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::ConsumeGenerator(config));
        }

        // Blocks.java:2543 — ThermalGenerator
        {
            let id = registry.register(ContentType::Block, "thermal-generator")?;
            let mut b = Block::new(id, "thermal-generator");
            let mut config = ThermalGenerator::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.no_update_disabled = true;
            b.size = 2;
            b.floating = true;
            b.ambient_sound = "loopHum".into();
            b.ambient_sound_volume = 0.06;
            b.subclass = Some("ThermalGenerator".into());
            config.generator.power_production = 1.8;
            config.generate_effect = "redgeneratespark".into();
            config.effect_chance = 0.011;
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 40),
                ItemStack::new(Items::GRAPHITE, 35),
                ItemStack::new(Items::LEAD, 50),
                ItemStack::new(Items::SILICON, 35),
                ItemStack::new(Items::METAGLASS, 40),
            ];
            config.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::ThermalGenerator(config));
        }

        // Blocks.java:2554 — ConsumeGenerator
        {
            let id = registry.register(ContentType::Block, "steam-generator")?;
            let mut b = Block::new(id, "steam-generator");
            let mut config = ConsumeGenerator::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.has_liquids = true;
            b.size = 2;
            b.ambient_sound = "loopSmelter".into();
            b.ambient_sound_volume = 0.06;
            b.subclass = Some("ConsumeGenerator".into());
            config.generator.power_production = 5.5;
            config.item_duration = 90.0;
            config.generate_effect = "generatespark".into();
            config.generator.explosion_shake = 1.0;
            config.generator.explosion_scorch_size = 2;
            config.generator.explosion_fireballs = 6;
            config
                .item_duration_multipliers
                .insert(Items::PYRATITE, 3.0);
            config.generator.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawWarmupRegion::default().into(),
                {
                    let mut draw = DrawRegion::new("-turbine");
                    draw.rotate_speed = 2.0;
                    draw.into()
                },
                {
                    let mut draw = DrawRegion::new("-turbine");
                    draw.rotate_speed = -2.0;
                    draw.rotation = 45.0;
                    draw.into()
                },
                DrawRegion::new("-cap").into(),
                DrawLiquidRegion::default().into(),
            ]);
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 35),
                ItemStack::new(Items::GRAPHITE, 25),
                ItemStack::new(Items::LEAD, 40),
                ItemStack::new(Items::SILICON, 30),
            ];
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(Liquids::WATER, 0.1)));
            b.add_consumer(Consumer::ItemFlammable(ConsumeItemFlammable::default()));
            config.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::ConsumeGenerator(config));
        }

        // Blocks.java:2589 — ConsumeGenerator
        {
            let id = registry.register(ContentType::Block, "differential-generator")?;
            let mut b = Block::new(id, "differential-generator");
            let mut config = ConsumeGenerator::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.has_liquids = true;
            b.has_items = true;
            b.size = 3;
            b.ambient_sound = "loopDifferential".into();
            b.ambient_sound_volume = 0.12;
            b.subclass = Some("ConsumeGenerator".into());
            config.generator.power_production = 18.0;
            config.item_duration = 220.0;
            config.generate_effect = "generatespark".into();
            config.generator.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawWarmupRegion::default().into(),
                DrawLiquidRegion::default().into(),
            ]);
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 70),
                ItemStack::new(Items::TITANIUM, 50),
                ItemStack::new(Items::LEAD, 100),
                ItemStack::new(Items::SILICON, 65),
                ItemStack::new(Items::METAGLASS, 50),
            ];
            b.add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                Items::PYRATITE,
                1,
            )])));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::CRYOFLUID,
                0.1,
            )));
            config.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::ConsumeGenerator(config));
        }

        // Blocks.java:2606 — ConsumeGenerator
        {
            let id = registry.register(ContentType::Block, "rtg-generator")?;
            let mut b = Block::new(id, "rtg-generator");
            let mut config = ConsumeGenerator::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.size = 2;
            b.env_enabled = env::ANY;
            b.subclass = Some("ConsumeGenerator".into());
            config.generator.power_production = 4.5;
            config.item_duration = 60.0 * 14.0;
            config.generate_effect = "generatespark".into();
            config
                .item_duration_multipliers
                .insert(Items::PHASE_FABRIC, 210.0 / 14.0);
            config.generator.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawWarmupRegion::default().into(),
            ]);
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 100),
                ItemStack::new(Items::SILICON, 75),
                ItemStack::new(Items::PHASE_FABRIC, 25),
                ItemStack::new(Items::PLASTANIUM, 75),
                ItemStack::new(Items::THORIUM, 50),
            ];
            b.add_consumer(Consumer::ItemRadioactive(ConsumeItemRadioactive::default()));
            config.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::ConsumeGenerator(config));
        }

        // Blocks.java:2619 — SolarGenerator
        {
            let id = registry.register(ContentType::Block, "solar-panel")?;
            let mut b = Block::new(id, "solar-panel");
            let mut config = SolarGenerator::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.flags = vec![];
            b.env_enabled = env::ANY;
            b.subclass = Some("SolarGenerator".into());
            config.generator.power_production = 0.12;
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 10),
                ItemStack::new(Items::SILICON, 8),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::SolarGenerator(config));
        }

        // Blocks.java:2624 — SolarGenerator
        {
            let id = registry.register(ContentType::Block, "solar-panel-large")?;
            let mut b = Block::new(id, "solar-panel-large");
            let mut config = SolarGenerator::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.flags = vec![];
            b.env_enabled = env::ANY;
            b.size = 3;
            b.subclass = Some("SolarGenerator".into());
            config.generator.power_production = 1.6;
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 60),
                ItemStack::new(Items::SILICON, 70),
                ItemStack::new(Items::PHASE_FABRIC, 15),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::SolarGenerator(config));
        }

        // Blocks.java:2630 — NuclearReactor
        {
            let id = registry.register(ContentType::Block, "thorium-reactor")?;
            let mut b = Block::new(id, "thorium-reactor");
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.item_capacity = 30;
            b.liquid_capacity = 30.0;
            b.has_items = true;
            b.has_liquids = true;
            b.rebuildable = false;
            b.emit_light = true;
            b.flags = vec![BlockFlag::Reactor, BlockFlag::Generator];
            b.schematic_priority = -5;
            b.env_enabled = env::ANY;
            b.ambient_sound = "loopThoriumReactor".into();
            b.ambient_sound_volume = 0.11;
            b.size = 3;
            b.health = 1400;
            b.subclass = Some("NuclearReactor".into());
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 300),
                ItemStack::new(Items::SILICON, 200),
                ItemStack::new(Items::GRAPHITE, 150),
                ItemStack::new(Items::THORIUM, 150),
                ItemStack::new(Items::METAGLASS, 50),
            ];
            b.add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                Items::THORIUM,
                1,
            )])));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2650 — ImpactReactor
        {
            let id = registry.register(ContentType::Block, "impact-reactor")?;
            let mut b = Block::new(id, "impact-reactor");
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.has_power = true;
            b.has_liquids = true;
            b.liquid_capacity = 30.0;
            b.has_items = true;
            b.outputs_power = true;
            b.consumes_power = true;
            b.flags = vec![BlockFlag::Reactor, BlockFlag::Generator];
            b.light_radius = 115.0;
            b.emit_light = true;
            b.env_enabled = env::ANY;
            b.size = 4;
            b.health = 900;
            b.ambient_sound = "loopPulse".into();
            b.ambient_sound_volume = 0.08;
            b.liquid_capacity = 80.0;
            b.subclass = Some("ImpactReactor".into());
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 500),
                ItemStack::new(Items::SILICON, 300),
                ItemStack::new(Items::GRAPHITE, 400),
                ItemStack::new(Items::THORIUM, 100),
                ItemStack::new(Items::SURGE_ALLOY, 250),
                ItemStack::new(Items::METAGLASS, 250),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(25.0, 0.0, false)));
            b.add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                Items::BLAST_COMPOUND,
                1,
            )])));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::CRYOFLUID,
                0.25,
            )));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2667 — BeamNode
        {
            let id = registry.register(ContentType::Block, "beam-node")?;
            let mut b = Block::new(id, "beam-node");
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = false;
            b.draw_disabled = false;
            b.env_enabled |= env::SPACE;
            b.allow_diagonal = false;
            b.under_bullets = true;
            b.consumes_power = true;
            b.outputs_power = true;
            b.health = 90;
            b.fog_radius = 1;
            b.research_cost = Some(vec![ItemStack::new(Items::BERYLLIUM, 5)]);
            b.crush_fragile = true;
            b.subclass = Some("BeamNode".into());
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![ItemStack::new(Items::BERYLLIUM, 8)];
            b.add_consumer(Consumer::Power(ConsumePower::new(0.0, 1000.0, true)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2679 — BeamNode
        {
            let id = registry.register(ContentType::Block, "beam-tower")?;
            let mut b = Block::new(id, "beam-tower");
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = false;
            b.draw_disabled = false;
            b.env_enabled |= env::SPACE;
            b.allow_diagonal = false;
            b.under_bullets = true;
            b.size = 3;
            b.consumes_power = true;
            b.outputs_power = true;
            b.scaled_health = 90.0;
            b.fog_radius = 2;
            b.subclass = Some("BeamNode".into());
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::BERYLLIUM, 30),
                ItemStack::new(Items::OXIDE, 10),
                ItemStack::new(Items::SILICON, 10),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(0.0, 40000.0, true)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2690 — LongPowerNode
        {
            let id = registry.register(ContentType::Block, "beam-link")?;
            let mut b = Block::new(id, "beam-link");
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.configurable = true;
            b.ignore_resize_config = true;
            b.consumes_power = false;
            b.outputs_power = false;
            b.can_overdrive = false;
            b.swap_diagonal_placement = true;
            b.schematic_priority = -10;
            b.draw_disabled = false;
            b.env_enabled |= env::SPACE;
            b.destructible = true;
            b.delay_landing_config = true;
            b.draw_cached = true;
            b.update = false;
            b.size = 3;
            b.scaled_health = 130.0;
            b.subclass = Some("LongPowerNode".into());
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::BERYLLIUM, 250),
                ItemStack::new(Items::SILICON, 250),
                ItemStack::new(Items::OXIDE, 150),
                ItemStack::new(Items::CARBIDE, 75),
                ItemStack::new(Items::SURGE_ALLOY, 75),
                ItemStack::new(Items::PHASE_FABRIC, 75),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2704 — ThermalGenerator
        {
            let id = registry.register(ContentType::Block, "turbine-condenser")?;
            let mut b = Block::new(id, "turbine-condenser");
            let mut config = ThermalGenerator::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.no_update_disabled = true;
            b.group = BlockGroup::Liquids;
            b.size = 3;
            b.ambient_sound = "loopHum".into();
            b.ambient_sound_volume = 0.06;
            b.has_liquids = true;
            b.liquid_capacity = 20.0;
            b.fog_radius = 3;
            b.research_cost = Some(vec![ItemStack::new(Items::BERYLLIUM, 15)]);
            b.subclass = Some("ThermalGenerator".into());
            config.attribute = Attribute::STEAM;
            config.display_efficiency_scale = 1.0 / 9.0;
            config.min_efficiency = 9.0 - 0.0001;
            config.generator.power_production = 3.0 / 9.0;
            config.display_efficiency = false;
            config.generate_effect = "turbinegenerate".into();
            config.effect_chance = 0.04;
            config.generator.drawer = Drawer::multi(vec![DrawDefault::default().into(), {
                let mut draw = DrawBlurSpin::new("-rotator", 0.6 * 9.0);
                draw.blur_thresh = 0.01;
                draw.into()
            }]);
            config.output_liquid = Some(LiquidStack::new(Liquids::WATER, 5.0 / 60.0 / 9.0));
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![ItemStack::new(Items::BERYLLIUM, 60)];
            config.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::ThermalGenerator(config));
        }

        // Blocks.java:2729 — ConsumeGenerator
        {
            let id = registry.register(ContentType::Block, "chemical-combustion-chamber")?;
            let mut b = Block::new(id, "chemical-combustion-chamber");
            let mut config = ConsumeGenerator::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.research_cost = Some(vec![
                ItemStack::new(Items::GRAPHITE, 2000),
                ItemStack::new(Items::TUNGSTEN, 1000),
                ItemStack::new(Items::OXIDE, 10),
                ItemStack::new(Items::SILICON, 1500),
            ]);
            b.size = 3;
            b.liquid_capacity = 20.0 * 5.0;
            b.ambient_sound = "loopSmelter".into();
            b.ambient_sound_volume = 0.06;
            b.subclass = Some("ConsumeGenerator".into());
            config.generator.power_production = 550.0 / 60.0;
            config.generator.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                {
                    let mut draw = DrawPistons::default();
                    draw.sin_mag = 3.0;
                    draw.sin_scl = 5.0;
                    draw.into()
                },
                DrawRegion::new("-mid").into(),
                {
                    let mut draw = DrawLiquidTile::new(Liquids::ARKYCITE);
                    draw.padding = 37.0 / 4.0;
                    draw.into()
                },
                DrawDefault::default().into(),
                {
                    let mut draw = DrawGlowRegion::default();
                    draw.alpha = 1.0;
                    draw.glow_scale = 5.0;
                    draw.color = Color::rgba8888(0xc967b099);
                    draw.into()
                },
            ]);
            config.generate_effect = "none".into();
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 40),
                ItemStack::new(Items::TUNGSTEN, 20),
                ItemStack::new(Items::OXIDE, 40),
                ItemStack::new(Items::SILICON, 30),
            ];
            b.add_consumer(Consumer::Liquids(ConsumeLiquids::new(vec![
                LiquidStack::new(Liquids::OZONE, 2.0 / 60.0),
                LiquidStack::new(Liquids::ARKYCITE, 40.0 / 60.0),
            ])));
            config.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::ConsumeGenerator(config));
        }

        // Blocks.java:2751 — ConsumeGenerator
        {
            let id = registry.register(ContentType::Block, "pyrolysis-generator")?;
            let mut b = Block::new(id, "pyrolysis-generator");
            let mut config = ConsumeGenerator::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.size = 3;
            b.liquid_capacity = 30.0 * 5.0;
            b.ambient_sound = "loopSmelter".into();
            b.ambient_sound_volume = 0.06;
            b.research_cost_multiplier = 0.4;
            b.subclass = Some("ConsumeGenerator".into());
            config.generator.power_production = 1400.0 / 60.0;
            config.generator.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                {
                    let mut draw = DrawPistons::default();
                    draw.sin_mag = 2.75;
                    draw.sin_scl = 5.0;
                    draw.sides = 8;
                    draw.side_offset = 3.1415927 / 2.0;
                    draw.into()
                },
                DrawRegion::new("-mid").into(),
                {
                    let mut draw = DrawLiquidTile::new(Liquids::ARKYCITE);
                    draw.padding = 38.0 / 4.0;
                    draw.into()
                },
                DrawDefault::default().into(),
                {
                    let mut draw = DrawGlowRegion::default();
                    draw.alpha = 1.0;
                    draw.glow_scale = 5.0;
                    draw.color = Pal::SLAG_ORANGE;
                    draw.into()
                },
            ]);
            config.output_liquid = Some(LiquidStack::new(Liquids::WATER, 20.0 / 60.0));
            config.generate_effect = "none".into();
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 100),
                ItemStack::new(Items::CARBIDE, 60),
                ItemStack::new(Items::OXIDE, 60),
                ItemStack::new(Items::SILICON, 100),
            ];
            b.add_consumer(Consumer::Liquids(ConsumeLiquids::new(vec![
                LiquidStack::new(Liquids::SLAG, 20.0 / 60.0),
                LiquidStack::new(Liquids::ARKYCITE, 40.0 / 60.0),
            ])));
            config.init(&mut b);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::ConsumeGenerator(config));
        }

        // Blocks.java:2781 — VariableReactor
        {
            let id = registry.register(ContentType::Block, "flux-reactor")?;
            let mut b = Block::new(id, "flux-reactor");
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.rebuildable = false;
            b.liquid_capacity = 30.0;
            b.ambient_sound = "loopFlux".into();
            b.ambient_sound_volume = 0.15;
            b.size = 5;
            b.subclass = Some("VariableReactor".into());
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 240),
                ItemStack::new(Items::CARBIDE, 60),
                ItemStack::new(Items::OXIDE, 80),
                ItemStack::new(Items::SILICON, 480),
                ItemStack::new(Items::SURGE_ALLOY, 120),
            ];
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::CYANOGEN,
                9.0 / 60.0,
            )));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2817 — HeaterGenerator
        {
            let id = registry.register(ContentType::Block, "neoplasia-reactor")?;
            let mut b = Block::new(id, "neoplasia-reactor");
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.consumes_power = false;
            b.outputs_power = true;
            b.sync = true;
            b.base_explosiveness = 5.0;
            b.flags = vec![BlockFlag::Generator];
            b.rotate_draw = false;
            b.rotate = true;
            b.can_overdrive = false;
            b.draw_arrow = true;
            b.size = 5;
            b.liquid_capacity = 80.0;
            b.item_capacity = 10;
            b.ambient_sound = "loopBio".into();
            b.ambient_sound_volume = 0.2;
            b.subclass = Some("HeaterGenerator".into());
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 750),
                ItemStack::new(Items::CARBIDE, 300),
                ItemStack::new(Items::OXIDE, 150),
                ItemStack::new(Items::SILICON, 500),
                ItemStack::new(Items::PHASE_FABRIC, 150),
                ItemStack::new(Items::SURGE_ALLOY, 200),
            ];
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::ARKYCITE,
                80.0 / 60.0,
            )));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::WATER,
                10.0 / 60.0,
            )));
            b.add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                Items::PHASE_FABRIC,
                1,
            )])));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:2884 — Drill
        {
            let id = registry.register(ContentType::Block, "mechanical-drill")?;
            let mut config = Drill::new(id, "mechanical-drill");
            config.block.update = true;
            config.block.solid = true;
            config.block.group = BlockGroup::Drills;
            config.block.has_liquids = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopDrill".into();
            config.block.ambient_sound_volume = 0.019;
            config.block.env_enabled |= env::SPACE;
            config.block.flags = vec![BlockFlag::Drill];
            config.block.size = 2;
            config.block.env_enabled ^= env::SPACE;
            config.block.research_cost = Some(vec![ItemStack::new(Items::COPPER, 10)]);
            config.block.subclass = Some("Drill".into());
            config.tier = 2;
            config.drill_time = 600.0;
            config.block.category = Category::Production;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![ItemStack::new(Items::COPPER, 12)];
            {
                let mut c = ConsumeLiquid::new(Liquids::WATER, 0.05);
                c.base = c.base.boost();
                config.block.add_consumer(Consumer::Liquid(c));
            }
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production.blocks.insert(id, ProductionBlock::Drill(config));
        }

        // Blocks.java:2896 — Drill
        {
            let id = registry.register(ContentType::Block, "pneumatic-drill")?;
            let mut config = Drill::new(id, "pneumatic-drill");
            config.block.update = true;
            config.block.solid = true;
            config.block.group = BlockGroup::Drills;
            config.block.has_liquids = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopDrill".into();
            config.block.ambient_sound_volume = 0.019;
            config.block.env_enabled |= env::SPACE;
            config.block.flags = vec![BlockFlag::Drill];
            config.block.size = 2;
            config.block.subclass = Some("Drill".into());
            config.tier = 3;
            config.drill_time = 400.0;
            config.block.category = Category::Production;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::COPPER, 18),
                ItemStack::new(Items::GRAPHITE, 10),
            ];
            {
                let mut c = ConsumeLiquid::new(Liquids::WATER, 3.5 / 60.0);
                c.base = c.base.boost();
                config.block.add_consumer(Consumer::Liquid(c));
            }
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production.blocks.insert(id, ProductionBlock::Drill(config));
        }

        // Blocks.java:2905 — Drill
        {
            let id = registry.register(ContentType::Block, "laser-drill")?;
            let mut config = Drill::new(id, "laser-drill");
            config.block.update = true;
            config.block.solid = true;
            config.block.group = BlockGroup::Drills;
            config.block.has_liquids = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopDrill".into();
            config.block.ambient_sound_volume = 0.019;
            config.block.env_enabled |= env::SPACE;
            config.block.flags = vec![BlockFlag::Drill];
            config.block.size = 3;
            config.block.has_power = true;
            config.block.subclass = Some("Drill".into());
            config.drill_time = 280.0;
            config.tier = 4;
            config.update_effect = "pulverizeMedium".into();
            config.drill_effect = "mineBig".into();
            config.block.category = Category::Production;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::COPPER, 35),
                ItemStack::new(Items::GRAPHITE, 30),
                ItemStack::new(Items::SILICON, 30),
                ItemStack::new(Items::TITANIUM, 20),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(1.10, 0.0, false)));
            {
                let mut c = ConsumeLiquid::new(Liquids::WATER, 0.08);
                c.base = c.base.boost();
                config.block.add_consumer(Consumer::Liquid(c));
            }
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production.blocks.insert(id, ProductionBlock::Drill(config));
        }

        // Blocks.java:2918 — Drill
        {
            let id = registry.register(ContentType::Block, "blast-drill")?;
            let mut config = Drill::new(id, "blast-drill");
            config.block.update = true;
            config.block.solid = true;
            config.block.group = BlockGroup::Drills;
            config.block.has_liquids = true;
            config.block.has_items = true;
            config.block.ambient_sound = "loopDrill".into();
            config.block.ambient_sound_volume = 0.019;
            config.block.env_enabled |= env::SPACE;
            config.block.flags = vec![BlockFlag::Drill];
            config.block.size = 4;
            config.block.has_power = true;
            config.block.item_capacity = 20;
            config.block.subclass = Some("Drill".into());
            config.drill_time = 280.0;
            config.draw_rim = true;
            config.tier = 5;
            config.update_effect = "pulverizeRed".into();
            config.update_effect_chance = 0.03;
            config.drill_effect = "mineHuge".into();
            config.rotate_speed = 6.0;
            config.warmup_speed = 0.01;
            config.liquid_boost_intensity = 1.8;
            config.block.category = Category::Production;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::COPPER, 65),
                ItemStack::new(Items::SILICON, 60),
                ItemStack::new(Items::TITANIUM, 50),
                ItemStack::new(Items::THORIUM, 75),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(3.0, 0.0, false)));
            {
                let mut c = ConsumeLiquid::new(Liquids::WATER, 0.1);
                c.base = c.base.boost();
                config.block.add_consumer(Consumer::Liquid(c));
            }
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production.blocks.insert(id, ProductionBlock::Drill(config));
        }

        // Blocks.java:2939 — SolidPump
        {
            let id = registry.register(ContentType::Block, "water-extractor")?;
            let mut config = SolidPump::new(id, "water-extractor", Liquids::WATER);
            config.pump.block.update = true;
            config.pump.block.solid = true;
            config.pump.block.has_liquids = true;
            config.pump.block.group = BlockGroup::Liquids;
            config.pump.block.outputs_liquid = true;
            config.pump.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.pump.block.group = BlockGroup::Liquids;
            config.pump.block.floating = true;
            config.pump.block.env_enabled = env::TERRESTRIAL;
            config.pump.block.has_power = true;
            config.pump.block.env_enabled = env::TERRESTRIAL;
            config.pump.block.size = 2;
            config.pump.block.liquid_capacity = 40.0;
            config.pump.block.env_required |= env::GROUND_WATER;
            config.pump.block.subclass = Some("SolidPump".into());
            config.result = Liquids::WATER;
            config.pump.pump_amount = 0.11;
            config.rotate_speed = 1.4;
            config.attribute = Some(Attribute::WATER);
            config.pump.block.category = Category::Production;
            config.pump.block.build_visibility = BuildVisibility::Shown;
            config.pump.block.requirements = vec![
                ItemStack::new(Items::METAGLASS, 30),
                ItemStack::new(Items::GRAPHITE, 30),
                ItemStack::new(Items::LEAD, 30),
                ItemStack::new(Items::COPPER, 30),
            ];
            config
                .pump
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(1.5, 0.0, false)));
            initialize(&mut config.pump.block, items, liquids);
            all.push(config.pump.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::SolidPump(config));
        }

        // Blocks.java:2952 — AttributeCrafter
        {
            let id = registry.register(ContentType::Block, "cultivator")?;
            let mut config = AttributeCrafter::new(GenericCrafter::new(id, "cultivator"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.size = 2;
            config.crafter.block.has_liquids = true;
            config.crafter.block.has_power = true;
            config.crafter.block.has_items = true;
            config.crafter.block.liquid_capacity = 80.0;
            config.crafter.block.env_required |= env::SPORES;
            config.crafter.block.ambient_sound = "loopCultivator".into();
            config.crafter.block.ambient_sound_volume = 0.075;
            config.crafter.block.subclass = Some("AttributeCrafter".into());
            config.crafter.output_items = Some(vec![ItemStack::new(Items::SPORE_POD, 1)]);
            config.crafter.craft_time = 100.0;
            config.crafter.craft_effect = "none".into();
            config.attribute = Attribute::SPORES;
            config.crafter.legacy_read_warmup = true;
            config.crafter.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                DrawLiquidTile::new(Liquids::WATER).into(),
                DrawDefault::default().into(),
                DrawCultivator::default().into(),
                DrawRegion::new("-top").into(),
            ]);
            config.max_boost = 2.0;
            config.crafter.block.category = Category::Production;
            config.crafter.block.build_visibility = BuildVisibility::Shown;
            config.crafter.block.requirements = vec![
                ItemStack::new(Items::COPPER, 25),
                ItemStack::new(Items::LEAD, 25),
                ItemStack::new(Items::SILICON, 10),
            ];
            config
                .crafter
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(80.0 / 60.0, 0.0, false)));
            config
                .crafter
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::WATER,
                    18.0 / 60.0,
                )));
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::AttributeCrafter(config));
        }

        // Blocks.java:2983 — Fracker
        {
            let id = registry.register(ContentType::Block, "oil-extractor")?;
            let mut config = Fracker::new(SolidPump::new(id, "oil-extractor", Liquids::WATER));
            config.pump.pump.block.update = true;
            config.pump.pump.block.solid = true;
            config.pump.pump.block.has_liquids = true;
            config.pump.pump.block.group = BlockGroup::Liquids;
            config.pump.pump.block.outputs_liquid = true;
            config.pump.pump.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.pump.pump.block.group = BlockGroup::Liquids;
            config.pump.pump.block.floating = true;
            config.pump.pump.block.env_enabled = env::TERRESTRIAL;
            config.pump.pump.block.has_power = true;
            config.pump.pump.block.env_enabled = env::TERRESTRIAL;
            config.pump.pump.block.has_items = true;
            config.pump.pump.block.ambient_sound = "loopDrill".into();
            config.pump.pump.block.ambient_sound_volume = 0.03;
            config.pump.pump.block.env_required |= env::GROUND_OIL;
            config.pump.pump.block.size = 3;
            config.pump.pump.block.liquid_capacity = 40.0;
            config.pump.pump.block.subclass = Some("Fracker".into());
            config.pump.result = Liquids::OIL;
            config.pump.update_effect = "pulverize".into();
            config.pump.update_effect_chance = 0.05;
            config.pump.pump.pump_amount = 0.25;
            config.pump.attribute = Some(Attribute::OIL);
            config.pump.base_efficiency = 0.0;
            config.item_use_time = 60.0;
            config.pump.pump.block.category = Category::Production;
            config.pump.pump.block.build_visibility = BuildVisibility::Shown;
            config.pump.pump.block.requirements = vec![
                ItemStack::new(Items::COPPER, 150),
                ItemStack::new(Items::GRAPHITE, 175),
                ItemStack::new(Items::LEAD, 115),
                ItemStack::new(Items::THORIUM, 115),
                ItemStack::new(Items::SILICON, 75),
            ];
            config
                .pump
                .pump
                .block
                .add_consumer(Consumer::Items(ConsumeItems::new(vec![ItemStack::new(
                    Items::SAND,
                    1,
                )])));
            config
                .pump
                .pump
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(3.0, 0.0, false)));
            config
                .pump
                .pump
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(Liquids::WATER, 0.15)));
            initialize(&mut config.pump.pump.block, items, liquids);
            all.push(config.pump.pump.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::Fracker(config));
        }

        // Blocks.java:3000 — AttributeCrafter
        {
            let id = registry.register(ContentType::Block, "vent-condenser")?;
            let mut config = AttributeCrafter::new(GenericCrafter::new(id, "vent-condenser"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.group = BlockGroup::Liquids;
            config.crafter.block.size = 3;
            config.crafter.block.ambient_sound = "loopHum".into();
            config.crafter.block.ambient_sound_volume = 0.06;
            config.crafter.block.has_liquids = true;
            config.crafter.block.item_capacity = 0;
            config.crafter.block.liquid_capacity = 60.0;
            config.crafter.block.subclass = Some("AttributeCrafter".into());
            config.attribute = Attribute::STEAM;
            config.min_efficiency = 9.0 - 0.0001;
            config.base_efficiency = 0.0;
            config.display_efficiency = false;
            config.crafter.craft_effect = "turbinegenerate".into();
            config.crafter.drawer = Drawer::multi(vec![
                DrawRegion::new("-bottom").into(),
                DrawBlurSpin::new("-rotator", 6.0).into(),
                DrawRegion::new("-mid").into(),
                {
                    let mut draw = DrawLiquidTile::new(Liquids::WATER);
                    draw.padding = 38.0 / 4.0;
                    draw.into()
                },
                DrawDefault::default().into(),
            ]);
            config.crafter.craft_time = 120.0;
            config.boost_scale = 1.0 / 9.0;
            config.crafter.output_liquids =
                Some(vec![LiquidStack::new(Liquids::WATER, 30.0 / 60.0)]);
            config.crafter.block.category = Category::Production;
            config.crafter.block.build_visibility = BuildVisibility::Shown;
            config.crafter.block.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 20),
                ItemStack::new(Items::BERYLLIUM, 60),
            ];
            config
                .crafter
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.5, 0.0, false)));
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::AttributeCrafter(config));
        }

        // Blocks.java:3021 — WallCrafter
        {
            let id = registry.register(ContentType::Block, "cliff-crusher")?;
            let mut config = WallCrafter::new(id, "cliff-crusher", Items::SAND);
            config.block.has_items = true;
            config.block.rotate = true;
            config.block.update = true;
            config.block.solid = true;
            config.block.ignore_line_rotation = true;
            config.block.region_rotated1 = 1;
            config.block.env_enabled |= env::SPACE;
            config.block.flags = vec![BlockFlag::Drill];
            config.block.size = 2;
            config.block.fog_radius = 2;
            config.block.research_cost = Some(vec![
                ItemStack::new(Items::BERYLLIUM, 100),
                ItemStack::new(Items::GRAPHITE, 40),
            ]);
            config.block.ambient_sound = "loopDrill".into();
            config.block.ambient_sound_volume = 0.04;
            config.block.subclass = Some("WallCrafter".into());
            config.drill_time = 110.0;
            config.attribute = Attribute::SAND;
            config.output = Items::SAND;
            config.block.category = Category::Production;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 25),
                ItemStack::new(Items::BERYLLIUM, 20),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(11.0 / 60.0, 0.0, false)));
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::WallCrafter(config));
        }

        // Blocks.java:3035 — WallCrafter
        {
            let id = registry.register(ContentType::Block, "large-cliff-crusher")?;
            let mut config = WallCrafter::new(id, "large-cliff-crusher", Items::SAND);
            config.block.has_items = true;
            config.block.rotate = true;
            config.block.update = true;
            config.block.solid = true;
            config.block.ignore_line_rotation = true;
            config.block.region_rotated1 = 1;
            config.block.env_enabled |= env::SPACE;
            config.block.flags = vec![BlockFlag::Drill];
            config.block.size = 3;
            config.block.fog_radius = 3;
            config.block.ambient_sound = "loopDrill".into();
            config.block.ambient_sound_volume = 0.08;
            config.block.item_capacity = 20;
            config.block.subclass = Some("WallCrafter".into());
            config.drill_time = 48.0;
            config.attribute = Attribute::SAND;
            config.output = Items::SAND;
            {
                let mut c = ConsumeItems::new(vec![ItemStack::new(Items::GRAPHITE, 1)]);
                c.base = c.base.boost();
                config.item_consumer = Some(Consumer::Items(c.clone()));
                config.block.add_consumer(Consumer::Items(c));
            }
            config.boost_item_use_time = 60.0 / 0.75;
            config.block.category = Category::Production;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::SILICON, 80),
                ItemStack::new(Items::SURGE_ALLOY, 15),
                ItemStack::new(Items::BERYLLIUM, 100),
                ItemStack::new(Items::TUNGSTEN, 50),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(1.0, 0.0, false)));
            config
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::HYDROGEN,
                    1.0 / 60.0,
                )));
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::WallCrafter(config));
        }

        // Blocks.java:3057 — BeamDrill
        {
            let id = registry.register(ContentType::Block, "plasma-bore")?;
            let mut config = BeamDrill::new(id, "plasma-bore");
            config.block.has_items = true;
            config.block.rotate = true;
            config.block.update = true;
            config.block.solid = true;
            config.block.draw_arrow = false;
            config.block.region_rotated1 = 1;
            config.block.ignore_line_rotation = true;
            config.block.ambient_sound_volume = 0.05;
            config.block.ambient_sound = "loopMineBeam".into();
            config.block.env_enabled |= env::SPACE;
            config.block.flags = vec![BlockFlag::Drill];
            config.block.size = 2;
            config.block.fog_radius = 3;
            config.block.research_cost = Some(vec![ItemStack::new(Items::BERYLLIUM, 10)]);
            config.block.subclass = Some("BeamDrill".into());
            config.drill_time = 160.0;
            config.tier = 3;
            config.range = 5;
            config.block.category = Category::Production;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![ItemStack::new(Items::BERYLLIUM, 40)];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.15, 0.0, false)));
            {
                let mut c = ConsumeLiquid::new(Liquids::HYDROGEN, 0.25 / 60.0);
                c.base = c.base.boost();
                config.block.add_consumer(Consumer::Liquid(c));
            }
            config.block.clip_size = config
                .block
                .clip_size
                .max(config.block.size as f32 * 8.0 + (config.range + 2) as f32 * 8.0 * 2.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::BeamDrill(config));
        }

        // Blocks.java:3071 — BeamDrill
        {
            let id = registry.register(ContentType::Block, "large-plasma-bore")?;
            let mut config = BeamDrill::new(id, "large-plasma-bore");
            config.block.has_items = true;
            config.block.rotate = true;
            config.block.update = true;
            config.block.solid = true;
            config.block.draw_arrow = false;
            config.block.region_rotated1 = 1;
            config.block.ignore_line_rotation = true;
            config.block.ambient_sound_volume = 0.05;
            config.block.ambient_sound = "loopMineBeam".into();
            config.block.env_enabled |= env::SPACE;
            config.block.flags = vec![BlockFlag::Drill];
            config.block.size = 3;
            config.block.fog_radius = 4;
            config.block.item_capacity = 20;
            config.block.research_cost = Some(vec![
                ItemStack::new(Items::SILICON, 1500),
                ItemStack::new(Items::OXIDE, 200),
                ItemStack::new(Items::BERYLLIUM, 3000),
                ItemStack::new(Items::TUNGSTEN, 1200),
            ]);
            config.block.subclass = Some("BeamDrill".into());
            config.drill_time = 100.0;
            config.tier = 5;
            config.range = 6;
            config.laser_width = 0.7;
            config.block.category = Category::Production;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::SILICON, 100),
                ItemStack::new(Items::OXIDE, 25),
                ItemStack::new(Items::BERYLLIUM, 100),
                ItemStack::new(Items::TUNGSTEN, 70),
            ];
            config
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(0.8, 0.0, false)));
            config
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::HYDROGEN,
                    0.5 / 60.0,
                )));
            {
                let mut c = ConsumeLiquid::new(Liquids::NITROGEN, 3.0 / 60.0);
                c.base = c.base.boost();
                config.block.add_consumer(Consumer::Liquid(c));
            }
            config.block.clip_size = config
                .block
                .clip_size
                .max(config.block.size as f32 * 8.0 + (config.range + 2) as f32 * 8.0 * 2.0);
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::BeamDrill(config));
        }

        // Blocks.java:3089 — BurstDrill
        {
            let id = registry.register(ContentType::Block, "impact-drill")?;
            let mut config = BurstDrill::new(Drill::new(id, "impact-drill"));
            config.drill.block.update = true;
            config.drill.block.solid = true;
            config.drill.block.group = BlockGroup::Drills;
            config.drill.block.has_liquids = true;
            config.drill.block.has_items = true;
            config.drill.block.ambient_sound = "loopDrill".into();
            config.drill.block.ambient_sound_volume = 0.019;
            config.drill.block.env_enabled |= env::SPACE;
            config.drill.block.flags = vec![BlockFlag::Drill];
            config.drill.block.ambient_sound_volume = 0.18;
            config.drill.block.ambient_sound = "drillCharge".into();
            config.drill.block.size = 4;
            config.drill.block.has_power = true;
            config.drill.block.item_capacity = 40;
            config.drill.block.research_cost_multiplier = 0.5;
            config.drill.block.fog_radius = 4;
            config.drill.block.subclass = Some("BurstDrill".into());
            config.drill.drill_time = 60.0 * 12.0;
            config.drill.tier = 6;
            config.shake = 4.0;
            config.drill.blocked_items = vec![Items::THORIUM];
            config.drill.drill_multipliers.insert(Items::BERYLLIUM, 2.0);
            config.drill.liquid_boost_intensity = 1.75;
            config.drill.block.category = Category::Production;
            config.drill.block.build_visibility = BuildVisibility::Shown;
            config.drill.block.requirements = vec![
                ItemStack::new(Items::SILICON, 70),
                ItemStack::new(Items::BERYLLIUM, 90),
                ItemStack::new(Items::GRAPHITE, 60),
            ];
            config
                .drill
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(160.0 / 60.0, 0.0, false)));
            config
                .drill
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::WATER,
                    10.0 / 60.0,
                )));
            {
                let mut c = ConsumeLiquid::new(Liquids::OZONE, 3.0 / 60.0);
                c.base = c.base.boost();
                config.drill.block.add_consumer(Consumer::Liquid(c));
            }
            config.drill.init();
            initialize(&mut config.drill.block, items, liquids);
            all.push(config.drill.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::BurstDrill(config));
        }

        // Blocks.java:3112 — BurstDrill
        {
            let id = registry.register(ContentType::Block, "eruption-drill")?;
            let mut config = BurstDrill::new(Drill::new(id, "eruption-drill"));
            config.drill.block.update = true;
            config.drill.block.solid = true;
            config.drill.block.group = BlockGroup::Drills;
            config.drill.block.has_liquids = true;
            config.drill.block.has_items = true;
            config.drill.block.ambient_sound = "loopDrill".into();
            config.drill.block.ambient_sound_volume = 0.019;
            config.drill.block.env_enabled |= env::SPACE;
            config.drill.block.flags = vec![BlockFlag::Drill];
            config.drill.block.ambient_sound_volume = 0.18;
            config.drill.block.ambient_sound = "drillCharge".into();
            config.drill.block.size = 5;
            config.drill.block.has_power = true;
            config.drill.block.item_capacity = 60;
            config.drill.block.fog_radius = 5;
            config.drill.block.subclass = Some("BurstDrill".into());
            config.drill.drill_time = 281.25;
            config.drill.tier = 7;
            config.shake = 4.0;
            config.arrow_offset = 2.0;
            config.arrow_spacing = 5.0;
            config.arrows = 2;
            config.glow_color.a = 0.6;
            config.drill.drill_multipliers.insert(Items::BERYLLIUM, 2.0);
            config.drill.liquid_boost_intensity = 2.0;
            config.drill.block.category = Category::Production;
            config.drill.block.build_visibility = BuildVisibility::Shown;
            config.drill.block.requirements = vec![
                ItemStack::new(Items::SILICON, 300),
                ItemStack::new(Items::OXIDE, 20),
                ItemStack::new(Items::TUNGSTEN, 250),
                ItemStack::new(Items::THORIUM, 150),
            ];
            config
                .drill
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(6.0, 0.0, false)));
            config
                .drill
                .block
                .add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                    Liquids::HYDROGEN,
                    4.0 / 60.0,
                )));
            {
                let mut c = ConsumeLiquid::new(Liquids::CYANOGEN, 0.75 / 60.0);
                c.base = c.base.boost();
                config.drill.block.add_consumer(Consumer::Liquid(c));
            }
            config.drill.init();
            initialize(&mut config.drill.block, items, liquids);
            all.push(config.drill.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::BurstDrill(config));
        }

        // Blocks.java:3145 — CoreBlock
        {
            let id = registry.register(ContentType::Block, "core-shard")?;
            let mut b = Block::new(id, "core-shard");
            let mut config = CoreBlock::default();
            b.has_items = true;
            b.solid = true;
            b.update = false;
            b.sync = true;
            b.destructible = true;
            b.separate_item_capacity = true;
            b.group = BlockGroup::Transportation;
            b.flags = vec![BlockFlag::Storage];
            b.allow_resupply = true;
            b.env_enabled = env::ANY;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.solid = true;
            b.update = true;
            b.has_items = true;
            b.always_allow_deposit = true;
            b.flags = vec![BlockFlag::Core];
            b.unit_cap_modifier = 10;
            b.sync = false;
            b.draw_disabled = false;
            b.can_overdrive = false;
            b.commandable = true;
            b.env_enabled |= env::SPACE;
            b.draw_cached = false;
            b.draw_dynamic = true;
            b.allowed_in_payloads = false;
            b.replaceable = false;
            b.destroy_sound = "explosionCore".into();
            b.destroy_sound_volume = 1.6;
            b.always_unlocked = true;
            b.health = 1100;
            b.item_capacity = 4000;
            b.size = 3;
            b.build_cost_multiplier = 2.0;
            b.unit_cap_modifier = 8;
            b.subclass = Some("CoreBlock".into());
            config.is_first_tier = true;
            config.unit_type = UnitTypes::ALPHA;
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::CoreZoneOnly;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 1000),
                ItemStack::new(Items::LEAD, 800),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Core(config));
        }

        // Blocks.java:3159 — CoreBlock
        {
            let id = registry.register(ContentType::Block, "core-foundation")?;
            let mut b = Block::new(id, "core-foundation");
            let mut config = CoreBlock::default();
            b.has_items = true;
            b.solid = true;
            b.update = false;
            b.sync = true;
            b.destructible = true;
            b.separate_item_capacity = true;
            b.group = BlockGroup::Transportation;
            b.flags = vec![BlockFlag::Storage];
            b.allow_resupply = true;
            b.env_enabled = env::ANY;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.solid = true;
            b.update = true;
            b.has_items = true;
            b.always_allow_deposit = true;
            b.flags = vec![BlockFlag::Core];
            b.unit_cap_modifier = 10;
            b.sync = false;
            b.draw_disabled = false;
            b.can_overdrive = false;
            b.commandable = true;
            b.env_enabled |= env::SPACE;
            b.draw_cached = false;
            b.draw_dynamic = true;
            b.allowed_in_payloads = false;
            b.replaceable = false;
            b.destroy_sound = "explosionCore".into();
            b.destroy_sound_volume = 1.6;
            b.health = 3500;
            b.item_capacity = 9000;
            b.size = 4;
            b.unit_cap_modifier = 16;
            b.research_cost_multiplier = 0.07;
            b.subclass = Some("CoreBlock".into());
            config.unit_type = UnitTypes::BETA;
            config.thruster_length = 34.0 / 4.0;
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 3000),
                ItemStack::new(Items::LEAD, 3000),
                ItemStack::new(Items::SILICON, 2000),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Core(config));
        }

        // Blocks.java:3172 — CoreBlock
        {
            let id = registry.register(ContentType::Block, "core-nucleus")?;
            let mut b = Block::new(id, "core-nucleus");
            let mut config = CoreBlock::default();
            b.has_items = true;
            b.solid = true;
            b.update = false;
            b.sync = true;
            b.destructible = true;
            b.separate_item_capacity = true;
            b.group = BlockGroup::Transportation;
            b.flags = vec![BlockFlag::Storage];
            b.allow_resupply = true;
            b.env_enabled = env::ANY;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.solid = true;
            b.update = true;
            b.has_items = true;
            b.always_allow_deposit = true;
            b.flags = vec![BlockFlag::Core];
            b.unit_cap_modifier = 10;
            b.sync = false;
            b.draw_disabled = false;
            b.can_overdrive = false;
            b.commandable = true;
            b.env_enabled |= env::SPACE;
            b.draw_cached = false;
            b.draw_dynamic = true;
            b.allowed_in_payloads = false;
            b.replaceable = false;
            b.destroy_sound = "explosionCore".into();
            b.destroy_sound_volume = 1.6;
            b.health = 6000;
            b.item_capacity = 13000;
            b.size = 5;
            b.unit_cap_modifier = 24;
            b.research_cost_multiplier = 0.11;
            b.subclass = Some("CoreBlock".into());
            config.unit_type = UnitTypes::GAMMA;
            config.thruster_length = 40.0 / 4.0;
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 8000),
                ItemStack::new(Items::LEAD, 8000),
                ItemStack::new(Items::SILICON, 5000),
                ItemStack::new(Items::THORIUM, 4000),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Core(config));
        }

        // Blocks.java:3185 — CoreBlock
        {
            let id = registry.register(ContentType::Block, "core-bastion")?;
            let mut b = Block::new(id, "core-bastion");
            let mut config = CoreBlock::default();
            b.has_items = true;
            b.solid = true;
            b.update = false;
            b.sync = true;
            b.destructible = true;
            b.separate_item_capacity = true;
            b.group = BlockGroup::Transportation;
            b.flags = vec![BlockFlag::Storage];
            b.allow_resupply = true;
            b.env_enabled = env::ANY;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.solid = true;
            b.update = true;
            b.has_items = true;
            b.always_allow_deposit = true;
            b.flags = vec![BlockFlag::Core];
            b.unit_cap_modifier = 10;
            b.sync = false;
            b.draw_disabled = false;
            b.can_overdrive = false;
            b.commandable = true;
            b.env_enabled |= env::SPACE;
            b.draw_cached = false;
            b.draw_dynamic = true;
            b.allowed_in_payloads = false;
            b.replaceable = false;
            b.destroy_sound = "explosionCore".into();
            b.destroy_sound_volume = 1.6;
            b.health = 4500;
            b.item_capacity = 2000;
            b.size = 4;
            b.armor = 5.0;
            b.always_unlocked = true;
            b.build_cost_multiplier = 0.7;
            b.unit_cap_modifier = 15;
            b.research_cost_multiplier = 0.07;
            b.subclass = Some("CoreBlock".into());
            config.is_first_tier = true;
            config.unit_type = UnitTypes::EVOKE;
            config.thruster_length = 34.0 / 4.0;
            config.incinerate_non_buildable = true;
            config.requires_core_zone = true;
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 1000),
                ItemStack::new(Items::SILICON, 1000),
                ItemStack::new(Items::BERYLLIUM, 800),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Core(config));
        }

        // Blocks.java:3207 — CoreBlock
        {
            let id = registry.register(ContentType::Block, "core-citadel")?;
            let mut b = Block::new(id, "core-citadel");
            let mut config = CoreBlock::default();
            b.has_items = true;
            b.solid = true;
            b.update = false;
            b.sync = true;
            b.destructible = true;
            b.separate_item_capacity = true;
            b.group = BlockGroup::Transportation;
            b.flags = vec![BlockFlag::Storage];
            b.allow_resupply = true;
            b.env_enabled = env::ANY;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.solid = true;
            b.update = true;
            b.has_items = true;
            b.always_allow_deposit = true;
            b.flags = vec![BlockFlag::Core];
            b.unit_cap_modifier = 10;
            b.sync = false;
            b.draw_disabled = false;
            b.can_overdrive = false;
            b.commandable = true;
            b.env_enabled |= env::SPACE;
            b.draw_cached = false;
            b.draw_dynamic = true;
            b.allowed_in_payloads = false;
            b.replaceable = false;
            b.destroy_sound = "explosionCore".into();
            b.destroy_sound_volume = 1.6;
            b.health = 16000;
            b.item_capacity = 3000;
            b.size = 5;
            b.armor = 10.0;
            b.build_cost_multiplier = 0.7;
            b.unit_cap_modifier = 15;
            b.research_cost_multiplier = 0.17;
            b.subclass = Some("CoreBlock".into());
            config.unit_type = UnitTypes::INCITE;
            config.thruster_length = 40.0 / 4.0;
            config.incinerate_non_buildable = true;
            config.requires_core_zone = true;
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 4000),
                ItemStack::new(Items::BERYLLIUM, 4000),
                ItemStack::new(Items::TUNGSTEN, 3000),
                ItemStack::new(Items::OXIDE, 1000),
            ];
            b.research_cost_multipliers.insert(Items::SILICON, 0.5);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Core(config));
        }

        // Blocks.java:3225 — CoreBlock
        {
            let id = registry.register(ContentType::Block, "core-acropolis")?;
            let mut b = Block::new(id, "core-acropolis");
            let mut config = CoreBlock::default();
            b.has_items = true;
            b.solid = true;
            b.update = false;
            b.sync = true;
            b.destructible = true;
            b.separate_item_capacity = true;
            b.group = BlockGroup::Transportation;
            b.flags = vec![BlockFlag::Storage];
            b.allow_resupply = true;
            b.env_enabled = env::ANY;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.solid = true;
            b.update = true;
            b.has_items = true;
            b.always_allow_deposit = true;
            b.flags = vec![BlockFlag::Core];
            b.unit_cap_modifier = 10;
            b.sync = false;
            b.draw_disabled = false;
            b.can_overdrive = false;
            b.commandable = true;
            b.env_enabled |= env::SPACE;
            b.draw_cached = false;
            b.draw_dynamic = true;
            b.allowed_in_payloads = false;
            b.replaceable = false;
            b.destroy_sound = "explosionCore".into();
            b.destroy_sound_volume = 1.6;
            b.health = 30000;
            b.item_capacity = 4000;
            b.size = 6;
            b.armor = 15.0;
            b.build_cost_multiplier = 0.7;
            b.unit_cap_modifier = 15;
            b.research_cost_multiplier = 0.1;
            b.subclass = Some("CoreBlock".into());
            config.unit_type = UnitTypes::EMANATE;
            config.thruster_length = 48.0 / 4.0;
            config.incinerate_non_buildable = true;
            config.requires_core_zone = true;
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::BERYLLIUM, 6000),
                ItemStack::new(Items::SILICON, 5000),
                ItemStack::new(Items::TUNGSTEN, 5000),
                ItemStack::new(Items::CARBIDE, 3000),
                ItemStack::new(Items::OXIDE, 3000),
            ];
            b.research_cost_multipliers.insert(Items::SILICON, 0.4);
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Core(config));
        }

        // Blocks.java:3243 — StorageBlock
        {
            let id = registry.register(ContentType::Block, "container")?;
            let mut b = Block::new(id, "container");
            let mut config = StorageBlock::default();
            b.has_items = true;
            b.solid = true;
            b.update = false;
            b.sync = true;
            b.destructible = true;
            b.separate_item_capacity = true;
            b.group = BlockGroup::Transportation;
            b.flags = vec![BlockFlag::Storage];
            b.allow_resupply = true;
            b.env_enabled = env::ANY;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.size = 2;
            b.item_capacity = 300;
            b.scaled_health = 55.0;
            b.subclass = Some("StorageBlock".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![ItemStack::new(Items::TITANIUM, 100)];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Storage(config));
        }

        // Blocks.java:3250 — StorageBlock
        {
            let id = registry.register(ContentType::Block, "vault")?;
            let mut b = Block::new(id, "vault");
            let mut config = StorageBlock::default();
            b.has_items = true;
            b.solid = true;
            b.update = false;
            b.sync = true;
            b.destructible = true;
            b.separate_item_capacity = true;
            b.group = BlockGroup::Transportation;
            b.flags = vec![BlockFlag::Storage];
            b.allow_resupply = true;
            b.env_enabled = env::ANY;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.size = 3;
            b.item_capacity = 1000;
            b.scaled_health = 55.0;
            b.subclass = Some("StorageBlock".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TITANIUM, 250),
                ItemStack::new(Items::THORIUM, 125),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Storage(config));
        }

        // Blocks.java:3257 — StorageBlock
        {
            let id = registry.register(ContentType::Block, "reinforced-container")?;
            let mut b = Block::new(id, "reinforced-container");
            let mut config = StorageBlock::default();
            b.has_items = true;
            b.solid = true;
            b.update = false;
            b.sync = true;
            b.destructible = true;
            b.separate_item_capacity = true;
            b.group = BlockGroup::Transportation;
            b.flags = vec![BlockFlag::Storage];
            b.allow_resupply = true;
            b.env_enabled = env::ANY;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.size = 2;
            b.item_capacity = 160;
            b.scaled_health = 120.0;
            b.subclass = Some("StorageBlock".into());
            config.core_merge = false;
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 30),
                ItemStack::new(Items::GRAPHITE, 40),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Storage(config));
        }

        // Blocks.java:3265 — StorageBlock
        {
            let id = registry.register(ContentType::Block, "reinforced-vault")?;
            let mut b = Block::new(id, "reinforced-vault");
            let mut config = StorageBlock::default();
            b.has_items = true;
            b.solid = true;
            b.update = false;
            b.sync = true;
            b.destructible = true;
            b.separate_item_capacity = true;
            b.group = BlockGroup::Transportation;
            b.flags = vec![BlockFlag::Storage];
            b.allow_resupply = true;
            b.env_enabled = env::ANY;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.size = 3;
            b.item_capacity = 900;
            b.scaled_health = 120.0;
            b.subclass = Some("StorageBlock".into());
            config.core_merge = false;
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 125),
                ItemStack::new(Items::THORIUM, 70),
                ItemStack::new(Items::BERYLLIUM, 100),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logistics
                .definitions
                .insert(id, LogisticsBlock::Storage(config));
        }

        // Blocks.java:3276 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "duo")?;
            let mut b = Block::new(id, "duo");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.health = 250;
            b.research_cost_multiplier = 0.05;
            b.deposit_cooldown = 2.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![ItemStack::new(Items::COPPER, 35)];
            all.push(b.clone());
        }

        // Blocks.java:3351 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "scatter")?;
            let mut b = Block::new(id, "scatter");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.size = 2;
            b.scaled_health = 200.0;
            b.research_cost_multiplier = 0.05;
            b.deposit_cooldown = 0.5;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 85),
                ItemStack::new(Items::LEAD, 45),
            ];
            all.push(b.clone());
        }

        // Blocks.java:3437 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "scorch")?;
            let mut b = Block::new(id, "scorch");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.health = 400;
            b.deposit_cooldown = 1.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 25),
                ItemStack::new(Items::GRAPHITE, 22),
            ];
            all.push(b.clone());
        }

        // Blocks.java:3481 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "hail")?;
            let mut b = Block::new(id, "hail");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.health = 260;
            b.deposit_cooldown = 2.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 40),
                ItemStack::new(Items::GRAPHITE, 17),
            ];
            all.push(b.clone());
        }

        // Blocks.java:3547 — LiquidTurret
        {
            let id = registry.register(ContentType::Block, "wave")?;
            let mut b = Block::new(id, "wave");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_liquids = true;
            b.size = 2;
            b.liquid_capacity = 10.0;
            b.scaled_health = 250.0;
            b.flags = vec![BlockFlag::Turret, BlockFlag::Extinguisher];
            b.subclass = Some("LiquidTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::METAGLASS, 45),
                ItemStack::new(Items::LEAD, 75),
                ItemStack::new(Items::COPPER, 25),
            ];
            all.push(b.clone());
        }

        // Blocks.java:3579 — PowerTurret
        {
            let id = registry.register(ContentType::Block, "lancer")?;
            let mut b = Block::new(id, "lancer");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_power = true;
            b.size = 2;
            b.scaled_health = 280.0;
            b.subclass = Some("PowerTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 60),
                ItemStack::new(Items::LEAD, 70),
                ItemStack::new(Items::SILICON, 60),
                ItemStack::new(Items::TITANIUM, 30),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(6.0, 0.0, false)));
            all.push(b.clone());
        }

        // Blocks.java:3620 — PowerTurret
        {
            let id = registry.register(ContentType::Block, "arc")?;
            let mut b = Block::new(id, "arc");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_power = true;
            b.research_cost_multiplier = 1.0 / 3.0;
            b.size = 1;
            b.health = 260;
            b.subclass = Some("PowerTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 50),
                ItemStack::new(Items::LEAD, 50),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(3.3, 0.0, false)));
            all.push(b.clone());
        }

        // Blocks.java:3662 — TractorBeamTurret
        {
            let id = registry.register(ContentType::Block, "parallax")?;
            let mut b = Block::new(id, "parallax");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.env_enabled |= env::SPACE;
            b.has_power = true;
            b.size = 2;
            b.scaled_health = 160.0;
            b.subclass = Some("TractorBeamTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 160),
                ItemStack::new(Items::TITANIUM, 110),
                ItemStack::new(Items::GRAPHITE, 50),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(3.3, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:3677 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "swarmer")?;
            let mut b = Block::new(id, "swarmer");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.size = 2;
            b.scaled_health = 300.0;
            b.env_enabled |= env::SPACE;
            b.deposit_cooldown = 2.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 35),
                ItemStack::new(Items::TITANIUM, 35),
                ItemStack::new(Items::PLASTANIUM, 45),
                ItemStack::new(Items::SILICON, 30),
            ];
            all.push(b.clone());
        }

        // Blocks.java:3753 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "salvo")?;
            let mut b = Block::new(id, "salvo");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.size = 2;
            b.scaled_health = 240.0;
            b.deposit_cooldown = 2.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 100),
                ItemStack::new(Items::GRAPHITE, 80),
                ItemStack::new(Items::TITANIUM, 50),
            ];
            all.push(b.clone());
        }

        // Blocks.java:3858 — PointDefenseTurret
        {
            let id = registry.register(ContentType::Block, "segment")?;
            let mut config = PointDefenseTurret::new(id, "segment");
            config.base.base.block.update = true;
            config.base.base.block.solid = true;
            config.base.base.block.outline_icon = true;
            config.base.base.block.attacks = true;
            config.base.base.block.group = BlockGroup::Turrets;
            config.base.base.block.flags = vec![BlockFlag::Turret];
            config.base.base.block.scaled_health = 250.0;
            config.base.base.block.has_power = true;
            config.base.base.block.size = 2;
            config.base.base.block.env_enabled |= env::SPACE;
            config.base.base.block.subclass = Some("PointDefenseTurret".into());
            config.range = 180.0;
            config.shoot_length = 5.0;
            config.bullet_damage = 30.0;
            config.reload = 8.0;
            config.base.base.block.category = Category::Turret;
            config.base.base.block.build_visibility = BuildVisibility::Shown;
            config.base.base.block.requirements = vec![
                ItemStack::new(Items::SILICON, 130),
                ItemStack::new(Items::THORIUM, 80),
                ItemStack::new(Items::PHASE_FABRIC, 40),
                ItemStack::new(Items::TITANIUM, 40),
            ];
            config
                .base
                .base
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(8.0, 0.0, false)));
            config.init();
            initialize(&mut config.base.base.block, items, liquids);
            all.push(config.base.base.block.clone());
            defense.turrets.register_point(config);
        }

        // Blocks.java:3872 — LiquidTurret
        {
            let id = registry.register(ContentType::Block, "tsunami")?;
            let mut b = Block::new(id, "tsunami");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_liquids = true;
            b.size = 3;
            b.liquid_capacity = 40.0;
            b.scaled_health = 250.0;
            b.flags = vec![BlockFlag::Turret, BlockFlag::Extinguisher];
            b.subclass = Some("LiquidTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::METAGLASS, 100),
                ItemStack::new(Items::LEAD, 400),
                ItemStack::new(Items::TITANIUM, 250),
                ItemStack::new(Items::THORIUM, 100),
            ];
            all.push(b.clone());
        }

        // Blocks.java:3937 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "fuse")?;
            let mut b = Block::new(id, "fuse");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.size = 3;
            b.env_enabled |= env::SPACE;
            b.scaled_health = 220.0;
            b.deposit_cooldown = 1.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 225),
                ItemStack::new(Items::GRAPHITE, 225),
                ItemStack::new(Items::THORIUM, 100),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:3977 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "ripple")?;
            let mut b = Block::new(id, "ripple");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.size = 3;
            b.scaled_health = 130.0;
            b.deposit_cooldown = 2.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 150),
                ItemStack::new(Items::GRAPHITE, 135),
                ItemStack::new(Items::TITANIUM, 60),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:4110 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "cyclone")?;
            let mut b = Block::new(id, "cyclone");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.size = 3;
            b.scaled_health = 145.0;
            b.deposit_cooldown = 2.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 200),
                ItemStack::new(Items::TITANIUM, 125),
                ItemStack::new(Items::PLASTANIUM, 80),
            ];
            all.push(b.clone());
        }

        // Blocks.java:4228 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "foreshadow")?;
            let mut b = Block::new(id, "foreshadow");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.size = 4;
            b.env_enabled |= env::SPACE;
            b.liquid_capacity = 60.0;
            b.scaled_health = 150.0;
            b.deposit_cooldown = 2.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 1000),
                ItemStack::new(Items::METAGLASS, 600),
                ItemStack::new(Items::SURGE_ALLOY, 300),
                ItemStack::new(Items::PLASTANIUM, 200),
                ItemStack::new(Items::SILICON, 600),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(10.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:4273 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "spectre")?;
            let mut b = Block::new(id, "spectre");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.liquid_capacity = 120.0;
            b.size = 4;
            b.scaled_health = 160.0;
            b.deposit_cooldown = 2.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 900),
                ItemStack::new(Items::GRAPHITE, 300),
                ItemStack::new(Items::SURGE_ALLOY, 250),
                ItemStack::new(Items::PLASTANIUM, 175),
                ItemStack::new(Items::THORIUM, 250),
            ];
            all.push(b.clone());
        }

        // Blocks.java:4341 — LaserTurret
        {
            let id = registry.register(ContentType::Block, "meltdown")?;
            let mut b = Block::new(id, "meltdown");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_power = true;
            b.size = 4;
            b.env_enabled |= env::SPACE;
            b.scaled_health = 200.0;
            b.liquid_capacity = 60.0;
            b.subclass = Some("LaserTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 1200),
                ItemStack::new(Items::LEAD, 350),
                ItemStack::new(Items::GRAPHITE, 300),
                ItemStack::new(Items::SURGE_ALLOY, 325),
                ItemStack::new(Items::SILICON, 325),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(17.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:4378 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "breach")?;
            let mut b = Block::new(id, "breach");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.outline_color = Pal::DARK_OUTLINE;
            b.size = 3;
            b.env_enabled |= env::SPACE;
            b.scaled_health = 180.0;
            b.research_cost_multiplier = 0.05;
            b.build_time = 60.0 * 9.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::BERYLLIUM, 150),
                ItemStack::new(Items::SILICON, 150),
                ItemStack::new(Items::GRAPHITE, 125),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:4490 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "diffuse")?;
            let mut b = Block::new(id, "diffuse");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.outline_color = Pal::DARK_OUTLINE;
            b.size = 3;
            b.env_enabled |= env::SPACE;
            b.scaled_health = 210.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::BERYLLIUM, 150),
                ItemStack::new(Items::SILICON, 200),
                ItemStack::new(Items::GRAPHITE, 200),
                ItemStack::new(Items::TUNGSTEN, 50),
            ];
            all.push(b.clone());
        }

        // Blocks.java:4580 — ContinuousLiquidTurret
        {
            let id = registry.register(ContentType::Block, "sublimate")?;
            let mut b = Block::new(id, "sublimate");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.env_enabled |= env::SPACE;
            b.has_liquids = true;
            b.outline_color = Pal::DARK_OUTLINE;
            b.liquid_capacity = 50.0;
            b.scaled_health = 210.0;
            b.size = 3;
            b.research_cost = Some(vec![
                ItemStack::new(Items::TUNGSTEN, 400),
                ItemStack::new(Items::SILICON, 400),
                ItemStack::new(Items::OXIDE, 80),
                ItemStack::new(Items::BERYLLIUM, 800),
            ]);
            b.subclass = Some("ContinuousLiquidTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 150),
                ItemStack::new(Items::SILICON, 200),
                ItemStack::new(Items::OXIDE, 40),
                ItemStack::new(Items::BERYLLIUM, 400),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:4666 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "titan")?;
            let mut b = Block::new(id, "titan");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.outline_color = Pal::DARK_OUTLINE;
            b.scaled_health = 250.0;
            b.size = 4;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 250),
                ItemStack::new(Items::SILICON, 300),
                ItemStack::new(Items::THORIUM, 400),
            ];
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::HYDROGEN,
                5.0 / 60.0,
            )));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:4873 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "disperse")?;
            let mut b = Block::new(id, "disperse");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.outline_color = Pal::DARK_OUTLINE;
            b.scaled_health = 280.0;
            b.size = 4;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::THORIUM, 50),
                ItemStack::new(Items::OXIDE, 50),
                ItemStack::new(Items::SILICON, 200),
                ItemStack::new(Items::BERYLLIUM, 350),
            ];
            all.push(b.clone());
        }

        // Blocks.java:5057 — PowerTurret
        {
            let id = registry.register(ContentType::Block, "afflict")?;
            let mut b = Block::new(id, "afflict");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_power = true;
            b.build_cost_multiplier = 1.0;
            b.outline_color = Pal::DARK_OUTLINE;
            b.size = 4;
            b.env_enabled |= env::SPACE;
            b.scaled_health = 220.0;
            b.research_cost_multiplier = 0.04;
            b.build_cost_multiplier = 1.5;
            b.subclass = Some("PowerTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SURGE_ALLOY, 100),
                ItemStack::new(Items::SILICON, 200),
                ItemStack::new(Items::GRAPHITE, 250),
                ItemStack::new(Items::OXIDE, 40),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(5.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:5180 — ContinuousTurret
        {
            let id = registry.register(ContentType::Block, "lustre")?;
            let mut b = Block::new(id, "lustre");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.env_enabled |= env::SPACE;
            b.outline_color = Pal::DARK_OUTLINE;
            b.size = 4;
            b.env_enabled |= env::SPACE;
            b.scaled_health = 210.0;
            b.subclass = Some("ContinuousTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 250),
                ItemStack::new(Items::GRAPHITE, 200),
                ItemStack::new(Items::OXIDE, 50),
                ItemStack::new(Items::CARBIDE, 90),
            ];
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::NITROGEN,
                6.0 / 60.0,
            )));
            b.add_consumer(Consumer::Power(ConsumePower::new(200.0 / 60.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:5245 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "scathe")?;
            let mut b = Block::new(id, "scathe");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.outline_color = Pal::DARK_OUTLINE;
            b.size = 4;
            b.env_enabled |= env::SPACE;
            b.scaled_health = 220.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 450),
                ItemStack::new(Items::GRAPHITE, 400),
                ItemStack::new(Items::TUNGSTEN, 500),
                ItemStack::new(Items::OXIDE, 100),
                ItemStack::new(Items::CARBIDE, 200),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:5689 — ItemTurret
        {
            let id = registry.register(ContentType::Block, "smite")?;
            let mut b = Block::new(id, "smite");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_items = true;
            b.outline_color = Pal::DARK_OUTLINE;
            b.size = 5;
            b.env_enabled |= env::SPACE;
            b.scaled_health = 350.0;
            b.subclass = Some("ItemTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::OXIDE, 200),
                ItemStack::new(Items::SURGE_ALLOY, 400),
                ItemStack::new(Items::SILICON, 800),
                ItemStack::new(Items::CARBIDE, 500),
                ItemStack::new(Items::PHASE_FABRIC, 300),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:5959 — PowerTurret
        {
            let id = registry.register(ContentType::Block, "malign")?;
            let mut b = Block::new(id, "malign");
            b.update = true;
            b.solid = true;
            b.outline_icon = true;
            b.attacks = true;
            b.group = BlockGroup::Turrets;
            b.flags = vec![BlockFlag::Turret];
            b.liquid_capacity = 20.0;
            b.outlined_icon = 1;
            b.draw_liquid_light = false;
            b.sync = true;
            b.rotate = true;
            b.quick_rotate = false;
            b.draw_arrow = false;
            b.ignore_line_rotation = true;
            b.rotate_draw_editor = false;
            b.visual_rotation_offset = -90.0;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.has_power = true;
            b.size = 5;
            b.outline_color = Pal::DARK_OUTLINE;
            b.env_enabled |= env::SPACE;
            b.scaled_health = 370.0;
            b.subclass = Some("PowerTurret".into());
            b.category = Category::Turret;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::CARBIDE, 200),
                ItemStack::new(Items::BERYLLIUM, 1000),
                ItemStack::new(Items::SILICON, 500),
                ItemStack::new(Items::GRAPHITE, 500),
                ItemStack::new(Items::PHASE_FABRIC, 200),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(40.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6302 — UnitFactory
        {
            let id = registry.register(ContentType::Block, "ground-factory")?;
            let mut b = Block::new(id, "ground-factory");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.update = true;
            b.has_power = true;
            b.has_items = true;
            b.solid = true;
            b.configurable = true;
            b.clear_on_double_tap = true;
            b.outputs_payload = true;
            b.rotate = true;
            b.region_rotated1 = 1;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.ambient_sound_volume = 0.09;
            b.size = 3;
            b.research_cost_multiplier = 0.5;
            b.subclass = Some("UnitFactory".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 50),
                ItemStack::new(Items::LEAD, 120),
                ItemStack::new(Items::SILICON, 80),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(1.2, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6314 — UnitFactory
        {
            let id = registry.register(ContentType::Block, "air-factory")?;
            let mut b = Block::new(id, "air-factory");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.update = true;
            b.has_power = true;
            b.has_items = true;
            b.solid = true;
            b.configurable = true;
            b.clear_on_double_tap = true;
            b.outputs_payload = true;
            b.rotate = true;
            b.region_rotated1 = 1;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.ambient_sound_volume = 0.09;
            b.size = 3;
            b.research_cost_multiplier = 0.5;
            b.subclass = Some("UnitFactory".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 60),
                ItemStack::new(Items::LEAD, 70),
                ItemStack::new(Items::SILICON, 60),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(1.2, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6325 — UnitFactory
        {
            let id = registry.register(ContentType::Block, "naval-factory")?;
            let mut b = Block::new(id, "naval-factory");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.update = true;
            b.has_power = true;
            b.has_items = true;
            b.solid = true;
            b.configurable = true;
            b.clear_on_double_tap = true;
            b.outputs_payload = true;
            b.rotate = true;
            b.region_rotated1 = 1;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.ambient_sound_volume = 0.09;
            b.size = 3;
            b.floating = true;
            b.subclass = Some("UnitFactory".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 150),
                ItemStack::new(Items::LEAD, 130),
                ItemStack::new(Items::METAGLASS, 120),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(1.2, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6336 — Reconstructor
        {
            let id = registry.register(ContentType::Block, "additive-reconstructor")?;
            let mut b = Block::new(id, "additive-reconstructor");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.configurable = true;
            b.size = 3;
            b.subclass = Some("Reconstructor".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 200),
                ItemStack::new(Items::LEAD, 120),
                ItemStack::new(Items::SILICON, 90),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(3.0, 0.0, false)));
            b.add_consumer(Consumer::Items(ConsumeItems::new(vec![
                ItemStack::new(Items::SILICON, 40),
                ItemStack::new(Items::GRAPHITE, 40),
            ])));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6356 — Reconstructor
        {
            let id = registry.register(ContentType::Block, "multiplicative-reconstructor")?;
            let mut b = Block::new(id, "multiplicative-reconstructor");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.configurable = true;
            b.size = 5;
            b.subclass = Some("Reconstructor".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 650),
                ItemStack::new(Items::SILICON, 450),
                ItemStack::new(Items::TITANIUM, 350),
                ItemStack::new(Items::THORIUM, 650),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(6.0, 0.0, false)));
            b.add_consumer(Consumer::Items(ConsumeItems::new(vec![
                ItemStack::new(Items::SILICON, 130),
                ItemStack::new(Items::TITANIUM, 80),
                ItemStack::new(Items::METAGLASS, 40),
            ])));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6376 — Reconstructor
        {
            let id = registry.register(ContentType::Block, "exponential-reconstructor")?;
            let mut b = Block::new(id, "exponential-reconstructor");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.configurable = true;
            b.size = 7;
            b.subclass = Some("Reconstructor".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 2000),
                ItemStack::new(Items::SILICON, 1000),
                ItemStack::new(Items::TITANIUM, 2000),
                ItemStack::new(Items::THORIUM, 750),
                ItemStack::new(Items::PLASTANIUM, 450),
                ItemStack::new(Items::PHASE_FABRIC, 600),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(13.0, 0.0, false)));
            b.add_consumer(Consumer::Items(ConsumeItems::new(vec![
                ItemStack::new(Items::SILICON, 850),
                ItemStack::new(Items::TITANIUM, 750),
                ItemStack::new(Items::PLASTANIUM, 650),
            ])));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::CRYOFLUID,
                1.0,
            )));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6398 — Reconstructor
        {
            let id = registry.register(ContentType::Block, "tetrative-reconstructor")?;
            let mut b = Block::new(id, "tetrative-reconstructor");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.configurable = true;
            b.size = 9;
            b.subclass = Some("Reconstructor".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 4000),
                ItemStack::new(Items::SILICON, 3000),
                ItemStack::new(Items::THORIUM, 1000),
                ItemStack::new(Items::PLASTANIUM, 600),
                ItemStack::new(Items::PHASE_FABRIC, 600),
                ItemStack::new(Items::SURGE_ALLOY, 800),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(25.0, 0.0, false)));
            b.add_consumer(Consumer::Items(ConsumeItems::new(vec![
                ItemStack::new(Items::SILICON, 1000),
                ItemStack::new(Items::PLASTANIUM, 600),
                ItemStack::new(Items::SURGE_ALLOY, 500),
                ItemStack::new(Items::PHASE_FABRIC, 350),
            ])));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::CRYOFLUID,
                3.0,
            )));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6420 — RepairTurret
        {
            let id = registry.register(ContentType::Block, "repair-point")?;
            let mut b = Block::new(id, "repair-point");
            b.update = true;
            b.solid = true;
            b.flags = vec![BlockFlag::Repair];
            b.has_power = true;
            b.outline_icon = true;
            b.group = BlockGroup::Projectors;
            b.env_enabled |= env::SPACE;
            b.ambient_sound = "beamHeal".into();
            b.ambient_sound_volume = 1.0;
            b.ambient_sound_volume = 0.9;
            b.subclass = Some("RepairTurret".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 30),
                ItemStack::new(Items::COPPER, 30),
                ItemStack::new(Items::SILICON, 20),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6430 — RepairTurret
        {
            let id = registry.register(ContentType::Block, "repair-turret")?;
            let mut b = Block::new(id, "repair-turret");
            b.update = true;
            b.solid = true;
            b.flags = vec![BlockFlag::Repair];
            b.has_power = true;
            b.outline_icon = true;
            b.group = BlockGroup::Projectors;
            b.env_enabled |= env::SPACE;
            b.ambient_sound = "beamHeal".into();
            b.ambient_sound_volume = 1.0;
            b.size = 2;
            b.ambient_sound_volume = 1.25;
            b.subclass = Some("RepairTurret".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 90),
                ItemStack::new(Items::THORIUM, 80),
                ItemStack::new(Items::PLASTANIUM, 60),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6448 — UnitFactory
        {
            let id = registry.register(ContentType::Block, "tank-fabricator")?;
            let mut b = Block::new(id, "tank-fabricator");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.update = true;
            b.has_power = true;
            b.has_items = true;
            b.solid = true;
            b.configurable = true;
            b.clear_on_double_tap = true;
            b.outputs_payload = true;
            b.rotate = true;
            b.region_rotated1 = 1;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.ambient_sound_volume = 0.09;
            b.size = 3;
            b.configurable = false;
            b.research_cost = Some(vec![
                ItemStack::new(Items::BERYLLIUM, 200),
                ItemStack::new(Items::GRAPHITE, 80),
                ItemStack::new(Items::SILICON, 80),
            ]);
            b.fog_radius = 3;
            b.subclass = Some("UnitFactory".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 200),
                ItemStack::new(Items::BERYLLIUM, 150),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(1.5, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6459 — UnitFactory
        {
            let id = registry.register(ContentType::Block, "ship-fabricator")?;
            let mut b = Block::new(id, "ship-fabricator");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.update = true;
            b.has_power = true;
            b.has_items = true;
            b.solid = true;
            b.configurable = true;
            b.clear_on_double_tap = true;
            b.outputs_payload = true;
            b.rotate = true;
            b.region_rotated1 = 1;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.ambient_sound_volume = 0.09;
            b.size = 3;
            b.configurable = false;
            b.fog_radius = 3;
            b.research_cost_multiplier = 0.5;
            b.subclass = Some("UnitFactory".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 250),
                ItemStack::new(Items::BERYLLIUM, 200),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(1.5, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6471 — UnitFactory
        {
            let id = registry.register(ContentType::Block, "mech-fabricator")?;
            let mut b = Block::new(id, "mech-fabricator");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.update = true;
            b.has_power = true;
            b.has_items = true;
            b.solid = true;
            b.configurable = true;
            b.clear_on_double_tap = true;
            b.outputs_payload = true;
            b.rotate = true;
            b.region_rotated1 = 1;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.ambient_sound_volume = 0.09;
            b.size = 3;
            b.configurable = false;
            b.fog_radius = 3;
            b.research_cost_multiplier = 0.65;
            b.subclass = Some("UnitFactory".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 200),
                ItemStack::new(Items::BERYLLIUM, 250),
                ItemStack::new(Items::TUNGSTEN, 10),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(1.5, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6482 — Reconstructor
        {
            let id = registry.register(ContentType::Block, "tank-refabricator")?;
            let mut b = Block::new(id, "tank-refabricator");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.configurable = true;
            b.size = 3;
            b.research_cost_multiplier = 0.75;
            b.subclass = Some("Reconstructor".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::BERYLLIUM, 200),
                ItemStack::new(Items::TUNGSTEN, 80),
                ItemStack::new(Items::SILICON, 100),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(3.0, 0.0, false)));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::HYDROGEN,
                3.0 / 60.0,
            )));
            b.add_consumer(Consumer::Items(ConsumeItems::new(vec![
                ItemStack::new(Items::SILICON, 40),
                ItemStack::new(Items::TUNGSTEN, 30),
            ])));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6500 — Reconstructor
        {
            let id = registry.register(ContentType::Block, "ship-refabricator")?;
            let mut b = Block::new(id, "ship-refabricator");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.configurable = true;
            b.size = 3;
            b.research_cost = Some(vec![
                ItemStack::new(Items::BERYLLIUM, 500),
                ItemStack::new(Items::TUNGSTEN, 200),
                ItemStack::new(Items::SILICON, 300),
                ItemStack::new(Items::OXIDE, 80),
            ]);
            b.subclass = Some("Reconstructor".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::BERYLLIUM, 250),
                ItemStack::new(Items::TUNGSTEN, 120),
                ItemStack::new(Items::SILICON, 150),
                ItemStack::new(Items::OXIDE, 15),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(2.5, 0.0, false)));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::HYDROGEN,
                3.0 / 60.0,
            )));
            b.add_consumer(Consumer::Items(ConsumeItems::new(vec![
                ItemStack::new(Items::SILICON, 60),
                ItemStack::new(Items::TUNGSTEN, 40),
            ])));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6519 — Reconstructor
        {
            let id = registry.register(ContentType::Block, "mech-refabricator")?;
            let mut b = Block::new(id, "mech-refabricator");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.configurable = true;
            b.size = 3;
            b.research_cost_multiplier = 0.75;
            b.subclass = Some("Reconstructor".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::BERYLLIUM, 250),
                ItemStack::new(Items::TUNGSTEN, 175),
                ItemStack::new(Items::SILICON, 150),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(2.5, 0.0, false)));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::HYDROGEN,
                3.0 / 60.0,
            )));
            b.add_consumer(Consumer::Items(ConsumeItems::new(vec![
                ItemStack::new(Items::SILICON, 50),
                ItemStack::new(Items::TUNGSTEN, 40),
            ])));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6537 — Reconstructor
        {
            let id = registry.register(ContentType::Block, "prime-refabricator")?;
            let mut b = Block::new(id, "prime-refabricator");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.group = BlockGroup::Units;
            b.outputs_payload = true;
            b.rotate = true;
            b.update = true;
            b.solid = true;
            b.region_rotated1 = 1;
            b.region_rotated2 = 2;
            b.commandable = true;
            b.ambient_sound = "loopUnitBuilding".into();
            b.configurable = true;
            b.size = 5;
            b.subclass = Some("Reconstructor".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::THORIUM, 250),
                ItemStack::new(Items::OXIDE, 200),
                ItemStack::new(Items::TUNGSTEN, 200),
                ItemStack::new(Items::SILICON, 400),
            ];
            b.research_cost_multipliers.insert(Items::THORIUM, 0.2);
            b.add_consumer(Consumer::Power(ConsumePower::new(4.5, 0.0, false)));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::NITROGEN,
                10.0 / 60.0,
            )));
            b.add_consumer(Consumer::Items(ConsumeItems::new(vec![
                ItemStack::new(Items::THORIUM, 80),
                ItemStack::new(Items::SILICON, 100),
            ])));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6558 — UnitAssembler
        {
            let id = registry.register(ContentType::Block, "tank-assembler")?;
            let mut b = Block::new(id, "tank-assembler");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.update = true;
            b.solid = true;
            b.rotate = true;
            b.rotate_draw = false;
            b.accepts_payload = true;
            b.has_items = true;
            b.flags = vec![BlockFlag::UnitAssembler];
            b.region_rotated1 = 1;
            b.sync = true;
            b.group = BlockGroup::Units;
            b.commandable = true;
            b.quick_rotate = false;
            b.ambient_sound = "loopUnitBuilding".into();
            b.ambient_sound_volume = 0.13;
            b.size = 5;
            b.research_cost_multiplier = 0.4;
            b.subclass = Some("UnitAssembler".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::THORIUM, 500),
                ItemStack::new(Items::OXIDE, 150),
                ItemStack::new(Items::CARBIDE, 80),
                ItemStack::new(Items::SILICON, 650),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(2.5, 0.0, false)));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::CYANOGEN,
                9.0 / 60.0,
            )));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6573 — UnitAssembler
        {
            let id = registry.register(ContentType::Block, "ship-assembler")?;
            let mut b = Block::new(id, "ship-assembler");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.update = true;
            b.solid = true;
            b.rotate = true;
            b.rotate_draw = false;
            b.accepts_payload = true;
            b.has_items = true;
            b.flags = vec![BlockFlag::UnitAssembler];
            b.region_rotated1 = 1;
            b.sync = true;
            b.group = BlockGroup::Units;
            b.commandable = true;
            b.quick_rotate = false;
            b.ambient_sound = "loopUnitBuilding".into();
            b.ambient_sound_volume = 0.13;
            b.size = 5;
            b.subclass = Some("UnitAssembler".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::CARBIDE, 100),
                ItemStack::new(Items::OXIDE, 200),
                ItemStack::new(Items::TUNGSTEN, 550),
                ItemStack::new(Items::SILICON, 900),
                ItemStack::new(Items::THORIUM, 400),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(2.5, 0.0, false)));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::CYANOGEN,
                12.0 / 60.0,
            )));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6587 — UnitAssembler
        {
            let id = registry.register(ContentType::Block, "mech-assembler")?;
            let mut b = Block::new(id, "mech-assembler");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.update = true;
            b.solid = true;
            b.rotate = true;
            b.rotate_draw = false;
            b.accepts_payload = true;
            b.has_items = true;
            b.flags = vec![BlockFlag::UnitAssembler];
            b.region_rotated1 = 1;
            b.sync = true;
            b.group = BlockGroup::Units;
            b.commandable = true;
            b.quick_rotate = false;
            b.ambient_sound = "loopUnitBuilding".into();
            b.ambient_sound_volume = 0.13;
            b.size = 5;
            b.subclass = Some("UnitAssembler".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::CARBIDE, 200),
                ItemStack::new(Items::THORIUM, 600),
                ItemStack::new(Items::OXIDE, 200),
                ItemStack::new(Items::TUNGSTEN, 550),
                ItemStack::new(Items::SILICON, 1000),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(3.0, 0.0, false)));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::CYANOGEN,
                12.0 / 60.0,
            )));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6603 — UnitAssemblerModule
        {
            let id = registry.register(ContentType::Block, "basic-assembler-module")?;
            let mut b = Block::new(id, "basic-assembler-module");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.rotate = true;
            b.rotate_draw = false;
            b.accepts_payload = true;
            b.research_cost_multiplier = 0.75;
            b.size = 5;
            b.subclass = Some("UnitAssemblerModule".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::CARBIDE, 300),
                ItemStack::new(Items::THORIUM, 500),
                ItemStack::new(Items::OXIDE, 250),
                ItemStack::new(Items::PHASE_FABRIC, 400),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(3.5, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6612 — RepairTower
        {
            let id = registry.register(ContentType::Block, "unit-repair-tower")?;
            let mut b = Block::new(id, "unit-repair-tower");
            b.update = true;
            b.solid = true;
            b.suppressable = true;
            b.flags = vec![BlockFlag::Repair];
            b.size = 2;
            b.subclass = Some("RepairTower".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 90),
                ItemStack::new(Items::SILICON, 90),
                ItemStack::new(Items::TUNGSTEN, 80),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(1.0, 0.0, false)));
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::OZONE,
                3.0 / 60.0,
            )));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6626 — PayloadConveyor
        {
            let id = registry.register(ContentType::Block, "payload-conveyor")?;
            let mut config = PayloadConveyor::new(id, "payload-conveyor");
            config.block.group = BlockGroup::Payloads;
            config.block.size = 3;
            config.block.rotate = true;
            config.block.update = true;
            config.block.outputs_payload = true;
            config.block.accepts_unit_payloads = true;
            config.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.block.sync = true;
            config.block.under_bullets = true;
            config.block.can_overdrive = false;
            config.block.subclass = Some("PayloadConveyor".into());
            config.block.category = Category::Units;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 10),
                ItemStack::new(Items::COPPER, 10),
            ];
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            payloads
                .definitions
                .insert(id, PayloadDefinition::Conveyor(config));
        }

        // Blocks.java:6631 — PayloadRouter
        {
            let id = registry.register(ContentType::Block, "payload-router")?;
            let mut config = PayloadRouter::new(PayloadConveyor::new(id, "payload-router"));
            config.conveyor.block.group = BlockGroup::Payloads;
            config.conveyor.block.size = 3;
            config.conveyor.block.rotate = true;
            config.conveyor.block.update = true;
            config.conveyor.block.outputs_payload = true;
            config.conveyor.block.accepts_unit_payloads = true;
            config.conveyor.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.conveyor.block.sync = true;
            config.conveyor.block.under_bullets = true;
            config.conveyor.block.outputs_payload = true;
            config.conveyor.block.output_facing = false;
            config.conveyor.block.configurable = true;
            config.conveyor.block.clear_on_double_tap = true;
            config.conveyor.block.can_overdrive = false;
            config.conveyor.block.subclass = Some("PayloadRouter".into());
            config.conveyor.block.category = Category::Units;
            config.conveyor.block.build_visibility = BuildVisibility::Shown;
            config.conveyor.block.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 15),
                ItemStack::new(Items::COPPER, 10),
            ];
            config.conveyor.init();
            initialize(&mut config.conveyor.block, items, liquids);
            all.push(config.conveyor.block.clone());
            payloads
                .definitions
                .insert(id, PayloadDefinition::Router(config));
        }

        // Blocks.java:6636 — PayloadConveyor
        {
            let id = registry.register(ContentType::Block, "reinforced-payload-conveyor")?;
            let mut config = PayloadConveyor::new(id, "reinforced-payload-conveyor");
            config.block.group = BlockGroup::Payloads;
            config.block.size = 3;
            config.block.rotate = true;
            config.block.update = true;
            config.block.outputs_payload = true;
            config.block.accepts_unit_payloads = true;
            config.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.block.sync = true;
            config.block.under_bullets = true;
            config.block.can_overdrive = false;
            config.block.health = 800;
            config.block.research_cost_multiplier = 4.0;
            config.block.under_bullets = true;
            config.block.subclass = Some("PayloadConveyor".into());
            config.move_time = 35.0;
            config.block.category = Category::Units;
            config.block.build_visibility = BuildVisibility::Shown;
            config.block.requirements = vec![ItemStack::new(Items::TUNGSTEN, 10)];
            config.init();
            initialize(&mut config.block, items, liquids);
            all.push(config.block.clone());
            payloads
                .definitions
                .insert(id, PayloadDefinition::Conveyor(config));
        }

        // Blocks.java:6645 — PayloadRouter
        {
            let id = registry.register(ContentType::Block, "reinforced-payload-router")?;
            let mut config =
                PayloadRouter::new(PayloadConveyor::new(id, "reinforced-payload-router"));
            config.conveyor.block.group = BlockGroup::Payloads;
            config.conveyor.block.size = 3;
            config.conveyor.block.rotate = true;
            config.conveyor.block.update = true;
            config.conveyor.block.outputs_payload = true;
            config.conveyor.block.accepts_unit_payloads = true;
            config.conveyor.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.conveyor.block.sync = true;
            config.conveyor.block.under_bullets = true;
            config.conveyor.block.outputs_payload = true;
            config.conveyor.block.output_facing = false;
            config.conveyor.block.configurable = true;
            config.conveyor.block.clear_on_double_tap = true;
            config.conveyor.block.health = 800;
            config.conveyor.block.can_overdrive = false;
            config.conveyor.block.research_cost_multiplier = 4.0;
            config.conveyor.block.under_bullets = true;
            config.conveyor.block.subclass = Some("PayloadRouter".into());
            config.conveyor.move_time = 35.0;
            config.conveyor.block.category = Category::Units;
            config.conveyor.block.build_visibility = BuildVisibility::Shown;
            config.conveyor.block.requirements = vec![ItemStack::new(Items::TUNGSTEN, 15)];
            config.conveyor.init();
            initialize(&mut config.conveyor.block, items, liquids);
            all.push(config.conveyor.block.clone());
            payloads
                .definitions
                .insert(id, PayloadDefinition::Router(config));
        }

        // Blocks.java:6654 — PayloadMassDriver
        {
            let id = registry.register(ContentType::Block, "payload-mass-driver")?;
            let mut b = Block::new(id, "payload-mass-driver");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.update = true;
            b.solid = true;
            b.configurable = true;
            b.has_power = true;
            b.outline_icon = true;
            b.sync = true;
            b.rotate = true;
            b.outputs_payload = true;
            b.group = BlockGroup::Units;
            b.region_rotated1 = 1;
            b.size = 3;
            b.fog_radius = 5;
            b.subclass = Some("PayloadMassDriver".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::TUNGSTEN, 40),
                ItemStack::new(Items::SILICON, 50),
                ItemStack::new(Items::GRAPHITE, 20),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(0.5, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6666 — PayloadMassDriver
        {
            let id = registry.register(ContentType::Block, "large-payload-mass-driver")?;
            let mut b = Block::new(id, "large-payload-mass-driver");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.update = true;
            b.solid = true;
            b.configurable = true;
            b.has_power = true;
            b.outline_icon = true;
            b.sync = true;
            b.rotate = true;
            b.outputs_payload = true;
            b.group = BlockGroup::Units;
            b.region_rotated1 = 1;
            b.size = 5;
            b.subclass = Some("PayloadMassDriver".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::PHASE_FABRIC, 10),
                ItemStack::new(Items::TUNGSTEN, 120),
                ItemStack::new(Items::SILICON, 150),
                ItemStack::new(Items::GRAPHITE, 60),
                ItemStack::new(Items::OXIDE, 30),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(3.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6677 — PayloadDeconstructor
        {
            let id = registry.register(ContentType::Block, "small-deconstructor")?;
            let mut b = Block::new(id, "small-deconstructor");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.outputs_payload = false;
            b.accepts_payload = true;
            b.update = true;
            b.rotate = false;
            b.solid = true;
            b.size = 5;
            b.clip_size = 120.0;
            b.has_items = true;
            b.has_power = true;
            b.item_capacity = 100;
            b.item_capacity = 100;
            b.size = 3;
            b.separate_item_capacity = true;
            b.subclass = Some("PayloadDeconstructor".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::BERYLLIUM, 70),
                ItemStack::new(Items::SILICON, 70),
                ItemStack::new(Items::OXIDE, 25),
                ItemStack::new(Items::GRAPHITE, 50),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(1.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6691 — PayloadDeconstructor
        {
            let id = registry.register(ContentType::Block, "deconstructor")?;
            let mut b = Block::new(id, "deconstructor");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.outputs_payload = false;
            b.accepts_payload = true;
            b.update = true;
            b.rotate = false;
            b.solid = true;
            b.size = 5;
            b.clip_size = 120.0;
            b.has_items = true;
            b.has_power = true;
            b.item_capacity = 100;
            b.item_capacity = 320;
            b.size = 5;
            b.separate_item_capacity = true;
            b.subclass = Some("PayloadDeconstructor".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::BERYLLIUM, 250),
                ItemStack::new(Items::OXIDE, 100),
                ItemStack::new(Items::SILICON, 250),
                ItemStack::new(Items::CARBIDE, 50),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(3.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6702 — Constructor
        {
            let id = registry.register(ContentType::Block, "constructor")?;
            let mut config =
                Constructor::new(BlockProducer::new(PayloadBlock::new(id, "constructor")));
            config.producer.payload.block.update = true;
            config.producer.payload.block.sync = true;
            config.producer.payload.block.group = BlockGroup::Payloads;
            config.producer.payload.block.accepts_unit_payloads = true;
            config.producer.payload.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.producer.payload.block.size = 3;
            config.producer.payload.block.update = true;
            config.producer.payload.block.outputs_payload = true;
            config.producer.payload.block.has_items = true;
            config.producer.payload.block.solid = true;
            config.producer.payload.block.has_power = true;
            config.producer.payload.block.accepts_unit_payloads = false;
            config.producer.payload.block.rotate = true;
            config.producer.payload.block.region_rotated1 = 1;
            config.producer.payload.block.size = 3;
            config.producer.payload.block.configurable = true;
            config.producer.payload.block.clear_on_double_tap = true;
            config.producer.payload.block.has_power = true;
            config.producer.payload.block.size = 3;
            config.producer.payload.block.subclass = Some("Constructor".into());
            config.producer.payload.region_suffix = "-dark".into();
            config.producer.build_speed = 0.6;
            config.filter = vec![
                Self::TUNGSTEN_WALL_LARGE,
                Self::BERYLLIUM_WALL_LARGE,
                Self::CARBIDE_WALL_LARGE,
                Self::REINFORCED_SURGE_WALL_LARGE,
                Self::REINFORCED_LIQUID_CONTAINER,
                Self::REINFORCED_CONTAINER,
                Self::BEAM_NODE,
            ];
            config.producer.payload.block.category = Category::Units;
            config.producer.payload.block.build_visibility = BuildVisibility::Shown;
            config.producer.payload.block.requirements = vec![
                ItemStack::new(Items::SILICON, 50),
                ItemStack::new(Items::BERYLLIUM, 75),
                ItemStack::new(Items::TUNGSTEN, 40),
            ];
            config
                .producer
                .payload
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(2.5, 0.0, false)));
            initialize(&mut config.producer.payload.block, items, liquids);
            all.push(config.producer.payload.block.clone());
            payloads
                .definitions
                .insert(id, PayloadDefinition::Constructor(config));
        }

        // Blocks.java:6714 — Constructor
        {
            let id = registry.register(ContentType::Block, "large-constructor")?;
            let mut config = Constructor::new(BlockProducer::new(PayloadBlock::new(
                id,
                "large-constructor",
            )));
            config.producer.payload.block.update = true;
            config.producer.payload.block.sync = true;
            config.producer.payload.block.group = BlockGroup::Payloads;
            config.producer.payload.block.accepts_unit_payloads = true;
            config.producer.payload.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.producer.payload.block.size = 3;
            config.producer.payload.block.update = true;
            config.producer.payload.block.outputs_payload = true;
            config.producer.payload.block.has_items = true;
            config.producer.payload.block.solid = true;
            config.producer.payload.block.has_power = true;
            config.producer.payload.block.accepts_unit_payloads = false;
            config.producer.payload.block.rotate = true;
            config.producer.payload.block.region_rotated1 = 1;
            config.producer.payload.block.size = 3;
            config.producer.payload.block.configurable = true;
            config.producer.payload.block.clear_on_double_tap = true;
            config.producer.payload.block.has_power = true;
            config.producer.payload.block.size = 5;
            config.producer.payload.block.subclass = Some("Constructor".into());
            config.producer.payload.region_suffix = "-dark".into();
            config.producer.build_speed = 5.0;
            config.max_block_size = 4;
            config.min_block_size = 3;
            config.producer.payload.block.category = Category::Units;
            config.producer.payload.block.build_visibility = BuildVisibility::Shown;
            config.producer.payload.block.requirements = vec![
                ItemStack::new(Items::SILICON, 150),
                ItemStack::new(Items::OXIDE, 100),
                ItemStack::new(Items::TUNGSTEN, 200),
                ItemStack::new(Items::THORIUM, 80),
            ];
            config
                .producer
                .payload
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(5.0, 0.0, false)));
            initialize(&mut config.producer.payload.block, items, liquids);
            all.push(config.producer.payload.block.clone());
            payloads
                .definitions
                .insert(id, PayloadDefinition::Constructor(config));
        }

        // Blocks.java:6726 — PayloadLoader
        {
            let id = registry.register(ContentType::Block, "payload-loader")?;
            let mut config = PayloadLoader::new(PayloadBlock::new(id, "payload-loader"));
            config.payload.block.update = true;
            config.payload.block.sync = true;
            config.payload.block.group = BlockGroup::Payloads;
            config.payload.block.accepts_unit_payloads = true;
            config.payload.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.payload.block.has_items = true;
            config.payload.block.has_liquids = true;
            config.payload.block.has_power = true;
            config.payload.block.item_capacity = 100;
            config.payload.block.liquid_capacity = 100.0;
            config.payload.block.update = true;
            config.payload.block.outputs_payload = true;
            config.payload.block.size = 3;
            config.payload.block.rotate = true;
            config.payload.block.can_overdrive = false;
            config.payload.block.has_power = true;
            config.payload.block.size = 3;
            config.payload.block.fog_radius = 5;
            config.payload.block.subclass = Some("PayloadLoader".into());
            config.payload.region_suffix = "-dark".into();
            config.payload.block.category = Category::Units;
            config.payload.block.build_visibility = BuildVisibility::Shown;
            config.payload.block.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 80),
                ItemStack::new(Items::SILICON, 160),
                ItemStack::new(Items::TUNGSTEN, 90),
            ];
            config
                .payload
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(2.0, 0.0, false)));
            config.init();
            initialize(&mut config.payload.block, items, liquids);
            all.push(config.payload.block.clone());
            payloads
                .definitions
                .insert(id, PayloadDefinition::Loader(config));
        }

        // Blocks.java:6735 — PayloadUnloader
        {
            let id = registry.register(ContentType::Block, "payload-unloader")?;
            let mut config = PayloadUnloader::new(PayloadBlock::new(id, "payload-unloader"));
            config.loader.payload.block.update = true;
            config.loader.payload.block.sync = true;
            config.loader.payload.block.group = BlockGroup::Payloads;
            config.loader.payload.block.accepts_unit_payloads = true;
            config.loader.payload.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.loader.payload.block.has_items = true;
            config.loader.payload.block.has_liquids = true;
            config.loader.payload.block.has_power = true;
            config.loader.payload.block.item_capacity = 100;
            config.loader.payload.block.liquid_capacity = 100.0;
            config.loader.payload.block.update = true;
            config.loader.payload.block.outputs_payload = true;
            config.loader.payload.block.size = 3;
            config.loader.payload.block.rotate = true;
            config.loader.payload.block.can_overdrive = false;
            config.loader.payload.block.outputs_power = true;
            config.loader.payload.block.consumes_power = true;
            config.loader.payload.block.outputs_liquid = true;
            config.loader.payload.block.can_overdrive = false;
            config.loader.payload.block.has_power = true;
            config.loader.payload.block.size = 3;
            config.loader.payload.block.fog_radius = 5;
            config.loader.payload.block.subclass = Some("PayloadUnloader".into());
            config.loader.payload.region_suffix = "-dark".into();
            config.loader.payload.block.category = Category::Units;
            config.loader.payload.block.build_visibility = BuildVisibility::Shown;
            config.loader.payload.block.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 140),
                ItemStack::new(Items::SILICON, 220),
                ItemStack::new(Items::TUNGSTEN, 180),
            ];
            config
                .loader
                .payload
                .block
                .add_consumer(Consumer::Power(ConsumePower::new(2.0, 0.0, false)));
            config.loader.init();
            initialize(&mut config.loader.payload.block, items, liquids);
            all.push(config.loader.payload.block.clone());
            payloads
                .definitions
                .insert(id, PayloadDefinition::Unloader(config));
        }

        // Blocks.java:6747 — PowerSource
        {
            let id = registry.register(ContentType::Block, "power-source")?;
            let mut b = Block::new(id, "power-source");
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.configurable = true;
            b.ignore_resize_config = true;
            b.consumes_power = false;
            b.outputs_power = false;
            b.can_overdrive = false;
            b.swap_diagonal_placement = true;
            b.schematic_priority = -10;
            b.draw_disabled = false;
            b.env_enabled |= env::SPACE;
            b.destructible = true;
            b.delay_landing_config = true;
            b.draw_cached = true;
            b.update = false;
            b.outputs_power = true;
            b.consumes_power = false;
            b.draw_disabled = true;
            b.env_enabled = env::ANY;
            b.always_unlocked = true;
            b.subclass = Some("PowerSource".into());
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::SandboxOnly;
            b.requirements = vec![];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6753 — PowerVoid
        {
            let id = registry.register(ContentType::Block, "power-void")?;
            let mut b = Block::new(id, "power-void");
            b.update = true;
            b.solid = true;
            b.has_power = true;
            b.group = BlockGroup::Power;
            b.env_enabled = env::ANY;
            b.enable_draw_status = false;
            b.always_unlocked = true;
            b.subclass = Some("PowerVoid".into());
            b.category = Category::Power;
            b.build_visibility = BuildVisibility::SandboxOnly;
            b.requirements = vec![];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6758 — ItemSource
        {
            let id = registry.register(ContentType::Block, "item-source")?;
            let mut b = Block::new(id, "item-source");
            b.has_items = true;
            b.update = true;
            b.solid = true;
            b.group = BlockGroup::Transportation;
            b.configurable = true;
            b.save_config = true;
            b.no_update_disabled = true;
            b.env_enabled = env::ANY;
            b.clear_on_double_tap = true;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.always_unlocked = true;
            b.subclass = Some("ItemSource".into());
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::SandboxOnly;
            b.requirements = vec![];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6763 — ItemVoid
        {
            let id = registry.register(ContentType::Block, "item-void")?;
            let mut b = Block::new(id, "item-void");
            b.group = BlockGroup::Transportation;
            b.update = true;
            b.solid = true;
            b.accepts_items = true;
            b.env_enabled = env::ANY;
            b.always_unlocked = true;
            b.subclass = Some("ItemVoid".into());
            b.category = Category::Distribution;
            b.build_visibility = BuildVisibility::SandboxOnly;
            b.requirements = vec![];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6768 — LiquidSource
        {
            let id = registry.register(ContentType::Block, "liquid-source")?;
            let mut b = Block::new(id, "liquid-source");
            b.update = true;
            b.solid = true;
            b.has_liquids = true;
            b.liquid_capacity = 10000.0;
            b.configurable = true;
            b.outputs_liquid = true;
            b.save_config = true;
            b.no_update_disabled = true;
            b.display_flow = false;
            b.group = BlockGroup::Liquids;
            b.env_enabled = env::ANY;
            b.clear_on_double_tap = true;
            b.always_unlocked = true;
            b.floating = true;
            b.subclass = Some("LiquidSource".into());
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::SandboxOnly;
            b.requirements = vec![];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6774 — LiquidVoid
        {
            let id = registry.register(ContentType::Block, "liquid-void")?;
            let mut b = Block::new(id, "liquid-void");
            b.has_liquids = true;
            b.solid = true;
            b.update = true;
            b.group = BlockGroup::Liquids;
            b.env_enabled = env::ANY;
            b.liquid_capacity = 10000.0;
            b.always_unlocked = true;
            b.floating = true;
            b.subclass = Some("LiquidVoid".into());
            b.category = Category::Liquid;
            b.build_visibility = BuildVisibility::SandboxOnly;
            b.requirements = vec![];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6780 — PayloadSource
        {
            let id = registry.register(ContentType::Block, "payload-source")?;
            let mut b = Block::new(id, "payload-source");
            b.update = true;
            b.sync = true;
            b.group = BlockGroup::Payloads;
            b.accepts_unit_payloads = true;
            b.env_enabled |= env::SPACE | env::UNDERWATER;
            b.size = 3;
            b.update = true;
            b.outputs_payload = true;
            b.has_power = false;
            b.rotate = true;
            b.configurable = true;
            b.selection_rows = 8;
            b.selection_columns = 8;
            b.clip_size = 120.0;
            b.no_update_disabled = true;
            b.clear_on_double_tap = true;
            b.region_rotated1 = 1;
            b.accepts_unit_payloads = false;
            b.commandable = true;
            b.size = 5;
            b.always_unlocked = true;
            b.subclass = Some("PayloadSource".into());
            b.category = Category::Units;
            b.build_visibility = BuildVisibility::SandboxOnly;
            b.requirements = vec![];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6786 — PayloadVoid
        {
            let id = registry.register(ContentType::Block, "payload-void")?;
            let mut config = PayloadVoid::new(PayloadBlock::new(id, "payload-void"));
            config.payload.block.update = true;
            config.payload.block.sync = true;
            config.payload.block.group = BlockGroup::Payloads;
            config.payload.block.accepts_unit_payloads = true;
            config.payload.block.env_enabled |= env::SPACE | env::UNDERWATER;
            config.payload.block.outputs_payload = false;
            config.payload.block.accepts_payload = true;
            config.payload.block.update = true;
            config.payload.block.rotate = false;
            config.payload.block.size = 3;
            config.payload.block.clip_size = 120.0;
            config.payload.block.size = 5;
            config.payload.block.always_unlocked = true;
            config.payload.block.subclass = Some("PayloadVoid".into());
            config.payload.block.category = Category::Units;
            config.payload.block.build_visibility = BuildVisibility::SandboxOnly;
            config.payload.block.requirements = vec![];
            initialize(&mut config.payload.block, items, liquids);
            all.push(config.payload.block.clone());
            payloads
                .definitions
                .insert(id, PayloadDefinition::Void(config));
        }

        // Blocks.java:6792 — HeatProducer
        {
            let id = registry.register(ContentType::Block, "heat-source")?;
            let mut config = HeatProducer::new(GenericCrafter::new(id, "heat-source"));
            config.crafter.block.update = true;
            config.crafter.block.solid = true;
            config.crafter.block.has_items = true;
            config.crafter.block.ambient_sound = "loopMachine".into();
            config.crafter.block.sync = true;
            config.crafter.block.ambient_sound_volume = 0.03;
            config.crafter.block.flags = vec![BlockFlag::Factory];
            config.crafter.block.draw_arrow = false;
            config.crafter.block.rotate_draw = false;
            config.crafter.block.rotate = true;
            config.crafter.block.can_overdrive = false;
            config.crafter.block.draw_arrow = true;
            config.crafter.block.flags = vec![];
            config.crafter.block.rotate_draw = false;
            config.crafter.block.size = 1;
            config.crafter.block.region_rotated1 = 1;
            config.crafter.block.item_capacity = 0;
            config.crafter.block.always_unlocked = true;
            config.crafter.block.ambient_sound = "none".into();
            config.crafter.block.all_database_tabs = true;
            config.crafter.block.subclass = Some("HeatProducer".into());
            config.crafter.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawHeatOutput::default().into(),
            ]);
            config.crafter.drawer = Drawer::multi(vec![
                DrawDefault::default().into(),
                DrawHeatOutput::default().into(),
            ]);
            config.heat_output = 1000.0;
            config.warmup_rate = 1000.0;
            config.crafter.block.category = Category::Crafting;
            config.crafter.block.build_visibility = BuildVisibility::SandboxOnly;
            config.crafter.block.requirements = vec![];
            config.crafter.init(None, None);
            initialize(&mut config.crafter.block, items, liquids);
            all.push(config.crafter.block.clone());
            production
                .blocks
                .insert(id, ProductionBlock::HeatProducer(config));
        }

        // Blocks.java:6806 — TargetDummy
        {
            let id = registry.register(ContentType::Block, "target-dummy")?;
            let mut b = Block::new(id, "target-dummy");
            b.update = true;
            b.always_update_in_units = true;
            b.configurable = true;
            b.logic_configurable = true;
            b.under_bullets = true;
            b.targetable = false;
            b.allowed_in_payloads = false;
            b.can_overdrive = false;
            b.save_config = true;
            b.size = 2;
            b.always_unlocked = true;
            b.subclass = Some("TargetDummy".into());
            b.category = Category::Defense;
            b.build_visibility = BuildVisibility::SandboxOnly;
            b.requirements = vec![];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6813 — LightBlock
        {
            let id = registry.register(ContentType::Block, "illuminator")?;
            let mut b = Block::new(id, "illuminator");
            b.has_power = true;
            b.update = true;
            b.configurable = true;
            b.save_config = true;
            b.env_enabled |= env::SPACE;
            b.swap_diagonal_placement = true;
            b.subclass = Some("LightBlock".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::LightingOnly;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 12),
                ItemStack::new(Items::SILICON, 8),
                ItemStack::new(Items::LEAD, 8),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(0.05, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6824 — LegacyMechPad
        {
            let id = registry.register(ContentType::Block, "legacy-mech-pad")?;
            let mut b = Block::new(id, "legacy-mech-pad");
            b.in_editor = false;
            b.generate_icons = false;
            b.update = true;
            b.has_power = true;
            b.subclass = Some("LegacyMechPad".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6825 — LegacyUnitFactory
        {
            let id = registry.register(ContentType::Block, "legacy-unit-factory")?;
            let mut b = Block::new(id, "legacy-unit-factory");
            b.in_editor = false;
            b.generate_icons = false;
            b.update = true;
            b.has_power = true;
            b.has_items = true;
            b.solid = false;
            b.subclass = Some("LegacyUnitFactory".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6826 — LegacyUnitFactory
        {
            let id = registry.register(ContentType::Block, "legacy-unit-factory-air")?;
            let mut b = Block::new(id, "legacy-unit-factory-air");
            b.in_editor = false;
            b.generate_icons = false;
            b.update = true;
            b.has_power = true;
            b.has_items = true;
            b.solid = false;
            b.subclass = Some("LegacyUnitFactory".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6829 — LegacyUnitFactory
        {
            let id = registry.register(ContentType::Block, "legacy-unit-factory-ground")?;
            let mut b = Block::new(id, "legacy-unit-factory-ground");
            b.in_editor = false;
            b.generate_icons = false;
            b.update = true;
            b.has_power = true;
            b.has_items = true;
            b.solid = false;
            b.subclass = Some("LegacyUnitFactory".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6833 — LegacyCommandCenter
        {
            let id = registry.register(ContentType::Block, "command-center")?;
            let mut b = Block::new(id, "command-center");
            b.in_editor = false;
            b.generate_icons = false;
            b.update = true;
            b.size = 2;
            b.subclass = Some("LegacyCommandCenter".into());
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6840 — LaunchPad
        {
            let id = registry.register(ContentType::Block, "launch-pad")?;
            let mut b = Block::new(id, "launch-pad");
            b.has_items = true;
            b.solid = true;
            b.update = true;
            b.configurable = true;
            b.flags = vec![BlockFlag::LaunchPad];
            b.size = 3;
            b.item_capacity = 100;
            b.has_power = true;
            b.subclass = Some("LaunchPad".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::LegacyLaunchPadOnly;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 350),
                ItemStack::new(Items::SILICON, 140),
                ItemStack::new(Items::LEAD, 200),
                ItemStack::new(Items::TITANIUM, 150),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(4.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6850 — LaunchPad
        {
            let id = registry.register(ContentType::Block, "advanced-launch-pad")?;
            let mut b = Block::new(id, "advanced-launch-pad");
            b.has_items = true;
            b.solid = true;
            b.update = true;
            b.configurable = true;
            b.flags = vec![BlockFlag::LaunchPad];
            b.size = 4;
            b.item_capacity = 100;
            b.liquid_capacity = 40.0;
            b.has_power = true;
            b.subclass = Some("LaunchPad".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::NotLegacyLaunchPadOnly;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 350),
                ItemStack::new(Items::SILICON, 250),
                ItemStack::new(Items::LEAD, 300),
                ItemStack::new(Items::TITANIUM, 200),
            ];
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::OIL,
                9.0 / 60.0,
            )));
            b.add_consumer(Consumer::Power(ConsumePower::new(8.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6862 — LandingPad
        {
            let id = registry.register(ContentType::Block, "landing-pad")?;
            let mut b = Block::new(id, "landing-pad");
            b.has_items = true;
            b.has_liquids = true;
            b.solid = true;
            b.update = true;
            b.configurable = true;
            b.accepts_items = false;
            b.can_overdrive = false;
            b.emit_light = true;
            b.light_radius = 90.0;
            b.size = 4;
            b.item_capacity = 100;
            b.liquid_capacity = 3000.0;
            b.subclass = Some("LandingPad".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::NotLegacyLaunchPadOnly;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 200),
                ItemStack::new(Items::GRAPHITE, 100),
                ItemStack::new(Items::TITANIUM, 100),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6873 — Accelerator
        {
            let id = registry.register(ContentType::Block, "interplanetary-accelerator")?;
            let mut b = Block::new(id, "interplanetary-accelerator");
            b.update = true;
            b.solid = true;
            b.has_items = true;
            b.has_power = true;
            b.item_capacity = 8000;
            b.configurable = true;
            b.emit_light = true;
            b.light_radius = 70.0;
            b.light_color = Pal::ACCENT;
            b.research_cost_multiplier = 0.1;
            b.size = 7;
            b.has_power = true;
            b.build_cost_multiplier = 0.5;
            b.scaled_health = 80.0;
            b.subclass = Some("Accelerator".into());
            b.category = Category::Effect;
            b.build_visibility = BuildVisibility::CampaignOnly;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 16000),
                ItemStack::new(Items::SILICON, 11000),
                ItemStack::new(Items::THORIUM, 13000),
                ItemStack::new(Items::TITANIUM, 12000),
                ItemStack::new(Items::SURGE_ALLOY, 6000),
                ItemStack::new(Items::PHASE_FABRIC, 5000),
            ];
            b.add_consumer(Consumer::Power(ConsumePower::new(10.0, 0.0, false)));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6887 — MessageBlock
        {
            let id = registry.register(ContentType::Block, "message")?;
            let mut b = Block::new(id, "message");
            let mut config = MessageBlock::default();
            config.apply(&mut b);
            b.configurable = true;
            b.solid = true;
            b.destructible = true;
            b.group = BlockGroup::Logic;
            b.draw_disabled = false;
            b.env_enabled = env::ANY;
            b.subclass = Some("MessageBlock".into());
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 5),
                ItemStack::new(Items::COPPER, 5),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logic_definitions.insert(id, LogicDefinition::Message(config));
        }

        // Blocks.java:6891 — SwitchBlock
        {
            let id = registry.register(ContentType::Block, "switch")?;
            let mut b = Block::new(id, "switch");
            b.configurable = true;
            b.update = true;
            b.draw_disabled = false;
            b.auto_reset_enabled = false;
            b.group = BlockGroup::Logic;
            b.env_enabled = env::ANY;
            b.subclass = Some("SwitchBlock".into());
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 5),
                ItemStack::new(Items::COPPER, 5),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6895 — LogicBlock
        {
            let id = registry.register(ContentType::Block, "micro-processor")?;
            let mut b = Block::new(id, "micro-processor");
            let mut config = LogicBlock::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.configurable = true;
            b.group = BlockGroup::Logic;
            b.schematic_priority = 5;
            b.ignore_resize_config = true;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.env_enabled = env::ANY;
            b.size = 1;
            b.subclass = Some("LogicBlock".into());
            config.instructions_per_tick = 2;
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::COPPER, 90),
                ItemStack::new(Items::LEAD, 50),
                ItemStack::new(Items::SILICON, 50),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logic_definitions.insert(id, LogicDefinition::Processor(config));
        }

        // Blocks.java:6902 — LogicBlock
        {
            let id = registry.register(ContentType::Block, "logic-processor")?;
            let mut b = Block::new(id, "logic-processor");
            let mut config = LogicBlock::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.configurable = true;
            b.group = BlockGroup::Logic;
            b.schematic_priority = 5;
            b.ignore_resize_config = true;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.env_enabled = env::ANY;
            b.size = 2;
            b.subclass = Some("LogicBlock".into());
            config.instructions_per_tick = 8;
            config.range = 8.0 * 22.0;
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 320),
                ItemStack::new(Items::SILICON, 80),
                ItemStack::new(Items::GRAPHITE, 60),
                ItemStack::new(Items::THORIUM, 50),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logic_definitions.insert(id, LogicDefinition::Processor(config));
        }

        // Blocks.java:6910 — LogicBlock
        {
            let id = registry.register(ContentType::Block, "hyper-processor")?;
            let mut b = Block::new(id, "hyper-processor");
            let mut config = LogicBlock::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.configurable = true;
            b.group = BlockGroup::Logic;
            b.schematic_priority = 5;
            b.ignore_resize_config = true;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.env_enabled = env::ANY;
            b.has_liquids = true;
            b.size = 3;
            b.subclass = Some("LogicBlock".into());
            config.instructions_per_tick = 25;
            config.range = 8.0 * 42.0;
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 450),
                ItemStack::new(Items::SILICON, 150),
                ItemStack::new(Items::THORIUM, 75),
                ItemStack::new(Items::SURGE_ALLOY, 50),
            ];
            b.add_consumer(Consumer::Liquid(ConsumeLiquid::new(
                Liquids::CRYOFLUID,
                0.08,
            )));
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logic_definitions.insert(id, LogicDefinition::Processor(config));
        }

        // Blocks.java:6921 — MemoryBlock
        {
            let id = registry.register(ContentType::Block, "memory-cell")?;
            let mut b = Block::new(id, "memory-cell");
            let mut config = MemoryBlock::default();
            config.apply(&mut b);
            b.destructible = true;
            b.solid = true;
            b.group = BlockGroup::Logic;
            b.draw_disabled = false;
            b.env_enabled = env::ANY;
            b.can_overdrive = false;
            b.subclass = Some("MemoryBlock".into());
            config.memory_capacity = 64;
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 30),
                ItemStack::new(Items::SILICON, 30),
                ItemStack::new(Items::COPPER, 30),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logic_definitions.insert(id, LogicDefinition::Memory(config));
        }

        // Blocks.java:6927 — MemoryBlock
        {
            let id = registry.register(ContentType::Block, "memory-bank")?;
            let mut b = Block::new(id, "memory-bank");
            let mut config = MemoryBlock::default();
            config.apply(&mut b);
            b.destructible = true;
            b.solid = true;
            b.group = BlockGroup::Logic;
            b.draw_disabled = false;
            b.env_enabled = env::ANY;
            b.can_overdrive = false;
            b.size = 2;
            b.subclass = Some("MemoryBlock".into());
            config.memory_capacity = 512;
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 80),
                ItemStack::new(Items::SILICON, 80),
                ItemStack::new(Items::PHASE_FABRIC, 30),
                ItemStack::new(Items::COPPER, 30),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logic_definitions.insert(id, LogicDefinition::Memory(config));
        }

        // Blocks.java:6934 — LogicDisplay
        {
            let id = registry.register(ContentType::Block, "logic-display")?;
            let mut b = Block::new(id, "logic-display");
            let mut config = LogicDisplay::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.can_overdrive = false;
            b.group = BlockGroup::Logic;
            b.draw_disabled = false;
            b.env_enabled = env::ANY;
            b.size = 3;
            b.subclass = Some("LogicDisplay".into());
            config.display_size = 80;
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 100),
                ItemStack::new(Items::SILICON, 50),
                ItemStack::new(Items::METAGLASS, 50),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logic_definitions.insert(id, LogicDefinition::Display(config));
        }

        // Blocks.java:6942 — LogicDisplay
        {
            let id = registry.register(ContentType::Block, "large-logic-display")?;
            let mut b = Block::new(id, "large-logic-display");
            let mut config = LogicDisplay::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.can_overdrive = false;
            b.group = BlockGroup::Logic;
            b.draw_disabled = false;
            b.env_enabled = env::ANY;
            b.size = 6;
            b.subclass = Some("LogicDisplay".into());
            config.display_size = 176;
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 200),
                ItemStack::new(Items::SILICON, 150),
                ItemStack::new(Items::METAGLASS, 100),
                ItemStack::new(Items::PHASE_FABRIC, 75),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logic_definitions.insert(id, LogicDefinition::Display(config));
        }

        // Blocks.java:6950 — TileableLogicDisplay
        {
            let id = registry.register(ContentType::Block, "tile-logic-display")?;
            let mut b = Block::new(id, "tile-logic-display");
            b.update = true;
            b.solid = true;
            b.can_overdrive = false;
            b.group = BlockGroup::Logic;
            b.draw_disabled = false;
            b.env_enabled = env::ANY;
            b.allow_rectangle_placement = true;
            b.subclass = Some("TileableLogicDisplay".into());
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::LEAD, 8),
                ItemStack::new(Items::SILICON, 8),
                ItemStack::new(Items::METAGLASS, 8),
                ItemStack::new(Items::PHASE_FABRIC, 3),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6954 — CanvasBlock
        {
            let id = registry.register(ContentType::Block, "canvas")?;
            let mut b = Block::new(id, "canvas");
            b.configurable = true;
            b.destructible = true;
            b.can_overdrive = false;
            b.solid = true;
            b.size = 2;
            b.subclass = Some("CanvasBlock".into());
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 10),
                ItemStack::new(Items::BERYLLIUM, 10),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6963 — CanvasBlock
        {
            let id = registry.register(ContentType::Block, "large-canvas")?;
            let mut b = Block::new(id, "large-canvas");
            b.configurable = true;
            b.destructible = true;
            b.can_overdrive = false;
            b.solid = true;
            b.size = 3;
            b.subclass = Some("CanvasBlock".into());
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::SILICON, 15),
                ItemStack::new(Items::BERYLLIUM, 15),
                ItemStack::new(Items::SURGE_ALLOY, 5),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }

        // Blocks.java:6992 — MessageBlock
        {
            let id = registry.register(ContentType::Block, "reinforced-message")?;
            let mut b = Block::new(id, "reinforced-message");
            let mut config = MessageBlock::default();
            config.apply(&mut b);
            b.configurable = true;
            b.solid = true;
            b.destructible = true;
            b.group = BlockGroup::Logic;
            b.draw_disabled = false;
            b.env_enabled = env::ANY;
            b.health = 100;
            b.crush_fragile = true;
            b.subclass = Some("MessageBlock".into());
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::Shown;
            b.requirements = vec![
                ItemStack::new(Items::GRAPHITE, 10),
                ItemStack::new(Items::BERYLLIUM, 5),
            ];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logic_definitions.insert(id, LogicDefinition::Message(config));
        }

        // Blocks.java:6998 — LogicBlock
        {
            let id = registry.register(ContentType::Block, "world-processor")?;
            let mut b = Block::new(id, "world-processor");
            let mut config = LogicBlock::default();
            config.apply(&mut b);
            b.update = true;
            b.solid = true;
            b.configurable = true;
            b.group = BlockGroup::Logic;
            b.schematic_priority = 5;
            b.ignore_resize_config = true;
            b.draw_cached = true;
            b.draw_dynamic = false;
            b.env_enabled = env::ANY;
            b.can_overdrive = false;
            b.targetable = false;
            b.force_dark = true;
            b.privileged = true;
            b.size = 1;
            b.subclass = Some("LogicBlock".into());
            config.instructions_per_tick = 8;
            config.max_instructions_per_tick = 1000;
            config.range = f32::MAX;
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::WorldProcessorOnly;
            b.requirements = vec![];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logic_definitions.insert(id, LogicDefinition::Processor(config));
        }

        // Blocks.java:7011 — MemoryBlock
        {
            let id = registry.register(ContentType::Block, "world-cell")?;
            let mut b = Block::new(id, "world-cell");
            let mut config = MemoryBlock::default();
            config.apply(&mut b);
            b.destructible = true;
            b.solid = true;
            b.group = BlockGroup::Logic;
            b.draw_disabled = false;
            b.env_enabled = env::ANY;
            b.can_overdrive = false;
            b.targetable = false;
            b.privileged = true;
            b.force_dark = true;
            b.subclass = Some("MemoryBlock".into());
            config.memory_capacity = 512;
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::WorldProcessorOnly;
            b.requirements = vec![];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logic_definitions.insert(id, LogicDefinition::Memory(config));
        }

        // Blocks.java:7020 — MessageBlock
        {
            let id = registry.register(ContentType::Block, "world-message")?;
            let mut b = Block::new(id, "world-message");
            let mut config = MessageBlock::default();
            config.apply(&mut b);
            b.configurable = true;
            b.solid = true;
            b.destructible = true;
            b.group = BlockGroup::Logic;
            b.draw_disabled = false;
            b.env_enabled = env::ANY;
            b.targetable = false;
            b.privileged = true;
            b.subclass = Some("MessageBlock".into());
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::WorldProcessorOnly;
            b.requirements = vec![];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
            logic_definitions.insert(id, LogicDefinition::Message(config));
        }

        // Blocks.java:7027 — SwitchBlock
        {
            let id = registry.register(ContentType::Block, "world-switch")?;
            let mut b = Block::new(id, "world-switch");
            b.configurable = true;
            b.update = true;
            b.draw_disabled = false;
            b.auto_reset_enabled = false;
            b.group = BlockGroup::Logic;
            b.env_enabled = env::ANY;
            b.targetable = false;
            b.privileged = true;
            b.subclass = Some("SwitchBlock".into());
            b.category = Category::Logic;
            b.build_visibility = BuildVisibility::WorldProcessorOnly;
            b.requirements = vec![];
            initialize(&mut b, items, liquids);
            all.push(b.clone());
        }
        {
            let liquid = floors[&Self::TAINTED_WATER].clone();
            let variants = all[Self::DARKSAND as usize].variants;
            let target = floors.get_mut(&Self::DARKSAND_TAINTED_WATER).unwrap();
            target.is_liquid = true;
            target.block.variants = variants;
            target.status = liquid.status;
            target.liquid_drop = liquid.liquid_drop;
            target.block.cache_layer = liquid.block.cache_layer;
            target.shallow = true;
            all[Self::DARKSAND_TAINTED_WATER as usize] = target.block.clone();
        }
        {
            let liquid = floors[&Self::WATER].clone();
            let variants = all[Self::SAND as usize].variants;
            let target = floors.get_mut(&Self::SAND_WATER).unwrap();
            target.is_liquid = true;
            target.block.variants = variants;
            target.status = liquid.status;
            target.liquid_drop = liquid.liquid_drop;
            target.block.cache_layer = liquid.block.cache_layer;
            target.shallow = true;
            all[Self::SAND_WATER as usize] = target.block.clone();
        }
        {
            let liquid = floors[&Self::WATER].clone();
            let variants = all[Self::DARKSAND as usize].variants;
            let target = floors.get_mut(&Self::DARKSAND_WATER).unwrap();
            target.is_liquid = true;
            target.block.variants = variants;
            target.status = liquid.status;
            target.liquid_drop = liquid.liquid_drop;
            target.block.cache_layer = liquid.block.cache_layer;
            target.shallow = true;
            all[Self::DARKSAND_WATER as usize] = target.block.clone();
        }
        floors.get_mut(&Self::METAL_FLOOR).unwrap().wall = Self::DARK_METAL;
        floors.get_mut(&Self::METAL_FLOOR_DAMAGED).unwrap().wall = Self::DARK_METAL;
        floors.get_mut(&Self::METAL_FLOOR2).unwrap().wall = Self::DARK_METAL;
        floors.get_mut(&Self::METAL_FLOOR3).unwrap().wall = Self::DARK_METAL;
        floors.get_mut(&Self::METAL_FLOOR4).unwrap().wall = Self::DARK_METAL;
        floors.get_mut(&Self::METAL_FLOOR5).unwrap().wall = Self::DARK_METAL;
        floors.get_mut(&Self::DARK_PANEL1).unwrap().wall = Self::DARK_METAL;
        floors.get_mut(&Self::DARK_PANEL2).unwrap().wall = Self::DARK_METAL;
        floors.get_mut(&Self::DARK_PANEL3).unwrap().wall = Self::DARK_METAL;
        floors.get_mut(&Self::DARK_PANEL4).unwrap().wall = Self::DARK_METAL;
        floors.get_mut(&Self::DARK_PANEL5).unwrap().wall = Self::DARK_METAL;
        floors.get_mut(&Self::DARK_PANEL6).unwrap().wall = Self::DARK_METAL;
        for floor in floors.values_mut() {
            if floor.block.id != Self::AIR {
                floor.init(|name| registry.id(ContentType::Block, name));
            }
        }
        Ok(Self {
            all,
            floors,
            static_walls,
            environment,
            logic_definitions,
            payloads,
            logistics,
            production,
            defense,
        })
    }
    pub fn get(&self, id: ContentId) -> &Block {
        &self.all[id as usize]
    }
    pub fn into_world(
        self,
        items: Vec<crate::type_::Item>,
        liquids: Vec<crate::type_::Liquid>,
    ) -> crate::core::World {
        let mut world = crate::core::World::new(self.all, items.len(), liquids.len());
        world.items = items;
        world.liquids = liquids;
        world.floors = self.floors;
        world.static_walls = self.static_walls;
        world.environment = self.environment;
        world.processors.definitions = self.logic_definitions;
        world.payloads = self.payloads;
        world.logistics = self.logistics;
        world.production = self.production;
        world.defense = self.defense;
        world
    }
}
fn initialize(block: &mut Block, items: &[Item], liquids: &[Liquid]) {
    block.requirements.sort_by_key(|stack| stack.item);
    block.init_consumers(items, liquids);
    block.init_geometry(|item| items[item as usize].health_scaling);
    if !block.requirements.is_empty() && block.build_time < 0.0 {
        block.build_time = block
            .requirements
            .iter()
            .map(|stack| stack.amount as f32 * items[stack.item as usize].cost)
            .sum();
    }
    if block.build_time < 0.0 {
        block.build_time = 20.0;
    }
    block.build_time *= block.build_cost_multiplier;
}
impl Blocks {
    /// Registers concrete turret ammunition in the same combat definition store used by units.
    pub fn load_turrets(world: &mut crate::core::World, combat: &mut CombatWorld) {
        {
            let id = Self::DUO;
            let mut config = ItemTurret::new(id, "duo");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.ammo_types = vec![
                (Items::COPPER, {
                    let mut bullet = BasicBulletType::new(2.5, 9.0);
                    bullet.width = 7.0;
                    bullet.height = 9.0;
                    bullet.lifetime = 60.0;
                    bullet.ammo_multiplier = 2.0;
                    bullet.hit_effect = "hitBulletColor".into();
                    bullet.despawn_effect = "hitBulletColor".into();
                    bullet.hit_color = Pal::COPPER_AMMO_BACK;
                    bullet.back_color = Pal::COPPER_AMMO_BACK;
                    bullet.trail_color = Pal::COPPER_AMMO_BACK;
                    bullet.front_color = Pal::COPPER_AMMO_FRONT;
                    combat.register_definition(bullet.into())
                }),
                (Items::GRAPHITE, {
                    let mut bullet = BasicBulletType::new(3.5, 18.0);
                    bullet.width = 9.0;
                    bullet.height = 12.0;
                    bullet.ammo_multiplier = 4.0;
                    bullet.lifetime = 60.0;
                    bullet.reload_multiplier = 0.8;
                    bullet.range_change = 16.0;
                    bullet.hit_effect = "hitBulletColor".into();
                    bullet.despawn_effect = "hitBulletColor".into();
                    bullet.hit_color = Pal::GRAPHITE_AMMO_BACK;
                    bullet.back_color = Pal::GRAPHITE_AMMO_BACK;
                    bullet.trail_color = Pal::GRAPHITE_AMMO_BACK;
                    bullet.front_color = Pal::GRAPHITE_AMMO_FRONT;
                    combat.register_definition(bullet.into())
                }),
                (Items::SILICON, {
                    let mut bullet = BasicBulletType::new(3.0, 12.0);
                    bullet.width = 7.0;
                    bullet.height = 9.0;
                    bullet.homing_power = 0.2;
                    bullet.reload_multiplier = 1.5;
                    bullet.ammo_multiplier = 5.0;
                    bullet.lifetime = 60.0;
                    bullet.trail_length = 5;
                    bullet.trail_width = 1.5;
                    bullet.hit_effect = "hitBulletColor".into();
                    bullet.despawn_effect = "hitBulletColor".into();
                    bullet.hit_color = Pal::SILICON_AMMO_BACK;
                    bullet.back_color = Pal::SILICON_AMMO_BACK;
                    bullet.trail_color = Pal::SILICON_AMMO_BACK;
                    bullet.front_color = Pal::SILICON_AMMO_FRONT;
                    combat.register_definition(bullet.into())
                }),
            ];
            config.shoot = {
                let mut shoot = ShootAlternate::new(3.5);
                Pattern::Alternate(shoot)
            };
            config.recoils = 2;
            config.drawer = {
                let mut draw = DrawTurret::default();
                draw.parts.push({
                    let mut part = RegionPart::new("-barrel-l");
                    part.progress = PartProgress::Recoil;
                    part.move_y = -1.5;
                    let mut part: DrawPart = part.into();
                    part.recoil_index = 0;
                    part.under = true;
                    part
                });
                draw.parts.push({
                    let mut part = RegionPart::new("-barrel-r");
                    part.progress = PartProgress::Recoil;
                    part.move_y = -1.5;
                    let mut part: DrawPart = part.into();
                    part.recoil_index = 1;
                    part.under = true;
                    part
                });
                draw.into()
            };
            config.shoot_sound = "shootDuo".into();
            config.recoil = 0.5;
            config.shoot_y = 3.0;
            config.reload = 20.0;
            config.range = 160.0;
            config.shoot_cone = 15.0;
            config.ammo_use_effect = "casing1".into();
            config.inaccuracy = 2.0;
            config.rotate_speed = 10.0;
            {
                let mut coolant = ConsumeCoolant::new(0.1);
                coolant.base.optional = true;
                coolant.base.booster = true;
                coolant.base.update = false;
                config.coolant = Some(TurretCoolant::Coolant(coolant.clone()));
                config.block.add_consumer(Consumer::Coolant(coolant));
            }
            config.coolant_multiplier = 10.0;
            config.limit_range(&mut combat.bullet_types, 5.0);
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Item(config));
        }
        {
            let id = Self::SCATTER;
            let mut config = ItemTurret::new(id, "scatter");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.ammo_types = vec![
                (Items::SCRAP, {
                    let mut bullet = FlakBulletType::new(4.0, 3.0);
                    bullet.lifetime = 60.0;
                    bullet.ammo_multiplier = 5.0;
                    bullet.shoot_effect = "shootSmall".into();
                    bullet.reload_multiplier = 0.5;
                    bullet.width = 6.0;
                    bullet.height = 8.0;
                    bullet.hit_effect = "flakExplosion".into();
                    bullet.splash_damage = 22.0 * 1.5;
                    bullet.splash_damage_radius = 24.0;
                    bullet.front_color = Pal::SCRAP_AMMO_FRONT;
                    bullet.back_color = Pal::SCRAP_AMMO_BACK;
                    bullet.hit_color = Pal::SCRAP_AMMO_BACK;
                    bullet.despawn_effect = "hitBulletColor".into();
                    combat.register_definition(bullet.into())
                }),
                (Items::LEAD, {
                    let mut bullet = FlakBulletType::new(4.2, 3.0);
                    bullet.lifetime = 60.0;
                    bullet.ammo_multiplier = 4.0;
                    bullet.shoot_effect = "shootSmall".into();
                    bullet.width = 6.0;
                    bullet.height = 8.0;
                    bullet.hit_effect = "flakExplosion".into();
                    bullet.splash_damage = 27.0 * 1.5;
                    bullet.splash_damage_radius = 15.0;
                    combat.register_definition(bullet.into())
                }),
                (Items::METAGLASS, {
                    let mut bullet = FlakBulletType::new(4.0, 3.0);
                    bullet.back_color = Pal::GLASS_AMMO_BACK;
                    bullet.trail_color = Pal::GLASS_AMMO_BACK;
                    bullet.hit_color = Pal::GLASS_AMMO_FRONT;
                    bullet.front_color = Pal::GLASS_AMMO_FRONT;
                    bullet.despawn_effect = "hitBulletColor".into();
                    bullet.lifetime = 60.0;
                    bullet.ammo_multiplier = 5.0;
                    bullet.shoot_effect = "shootSmall".into();
                    bullet.reload_multiplier = 0.8;
                    bullet.width = 6.0;
                    bullet.height = 8.0;
                    bullet.hit_effect = "flakExplosion".into();
                    bullet.splash_damage = 30.0 * 1.5;
                    bullet.splash_damage_radius = 20.0;
                    bullet.frag_bullets = 6;
                    bullet.frag_bullet = Some({
                        let mut bullet = BasicBulletType::new(3.0, 5.0);
                        bullet.width = 5.0;
                        bullet.height = 12.0;
                        bullet.shrink_y = 1.0;
                        bullet.lifetime = 20.0;
                        bullet.back_color = Pal::GLASS_AMMO_BACK;
                        bullet.trail_color = Pal::GLASS_AMMO_BACK;
                        bullet.hit_color = Pal::GLASS_AMMO_FRONT;
                        bullet.front_color = Pal::GLASS_AMMO_FRONT;
                        bullet.despawn_effect = "none".into();
                        bullet.collides_ground = false;
                        combat.register_definition(bullet.into())
                    });
                    combat.register_definition(bullet.into())
                }),
            ];
            config.drawer = {
                let mut draw = DrawTurret::default();
                draw.parts.push({
                    let mut part = RegionPart::new("-mid");
                    part.progress = PartProgress::Recoil;
                    part.move_y = -1.25;
                    let mut part: DrawPart = part.into();
                    part.under = false;
                    part
                });
                draw.into()
            };
            config.reload = 18.0;
            config.range = 220.0;
            config.target_ground = false;
            pattern_base_mut(&mut config.shoot).shot_delay = 5.0;
            pattern_base_mut(&mut config.shoot).shots = 2;
            config.recoil = 1.0;
            config.rotate_speed = 15.0;
            config.inaccuracy = 17.0;
            config.shoot_cone = 35.0;
            config.shoot_sound = "shootScatter".into();
            {
                let mut coolant = ConsumeCoolant::new(0.2);
                coolant.base.optional = true;
                coolant.base.booster = true;
                coolant.base.update = false;
                config.coolant = Some(TurretCoolant::Coolant(coolant.clone()));
                config.block.add_consumer(Consumer::Coolant(coolant));
            }
            config.limit_range(&mut combat.bullet_types, 2.0);
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Item(config));
        }
        {
            let id = Self::SCORCH;
            let mut config = ItemTurret::new(id, "scorch");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.ammo_types = vec![
                (Items::COAL, {
                    let mut bullet = BulletType::new(3.35, 17.0);
                    bullet.ammo_multiplier = 3.0;
                    bullet.hit_size = 7.0;
                    bullet.lifetime = 18.0;
                    bullet.pierce = true;
                    bullet.collides_air = false;
                    bullet.status_duration = 60.0 * 4.0;
                    bullet.shoot_effect = "shootSmallFlame".into();
                    bullet.hit_effect = "hitFlameSmall".into();
                    bullet.despawn_effect = "none".into();
                    bullet.status = StatusEffects::BURNING;
                    bullet.hittable = false;
                    combat.register_definition(bullet.into())
                }),
                (Items::PYRATITE, {
                    let mut bullet = BulletType::new(4.0, 30.0);
                    bullet.ammo_multiplier = 10.0;
                    bullet.hit_size = 7.0;
                    bullet.lifetime = 18.0;
                    bullet.pierce = true;
                    bullet.collides_air = false;
                    bullet.status_duration = 60.0 * 10.0;
                    bullet.shoot_effect = "shootPyraFlame".into();
                    bullet.hit_effect = "hitFlameSmall".into();
                    bullet.despawn_effect = "none".into();
                    bullet.status = StatusEffects::BURNING;
                    bullet.hittable = false;
                    combat.register_definition(bullet.into())
                }),
            ];
            config.recoil = 0.0;
            config.reload = 6.0;
            config.coolant_multiplier = 1.5;
            config.range = 60.0;
            config.shoot_y = 3.0;
            config.shoot_cone = 50.0;
            config.target_air = false;
            config.ammo_use_effect = "none".into();
            config.shoot_sound = "shootFlame".into();
            {
                let mut coolant = ConsumeCoolant::new(0.1);
                coolant.base.optional = true;
                coolant.base.booster = true;
                coolant.base.update = false;
                config.coolant = Some(TurretCoolant::Coolant(coolant.clone()));
                config.block.add_consumer(Consumer::Coolant(coolant));
            }
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Item(config));
        }
        {
            let id = Self::HAIL;
            let mut config = ItemTurret::new(id, "hail");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.ammo_types = vec![
                (Items::GRAPHITE, {
                    let mut bullet = ArtilleryBulletType::new(3.0, 20.0);
                    bullet.knockback = 0.8;
                    bullet.lifetime = 80.0;
                    bullet.width = 11.0;
                    bullet.height = 11.0;
                    bullet.collides_tiles = false;
                    bullet.splash_damage_radius = 25.0 * 0.75;
                    bullet.splash_damage = 33.0;
                    bullet.hit_color = Pal::GRAPHITE_AMMO_BACK;
                    bullet.back_color = Pal::GRAPHITE_AMMO_BACK;
                    bullet.trail_color = Pal::GRAPHITE_AMMO_BACK;
                    bullet.front_color = Pal::GRAPHITE_AMMO_FRONT;
                    bullet.despawn_effect = "hitBulletColor".into();
                    combat.register_definition(bullet.into())
                }),
                (Items::SILICON, {
                    let mut bullet = ArtilleryBulletType::new(3.0, 20.0);
                    bullet.knockback = 0.8;
                    bullet.lifetime = 80.0;
                    bullet.width = 11.0;
                    bullet.height = 11.0;
                    bullet.collides_tiles = false;
                    bullet.splash_damage_radius = 25.0 * 0.75;
                    bullet.splash_damage = 33.0;
                    bullet.reload_multiplier = 1.2;
                    bullet.ammo_multiplier = 3.0;
                    bullet.homing_power = 0.08;
                    bullet.homing_range = 50.0;
                    bullet.trail_length = 7;
                    bullet.trail_width = 3.0;
                    bullet.hit_color = Pal::SILICON_AMMO_BACK;
                    bullet.back_color = Pal::SILICON_AMMO_BACK;
                    bullet.trail_color = Pal::SILICON_AMMO_BACK;
                    bullet.front_color = Pal::SILICON_AMMO_FRONT;
                    bullet.despawn_effect = "hitBulletColor".into();
                    combat.register_definition(bullet.into())
                }),
                (Items::PYRATITE, {
                    let mut bullet = ArtilleryBulletType::new(3.0, 25.0);
                    bullet.hit_effect = "blastExplosion".into();
                    bullet.knockback = 0.8;
                    bullet.lifetime = 80.0;
                    bullet.width = 13.0;
                    bullet.height = 13.0;
                    bullet.collides_tiles = false;
                    bullet.splash_damage_radius = 25.0 * 0.75;
                    bullet.splash_damage = 45.0;
                    bullet.status = StatusEffects::BURNING;
                    bullet.status_duration = 60.0 * 12.0;
                    bullet.front_color = Pal::LIGHTISH_ORANGE;
                    bullet.trail_color = Pal::LIGHTISH_ORANGE;
                    bullet.hit_color = Pal::LIGHTISH_ORANGE;
                    bullet.back_color = Pal::LIGHT_ORANGE;
                    bullet.make_fire = true;
                    bullet.trail_effect = "incendTrail".into();
                    bullet.ammo_multiplier = 4.0;
                    bullet.despawn_effect = "hitBulletColor".into();
                    combat.register_definition(bullet.into())
                }),
            ];
            config.target_air = false;
            config.reload = 60.0;
            config.recoil = 2.0;
            config.range = 235.0;
            config.inaccuracy = 1.0;
            config.shoot_cone = 10.0;
            config.shoot_sound = "shootArtillerySmall".into();
            {
                let mut coolant = ConsumeCoolant::new(0.1);
                coolant.base.optional = true;
                coolant.base.booster = true;
                coolant.base.update = false;
                config.coolant = Some(TurretCoolant::Coolant(coolant.clone()));
                config.block.add_consumer(Consumer::Coolant(coolant));
            }
            config.coolant_multiplier = 10.0;
            config.limit_range(&mut combat.bullet_types, 0.0);
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Item(config));
        }
        {
            let id = Self::WAVE;
            let mut config = LiquidTurret::new(id, "wave");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.ammo_types = vec![
                (Liquids::WATER, {
                    let mut bullet =
                        LiquidBulletType::new(Some(&world.liquids[Liquids::WATER as usize]));
                    bullet.knockback = 0.7;
                    bullet.drag = 0.01;
                    bullet.layer = Layer::BULLET - 2.0;
                    combat.register_definition(bullet.into())
                }),
                (Liquids::SLAG, {
                    let mut bullet =
                        LiquidBulletType::new(Some(&world.liquids[Liquids::SLAG as usize]));
                    bullet.damage = 4.0;
                    bullet.drag = 0.01;
                    combat.register_definition(bullet.into())
                }),
                (Liquids::CRYOFLUID, {
                    let mut bullet =
                        LiquidBulletType::new(Some(&world.liquids[Liquids::CRYOFLUID as usize]));
                    bullet.drag = 0.01;
                    combat.register_definition(bullet.into())
                }),
                (Liquids::OIL, {
                    let mut bullet =
                        LiquidBulletType::new(Some(&world.liquids[Liquids::OIL as usize]));
                    bullet.drag = 0.01;
                    bullet.layer = Layer::BULLET - 2.0;
                    combat.register_definition(bullet.into())
                }),
            ];
            config.recoil = 0.0;
            config.reload = 3.0;
            config.inaccuracy = 5.0;
            config.shoot_cone = 50.0;
            config.shoot_effect = Some("shootLiquid".into());
            config.range = 110.0;
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Liquid(config));
        }
        {
            let id = Self::LANCER;
            let mut config = PowerTurret::new(id, "lancer");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.shoot_type = {
                let mut bullet = LaserBulletType::new(140.0);
                bullet.colors = vec![
                    {
                        let mut color = Pal::LANCER_LASER;
                        color.a(0.4);
                        color
                    },
                    Pal::LANCER_LASER,
                    Color::WHITE,
                ];
                bullet.charge_effect = "block-effect-b33e5081dabd201a".into();
                bullet.building_damage_multiplier = 0.25;
                bullet.armor_multiplier = 4.0;
                bullet.hit_effect = "hitLancer".into();
                bullet.hit_size = 4.0;
                bullet.lifetime = 16.0;
                bullet.draw_size = 400.0;
                bullet.collides_air = false;
                bullet.length = 173.0;
                bullet.ammo_multiplier = 1.0;
                bullet.pierce_cap = 4;
                combat.register_definition(bullet.into())
            };
            config.range = 165.0;
            pattern_base_mut(&mut config.shoot).first_shot_delay = 40.0;
            config.recoil = 2.0;
            config.reload = 80.0;
            config.shake = 2.0;
            config.shoot_effect = Some("lancerLaserShoot".into());
            config.smoke_effect = Some("none".into());
            config.heat_color = Color::RED;
            config.target_air = false;
            config.move_while_charging = false;
            config.accurate_delay = false;
            config.shoot_sound = "shootLancer".into();
            {
                let mut coolant = ConsumeCoolant::new(0.2);
                coolant.base.optional = true;
                coolant.base.booster = true;
                coolant.base.update = false;
                config.coolant = Some(TurretCoolant::Coolant(coolant.clone()));
                config.block.add_consumer(Consumer::Coolant(coolant));
            }
            config.charge_sound = "chargeLancer".into();
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Power(config));
        }
        {
            let id = Self::ARC;
            let mut config = PowerTurret::new(id, "arc");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.shoot_type = {
                let mut bullet = LightningBulletType::default();
                bullet.damage = 12.0;
                bullet.lightning_length = 25;
                bullet.collides_air = false;
                bullet.ammo_multiplier = 1.0;
                bullet.building_damage_multiplier = 0.4;
                bullet.pierce_cap = 5;
                bullet.lightning_type = Some({
                    let mut bullet = BulletType::new(0.0001, 0.0);
                    bullet.lifetime = 10.0;
                    bullet.hit_effect = "hitLancer".into();
                    bullet.despawn_effect = "none".into();
                    bullet.status = StatusEffects::SHOCKED;
                    bullet.hittable = false;
                    bullet.light_color = Color::WHITE;
                    bullet.collides_air = false;
                    bullet.building_damage_multiplier = 0.4;
                    bullet.shield_damage_multiplier = 0.2;
                    combat.register_definition(bullet.into())
                });
                combat.register_definition(bullet.into())
            };
            config.reload = 35.0;
            config.shoot_cone = 40.0;
            config.rotate_speed = 8.0;
            config.target_air = false;
            config.range = 90.0;
            config.shoot_effect = Some("lightningShoot".into());
            config.heat_color = Color::RED;
            config.recoil = 1.0;
            config.shoot_sound = "shootArc".into();
            {
                let mut coolant = ConsumeCoolant::new(0.1);
                coolant.base.optional = true;
                coolant.base.booster = true;
                coolant.base.update = false;
                config.coolant = Some(TurretCoolant::Coolant(coolant.clone()));
                config.block.add_consumer(Consumer::Coolant(coolant));
            }
            config.coolant_multiplier = 30.0;
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Power(config));
        }
        {
            let id = Self::SWARMER;
            let mut config = ItemTurret::new(id, "swarmer");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.ammo_types = vec![
                (Items::BLAST_COMPOUND, {
                    let mut bullet = MissileBulletType::new(3.7, 10.0);
                    bullet.width = 8.0;
                    bullet.height = 8.0;
                    bullet.shrink_y = 0.0;
                    bullet.splash_damage_radius = 30.0;
                    bullet.splash_damage = 30.0 * 1.5;
                    bullet.ammo_multiplier = 5.0;
                    bullet.hit_effect = "blastExplosion".into();
                    bullet.despawn_effect = "blastExplosion".into();
                    bullet.status = StatusEffects::BLASTED;
                    bullet.hit_color = Pal::BLAST_AMMO_BACK;
                    bullet.back_color = Pal::BLAST_AMMO_BACK;
                    bullet.trail_color = Pal::BLAST_AMMO_BACK;
                    bullet.front_color = Pal::BLAST_AMMO_FRONT;
                    combat.register_definition(bullet.into())
                }),
                (Items::PYRATITE, {
                    let mut bullet = MissileBulletType::new(3.7, 12.0);
                    bullet.front_color = Pal::LIGHTISH_ORANGE;
                    bullet.back_color = Pal::LIGHT_ORANGE;
                    bullet.width = 7.0;
                    bullet.height = 8.0;
                    bullet.shrink_y = 0.0;
                    bullet.homing_power = 0.08;
                    bullet.splash_damage_radius = 20.0;
                    bullet.splash_damage = 30.0 * 1.5;
                    bullet.make_fire = true;
                    bullet.ammo_multiplier = 5.0;
                    bullet.hit_effect = "blastExplosion".into();
                    bullet.status = StatusEffects::BURNING;
                    combat.register_definition(bullet.into())
                }),
                (Items::SURGE_ALLOY, {
                    let mut bullet = MissileBulletType::new(3.7, 18.0);
                    bullet.width = 8.0;
                    bullet.height = 8.0;
                    bullet.shrink_y = 0.0;
                    bullet.splash_damage_radius = 25.0;
                    bullet.splash_damage = 25.0 * 1.4;
                    bullet.hit_effect = "blastExplosion".into();
                    bullet.despawn_effect = "blastExplosion".into();
                    bullet.ammo_multiplier = 4.0;
                    bullet.lightning_damage = 10.0;
                    bullet.lightning = 2;
                    bullet.lightning_length = 10;
                    bullet.hit_color = Pal::SURGE_AMMO_BACK;
                    bullet.back_color = Pal::SURGE_AMMO_BACK;
                    bullet.trail_color = Pal::SURGE_AMMO_BACK;
                    bullet.front_color = Pal::SURGE_AMMO_FRONT;
                    combat.register_definition(bullet.into())
                }),
            ];
            config.shoot = {
                let mut shoot = ShootBarrel::default();
                shoot.barrels = vec![-4.0, -1.25, 0.0, 0.0, 0.0, 0.0, 4.0, -1.25, 0.0];
                shoot.base.shots = 4;
                shoot.base.shot_delay = 5.0;
                Pattern::Barrel(shoot)
            };
            config.shoot_y = 4.5;
            config.reload = 60.0 * 4.0 / 7.0;
            config.inaccuracy = 10.0;
            config.range = 240.0;
            config.consume_ammo_once = false;
            config.shoot_sound = "shootMissile".into();
            config.rotate_speed = 4.0;
            {
                let mut coolant = ConsumeCoolant::new(0.3);
                coolant.base.optional = true;
                coolant.base.booster = true;
                coolant.base.update = false;
                config.coolant = Some(TurretCoolant::Coolant(coolant.clone()));
                config.block.add_consumer(Consumer::Coolant(coolant));
            }
            config.limit_range(&mut combat.bullet_types, 5.0);
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Item(config));
        }
        {
            let id = Self::SALVO;
            let mut config = ItemTurret::new(id, "salvo");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.ammo_types = vec![
                (Items::COPPER, {
                    let mut bullet = BasicBulletType::new(2.5, 15.0);
                    bullet.width = 7.0;
                    bullet.height = 9.0;
                    bullet.lifetime = 60.0;
                    bullet.ammo_multiplier = 5.0;
                    bullet.armor_multiplier = 1.5;
                    bullet.hit_effect = "hitBulletColor".into();
                    bullet.despawn_effect = "hitBulletColor".into();
                    bullet.hit_color = Pal::COPPER_AMMO_BACK;
                    bullet.back_color = Pal::COPPER_AMMO_BACK;
                    bullet.trail_color = Pal::COPPER_AMMO_BACK;
                    bullet.front_color = Pal::COPPER_AMMO_FRONT;
                    combat.register_definition(bullet.into())
                }),
                (Items::GRAPHITE, {
                    let mut bullet = BasicBulletType::new(3.5, 31.0);
                    bullet.width = 9.0;
                    bullet.height = 12.0;
                    bullet.ammo_multiplier = 4.0;
                    bullet.lifetime = 60.0;
                    bullet.reload_multiplier = 0.8;
                    bullet.range_change = 4.0 * 8.0;
                    bullet.hit_effect = "hitBulletColor".into();
                    bullet.despawn_effect = "hitBulletColor".into();
                    bullet.hit_color = Pal::GRAPHITE_AMMO_BACK;
                    bullet.back_color = Pal::GRAPHITE_AMMO_BACK;
                    bullet.trail_color = Pal::GRAPHITE_AMMO_BACK;
                    bullet.front_color = Pal::GRAPHITE_AMMO_FRONT;
                    combat.register_definition(bullet.into())
                }),
                (Items::PYRATITE, {
                    let mut bullet = BasicBulletType::new(3.2, 25.0);
                    bullet.width = 10.0;
                    bullet.height = 12.0;
                    bullet.front_color = Pal::LIGHTISH_ORANGE;
                    bullet.hit_color = Pal::LIGHTISH_ORANGE;
                    bullet.back_color = Pal::LIGHT_ORANGE;
                    bullet.status = StatusEffects::BURNING;
                    bullet.hit_effect = "block-effect-1b3b9c9b6fc3c39b".into();
                    bullet.ammo_multiplier = 5.0;
                    bullet.splash_damage = 15.0;
                    bullet.splash_damage_radius = 22.0;
                    bullet.make_fire = true;
                    bullet.lifetime = 60.0;
                    combat.register_definition(bullet.into())
                }),
                (Items::SILICON, {
                    let mut bullet = BasicBulletType::with_sprite(3.0, 23.0, "bullet");
                    bullet.width = 8.0;
                    bullet.height = 10.0;
                    bullet.homing_power = 0.2;
                    bullet.reload_multiplier = 1.5;
                    bullet.ammo_multiplier = 5.0;
                    bullet.lifetime = 60.0;
                    bullet.trail_length = 5;
                    bullet.trail_width = 1.5;
                    bullet.hit_effect = "hitBulletColor".into();
                    bullet.despawn_effect = "hitBulletColor".into();
                    bullet.hit_color = Pal::SILICON_AMMO_BACK;
                    bullet.back_color = Pal::SILICON_AMMO_BACK;
                    bullet.trail_color = Pal::SILICON_AMMO_BACK;
                    bullet.front_color = Pal::SILICON_AMMO_FRONT;
                    combat.register_definition(bullet.into())
                }),
                (Items::THORIUM, {
                    let mut bullet = BasicBulletType::with_sprite(4.0, 28.0, "bullet");
                    bullet.width = 8.0;
                    bullet.height = 13.0;
                    bullet.shoot_effect = "shootBig".into();
                    bullet.smoke_effect = "shootBigSmoke".into();
                    bullet.ammo_multiplier = 4.0;
                    bullet.lifetime = 60.0;
                    bullet.armor_multiplier = 0.8;
                    bullet.hit_effect = "hitBulletColor".into();
                    bullet.despawn_effect = "hitBulletColor".into();
                    bullet.back_color = Pal::THORIUM_AMMO_BACK;
                    bullet.hit_color = Pal::THORIUM_AMMO_BACK;
                    bullet.trail_color = Pal::THORIUM_AMMO_BACK;
                    bullet.front_color = Pal::THORIUM_AMMO_FRONT;
                    combat.register_definition(bullet.into())
                }),
            ];
            config.drawer = {
                let mut draw = DrawTurret::default();
                draw.parts.push({
                    let mut part = RegionPart::new("-side");
                    part.progress = PartProgress::Warmup;
                    part.move_x = 0.6;
                    part.move_rot = -15.0;
                    part.mirror = true;
                    part.layer_offset = 0.001;
                    part.moves
                        .push(PartMove::new(PartProgress::Recoil, 0.5, -0.5, -8.0));
                    let mut part: DrawPart = part.into();
                    part
                });
                draw.parts.push({
                    let mut part = RegionPart::new("-barrel");
                    part.progress = PartProgress::Recoil;
                    part.move_y = -2.5;
                    let mut part: DrawPart = part.into();
                    part
                });
                draw.into()
            };
            config.range = 190.0;
            config.reload = 29.0;
            config.consume_ammo_once = false;
            config.ammo_eject_back = 3.0;
            config.recoil = 0.0;
            config.shake = 1.0;
            pattern_base_mut(&mut config.shoot).shots = 4;
            pattern_base_mut(&mut config.shoot).shot_delay = 3.0;
            config.ammo_use_effect = "casing2".into();
            config.shoot_sound = "shootSalvo".into();
            {
                let mut coolant = ConsumeCoolant::new(0.2);
                coolant.base.optional = true;
                coolant.base.booster = true;
                coolant.base.update = false;
                config.coolant = Some(TurretCoolant::Coolant(coolant.clone()));
                config.block.add_consumer(Consumer::Coolant(coolant));
            }
            config.limit_range(&mut combat.bullet_types, 9.0);
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Item(config));
        }
        {
            let id = Self::TSUNAMI;
            let mut config = LiquidTurret::new(id, "tsunami");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.ammo_types = vec![
                (Liquids::WATER, {
                    let mut bullet =
                        LiquidBulletType::new(Some(&world.liquids[Liquids::WATER as usize]));
                    bullet.lifetime = 49.0;
                    bullet.speed = 4.0;
                    bullet.knockback = 1.7;
                    bullet.puddle_size = 8.0;
                    bullet.orb_size = 4.0;
                    bullet.drag = 0.001;
                    bullet.ammo_multiplier = 0.4;
                    bullet.status_duration = 60.0 * 4.0;
                    bullet.damage = 0.2;
                    bullet.layer = Layer::BULLET - 2.0;
                    combat.register_definition(bullet.into())
                }),
                (Liquids::SLAG, {
                    let mut bullet =
                        LiquidBulletType::new(Some(&world.liquids[Liquids::SLAG as usize]));
                    bullet.lifetime = 49.0;
                    bullet.speed = 4.0;
                    bullet.knockback = 1.3;
                    bullet.puddle_size = 8.0;
                    bullet.orb_size = 4.0;
                    bullet.damage = 4.75;
                    bullet.drag = 0.001;
                    bullet.ammo_multiplier = 0.4;
                    bullet.status_duration = 60.0 * 4.0;
                    combat.register_definition(bullet.into())
                }),
                (Liquids::CRYOFLUID, {
                    let mut bullet =
                        LiquidBulletType::new(Some(&world.liquids[Liquids::CRYOFLUID as usize]));
                    bullet.lifetime = 49.0;
                    bullet.speed = 4.0;
                    bullet.knockback = 1.3;
                    bullet.puddle_size = 8.0;
                    bullet.orb_size = 4.0;
                    bullet.drag = 0.001;
                    bullet.ammo_multiplier = 0.4;
                    bullet.status_duration = 60.0 * 4.0;
                    bullet.damage = 0.2;
                    combat.register_definition(bullet.into())
                }),
                (Liquids::OIL, {
                    let mut bullet =
                        LiquidBulletType::new(Some(&world.liquids[Liquids::OIL as usize]));
                    bullet.lifetime = 49.0;
                    bullet.speed = 4.0;
                    bullet.knockback = 1.3;
                    bullet.puddle_size = 8.0;
                    bullet.orb_size = 4.0;
                    bullet.drag = 0.001;
                    bullet.ammo_multiplier = 0.4;
                    bullet.status_duration = 60.0 * 4.0;
                    bullet.damage = 0.2;
                    bullet.layer = Layer::BULLET - 2.0;
                    combat.register_definition(bullet.into())
                }),
            ];
            config.reload = 3.0;
            config.shoot = {
                let mut shoot = ShootAlternate::new(4.0);
                Pattern::Alternate(shoot)
            };
            pattern_base_mut(&mut config.shoot).shots = 2;
            config.velocity_rnd = 0.1;
            config.inaccuracy = 3.0;
            config.recoil = 1.0;
            config.shoot_cone = 45.0;
            config.shoot_effect = Some("shootLiquid".into());
            config.range = 190.0;
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Liquid(config));
        }
        {
            let id = Self::CYCLONE;
            let mut config = ItemTurret::new(id, "cyclone");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.ammo_types = vec![
                (Items::METAGLASS, {
                    let mut bullet = FlakBulletType::new(4.0, 6.0);
                    bullet.ammo_multiplier = 2.0;
                    bullet.shoot_effect = "shootSmall".into();
                    bullet.reload_multiplier = 0.8;
                    bullet.width = 6.0;
                    bullet.height = 11.0;
                    bullet.hit_effect = "flakExplosion".into();
                    bullet.splash_damage = 45.0;
                    bullet.splash_damage_radius = 25.0;
                    bullet.frag_bullet = Some({
                        let mut bullet = BasicBulletType::with_sprite(3.0, 12.0, "bullet");
                        bullet.width = 5.0;
                        bullet.height = 12.0;
                        bullet.shrink_y = 1.0;
                        bullet.lifetime = 20.0;
                        bullet.back_color = Pal::GRAY;
                        bullet.front_color = Color::WHITE;
                        bullet.despawn_effect = "none".into();
                        combat.register_definition(bullet.into())
                    });
                    bullet.frag_bullets = 4;
                    bullet.explode_range = 20.0;
                    bullet.collides_ground = true;
                    bullet.back_color = Pal::GLASS_AMMO_BACK;
                    bullet.hit_color = Pal::GLASS_AMMO_BACK;
                    bullet.trail_color = Pal::GLASS_AMMO_BACK;
                    bullet.front_color = Pal::GLASS_AMMO_FRONT;
                    bullet.despawn_effect = "hitBulletColor".into();
                    combat.register_definition(bullet.into())
                }),
                (Items::BLAST_COMPOUND, {
                    let mut bullet = FlakBulletType::new(4.0, 8.0);
                    bullet.shoot_effect = "shootBig".into();
                    bullet.ammo_multiplier = 5.0;
                    bullet.splash_damage = 45.0;
                    bullet.splash_damage_radius = 60.0;
                    bullet.collides_ground = true;
                    bullet.status = StatusEffects::BLASTED;
                    bullet.back_color = Pal::BLAST_AMMO_BACK;
                    bullet.hit_color = Pal::BLAST_AMMO_BACK;
                    bullet.trail_color = Pal::BLAST_AMMO_BACK;
                    bullet.front_color = Pal::BLAST_AMMO_FRONT;
                    bullet.despawn_effect = "hitBulletColor".into();
                    combat.register_definition(bullet.into())
                }),
                (Items::PLASTANIUM, {
                    let mut bullet = FlakBulletType::new(4.0, 8.0);
                    bullet.ammo_multiplier = 4.0;
                    bullet.splash_damage_radius = 40.0;
                    bullet.splash_damage = 37.5;
                    bullet.frag_bullet = Some({
                        let mut bullet = BasicBulletType::with_sprite(2.5, 12.0, "bullet");
                        bullet.width = 10.0;
                        bullet.height = 12.0;
                        bullet.shrink_y = 1.0;
                        bullet.lifetime = 15.0;
                        bullet.back_color = Pal::PLASTANIUM_BACK;
                        bullet.front_color = Pal::PLASTANIUM_FRONT;
                        bullet.despawn_effect = "none".into();
                        combat.register_definition(bullet.into())
                    });
                    bullet.frag_bullets = 6;
                    bullet.hit_effect = "plasticExplosion".into();
                    bullet.front_color = Pal::PLASTANIUM_FRONT;
                    bullet.back_color = Pal::PLASTANIUM_BACK;
                    bullet.shoot_effect = "shootBig".into();
                    bullet.collides_ground = true;
                    bullet.explode_range = 20.0;
                    bullet.despawn_effect = "hitBulletColor".into();
                    combat.register_definition(bullet.into())
                }),
                (Items::SURGE_ALLOY, {
                    let mut bullet = FlakBulletType::new(4.5, 13.0);
                    bullet.ammo_multiplier = 5.0;
                    bullet.splash_damage = 50.0 * 1.5;
                    bullet.splash_damage_radius = 38.0;
                    bullet.lightning = 2;
                    bullet.lightning_length = 7;
                    bullet.shoot_effect = "shootBig".into();
                    bullet.collides_ground = true;
                    bullet.explode_range = 20.0;
                    bullet.back_color = Pal::SURGE_AMMO_BACK;
                    bullet.hit_color = Pal::SURGE_AMMO_BACK;
                    bullet.trail_color = Pal::SURGE_AMMO_BACK;
                    bullet.front_color = Pal::SURGE_AMMO_FRONT;
                    bullet.despawn_effect = "hitBulletColor".into();
                    combat.register_definition(bullet.into())
                }),
            ];
            config.shoot_y = 10.0;
            config.shoot = {
                let mut shoot = ShootBarrel::default();
                shoot.barrels = vec![0.0, 1.0, 0.0, 3.0, 0.0, 0.0, -3.0, 0.0, 0.0];
                Pattern::Barrel(shoot)
            };
            config.recoils = 3;
            config.drawer = {
                let mut draw = DrawTurret::default();
                draw.parts.push({
                    let mut part = RegionPart::new("-barrel-3");
                    part.progress = PartProgress::Recoil;
                    part.move_y = -2.0;
                    let mut part: DrawPart = part.into();
                    part.recoil_index = 3 - 1;
                    part.under = true;
                    part
                });
                draw.parts.push({
                    let mut part = RegionPart::new("-barrel-2");
                    part.progress = PartProgress::Recoil;
                    part.move_y = -2.0;
                    let mut part: DrawPart = part.into();
                    part.recoil_index = 2 - 1;
                    part.under = true;
                    part
                });
                draw.parts.push({
                    let mut part = RegionPart::new("-barrel-1");
                    part.progress = PartProgress::Recoil;
                    part.move_y = -2.0;
                    let mut part: DrawPart = part.into();
                    part.recoil_index = 1 - 1;
                    part.under = true;
                    part
                });
                draw.into()
            };
            config.reload = 10.0;
            config.range = 200.0;
            config.recoil = 1.5;
            config.recoil_time = 10.0;
            config.rotate_speed = 7.0;
            config.inaccuracy = 10.0;
            config.shoot_cone = 30.0;
            config.shoot_sound = "shootCyclone".into();
            {
                let mut coolant = ConsumeCoolant::new(0.3);
                coolant.base.optional = true;
                coolant.base.booster = true;
                coolant.base.update = false;
                config.coolant = Some(TurretCoolant::Coolant(coolant.clone()));
                config.block.add_consumer(Consumer::Coolant(coolant));
            }
            config.limit_range(&mut combat.bullet_types, 9.0);
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Item(config));
        }
        {
            let id = Self::SPECTRE;
            let mut config = ItemTurret::new(id, "spectre");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.ammo_types = vec![
                (Items::GRAPHITE, {
                    let mut bullet = BasicBulletType::new(7.5, 50.0);
                    bullet.hit_size = 4.8;
                    bullet.width = 15.0;
                    bullet.height = 21.0;
                    bullet.shoot_effect = "shootBig".into();
                    bullet.ammo_multiplier = 4.0;
                    bullet.reload_multiplier = 1.7;
                    bullet.knockback = 0.3;
                    bullet.hit_effect = "hitBulletColor".into();
                    bullet.despawn_effect = "hitBulletColor".into();
                    bullet.hit_color = Pal::GRAPHITE_AMMO_BACK;
                    bullet.back_color = Pal::GRAPHITE_AMMO_BACK;
                    bullet.trail_color = Pal::GRAPHITE_AMMO_BACK;
                    bullet.front_color = Pal::GRAPHITE_AMMO_FRONT;
                    combat.register_definition(bullet.into())
                }),
                (Items::THORIUM, {
                    let mut bullet = BasicBulletType::new(8.0, 80.0);
                    bullet.hit_size = 5.0;
                    bullet.width = 16.0;
                    bullet.height = 23.0;
                    bullet.shoot_effect = "shootBig".into();
                    bullet.pierce_cap = 2;
                    bullet.pierce_building = true;
                    bullet.knockback = 0.7;
                    bullet.back_color = Pal::THORIUM_AMMO_BACK;
                    bullet.hit_color = Pal::THORIUM_AMMO_BACK;
                    bullet.trail_color = Pal::THORIUM_AMMO_BACK;
                    bullet.front_color = Pal::THORIUM_AMMO_FRONT;
                    combat.register_definition(bullet.into())
                }),
                (Items::PYRATITE, {
                    let mut bullet = BasicBulletType::new(7.0, 70.0);
                    bullet.hit_size = 5.0;
                    bullet.width = 16.0;
                    bullet.height = 21.0;
                    bullet.front_color = Pal::LIGHTISH_ORANGE;
                    bullet.back_color = Pal::LIGHT_ORANGE;
                    bullet.status = StatusEffects::BURNING;
                    bullet.hit_effect = "block-effect-59b4bee5b26d169d".into();
                    bullet.shoot_effect = "shootBig".into();
                    bullet.make_fire = true;
                    bullet.pierce_cap = 2;
                    bullet.pierce_building = true;
                    bullet.knockback = 0.6;
                    bullet.ammo_multiplier = 3.0;
                    bullet.splash_damage = 20.0;
                    bullet.splash_damage_radius = 25.0;
                    combat.register_definition(bullet.into())
                }),
            ];
            config.reload = 7.0;
            config.recoil_time = config.reload * 2.0;
            config.coolant_multiplier = 0.5;
            config.ammo_use_effect = "casing3".into();
            config.range = 260.0;
            config.inaccuracy = 3.0;
            config.recoil = 3.0;
            config.shoot = {
                let mut shoot = ShootAlternate::new(8.0);
                Pattern::Alternate(shoot)
            };
            config.shake = 2.0;
            config.shoot_cone = 24.0;
            config.shoot_sound = "shootSpectre".into();
            {
                let mut coolant = ConsumeCoolant::new(1.0);
                coolant.base.optional = true;
                coolant.base.booster = true;
                coolant.base.update = false;
                config.coolant = Some(TurretCoolant::Coolant(coolant.clone()));
                config.block.add_consumer(Consumer::Coolant(coolant));
            }
            config.rotate_speed = 4.0;
            config.limit_range(&mut combat.bullet_types, 9.0);
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Item(config));
        }
        {
            let id = Self::DIFFUSE;
            let mut config = ItemTurret::new(id, "diffuse");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.ammo_types = vec![
                (Items::GRAPHITE, {
                    let mut bullet = BasicBulletType::new(8.0, 41.0);
                    bullet.knockback = 4.0;
                    bullet.width = 25.0;
                    bullet.hit_size = 7.0;
                    bullet.height = 20.0;
                    bullet.shoot_effect = "shootBigColor".into();
                    bullet.smoke_effect = "shootSmokeSquareSparse".into();
                    bullet.ammo_multiplier = 1.0;
                    bullet.hit_color = Color::rgba8888(0xea8878ff);
                    bullet.back_color = Color::rgba8888(0xea8878ff);
                    bullet.trail_color = Color::rgba8888(0xea8878ff);
                    bullet.front_color = Pal::RED_LIGHT;
                    bullet.trail_width = 6.0;
                    bullet.trail_length = 3;
                    bullet.hit_effect = "hitSquaresColor".into();
                    bullet.despawn_effect = "hitSquaresColor".into();
                    bullet.building_damage_multiplier = 0.2;
                    combat.register_definition(bullet.into())
                }),
                (Items::OXIDE, {
                    let mut bullet = BasicBulletType::new(8.0, 90.0);
                    bullet.knockback = 3.0;
                    bullet.width = 25.0;
                    bullet.hit_size = 7.0;
                    bullet.height = 20.0;
                    bullet.shoot_effect = "shootBigColor".into();
                    bullet.smoke_effect = "shootSmokeSquareSparse".into();
                    bullet.ammo_multiplier = 2.0;
                    bullet.hit_color = Color::rgba8888(0xa0b380ff);
                    bullet.back_color = Color::rgba8888(0xa0b380ff);
                    bullet.trail_color = Color::rgba8888(0xa0b380ff);
                    bullet.front_color = Color::rgba8888(0xe4ffd6ff);
                    bullet.trail_width = 6.0;
                    bullet.trail_length = 3;
                    bullet.hit_effect = "hitSquaresColor".into();
                    bullet.despawn_effect = "hitSquaresColor".into();
                    bullet.building_damage_multiplier = 0.2;
                    combat.register_definition(bullet.into())
                }),
                (Items::SILICON, {
                    let mut bullet = BasicBulletType::new(8.0, 35.0);
                    bullet.knockback = 3.0;
                    bullet.width = 25.0;
                    bullet.hit_size = 7.0;
                    bullet.height = 20.0;
                    bullet.homing_power = 0.045;
                    bullet.shoot_effect = "shootBigColor".into();
                    bullet.smoke_effect = "shootSmokeSquareSparse".into();
                    bullet.ammo_multiplier = 1.0;
                    bullet.hit_color = Pal::SILICON_AMMO_BACK;
                    bullet.back_color = Pal::SILICON_AMMO_BACK;
                    bullet.trail_color = Pal::SILICON_AMMO_BACK;
                    bullet.front_color = Color::rgba8888(0xdae1eeff);
                    bullet.trail_width = 6.0;
                    bullet.trail_length = 6;
                    bullet.hit_effect = "hitSquaresColor".into();
                    bullet.despawn_effect = "hitSquaresColor".into();
                    bullet.building_damage_multiplier = 0.2;
                    combat.register_definition(bullet.into())
                }),
            ];
            config.shoot = {
                let mut shoot = ShootSpread::new(15, 4.0);
                Pattern::Spread(shoot)
            };
            config.coolant_multiplier = 15.0;
            config.inaccuracy = 0.2;
            config.velocity_rnd = 0.17;
            config.shake = 1.0;
            config.ammo_per_shot = 3;
            config.max_ammo = 30;
            config.consume_ammo_once = true;
            config.target_under_blocks = false;
            config.shoot_sound = "shootDiffuse".into();
            config.drawer = {
                let mut draw = DrawTurret::new("reinforced-");
                draw.parts.push({
                    let mut part = RegionPart::new("-front");
                    part.progress = PartProgress::Warmup;
                    part.move_rot = -10.0;
                    part.mirror = true;
                    part.moves
                        .push(PartMove::new(PartProgress::Recoil, 0.0, -3.0, -5.0));
                    part.heat_color = Color::RED;
                    let mut part: DrawPart = part.into();
                    part
                });
                draw.into()
            };
            config.shoot_y = 5.0;
            config.reload = 30.0;
            config.recoil = 2.0;
            config.range = 125.0;
            config.shoot_cone = 40.0;
            config.rotate_speed = 3.0;
            {
                let mut coolant = ConsumeLiquid::new(Liquids::WATER, 15.0 / 60.0);
                coolant.base.optional = true;
                coolant.base.booster = true;
                coolant.base.update = false;
                config.coolant = Some(TurretCoolant::Liquid(coolant.clone()));
                config.block.add_consumer(Consumer::Liquid(coolant));
            }
            config.limit_range(&mut combat.bullet_types, 25.0);
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Item(config));
        }
        {
            let id = Self::DISPERSE;
            let mut config = ItemTurret::new(id, "disperse");
            let constructor_timers = config.block.timers;
            config.block = world.blocks[id as usize].clone();
            config.block.timers = constructor_timers;
            let bullet_start = combat.bullet_types.len();
            config.ammo_types = vec![
                (Items::TUNGSTEN, {
                    let mut bullet = BasicBulletType::default();
                    bullet.damage = 65.0;
                    bullet.speed = 8.5;
                    bullet.width = 16.0;
                    bullet.height = 16.0;
                    bullet.shrink_y = 0.3;
                    bullet.back_sprite = Some("large-bomb-back".into());
                    bullet.sprite = "mine-bullet".into();
                    bullet.collides_ground = false;
                    bullet.collides_tiles = false;
                    bullet.shoot_effect = "shootBig2".into();
                    bullet.smoke_effect = "shootSmokeDisperse".into();
                    bullet.front_color = Color::WHITE;
                    bullet.back_color = Color::SKY;
                    bullet.trail_color = Color::SKY;
                    bullet.hit_color = Color::SKY;
                    bullet.trail_chance = 0.44;
                    bullet.ammo_multiplier = 3.0;
                    bullet.lifetime = 34.0;
                    bullet.rotation_offset = 90.0;
                    bullet.trail_rotation = true;
                    bullet.trail_effect = "disperseTrail".into();
                    bullet.hit_effect = "hitBulletColor".into();
                    bullet.despawn_effect = "hitBulletColor".into();
                    combat.register_definition(bullet.into())
                }),
                (Items::THORIUM, {
                    let mut bullet = BasicBulletType::default();
                    bullet.damage = 90.0;
                    bullet.reload_multiplier = 0.85;
                    bullet.range_change = -120.0;
                    bullet.speed = 9.5;
                    bullet.width = 16.0;
                    bullet.height = 16.0;
                    bullet.pierce_cap = 2;
                    bullet.shrink_y = 0.3;
                    bullet.back_sprite = Some("large-bomb-back".into());
                    bullet.sprite = "mine-bullet".into();
                    bullet.collides_ground = false;
                    bullet.collides_tiles = false;
                    bullet.shoot_effect = "shootBig2".into();
                    bullet.smoke_effect = "shootSmokeDisperse".into();
                    bullet.front_color = Color::WHITE;
                    bullet.back_color = Color::rgba8888(0xe89dbdff);
                    bullet.trail_color = Color::rgba8888(0xe89dbdff);
                    bullet.hit_color = Color::rgba8888(0xe89dbdff);
                    bullet.trail_chance = 0.44;
                    bullet.ammo_multiplier = 1.0;
                    bullet.lifetime = 34.0;
                    bullet.extra_range_margin = 32.0;
                    bullet.rotation_offset = 90.0;
                    bullet.trail_rotation = true;
                    bullet.trail_effect = "disperseTrail".into();
                    bullet.hit_effect = "hitBulletColor".into();
                    bullet.despawn_effect = "hitBulletColor".into();
                    combat.register_definition(bullet.into())
                }),
                (Items::SILICON, {
                    let mut bullet = BasicBulletType::default();
                    bullet.damage = 37.0;
                    bullet.homing_power = 0.045;
                    bullet.speed = 9.0;
                    bullet.width = 16.0;
                    bullet.height = 16.0;
                    bullet.shrink_y = 0.3;
                    bullet.back_sprite = Some("large-bomb-back".into());
                    bullet.sprite = "mine-bullet".into();
                    bullet.collides_ground = false;
                    bullet.collides_tiles = false;
                    bullet.shoot_effect = "shootBig2".into();
                    bullet.smoke_effect = "shootSmokeDisperse".into();
                    bullet.front_color = Color::rgba8888(0xdae1eeff);
                    bullet.back_color = Pal::SILICON_AMMO_BACK;
                    bullet.trail_color = Pal::SILICON_AMMO_BACK;
                    bullet.hit_color = Pal::SILICON_AMMO_BACK;
                    bullet.ammo_multiplier = 4.0;
                    bullet.lifetime = 34.0;
                    bullet.rotation_offset = 90.0;
                    bullet.trail_length = 7;
                    bullet.extra_range_margin = 32.0;
                    bullet.hit_effect = "hitBulletColor".into();
                    bullet.despawn_effect = "hitBulletColor".into();
                    combat.register_definition(bullet.into())
                }),
                (Items::SURGE_ALLOY, {
                    let mut bullet = BasicBulletType::default();
                    bullet.reload_multiplier = 0.75;
                    bullet.damage = 65.0;
                    bullet.range_change = 8.0 * 3.0;
                    bullet.lightning = 3;
                    bullet.lightning_length = 4;
                    bullet.lightning_damage = 18.0;
                    bullet.lightning_length_rand = 3;
                    bullet.speed = 6.0;
                    bullet.width = 16.0;
                    bullet.height = 16.0;
                    bullet.shrink_y = 0.3;
                    bullet.back_sprite = Some("large-bomb-back".into());
                    bullet.sprite = "mine-bullet".into();
                    bullet.collides_ground = false;
                    bullet.collides_tiles = false;
                    bullet.shoot_effect = "shootBig2".into();
                    bullet.smoke_effect = "shootSmokeDisperse".into();
                    bullet.front_color = Color::WHITE;
                    bullet.back_color = Pal::SURGE;
                    bullet.trail_color = Pal::SURGE;
                    bullet.hit_color = Pal::SURGE;
                    bullet.trail_chance = 0.44;
                    bullet.ammo_multiplier = 3.0;
                    bullet.lifetime = 34.0;
                    bullet.rotation_offset = 90.0;
                    bullet.trail_rotation = true;
                    bullet.trail_effect = "disperseTrail".into();
                    bullet.hit_effect = "hitBulletColor".into();
                    bullet.despawn_effect = "hitBulletColor".into();
                    bullet.bullet_interval = 4.0;
                    bullet.interval_bullet = Some({
                        let mut bullet = BulletType::default();
                        bullet.collides_ground = false;
                        bullet.collides_tiles = false;
                        bullet.lightning_length_rand = 4;
                        bullet.lightning_length = 2;
                        bullet.lightning_cone = 30.0;
                        bullet.lightning_damage = 20.0;
                        bullet.lightning = 1;
                        bullet.hittable = false;
                        bullet.collides = false;
                        bullet.instant_disappear = true;
                        bullet.hit_effect = "none".into();
                        bullet.despawn_effect = "none".into();
                        combat.register_definition(bullet.into())
                    });
                    combat.register_definition(bullet.into())
                }),
            ];
            config.velocity_rnd = 0.11;
            config.velocity_rnd = 0.5;
            config.velocity_rnd = 0.11;
            config.velocity_rnd = 0.11;
            config.reload = 9.0;
            config.shoot_y = 15.0;
            config.rotate_speed = 5.0;
            config.shoot_cone = 30.0;
            config.consume_ammo_once = true;
            config.shoot_sound = "shootDisperse".into();
            config.drawer = {
                let mut draw = DrawTurret::new("reinforced-");
                draw.parts.push({
                    let mut part = RegionPart::new("-side");
                    part.mirror = true;
                    part.move_x = 1.75;
                    part.move_y = -0.5;
                    let mut part: DrawPart = part.into();
                    part.under = true;
                    part
                });
                draw.parts.push({
                    let mut part = RegionPart::new("-mid");
                    part.move_y = -1.5;
                    part.progress = PartProgress::Recoil;
                    part.heat_progress = PartProgress::Recoil.add(0.25).min(PartProgress::Warmup);
                    part.heat_color = {
                        let mut color = Color::SKY;
                        color.a(0.9);
                        color
                    };
                    let mut part: DrawPart = part.into();
                    part.under = true;
                    part
                });
                draw.parts.push({
                    let mut part = RegionPart::new("-blade");
                    part.heat_progress = PartProgress::Warmup;
                    part.heat_color = {
                        let mut color = Color::SKY;
                        color.a(0.9);
                        color
                    };
                    part.mirror = true;
                    part.move_y = 1.0;
                    part.move_x = 1.5;
                    part.move_rot = 8.0;
                    let mut part: DrawPart = part.into();
                    part.under = true;
                    part
                });
                draw.into()
            };
            config.shoot = {
                let mut shoot = ShootAlternate::default();
                shoot.spread = 4.7;
                shoot.base.shots = 4;
                shoot.barrels = 4;
                Pattern::Alternate(shoot)
            };
            config.target_ground = false;
            config.inaccuracy = 8.0;
            config.shoot_warmup_speed = 0.08;
            config.range = 310.0;
            {
                let mut coolant = ConsumeLiquid::new(Liquids::WATER, 20.0 / 60.0);
                coolant.base.optional = true;
                coolant.base.booster = true;
                coolant.base.update = false;
                config.coolant = Some(TurretCoolant::Liquid(coolant.clone()));
                config.block.add_consumer(Consumer::Liquid(coolant));
            }
            config.coolant_multiplier = 6.25;
            config.limit_range(&mut combat.bullet_types, 16.0);
            for bullet in &mut combat.bullet_types[bullet_start..] {
                bullet.initialize();
            }
            config.init(&combat.bullet_types);
            initialize(&mut config.block, &world.items, &world.liquids);
            world.blocks[id as usize] = config.block.clone();
            world
                .defense
                .turrets
                .register(TurretDefinition::Item(config));
        }
    }
}
fn pattern_base_mut(pattern: &mut Pattern) -> &mut ShootPattern {
    match pattern {
        Pattern::Single(value) => value,
        Pattern::Alternate(value) => &mut value.base,
        Pattern::Barrel(value) => &mut value.base,
        Pattern::Helix(value) => &mut value.base,
        Pattern::Multi(value) => &mut value.base,
        Pattern::Sine(value) => &mut value.base,
        Pattern::Spread(value) => &mut value.base,
        Pattern::Summon(value) => &mut value.base,
    }
}
impl Blocks {
    /// Loads anonymous source effects after the referenced builtin Fx definitions.
    pub fn load_effects(effects: &mut crate::entities::effect::EffectSystem) {
        {
            let child0 = effects
                .find("lancerLaserCharge")
                .expect("Builtin and earlier compound effects load first")
                .id;
            let child1 = effects
                .find("lancerLaserChargeBegin")
                .expect("Builtin and earlier compound effects load first")
                .id;
            effects.register_multi("block-effect-b33e5081dabd201a", vec![child0, child1]);
        }
        {
            let child0 = effects
                .find("hitBulletColor")
                .expect("Builtin and earlier compound effects load first")
                .id;
            let child1 = effects
                .find("fireHit")
                .expect("Builtin and earlier compound effects load first")
                .id;
            effects.register_multi("block-effect-1b3b9c9b6fc3c39b", vec![child0, child1]);
        }
        {
            let child0 = effects
                .find("hitBulletSmall")
                .expect("Builtin and earlier compound effects load first")
                .id;
            let child1 = effects
                .find("fireHit")
                .expect("Builtin and earlier compound effects load first")
                .id;
            effects.register_multi("block-effect-59b4bee5b26d169d", vec![child0, child1]);
        }
    }
}
