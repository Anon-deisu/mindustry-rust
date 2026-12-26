// Source: core/src/mindustry/world/blocks/production/Fracker.java
use super::{ProductionBlock, ProductionContext, SolidPump, SolidPumpBuild, lerp_delta};
use crate::world::{Block, Definition};

pub struct Fracker {
    pub pump: SolidPump,
    pub item_use_time: f32,
}
impl Fracker {
    pub fn new(block: &mut Block, pump: SolidPump) -> Self {
        block.has_items = true;
        block.ambient_sound = "loopDrill".into();
        block.ambient_sound_volume = 0.03;
        block.env_required |= crate::world::meta::env::GROUND_OIL;
        Self {
            pump,
            item_use_time: 100.0,
        }
    }
}
pub struct FrackerBuild {
    pub pump: SolidPumpBuild,
    pub accumulator: f32,
}
impl FrackerBuild {
    pub fn new(pump: SolidPumpBuild) -> Self {
        Self {
            pump,
            accumulator: 0.0,
        }
    }
    pub fn update_tile(
        &mut self,
        definition: &Definition<ProductionBlock>,
        delta: f32,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        if self.pump.pump.base.efficiency > 0.0 {
            let use_time = {
                let config = definition.borrow();
                let ProductionBlock::Fracker(block) = &*config else {
                    unreachable!()
                };
                block.item_use_time
            };
            if self.accumulator >= use_time {
                context.consume(&mut self.pump.pump.base);
                let use_time = {
                    let config = definition.borrow();
                    let ProductionBlock::Fracker(block) = &*config else {
                        unreachable!()
                    };
                    block.item_use_time
                };
                self.accumulator -= use_time;
            }
            self.pump.update_tile(definition, delta, context)?;
            self.accumulator += self.pump.pump.base.delta(delta) * self.pump.pump.base.efficiency;
        } else {
            self.pump.warmup = lerp_delta(self.pump.warmup, 0.0, 0.02, delta);
            self.pump.last_pump = 0.0;
            let result = {
                let config = definition.borrow();
                let ProductionBlock::Fracker(block) = &*config else {
                    unreachable!()
                };
                block.pump.result
            };
            context.dump_liquid(&mut self.pump.pump.base, result, 2.0, -1)?;
        }
        Ok(())
    }
}
