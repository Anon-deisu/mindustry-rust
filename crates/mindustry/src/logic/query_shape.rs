// Source: core/src/mindustry/logic/QueryShape.java

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum QueryShape {
    Circle,
    Rect,
}

impl QueryShape {
    pub const ALL: &'static [Self] = &[Self::Circle, Self::Rect];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Circle => "circle",
            Self::Rect => "rect",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "circle" => Some(Self::Circle),
            "rect" => Some(Self::Rect),
            _ => None,
        }
    }
}
