// Source: core/src/mindustry/logic/LLocate.java

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum LLocate {
    Ore,
    Building,
    Spawn,
    Damaged,
}

impl LLocate {
    pub const ALL: &'static [Self] = &[Self::Ore, Self::Building, Self::Spawn, Self::Damaged];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ore => "ore",
            Self::Building => "building",
            Self::Spawn => "spawn",
            Self::Damaged => "damaged",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "ore" => Some(Self::Ore),
            "building" => Some(Self::Building),
            "spawn" => Some(Self::Spawn),
            "damaged" => Some(Self::Damaged),
            _ => None,
        }
    }
}
