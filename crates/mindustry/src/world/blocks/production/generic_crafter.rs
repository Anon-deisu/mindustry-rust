// Source: core/src/mindustry/world/blocks/production/GenericCrafter.java
use super::{BuildingLease, ProductionBlock, ProductionContext, ProductionEffect, approach, read_f32};
use crate::{
    arc::math::Mathf,
    type_::{ItemStackRef, ItemStackArrayRef, LiquidStack},
    world::{Block, Building, Definition},
};
use std::io::{Read, Write};

pub struct GenericCrafter {
    pub drawer: crate::world::draw::Drawer,
    pub output_item: Option<ItemStackRef>,
    pub output_items: ItemStackArrayRef,
    // An explicitly separate outputLiquid only when both fields were supplied.
    // Otherwise the initialized singular field refers to the first array slot.
    pub(crate) output_liquid: Option<LiquidStack>,
    pub(crate) liquid_array_from_single: bool,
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
    pub fn new(block: &mut Block) -> Self {
        block.update = true;
        block.solid = true;
        block.has_items = true;
        block.sync = true;
        block.ambient_sound = "loopMachine".into();
        block.ambient_sound_volume = 0.03;
        block.flags = vec![crate::world::meta::BlockFlag::Factory];
        block.draw_arrow = false;
        Self {
            drawer: crate::world::draw::Drawer::default(),
            output_item: None,
            output_items: ItemStackArrayRef::null(),
            output_liquid: None,
            liquid_array_from_single: false,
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

    pub fn init(
        &mut self,
        definition: &mut Block,
        output_item: Option<ItemStackRef>,
        output_liquid: Option<LiquidStack>,
    ) {
        if let Some(output_item) = output_item {
            self.output_item = Some(output_item);
        }
        if self.output_items.is_null() {
            if let Some(stack) = &self.output_item {
                self.output_items = ItemStackArrayRef::from_stacks(vec![stack.clone()]);
            }
        }
        if output_liquid.is_some() {
            self.output_liquid = output_liquid;
        }
        if self.output_liquids.is_none() {
            if let Some(stack) = self.output_liquid.take() {
                self.output_liquids = Some(vec![stack]);
                self.liquid_array_from_single = true;
            }
        }
        if !self.output_items.is_null() {
            definition.has_items = true;
        }
        if self.output_liquids.is_some() {
            definition.has_liquids = true;
        }
        definition.outputs_liquid = self.output_liquids.is_some();
    }

    pub fn output_liquid(&self) -> Option<&LiquidStack> {
        self.output_liquid.as_ref().or_else(|| self.output_liquids.as_deref()?.first())
    }

    pub fn outputs_items(&self) -> bool {
        !self.output_items.is_null()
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

    pub fn should_consume(
        &self,
        block: &GenericCrafter,
        definition: &Block,
        modifiers: CrafterModifiers,
    ) -> bool {
        Self::should_consume_base(&self.base, block, definition, modifiers)
    }
    pub fn should_consume_base(
        base: &Building,
        block: &GenericCrafter,
        definition: &Block,
        modifiers: CrafterModifiers,
    ) -> bool {
        if !block.output_items.is_null() {
            let outputs = &block.output_items;
            let items = base.items.as_ref().unwrap();
            for output in outputs.iter() {
                if items.get(output.borrow().item.as_ref().unwrap()) as f32
                    + output.amount() as f32 * modifiers.output_multiplier
                    > definition.item_capacity as f32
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
                    if liquids.get(&output.liquid) >= definition.liquid_capacity - 0.001 {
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
        definition: &Block,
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
                let value = (definition.liquid_capacity - liquids.get(&output.liquid))
                    / (output.amount * modifiers.output_multiplier * self.base.edelta(delta));
                scaling = Mathf::min(scaling, value);
                max = Mathf::max(max, value);
            }
        }
        increase
            * if block.dump_extra_liquid {
                Mathf::min(max, 1.0)
            } else {
                scaling
            }
            * modifiers.progress_multiplier
    }

    pub fn update_tile(
        &mut self,
        definition: &Definition<ProductionBlock>,
        delta: f32,
        modifiers: CrafterModifiers,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        if self.base.efficiency > 0.0 {
            {
                let config = definition.borrow();
                let block = config.crafter().unwrap();
                let base = context.block(definition.content_ref());
                self.progress +=
                    self.progress_increase(block, base, block.craft_time, delta, modifiers);
                self.warmup = approach(
                    self.warmup,
                    modifiers.warmup_target,
                    block.warmup_speed * delta,
                );
                if let Some(outputs) = &block.output_liquids {
                    let inc = self.progress_increase(block, base, 1.0, delta, modifiers);
                    let liquids = self.base.liquids.as_mut().unwrap();
                    for output in outputs.iter() {
                        let amount = Mathf::min(
                            output.amount * inc,
                            base.liquid_capacity - liquids.get(&output.liquid),
                        );
                        liquids.add(&output.liquid, amount);
                    }
                }
            }
            if context.was_visible(&self.base) {
                let chance = definition.borrow().crafter().unwrap().update_effect_chance;
                if context.chance_delta(chance as f64, delta) {
                    let spread = {
                        let config = definition.borrow();
                        context.block(definition.content_ref()).size as f32
                            * config.crafter().unwrap().update_effect_spread
                    };
                    context.effect(&self.base, ProductionEffect::Update, spread, None);
                }
            }
        } else {
            let speed = definition.borrow().crafter().unwrap().warmup_speed;
            self.warmup = approach(self.warmup, 0.0, speed * delta);
        }
        self.total_progress += self.warmup * delta;
        if self.progress >= 1.0 {
            self.craft(definition, modifiers, context)?;
        }
        self.dump_outputs(definition, modifiers, context)?;
        Ok(())
    }

    pub fn craft(
        &mut self,
        definition: &Definition<ProductionBlock>,
        modifiers: CrafterModifiers,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        context.consume(&mut self.base);
        let count = { let config = definition.borrow(); let outputs = &config.crafter().unwrap().output_items; (!outputs.is_null()).then(|| outputs.len()) };
        if let Some(count) = count {
            if self.output_accumulator.len() != count {
                self.output_accumulator = vec![0.0; count];
            }
            let mut index = 0;
            loop {
                // The source indexed loop re-reads outputItems after offload.
                let output = {
                    let config = definition.borrow();
                    let outputs = &config.crafter().unwrap().output_items;
                    if index >= outputs.len() { break; }
                    outputs.get(index).unwrap()
                };
                self.output_accumulator[index] +=
                    output.amount() as f32 * modifiers.output_multiplier;
                let floored = self.output_accumulator[index].floor() as i32;
                self.output_accumulator[index] -= floored as f32;
                for _ in 0..floored {
                    let item = output.borrow().item.as_ref().unwrap().clone();
                    context.offload(&mut self.base, &item)?;
                }
                index += 1;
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
        definition: &Definition<ProductionBlock>,
        modifiers: CrafterModifiers,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        let has_items = !definition.borrow().crafter().unwrap().output_items.is_null();
        if has_items {
            let interval = context.block(definition.content_ref()).dump_time as f32
                / self.base.time_scale;
            if context.dump_timer(&self.base, interval) {
                // Retain the original output array and each original stack body.
                // The source enhanced-for captures its output array once.
                let outputs = definition.borrow().crafter().unwrap().output_items.clone();
                for output in outputs.iter() {
                    let amount =
                        ((output.amount() as f32 * modifiers.output_multiplier + 0.5).floor() as i32)
                            .max(1);
                    for _ in 0..amount {
                        let item = output.borrow().item.as_ref().unwrap().clone();
                        if !context.dump(&mut self.base, Some(&item))? {
                            break;
                        }
                    }
                }
            }
        }
        let has_liquids = definition.borrow().crafter().unwrap().output_liquids.is_some();
        if has_liquids {
            let mut index = 0;
            loop {
                let (liquid, direction) = {
                    let config = definition.borrow();
                    let block = config.crafter().unwrap();
                    let outputs = block.output_liquids.as_ref().unwrap();
                    if index >= outputs.len() { break; }
                    let direction = if index < block.liquid_output_directions.len() {
                        block.liquid_output_directions[index]
                    } else {
                        -1
                    };
                    (outputs[index].liquid.clone(), direction)
                };
                context.dump_liquid(&mut self.base, liquid, 2.0, direction)?;
                index += 1;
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
