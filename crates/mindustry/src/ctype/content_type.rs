// Source: core/src/mindustry/ctype/ContentType.java
use serde::{Deserialize, Serialize};

/// Ordinals are part of the save and network format. Never reorder these values.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum ContentType {
    #[serde(rename = "item")]
    Item = 0,
    #[serde(rename = "block")]
    Block = 1,
    #[serde(rename = "mech_UNUSED")]
    MechUnused = 2,
    #[serde(rename = "bullet")]
    Bullet = 3,
    #[serde(rename = "liquid")]
    Liquid = 4,
    #[serde(rename = "status")]
    Status = 5,
    #[serde(rename = "unit")]
    Unit = 6,
    #[serde(rename = "weather")]
    Weather = 7,
    #[serde(rename = "effect_UNUSED")]
    EffectUnused = 8,
    #[serde(rename = "sector")]
    Sector = 9,
    #[serde(rename = "loadout_UNUSED")]
    LoadoutUnused = 10,
    #[serde(rename = "typeid_UNUSED")]
    TypeidUnused = 11,
    #[serde(rename = "error")]
    Error = 12,
    #[serde(rename = "planet")]
    Planet = 13,
    #[serde(rename = "ammo_UNUSED")]
    AmmoUnused = 14,
    #[serde(rename = "team")]
    Team = 15,
    #[serde(rename = "unitCommand")]
    UnitCommand = 16,
    #[serde(rename = "unitStance")]
    UnitStance = 17,
}

/// The concrete source class accepted by ContentParser for a content directory.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ContentClass {
    Item,
    Block,
    BulletType,
    Liquid,
    StatusEffect,
    UnitType,
    Weather,
    SectorPreset,
    Planet,
    TeamEntry,
    UnitCommand,
    UnitStance,
}
impl ContentClass {
    pub const fn java_name(self) -> &'static str {
        match self {
            Self::Item => "mindustry.type.Item",
            Self::Block => "mindustry.world.Block",
            Self::BulletType => "mindustry.entities.bullet.BulletType",
            Self::Liquid => "mindustry.type.Liquid",
            Self::StatusEffect => "mindustry.type.StatusEffect",
            Self::UnitType => "mindustry.type.UnitType",
            Self::Weather => "mindustry.type.Weather",
            Self::SectorPreset => "mindustry.type.SectorPreset",
            Self::Planet => "mindustry.type.Planet",
            Self::TeamEntry => "mindustry.type.TeamEntry",
            Self::UnitCommand => "mindustry.ai.UnitCommand",
            Self::UnitStance => "mindustry.ai.UnitStance",
        }
    }
}

impl ContentType {
    pub const ALL: [Self; 18] = [
        Self::Item,
        Self::Block,
        Self::MechUnused,
        Self::Bullet,
        Self::Liquid,
        Self::Status,
        Self::Unit,
        Self::Weather,
        Self::EffectUnused,
        Self::Sector,
        Self::LoadoutUnused,
        Self::TypeidUnused,
        Self::Error,
        Self::Planet,
        Self::AmmoUnused,
        Self::Team,
        Self::UnitCommand,
        Self::UnitStance,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Block => "block",
            Self::MechUnused => "mech_UNUSED",
            Self::Bullet => "bullet",
            Self::Liquid => "liquid",
            Self::Status => "status",
            Self::Unit => "unit",
            Self::Weather => "weather",
            Self::EffectUnused => "effect_UNUSED",
            Self::Sector => "sector",
            Self::LoadoutUnused => "loadout_UNUSED",
            Self::TypeidUnused => "typeid_UNUSED",
            Self::Error => "error",
            Self::Planet => "planet",
            Self::AmmoUnused => "ammo_UNUSED",
            Self::Team => "team",
            Self::UnitCommand => "unitCommand",
            Self::UnitStance => "unitStance",
        }
    }

    pub const fn folder_name(self) -> &'static str {
        match self {
            Self::Item => "items",
            Self::Block => "blocks",
            Self::Bullet => "bullets",
            Self::Liquid => "liquids",
            Self::Status => "statuses",
            Self::Unit => "units",
            Self::Weather => "weather",
            Self::Sector => "sectors",
            Self::Planet => "planets",
            Self::Team => "teams",
            Self::UnitCommand => "unitCommands",
            Self::UnitStance => "unitStances",
            _ => "unused",
        }
    }

    pub const fn content_class(self) -> Option<ContentClass> {
        Some(match self {
            Self::Item => ContentClass::Item,
            Self::Block => ContentClass::Block,
            Self::Bullet => ContentClass::BulletType,
            Self::Liquid => ContentClass::Liquid,
            Self::Status => ContentClass::StatusEffect,
            Self::Unit => ContentClass::UnitType,
            Self::Weather => ContentClass::Weather,
            Self::Sector => ContentClass::SectorPreset,
            Self::Planet => ContentClass::Planet,
            Self::Team => ContentClass::TeamEntry,
            Self::UnitCommand => ContentClass::UnitCommand,
            Self::UnitStance => ContentClass::UnitStance,
            _ => return None,
        })
    }

    pub fn from_ordinal(ordinal: u8) -> Option<Self> {
        Self::ALL.get(ordinal as usize).copied()
    }
}

impl std::fmt::Display for ContentType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}
