// Source: core/src/mindustry/logic/TileLayer.java

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum TileLayer {
    Floor,
    Ore,
    Block,
    Building,
}

impl TileLayer {
    pub const ALL: &'static [Self] = &[Self::Floor, Self::Ore, Self::Block, Self::Building];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Floor => "floor",
            Self::Ore => "ore",
            Self::Block => "block",
            Self::Building => "building",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "floor" => Some(Self::Floor),
            "ore" => Some(Self::Ore),
            "block" => Some(Self::Block),
            "building" => Some(Self::Building),
            _ => None,
        }
    }
    pub const SETTABLE: &'static [Self] = &[Self::Floor, Self::Ore, Self::Block];
}
