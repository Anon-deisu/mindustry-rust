// Source: core/src/mindustry/world/blocks/production/SolidPump.java
use super::{ProductionContext, ProductionEffect, Pump, PumpBuild, lerp_delta};
use crate::{ContentId, world::Building};

#[derive(Clone)]
pub struct SolidPump {
    pub pump: Pump,
    pub result: ContentId,
    pub update_effect_chance: f32,
    pub update_effect: String,
    pub rotate_speed: f32,
    pub base_efficiency: f32,
    pub attribute: Option<usize>,
}
impl SolidPump {
    pub fn new(id: ContentId, name: impl Into<String>, water: ContentId) -> Self {
        let mut pump = Pump::new(id, name);
        pump.block.has_power = true;
        Self {
            pump,
            result: water,
            update_effect_chance: 0.02,
            update_effect: "none".into(),
            rotate_speed: 1.0,
            base_efficiency: 1.0,
            attribute: None,
        }
    }
    pub fn can_place_on(&self, floors: impl IntoIterator<Item = (bool, f32)>) -> bool {
        floors
            .into_iter()
            .map(|(is_liquid, attribute)| {
                if is_liquid {
                    0.0
                } else {
                    self.base_efficiency
                        + if self.attribute.is_some() {
                            attribute
                        } else {
                            0.0
                        }
                }
            })
            .sum::<f32>()
            > 0.00001
    }
}
pub struct SolidPumpBuild {
    pub pump: PumpBuild,
    /// SolidPumpBuild shadows PumpBuild.warmup in the original Java class.
    pub warmup: f32,
    pub pump_time: f32,
    pub boost: f32,
    pub valid_tiles: f32,
    pub last_pump: f32,
}
impl SolidPumpBuild {
    pub fn new(base: Building) -> Self {
        Self {
            pump: PumpBuild::new(base),
            warmup: 0.0,
            pump_time: 0.0,
            boost: 0.0,
            valid_tiles: 0.0,
            last_pump: 0.0,
        }
    }
    pub fn picked_up(&mut self) {
        self.boost = 0.0;
        self.valid_tiles = 0.0;
    }
    pub fn should_consume(&self, block: &SolidPump) -> bool {
        self.type_liquid(block) < block.pump.block.liquid_capacity - 0.01
    }
    pub fn type_liquid(&self, block: &SolidPump) -> f32 {
        self.pump.base.liquids.as_ref().unwrap().get(block.result)
    }
    pub fn on_proximity_update(
        &mut self,
        block: &SolidPump,
        attribute_sum: f32,
        solid_tiles: usize,
    ) {
        self.boost = attribute_sum / block.pump.block.size as f32 / block.pump.block.size as f32;
        self.valid_tiles = 0.0;
        for _ in 0..solid_tiles {
            self.valid_tiles +=
                block.base_efficiency / (block.pump.block.size * block.pump.block.size) as f32;
        }
    }
    pub fn update_tile(
        &mut self,
        block: &SolidPump,
        delta: f32,
        environment_attribute: f32,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        self.pump.liquid_drop = Some(block.result);
        let fraction = (self.valid_tiles
            + self.boost
            + if block.attribute.is_some() {
                environment_attribute
            } else {
                0.0
            })
        .max(0.0);
        if self.pump.base.efficiency > 0.0
            && self.type_liquid(block) < block.pump.block.liquid_capacity - 0.001
        {
            let amount = (block.pump.block.liquid_capacity - self.type_liquid(block)).min(
                block.pump.pump_amount
                    * self.pump.base.delta(delta)
                    * fraction
                    * self.pump.base.efficiency,
            );
            self.pump
                .base
                .liquids
                .as_mut()
                .unwrap()
                .add(block.result, amount);
            self.last_pump = amount / delta;
            self.warmup = lerp_delta(self.warmup, 1.0, 0.02, delta);
            if context.chance((self.pump.base.delta(delta) * block.update_effect_chance) as f64) {
                context.effect(
                    &self.pump.base,
                    ProductionEffect::Update,
                    block.pump.block.size as f32 * 2.0,
                    None,
                );
            }
        } else {
            self.warmup = lerp_delta(self.warmup, 0.0, 0.02, delta);
            self.last_pump = 0.0;
        }
        self.pump_time += self.warmup * self.pump.base.edelta(delta);
        context.dump_liquid(&mut self.pump.base, block.result, 2.0, -1)?;
        Ok(())
    }
    pub fn sensed_efficiency(&self) -> f64 {
        ((self.valid_tiles + self.boost) * self.pump.base.efficiency) as f64
    }
}
