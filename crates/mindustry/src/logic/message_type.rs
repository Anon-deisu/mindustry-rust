// Source: core/src/mindustry/logic/MessageType.java

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum MessageType {
    Notify,
    Announce,
    Toast,
    Mission,
}

impl MessageType {
    pub const ALL: &'static [Self] = &[Self::Notify, Self::Announce, Self::Toast, Self::Mission];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Notify => "notify",
            Self::Announce => "announce",
            Self::Toast => "toast",
            Self::Mission => "mission",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "notify" => Some(Self::Notify),
            "announce" => Some(Self::Announce),
            "toast" => Some(Self::Toast),
            "mission" => Some(Self::Mission),
            _ => None,
        }
    }
}
