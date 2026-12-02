// Source: core/src/mindustry/logic/FetchType.java

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum FetchType {
    Unit,
    UnitCount,
    Player,
    PlayerCount,
    Core,
    CoreCount,
    Build,
    BuildCount,
}

impl FetchType {
    pub const ALL: &'static [Self] = &[
        Self::Unit,
        Self::UnitCount,
        Self::Player,
        Self::PlayerCount,
        Self::Core,
        Self::CoreCount,
        Self::Build,
        Self::BuildCount,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unit => "unit",
            Self::UnitCount => "unitCount",
            Self::Player => "player",
            Self::PlayerCount => "playerCount",
            Self::Core => "core",
            Self::CoreCount => "coreCount",
            Self::Build => "build",
            Self::BuildCount => "buildCount",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "unit" => Some(Self::Unit),
            "unitCount" => Some(Self::UnitCount),
            "player" => Some(Self::Player),
            "playerCount" => Some(Self::PlayerCount),
            "core" => Some(Self::Core),
            "coreCount" => Some(Self::CoreCount),
            "build" => Some(Self::Build),
            "buildCount" => Some(Self::BuildCount),
            _ => None,
        }
    }
}
