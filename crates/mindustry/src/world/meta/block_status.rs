// Source: core/src/mindustry/world/meta/BlockStatus.java
use crate::arc::graphics::Color;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockStatus {
    Active,
    NoOutput,
    NoInput,
    LogicDisable,
    InactiveUnitFactory,
    Inactive,
}
impl BlockStatus {
    pub fn color(self) -> Color {
        let (r, g, b) = match self {
            Self::Active => (0x5c, 0xe6, 0x77),
            Self::NoOutput => (0xff, 0xa5, 0x00),
            Self::NoInput => (0xe5, 0x54, 0x54),
            Self::LogicDisable => (0x8a, 0x73, 0xc6),
            Self::InactiveUnitFactory | Self::Inactive => (0xbf, 0xbf, 0xbf),
        };
        Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
    }
}
