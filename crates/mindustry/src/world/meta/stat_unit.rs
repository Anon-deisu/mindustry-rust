// Source: core/src/mindustry/world/meta/StatUnit.java
use std::borrow::Cow;
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StatIcon {
    Power,
    Liquid,
    Waves,
    Custom(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatUnit {
    pub name: Cow<'static, str>,
    pub space: bool,
    pub icon: Option<StatIcon>,
}
impl StatUnit {
    pub const BLOCKS: Self = Self {
        name: Cow::Borrowed("blocks"),
        space: true,
        icon: None,
    };
    pub const BLOCKS_SQUARED: Self = Self {
        name: Cow::Borrowed("blocksSquared"),
        space: true,
        icon: None,
    };
    pub const WORLD_UNITS: Self = Self {
        name: Cow::Borrowed("worldUnits"),
        space: true,
        icon: None,
    };
    pub const TILES_SECOND: Self = Self {
        name: Cow::Borrowed("tilesSecond"),
        space: true,
        icon: None,
    };
    pub const POWER_SECOND: Self = Self {
        name: Cow::Borrowed("powerSecond"),
        space: true,
        icon: Some(StatIcon::Power),
    };
    pub const LIQUID_SECOND: Self = Self {
        name: Cow::Borrowed("liquidSecond"),
        space: true,
        icon: Some(StatIcon::Liquid),
    };
    pub const ITEMS_SECOND: Self = Self {
        name: Cow::Borrowed("itemsSecond"),
        space: true,
        icon: None,
    };
    pub const LIQUID_UNITS: Self = Self {
        name: Cow::Borrowed("liquidUnits"),
        space: true,
        icon: Some(StatIcon::Liquid),
    };
    pub const POWER_UNITS: Self = Self {
        name: Cow::Borrowed("powerUnits"),
        space: true,
        icon: Some(StatIcon::Power),
    };
    pub const POWER_EQUILIBRIUM: Self = Self {
        name: Cow::Borrowed("powerEquilibrium"),
        space: true,
        icon: None,
    };
    pub const HEAT_UNITS: Self = Self {
        name: Cow::Borrowed("heatUnits"),
        space: true,
        icon: Some(StatIcon::Waves),
    };
    pub const DEGREES: Self = Self {
        name: Cow::Borrowed("degrees"),
        space: true,
        icon: None,
    };
    pub const SECONDS: Self = Self {
        name: Cow::Borrowed("seconds"),
        space: true,
        icon: None,
    };
    pub const MINUTES: Self = Self {
        name: Cow::Borrowed("minutes"),
        space: true,
        icon: None,
    };
    pub const SHOTS: Self = Self {
        name: Cow::Borrowed("shots"),
        space: true,
        icon: None,
    };
    pub const PER_SECOND: Self = Self {
        name: Cow::Borrowed("perSecond"),
        space: false,
        icon: None,
    };
    pub const PER_MINUTE: Self = Self {
        name: Cow::Borrowed("perMinute"),
        space: false,
        icon: None,
    };
    pub const PER_SHOT: Self = Self {
        name: Cow::Borrowed("perShot"),
        space: false,
        icon: None,
    };
    pub const PER_LEG: Self = Self {
        name: Cow::Borrowed("perLeg"),
        space: true,
        icon: None,
    };
    pub const PER_SIDE: Self = Self {
        name: Cow::Borrowed("perSide"),
        space: true,
        icon: None,
    };
    pub const TIMES_SPEED: Self = Self {
        name: Cow::Borrowed("timesSpeed"),
        space: false,
        icon: None,
    };
    pub const MULTIPLIER: Self = Self {
        name: Cow::Borrowed("multiplier"),
        space: false,
        icon: None,
    };
    pub const PERCENT: Self = Self {
        name: Cow::Borrowed("percent"),
        space: false,
        icon: None,
    };
    pub const SHIELD_HEALTH: Self = Self {
        name: Cow::Borrowed("shieldHealth"),
        space: true,
        icon: None,
    };
    pub const NONE: Self = Self {
        name: Cow::Borrowed("none"),
        space: true,
        icon: None,
    };
    pub const ITEMS: Self = Self {
        name: Cow::Borrowed("items"),
        space: true,
        icon: None,
    };
    pub const INSTANT: Self = Self {
        name: Cow::Borrowed("instant"),
        space: true,
        icon: None,
    };
    pub fn new(name: impl Into<String>, space: bool) -> Self {
        Self {
            name: Cow::Owned(name.into()),
            space,
            icon: None,
        }
    }
    pub fn with_icon(name: impl Into<String>, icon: impl Into<String>) -> Self {
        Self {
            name: Cow::Owned(name.into()),
            space: true,
            icon: Some(StatIcon::Custom(icon.into())),
        }
    }
    pub fn localized(&self, lookup: impl FnOnce(&str) -> String) -> String {
        if matches!(self.name, Cow::Borrowed("none")) {
            String::new()
        } else {
            lookup(&format!("unit.{}", self.name.to_lowercase()))
        }
    }
}
