// Source: core/src/mindustry/graphics/BuildingCacheLayer.java
use super::Layer;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildingCacheLayer {
    Under,
    Normal,
}

impl BuildingCacheLayer {
    pub const ALL: [Self; 2] = [Self::Under, Self::Normal];
    pub const AMOUNT: usize = 2;
    pub const LAYERS: [f32; 2] = [Layer::BLOCK - 0.5, Layer::BLOCK];
    pub const fn layer(self) -> f32 {
        Self::LAYERS[self as usize]
    }
}
