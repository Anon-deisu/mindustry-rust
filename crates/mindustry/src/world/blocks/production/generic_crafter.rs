// Source: core/src/mindustry/world/blocks/production/GenericCrafter.java
use super::{BuildingLease, ProductionContext, ProductionEffect, approach, read_f32};
use crate::{
    ContentId,
    type_::{ItemStack, LiquidStack},
    world::{Block, Building},
};
use std::io::{Read, Write};

#[derive(Clone)]
pub struct GenericCrafter {
    pub drawer: crate::world::draw::Drawer,
    pub block: Block,
    pub output_items: Option<Vec<ItemStack>>,
    pub output_liquids: Option<Vec<LiquidStack>>,
    pub liquid_output_directions: Vec<i32>,
    pub dump_extra_liquid: bool,
    pub ignore_liquid_fullness: bool,
    pub craft_time: f32,
    pub craft_effect: String,
    pub update_effect: String,
    pub update_effect_chance: f32,
    pub update_effect_spread: f32,
    pub warmup_speed: f32,
    pub legacy_read_warmup: bool,
}

impl GenericCrafter {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut block = Block::new(id, name);
        block.update = true;
        block.solid = true;
        block.has_items = true;
        block.sync = true;
        block.ambient_sound_volume = 0.03;
        block.flags = vec![crate::world::meta::BlockFlag::Factory];
        block.draw_arrow = false;
        Self {
            drawer: crate::world::draw::Drawer::default(),
            block,
            output_items: None,
            output_liquids: None,
            liquid_output_directions: vec![-1],
            dump_extra_liquid: true,
            ignore_liquid_fullness: false,
            craft_time: 80.0,
            craft_effect: "none".into(),
            update_effect: "none".into(),
            update_effect_chance: 0.04,
            update_effect_spread: 4.0,
            warmup_speed: 0.019,
            legacy_read_warmup: false,
        }
    }

    pub fn init(&mut self, output_item: Option<ItemStack>, output_liquid: Option<LiquidStack>) {
        if self.output_items.is_none() {
            self.output_items = output_item.map(|s| vec![s]);
        }
        if self.output_liquids.is_none() {
            self.output_liquids = output_liquid.map(|s| vec![s]);
        }
        if self.output_items.is_some() {
            self.block.has_items = true;
        }
        if self.output_liquids.is_some() {
            self.block.has_liquids = true;
        }
        self.block.outputs_liquid = self.output_liquids.is_some();
    }

    pub fn outputs_items(&self) -> bool {
        self.output_items.is_some()
    }

    pub fn rotated_output(&self, to_conduit: bool, relative_direction: i32, rotation: i32) -> bool {
        to_conduit
            && !self
                .liquid_output_directions
                .iter()
                .any(|&dir| dir == -1 || dir == (relative_direction - rotation).rem_euclid(4))
    }
}

/// Rust equivalent of the three overridable GenericCrafterBuild multipliers.
#[derive(Clone, Copy, Debug)]
pub struct CrafterModifiers {
    pub progress_multiplier: f32,
    pub output_multiplier: f32,
    pub warmup_target: f32,
}
impl Default for CrafterModifiers {
    fn default() -> Self {
        Self {
            progress_multiplier: 1.0,
            output_multiplier: 1.0,
            warmup_target: 1.0,
        }
    }
}

pub struct GenericCrafterBuild {
    pub base: BuildingLease,
    pub progress: f32,
    pub total_progress: f32,
    pub warmup: f32,
    pub output_accumulator: Vec<f32>,
}

impl GenericCrafterBuild {
    pub fn new(base: Building) -> Self {
        Self {
            base: BuildingLease::new(base),
            progress: 0.0,
            total_progress: 0.0,
            warmup: 0.0,
            output_accumulator: Vec::new(),
        }
    }

    pub fn should_consume(&self, block: &GenericCrafter, modifiers: CrafterModifiers) -> bool {
        Self::should_consume_base(&self.base, block, modifiers)
    }
    pub fn should_consume_base(
        base: &Building,
        block: &GenericCrafter,
        modifiers: CrafterModifiers,
    ) -> bool {
        if let Some(outputs) = &block.output_items {
            let items = base.items.as_ref().unwrap();
            for output in outputs {
                if items.get(output.item) as f32
                    + output.amount as f32 * modifiers.output_multiplier
                    > block.block.item_capacity as f32
                {
                    return false;
                }
            }
        }
        if let Some(outputs) = &block.output_liquids {
            if !block.ignore_liquid_fullness {
                let liquids = base.liquids.as_ref().unwrap();
                let mut all_full = true;
                for output in outputs {
                    if liquids.get(output.liquid) >= block.block.liquid_capacity - 0.001 {
                        if !block.dump_extra_liquid {
                            return false;
                        }
                    } else {
                        all_full = false;
                    }
                }
                if all_full {
                    return false;
                }
            }
        }
        base.enabled
    }

