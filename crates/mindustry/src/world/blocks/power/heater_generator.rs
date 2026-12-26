// Source: core/src/mindustry/world/blocks/power/HeaterGenerator.java
use super::{ConsumeGenerator, ConsumeGeneratorBuild};
use crate::{
    arc::math::Mathf,
    world::{
        Block, Building,
        blocks::heat::HeatBlock,
        draw::{DrawDefault, DrawHeatOutput, DrawMulti},
    },
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct HeaterGenerator {
    pub consumer: ConsumeGenerator,
    pub heat_output: f32,
    pub warmup_rate: f32,
}

impl Default for HeaterGenerator {
    fn default() -> Self {
        let mut consumer = ConsumeGenerator::default();
        consumer.generator.drawer = DrawMulti {
            drawers: vec![DrawDefault.into(), DrawHeatOutput::default().into()],
        }
        .into();
        Self {
            consumer,
            heat_output: 10.0,
            warmup_rate: 0.15,
        }
    }
}

impl HeaterGenerator {
    pub fn apply(&self, block: &mut Block) {
        self.consumer.apply(block);
        block.rotate_draw = false;
        block.rotate = true;
        block.can_overdrive = false;
        block.draw_arrow = true;
    }

    pub fn init(&mut self, block: &mut Block) {
        self.consumer.init(block);
        self.consumer.generator.drawer.prepare();
    }

    pub fn after_patch(&mut self, block: &mut Block) {
        self.consumer.after_patch(block);
    }
}

#[derive(Clone, Debug, Default)]
pub struct HeaterGeneratorBuild {
    pub consumer: ConsumeGeneratorBuild,
    pub heat: f32,
}

impl HeaterGeneratorBuild {
    /// Called after the complete ConsumeGenerator update, including callbacks.
    pub fn update_heat(&mut self, config: &HeaterGenerator, building: &Building, delta: f32) {
        self.heat = Mathf::approach_delta(
            self.heat,
            config.heat_output * building.efficiency,
            config.warmup_rate * building.delta(delta),
            delta,
        );
    }

    pub fn heat_frac(&self, config: &HeaterGenerator) -> f32 {
        self.heat / config.heat_output
    }

    pub fn heat_block<'a>(&'a self, config: &'a HeaterGenerator) -> HeaterHeatBlock<'a> {
        HeaterHeatBlock {
            state: self,
            config,
        }
    }

    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        self.consumer.generator.write(output)?;
        output.write_all(&self.heat.to_be_bytes())
    }

    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        self.consumer.generator.read(input, revision)?;
        let mut bytes = [0; 4];
        input.read_exact(&mut bytes)?;
        self.heat = f32::from_be_bytes(bytes);
        Ok(())
    }
}

pub struct HeaterHeatBlock<'a> {
    state: &'a HeaterGeneratorBuild,
    config: &'a HeaterGenerator,
}

impl HeatBlock for HeaterHeatBlock<'_> {
    fn heat(&self) -> f32 {
        self.state.heat
    }

    fn heat_frac(&self) -> f32 {
        self.state.heat_frac(self.config)
    }
}
