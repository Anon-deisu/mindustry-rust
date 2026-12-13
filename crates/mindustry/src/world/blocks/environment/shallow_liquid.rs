// Source: core/src/mindustry/world/blocks/environment/ShallowLiquid.java
use super::Floor;
use crate::ContentId;

#[derive(Clone, Debug)]
pub struct ShallowLiquid {
    pub floor: Floor,
    pub liquid_base: Option<ContentId>,
    pub floor_base: Option<ContentId>,
    pub liquid_opacity: f32,
}
impl ShallowLiquid {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        Self {
            floor: Floor::new(id, name),
            liquid_base: None,
            floor_base: None,
            liquid_opacity: 0.35,
        }
    }
    pub fn set(&mut self, liquid: &Floor, floor: &Floor) {
        self.liquid_base = Some(liquid.block.id);
        self.floor_base = Some(floor.block.id);
        self.floor.is_liquid = true;
        self.floor.block.variants = floor.block.variants;
        self.floor.status = liquid.status;
        self.floor.liquid_drop = liquid.liquid_drop;
        self.floor.block.cache_layer = liquid.block.cache_layer;
        self.floor.shallow = true;
    }
}
