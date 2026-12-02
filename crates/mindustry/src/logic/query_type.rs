// Source: core/src/mindustry/logic/QueryType.java

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum QueryType {
    Unit,
    Building,
    Bullet,
}

impl QueryType {
    pub const ALL: &'static [Self] = &[Self::Unit, Self::Building, Self::Bullet];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unit => "unit",
            Self::Building => "building",
            Self::Bullet => "bullet",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "unit" => Some(Self::Unit),
            "building" => Some(Self::Building),
            "bullet" => Some(Self::Bullet),
            _ => None,
        }
    }
    pub const QUERYABLE: &'static [Self] = &[Self::Unit, Self::Building];
}
