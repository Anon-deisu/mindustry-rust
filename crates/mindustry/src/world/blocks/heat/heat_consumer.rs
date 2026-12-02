// Source: core/src/mindustry/world/blocks/heat/HeatConsumer.java
pub trait HeatConsumer {
    fn side_heat(&self) -> &[f32; 4];
    fn heat_requirement(&self) -> f32;
}