    pub fn progress_increase(
        &self,
        block: &GenericCrafter,
        base_time: f32,
        delta: f32,
        modifiers: CrafterModifiers,
    ) -> f32 {
        let increase = self.base.get_progress_increase(base_time, delta);
        if block.ignore_liquid_fullness {
            return increase * modifiers.progress_multiplier;
        }
        let mut scaling = 1.0_f32;
        let mut max = 1.0_f32;
        if let Some(outputs) = &block.output_liquids {
            max = 0.0;
            let liquids = self.base.liquids.as_ref().unwrap();
            for output in outputs {
                let value = (block.block.liquid_capacity - liquids.get(output.liquid))
                    / (output.amount * modifiers.output_multiplier * self.base.edelta(delta));
                scaling = scaling.min(value);
                max = max.max(value);
            }
        }
        increase
            * if block.dump_extra_liquid {
                max.min(1.0)
            } else {
                scaling
            }
            * modifiers.progress_multiplier
    }

    pub fn update_tile(
        &mut self,
        block: &GenericCrafter,
        delta: f32,
        modifiers: CrafterModifiers,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        if self.base.efficiency > 0.0 {
            self.progress += self.progress_increase(block, block.craft_time, delta, modifiers);
            self.warmup = approach(
                self.warmup,
                modifiers.warmup_target,
                block.warmup_speed * delta,
            );
            if let Some(outputs) = &block.output_liquids {
                let inc = self.progress_increase(block, 1.0, delta, modifiers);
                let liquids = self.base.liquids.as_mut().unwrap();
                for output in outputs {
                    let amount = (output.amount * inc)
                        .min(block.block.liquid_capacity - liquids.get(output.liquid));
                    liquids.add(output.liquid, amount);
                }
            }
            if context.was_visible(&self.base)
                && context.chance_delta(block.update_effect_chance as f64, delta)
            {
                context.effect(
                    &self.base,
                    ProductionEffect::Update,
                    block.block.size as f32 * block.update_effect_spread,
                    None,
                );
            }
        } else {
            self.warmup = approach(self.warmup, 0.0, block.warmup_speed * delta);
        }
        self.total_progress += self.warmup * delta;
        if self.progress >= 1.0 {
            self.craft(block, modifiers, context)?;
        }
        self.dump_outputs(block, modifiers, context)?;
        Ok(())
    }

    pub fn craft(
        &mut self,
        block: &GenericCrafter,
        modifiers: CrafterModifiers,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        context.consume(&mut self.base);
        if let Some(outputs) = &block.output_items {
            if self.output_accumulator.len() != outputs.len() {
                self.output_accumulator = vec![0.0; outputs.len()];
            }
            for (index, output) in outputs.iter().enumerate() {
                self.output_accumulator[index] +=
                    output.amount as f32 * modifiers.output_multiplier;
                let floored = self.output_accumulator[index].floor() as i32;
                self.output_accumulator[index] -= floored as f32;
                for _ in 0..floored {
                    context.offload(&mut self.base, output.item)?;
                }
            }
        }
        if context.was_visible(&self.base) {
            context.effect(&self.base, ProductionEffect::Craft, 0.0, None);
        }
        self.progress %= 1.0;
        Ok(())
    }

    pub fn dump_outputs(
        &mut self,
        block: &GenericCrafter,
        modifiers: CrafterModifiers,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        if let Some(outputs) = &block.output_items {
            if context.dump_timer(
                &self.base,
                block.block.dump_time as f32 / self.base.time_scale,
            ) {
                for output in outputs {
                    let amount =
                        ((output.amount as f32 * modifiers.output_multiplier + 0.5).floor() as i32)
                            .max(1);
                    for _ in 0..amount {
                        if !context.dump(&mut self.base, Some(output.item))? {
                            break;
                        }
                    }
                }
            }
        }
        if let Some(outputs) = &block.output_liquids {
            for (i, output) in outputs.iter().enumerate() {
                let direction = if i < block.liquid_output_directions.len() {
                    block.liquid_output_directions[i]
                } else {
                    -1
                };
                context.dump_liquid(&mut self.base, output.liquid, 2.0, direction)?;
            }
        }
        Ok(())
    }

    pub fn progress(&self) -> f32 {
        self.progress.clamp(0.0, 1.0)
    }
    pub fn should_ambient_sound(&self) -> bool {
        self.base.efficiency > 0.0
    }
    pub fn write_state(
        &self,
        block: &GenericCrafter,
        write: &mut impl Write,
    ) -> std::io::Result<()> {
        write.write_all(&self.progress.to_be_bytes())?;
        write.write_all(&self.warmup.to_be_bytes())?;
        if block.legacy_read_warmup {
            write.write_all(&0.0_f32.to_be_bytes())?;
        }
        Ok(())
    }
    pub fn read_state(
        &mut self,
        block: &GenericCrafter,
        read: &mut impl Read,
    ) -> std::io::Result<()> {
        self.progress = read_f32(read)?;
        self.warmup = read_f32(read)?;
        if block.legacy_read_warmup {
            read_f32(read)?;
        }
        Ok(())
    }
}
