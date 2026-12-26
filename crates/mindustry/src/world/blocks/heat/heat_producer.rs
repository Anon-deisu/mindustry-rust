// Source: core/src/mindustry/world/blocks/heat/HeatProducer.java
use super::HeatBlock;
use crate::world::blocks::production::{
    CrafterModifiers, GenericCrafter, GenericCrafterBuild, ProductionBlock, ProductionContext,
    approach, read_f32,
};
use crate::world::{Block, Definition};
use std::io::{Read, Write};

pub struct HeatProducer {
    pub crafter: GenericCrafter,
    pub heat_output: f32,
    pub warmup_rate: f32,
}
impl HeatProducer {
    pub fn new(block: &mut Block) -> Self {
        let mut crafter = GenericCrafter::new(block);
        crafter.drawer = crate::world::draw::Drawer::multi(vec![
            crate::world::draw::Drawer::default(),
            crate::world::draw::DrawHeatOutput::default().into(),
        ]);
        block.rotate_draw = false;
        block.rotate = true;
        block.can_overdrive = false;
        block.draw_arrow = true;
        block.flags.clear();
        Self {
            crafter,
            heat_output: 10.0,
            warmup_rate: 0.15,
        }
    }
}
pub struct HeatProducerBuild {
    pub crafter: GenericCrafterBuild,
    pub heat: f32,
    pub heat_output: f32,
}
impl HeatProducerBuild {
    pub fn new(crafter: GenericCrafterBuild, block: &HeatProducer) -> Self {
        Self {
            crafter,
            heat: 0.0,
            heat_output: block.heat_output,
        }
    }
    pub fn update_tile(
        &mut self,
        definition: &Definition<ProductionBlock>,
        delta: f32,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        self.crafter
            .update_tile(definition, delta, CrafterModifiers::default(), context)?;
        let definition = definition.borrow();
        let ProductionBlock::HeatProducer(block) = &*definition else {
            unreachable!()
        };
        self.heat_output = block.heat_output;
        self.heat = approach(
            self.heat,
            block.heat_output * self.crafter.base.efficiency,
            block.warmup_rate * self.crafter.base.delta(delta) * delta,
        );
        Ok(())
    }
    pub fn write_state(&self, block: &HeatProducer, write: &mut impl Write) -> std::io::Result<()> {
        self.crafter.write_state(&block.crafter, write)?;
        write.write_all(&self.heat.to_be_bytes())
    }
    pub fn read_state(
        &mut self,
        block: &HeatProducer,
        read: &mut impl Read,
    ) -> std::io::Result<()> {
        self.crafter.read_state(&block.crafter, read)?;
        self.heat = read_f32(read)?;
        Ok(())
    }
}
impl HeatBlock for HeatProducerBuild {
    fn heat(&self) -> f32 {
        self.heat
    }
    fn heat_frac(&self) -> f32 {
        self.heat / self.heat_output
    }
}
