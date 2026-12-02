// Source: core/src/mindustry/logic/RadarSort.java
use super::radar_target::RadarUnit;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RadarSort {
    Distance,
    Health,
    Shield,
    Armor,
    MaxHealth,
}
impl RadarSort {
    pub const ALL: &'static [Self] = &[
        Self::Distance,
        Self::Health,
        Self::Shield,
        Self::Armor,
        Self::MaxHealth,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Distance => "distance",
            Self::Health => "health",
            Self::Shield => "shield",
            Self::Armor => "armor",
            Self::MaxHealth => "maxHealth",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|v| v.name() == name)
    }
    pub fn value(self, x: f32, y: f32, other: &impl RadarUnit) -> f32 {
        match self {
            Self::Distance => {
                let dx = x - other.x();
                let dy = y - other.y();
                -(dx * dx + dy * dy)
            }
            Self::Health => other.health(),
            Self::Shield => other.shield(),
            Self::Armor => other.armor(),
            Self::MaxHealth => other.max_health(),
        }
    }
}
