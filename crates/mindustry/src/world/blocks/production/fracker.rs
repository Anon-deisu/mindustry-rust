// Source: core/src/mindustry/world/blocks/production/Fracker.java
use super::{ProductionContext, SolidPump, SolidPumpBuild, lerp_delta};

#[derive(Clone)]
pub struct Fracker {
    pub pump: SolidPump,
    pub item_use_time: f32,
}
impl Fracker {
    pub fn new(mut pump: SolidPump) -> Self {
        pump.pump.block.has_items = true;
        pump.pump.block.ambient_sound_volume = 0.03;
        pump.pump.block.env_required |= crate::world::meta::env::GROUND_OIL;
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
        block: &Fracker,
        delta: f32,
        environment_attribute: f32,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        if self.pump.pump.base.efficiency > 0.0 {
            if self.accumulator >= block.item_use_time {
                context.consume(&mut self.pump.pump.base);
                self.accumulator -= block.item_use_time;
            }
            self.pump
                .update_tile(&block.pump, delta, environment_attribute, context)?;
            self.accumulator += self.pump.pump.base.delta(delta) * self.pump.pump.base.efficiency;
        } else {
            self.pump.warmup = lerp_delta(self.pump.warmup, 0.0, 0.02, delta);
            self.pump.last_pump = 0.0;
            context.dump_liquid(&mut self.pump.pump.base, block.pump.result, 2.0, -1)?;
        }
        Ok(())
    }
}
