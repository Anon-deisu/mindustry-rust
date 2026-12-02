// Source: core/src/mindustry/type/Category.java
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum Category {
    Turret,
    Production,
    Distribution,
    Liquid,
    Power,
    Defense,
    Crafting,
    Units,
    Effect,
    Logic,
}
impl Category {
    pub const ALL: [Self; 10] = [
        Self::Turret,
        Self::Production,
        Self::Distribution,
        Self::Liquid,
        Self::Power,
        Self::Defense,
        Self::Crafting,
        Self::Units,
        Self::Effect,
        Self::Logic,
    ];
    pub fn prev(self) -> Self {
        Self::ALL[(self as usize + Self::ALL.len() - 1) % Self::ALL.len()]
    }
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
    pub const fn name(self) -> &'static str {
        match self {
            Self::Turret => "turret",
            Self::Production => "production",
            Self::Distribution => "distribution",
            Self::Liquid => "liquid",
            Self::Power => "power",
            Self::Defense => "defense",
            Self::Crafting => "crafting",
            Self::Units => "units",
            Self::Effect => "effect",
            Self::Logic => "logic",
        }
    }
}
