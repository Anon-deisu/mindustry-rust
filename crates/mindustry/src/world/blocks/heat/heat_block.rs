// Source: core/src/mindustry/world/blocks/heat/HeatBlock.java
pub trait HeatBlock {
    fn heat(&self) -> f32;
    fn heat_frac(&self) -> f32;
}
