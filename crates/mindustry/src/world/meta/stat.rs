// Source: core/src/mindustry/world/meta/Stat.java
use super::StatCat;
use std::{borrow::Cow, cmp::Ordering};
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Stat {
    pub id: usize,
    pub name: Cow<'static, str>,
    pub category: StatCat,
}
impl Stat {
    pub const HEALTH: Self = Self {
        id: 0,
        name: Cow::Borrowed("health"),
        category: StatCat::GENERAL,
    };
    pub const ARMOR: Self = Self {
        id: 1,
        name: Cow::Borrowed("armor"),
        category: StatCat::GENERAL,
    };
    pub const SIZE: Self = Self {
        id: 2,
        name: Cow::Borrowed("size"),
        category: StatCat::GENERAL,
    };
    pub const DISPLAY_SIZE: Self = Self {
        id: 3,
        name: Cow::Borrowed("displaySize"),
        category: StatCat::GENERAL,
    };
    pub const BUILD_TIME: Self = Self {
        id: 4,
        name: Cow::Borrowed("buildTime"),
        category: StatCat::GENERAL,
    };
    pub const BUILD_COST: Self = Self {
        id: 5,
        name: Cow::Borrowed("buildCost"),
        category: StatCat::GENERAL,
    };
    pub const MEMORY_CAPACITY: Self = Self {
        id: 6,
        name: Cow::Borrowed("memoryCapacity"),
        category: StatCat::GENERAL,
    };
    pub const EXPLOSIVENESS: Self = Self {
        id: 7,
        name: Cow::Borrowed("explosiveness"),
        category: StatCat::GENERAL,
    };
    pub const FLAMMABILITY: Self = Self {
        id: 8,
        name: Cow::Borrowed("flammability"),
        category: StatCat::GENERAL,
    };
    pub const RADIOACTIVITY: Self = Self {
        id: 9,
        name: Cow::Borrowed("radioactivity"),
        category: StatCat::GENERAL,
    };
    pub const CHARGE: Self = Self {
        id: 10,
        name: Cow::Borrowed("charge"),
        category: StatCat::GENERAL,
    };
    pub const HEAT_CAPACITY: Self = Self {
        id: 11,
        name: Cow::Borrowed("heatCapacity"),
        category: StatCat::GENERAL,
    };
    pub const VISCOSITY: Self = Self {
        id: 12,
        name: Cow::Borrowed("viscosity"),
        category: StatCat::GENERAL,
    };
    pub const TEMPERATURE: Self = Self {
        id: 13,
        name: Cow::Borrowed("temperature"),
        category: StatCat::GENERAL,
    };
    pub const FLYING: Self = Self {
        id: 14,
        name: Cow::Borrowed("flying"),
        category: StatCat::GENERAL,
    };
    pub const SPEED: Self = Self {
        id: 15,
        name: Cow::Borrowed("speed"),
        category: StatCat::GENERAL,
    };
    pub const BUILD_SPEED: Self = Self {
        id: 16,
        name: Cow::Borrowed("buildSpeed"),
        category: StatCat::GENERAL,
    };
    pub const MINE_SPEED: Self = Self {
        id: 17,
        name: Cow::Borrowed("mineSpeed"),
        category: StatCat::GENERAL,
    };
    pub const MINE_TIER: Self = Self {
        id: 18,
        name: Cow::Borrowed("mineTier"),
        category: StatCat::GENERAL,
    };
    pub const PAYLOAD_CAPACITY: Self = Self {
        id: 19,
        name: Cow::Borrowed("payloadCapacity"),
        category: StatCat::GENERAL,
    };
    pub const BASE_DEFLECT_CHANCE: Self = Self {
        id: 20,
        name: Cow::Borrowed("baseDeflectChance"),
        category: StatCat::GENERAL,
    };
    pub const LIGHTNING_CHANCE: Self = Self {
        id: 21,
        name: Cow::Borrowed("lightningChance"),
        category: StatCat::GENERAL,
    };
    pub const LIGHTNING_DAMAGE: Self = Self {
        id: 22,
        name: Cow::Borrowed("lightningDamage"),
        category: StatCat::GENERAL,
    };
    pub const ABILITIES: Self = Self {
        id: 23,
        name: Cow::Borrowed("abilities"),
        category: StatCat::GENERAL,
    };
    pub const CAN_BOOST: Self = Self {
        id: 24,
        name: Cow::Borrowed("canBoost"),
        category: StatCat::GENERAL,
    };
    pub const BOOSTING_SPEED: Self = Self {
        id: 25,
        name: Cow::Borrowed("boostingspeed"),
        category: StatCat::GENERAL,
    };
    pub const MAX_UNITS: Self = Self {
        id: 26,
        name: Cow::Borrowed("maxUnits"),
        category: StatCat::GENERAL,
    };
    pub const DAMAGE_MULTIPLIER: Self = Self {
        id: 27,
        name: Cow::Borrowed("damageMultiplier"),
        category: StatCat::GENERAL,
    };
    pub const HEALTH_MULTIPLIER: Self = Self {
        id: 28,
        name: Cow::Borrowed("healthMultiplier"),
        category: StatCat::GENERAL,
    };
    pub const SPEED_MULTIPLIER: Self = Self {
        id: 29,
        name: Cow::Borrowed("speedMultiplier"),
        category: StatCat::GENERAL,
    };
    pub const RELOAD_MULTIPLIER: Self = Self {
        id: 30,
        name: Cow::Borrowed("reloadMultiplier"),
        category: StatCat::GENERAL,
    };
    pub const BUILD_SPEED_MULTIPLIER: Self = Self {
        id: 31,
        name: Cow::Borrowed("buildSpeedMultiplier"),
        category: StatCat::GENERAL,
    };
    pub const REACTIVE: Self = Self {
        id: 32,
        name: Cow::Borrowed("reactive"),
        category: StatCat::GENERAL,
    };
    pub const HEALING: Self = Self {
        id: 33,
        name: Cow::Borrowed("healing"),
        category: StatCat::GENERAL,
    };
    pub const IMMUNITIES: Self = Self {
        id: 34,
        name: Cow::Borrowed("immunities"),
        category: StatCat::GENERAL,
    };
    pub const ITEM_CAPACITY: Self = Self {
        id: 35,
        name: Cow::Borrowed("itemCapacity"),
        category: StatCat::ITEMS,
    };
    pub const ITEMS_MOVED: Self = Self {
        id: 36,
        name: Cow::Borrowed("itemsMoved"),
        category: StatCat::ITEMS,
    };
    pub const LAUNCH_TIME: Self = Self {
        id: 37,
        name: Cow::Borrowed("launchTime"),
        category: StatCat::ITEMS,
    };
    pub const MAX_CONSECUTIVE: Self = Self {
        id: 38,
        name: Cow::Borrowed("maxConsecutive"),
        category: StatCat::ITEMS,
    };
    pub const LIQUID_CAPACITY: Self = Self {
        id: 39,
        name: Cow::Borrowed("liquidCapacity"),
        category: StatCat::LIQUIDS,
    };
    pub const POWER_CAPACITY: Self = Self {
        id: 40,
        name: Cow::Borrowed("powerCapacity"),
        category: StatCat::POWER,
    };
    pub const POWER_USE: Self = Self {
        id: 41,
        name: Cow::Borrowed("powerUse"),
        category: StatCat::POWER,
    };
    pub const POWER_DAMAGE: Self = Self {
        id: 42,
        name: Cow::Borrowed("powerDamage"),
        category: StatCat::POWER,
    };
    pub const POWER_RANGE: Self = Self {
        id: 43,
        name: Cow::Borrowed("powerRange"),
        category: StatCat::POWER,
    };
    pub const POWER_CONNECTIONS: Self = Self {
        id: 44,
        name: Cow::Borrowed("powerConnections"),
        category: StatCat::POWER,
    };
    pub const BASE_POWER_GENERATION: Self = Self {
        id: 45,
        name: Cow::Borrowed("basePowerGeneration"),
        category: StatCat::POWER,
    };
    pub const MELTDOWN_TIME: Self = Self {
        id: 46,
        name: Cow::Borrowed("meltdownTime"),
        category: StatCat::POWER,
    };
    pub const WARMUP_TIME: Self = Self {
        id: 47,
        name: Cow::Borrowed("warmupTime"),
        category: StatCat::POWER,
    };
    pub const TILES: Self = Self {
        id: 48,
        name: Cow::Borrowed("tiles"),
        category: StatCat::CRAFTING,
    };
    pub const INPUT: Self = Self {
        id: 49,
        name: Cow::Borrowed("input"),
        category: StatCat::CRAFTING,
    };
    pub const OUTPUT: Self = Self {
        id: 50,
        name: Cow::Borrowed("output"),
        category: StatCat::CRAFTING,
    };
    pub const PRODUCTION_TIME: Self = Self {
        id: 51,
        name: Cow::Borrowed("productionTime"),
        category: StatCat::CRAFTING,
    };
    pub const MAX_EFFICIENCY: Self = Self {
        id: 52,
        name: Cow::Borrowed("maxEfficiency"),
        category: StatCat::CRAFTING,
    };
    pub const DRILL_TIER: Self = Self {
        id: 53,
        name: Cow::Borrowed("drillTier"),
        category: StatCat::CRAFTING,
    };
    pub const DRILL_SPEED: Self = Self {
        id: 54,
        name: Cow::Borrowed("drillSpeed"),
        category: StatCat::CRAFTING,
    };
    pub const LINK_RANGE: Self = Self {
        id: 55,
        name: Cow::Borrowed("linkRange"),
        category: StatCat::CRAFTING,
    };
    pub const INSTRUCTIONS: Self = Self {
        id: 56,
        name: Cow::Borrowed("instructions"),
        category: StatCat::CRAFTING,
    };
    pub const WEAPONS: Self = Self {
        id: 57,
        name: Cow::Borrowed("weapons"),
        category: StatCat::FUNCTION,
    };
    pub const BULLET: Self = Self {
        id: 58,
        name: Cow::Borrowed("bullet"),
        category: StatCat::FUNCTION,
    };
    pub const SPEED_INCREASE: Self = Self {
        id: 59,
        name: Cow::Borrowed("speedIncrease"),
        category: StatCat::FUNCTION,
    };
    pub const REPAIR_TIME: Self = Self {
        id: 60,
        name: Cow::Borrowed("repairTime"),
        category: StatCat::FUNCTION,
    };
    pub const REPAIR_SPEED: Self = Self {
        id: 61,
        name: Cow::Borrowed("repairSpeed"),
        category: StatCat::FUNCTION,
    };
    pub const RANGE: Self = Self {
        id: 62,
        name: Cow::Borrowed("range"),
        category: StatCat::FUNCTION,
    };
    pub const SHOOT_RANGE: Self = Self {
        id: 63,
        name: Cow::Borrowed("shootRange"),
        category: StatCat::FUNCTION,
    };
    pub const INACCURACY: Self = Self {
        id: 64,
        name: Cow::Borrowed("inaccuracy"),
        category: StatCat::FUNCTION,
    };
    pub const SHOTS: Self = Self {
        id: 65,
        name: Cow::Borrowed("shots"),
        category: StatCat::FUNCTION,
    };
    pub const RELOAD: Self = Self {
        id: 66,
        name: Cow::Borrowed("reload"),
        category: StatCat::FUNCTION,
    };
    pub const CRUSH_DAMAGE: Self = Self {
        id: 67,
        name: Cow::Borrowed("crushDamage"),
        category: StatCat::FUNCTION,
    };
    pub const LEG_SPLASH_DAMAGE: Self = Self {
        id: 68,
        name: Cow::Borrowed("legSplashDamage"),
        category: StatCat::FUNCTION,
    };
    pub const TARGETS_AIR: Self = Self {
        id: 69,
        name: Cow::Borrowed("targetsAir"),
        category: StatCat::FUNCTION,
    };
    pub const TARGETS_GROUND: Self = Self {
        id: 70,
        name: Cow::Borrowed("targetsGround"),
        category: StatCat::FUNCTION,
    };
    pub const DAMAGE: Self = Self {
        id: 71,
        name: Cow::Borrowed("damage"),
        category: StatCat::FUNCTION,
    };
    pub const STATUS: Self = Self {
        id: 72,
        name: Cow::Borrowed("status"),
        category: StatCat::FUNCTION,
    };
    pub const FREQUENCY: Self = Self {
        id: 73,
        name: Cow::Borrowed("frequency"),
        category: StatCat::FUNCTION,
    };
    pub const AMMO: Self = Self {
        id: 74,
        name: Cow::Borrowed("ammo"),
        category: StatCat::FUNCTION,
    };
    pub const AMMO_CAPACITY: Self = Self {
        id: 75,
        name: Cow::Borrowed("ammoCapacity"),
        category: StatCat::FUNCTION,
    };
    pub const AMMO_USE: Self = Self {
        id: 76,
        name: Cow::Borrowed("ammoUse"),
        category: StatCat::FUNCTION,
    };
    pub const SHIELD_HEALTH: Self = Self {
        id: 77,
        name: Cow::Borrowed("shieldHealth"),
        category: StatCat::FUNCTION,
    };
    pub const COOLDOWN_TIME: Self = Self {
        id: 78,
        name: Cow::Borrowed("cooldownTime"),
        category: StatCat::FUNCTION,
    };
    pub const REGENERATION_RATE: Self = Self {
        id: 79,
        name: Cow::Borrowed("regenerationRate"),
        category: StatCat::FUNCTION,
    };
    pub const ACTIVATION_TIME: Self = Self {
        id: 80,
        name: Cow::Borrowed("activationTime"),
        category: StatCat::FUNCTION,
    };
    pub const MODULE_TIER: Self = Self {
        id: 81,
        name: Cow::Borrowed("moduletier"),
        category: StatCat::FUNCTION,
    };
    pub const UNIT_TYPE: Self = Self {
        id: 82,
        name: Cow::Borrowed("unittype"),
        category: StatCat::FUNCTION,
    };
    pub const RECEIVE_RATE: Self = Self {
        id: 83,
        name: Cow::Borrowed("receiveRate"),
        category: StatCat::FUNCTION,
    };
    pub const BOOSTER: Self = Self {
        id: 84,
        name: Cow::Borrowed("booster"),
        category: StatCat::OPTIONAL,
    };
    pub const BOOST_EFFECT: Self = Self {
        id: 85,
        name: Cow::Borrowed("boostEffect"),
        category: StatCat::OPTIONAL,
    };
    pub const AFFINITIES: Self = Self {
        id: 86,
        name: Cow::Borrowed("affinities"),
        category: StatCat::OPTIONAL,
    };
    pub const OPPOSITES: Self = Self {
        id: 87,
        name: Cow::Borrowed("opposites"),
        category: StatCat::OPTIONAL,
    };
    pub const ALL: [Self; 88] = [
        Self::HEALTH,
        Self::ARMOR,
        Self::SIZE,
        Self::DISPLAY_SIZE,
        Self::BUILD_TIME,
        Self::BUILD_COST,
        Self::MEMORY_CAPACITY,
        Self::EXPLOSIVENESS,
        Self::FLAMMABILITY,
        Self::RADIOACTIVITY,
        Self::CHARGE,
        Self::HEAT_CAPACITY,
        Self::VISCOSITY,
        Self::TEMPERATURE,
        Self::FLYING,
        Self::SPEED,
        Self::BUILD_SPEED,
        Self::MINE_SPEED,
        Self::MINE_TIER,
        Self::PAYLOAD_CAPACITY,
        Self::BASE_DEFLECT_CHANCE,
        Self::LIGHTNING_CHANCE,
        Self::LIGHTNING_DAMAGE,
        Self::ABILITIES,
        Self::CAN_BOOST,
        Self::BOOSTING_SPEED,
        Self::MAX_UNITS,
        Self::DAMAGE_MULTIPLIER,
        Self::HEALTH_MULTIPLIER,
        Self::SPEED_MULTIPLIER,
        Self::RELOAD_MULTIPLIER,
        Self::BUILD_SPEED_MULTIPLIER,
        Self::REACTIVE,
        Self::HEALING,
        Self::IMMUNITIES,
        Self::ITEM_CAPACITY,
        Self::ITEMS_MOVED,
        Self::LAUNCH_TIME,
        Self::MAX_CONSECUTIVE,
        Self::LIQUID_CAPACITY,
        Self::POWER_CAPACITY,
        Self::POWER_USE,
        Self::POWER_DAMAGE,
        Self::POWER_RANGE,
        Self::POWER_CONNECTIONS,
        Self::BASE_POWER_GENERATION,
        Self::MELTDOWN_TIME,
        Self::WARMUP_TIME,
        Self::TILES,
        Self::INPUT,
        Self::OUTPUT,
        Self::PRODUCTION_TIME,
        Self::MAX_EFFICIENCY,
        Self::DRILL_TIER,
        Self::DRILL_SPEED,
        Self::LINK_RANGE,
        Self::INSTRUCTIONS,
        Self::WEAPONS,
        Self::BULLET,
        Self::SPEED_INCREASE,
        Self::REPAIR_TIME,
        Self::REPAIR_SPEED,
        Self::RANGE,
        Self::SHOOT_RANGE,
        Self::INACCURACY,
        Self::SHOTS,
        Self::RELOAD,
        Self::CRUSH_DAMAGE,
        Self::LEG_SPLASH_DAMAGE,
        Self::TARGETS_AIR,
        Self::TARGETS_GROUND,
        Self::DAMAGE,
        Self::STATUS,
        Self::FREQUENCY,
        Self::AMMO,
        Self::AMMO_CAPACITY,
        Self::AMMO_USE,
        Self::SHIELD_HEALTH,
        Self::COOLDOWN_TIME,
        Self::REGENERATION_RATE,
        Self::ACTIVATION_TIME,
        Self::MODULE_TIER,
        Self::UNIT_TYPE,
        Self::RECEIVE_RATE,
        Self::BOOSTER,
        Self::BOOST_EFFECT,
        Self::AFFINITIES,
        Self::OPPOSITES,
    ];
    pub fn localized(&self, lookup: impl FnOnce(&str) -> String) -> String {
        lookup(&format!("stat.{}", self.name.to_lowercase()))
    }
    pub fn info_key(&self) -> String {
        format!("stat.{}.info", self.name.to_lowercase())
    }
}
impl std::fmt::Display for Stat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}
impl Ord for Stat {
    fn cmp(&self, other: &Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}
impl PartialOrd for Stat {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[derive(Clone, Debug)]
pub struct StatRegistry {
    pub all: Vec<Stat>,
}
impl Default for StatRegistry {
    fn default() -> Self {
        Self {
            all: Stat::ALL.to_vec(),
        }
    }
}
impl StatRegistry {
    pub fn add(&mut self, name: impl Into<String>, category: StatCat) -> Stat {
        let stat = Stat {
            id: self.all.len(),
            name: Cow::Owned(name.into()),
            category,
        };
        self.all.push(stat.clone());
        stat
    }
}
