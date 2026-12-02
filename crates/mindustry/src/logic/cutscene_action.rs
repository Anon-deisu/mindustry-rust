// Source: core/src/mindustry/logic/CutsceneAction.java

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum CutsceneAction {
    Active,
    Pan,
    Zoom,
    Stop,
    Shake,
    GetHud,
    SetHud,
}

impl CutsceneAction {
    pub const ALL: &'static [Self] = &[
        Self::Active,
        Self::Pan,
        Self::Zoom,
        Self::Stop,
        Self::Shake,
        Self::GetHud,
        Self::SetHud,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Pan => "pan",
            Self::Zoom => "zoom",
            Self::Stop => "stop",
            Self::Shake => "shake",
            Self::GetHud => "getHud",
            Self::SetHud => "setHud",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "active" => Some(Self::Active),
            "pan" => Some(Self::Pan),
            "zoom" => Some(Self::Zoom),
            "stop" => Some(Self::Stop),
            "shake" => Some(Self::Shake),
            "getHud" => Some(Self::GetHud),
            "setHud" => Some(Self::SetHud),
            _ => None,
        }
    }
}
