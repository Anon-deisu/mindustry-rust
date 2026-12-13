// Source: core/src/mindustry/world/modules/LiquidModule.java
use super::{
    block_module::{read_count, read_f32},
    flow::{Flow, FlowClass},
};
use crate::{ContentId, ctype::ContentRef, type_::LiquidStore};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct LiquidModule {
    liquids: Vec<f32>,
    current: ContentRef,
    flow: Option<Flow>,
}
impl LiquidModule {
    pub fn new(content_count: usize, current: ContentRef) -> Self {
        Self {
            liquids: vec![0.0; content_count],
            current,
            flow: None,
        }
    }
    pub fn update_flow(&mut self, time: f32) {
        self.update_flow_with_count(time, self.liquids.len());
    }
    pub fn update_flow_with_count(&mut self, time: f32, count: usize) {
        Flow::update(&mut self.flow, &mut self.liquids, FlowClass::Liquids, time, count);
    }
    pub fn stop_flow(&mut self) {
        self.flow = None;
    }
    pub fn get_flow_rate(&self, liquid: &ContentRef) -> f32 {
        self.flow
            .as_ref()
            .map_or(-1.0, |flow| flow.rate(liquid.id() as usize))
    }
    pub fn has_flow_liquid(&self, liquid: &ContentRef) -> bool {
        self.flow
            .as_ref()
            .is_some_and(|flow| flow.has(liquid.id() as usize))
    }
    pub fn current(&self) -> &ContentRef {
        &self.current
    }
    pub fn current_amount(&self) -> f32 {
        self.get(&self.current)
    }
    pub fn get(&self, liquid: &ContentRef) -> f32 {
        self.liquids[liquid.id() as usize]
    }
    pub fn reset(&mut self, liquid: &ContentRef, amount: f32) {
        self.liquids.fill(0.0);
        self.liquids[liquid.id() as usize] = amount;
        self.current = liquid.clone();
    }
    pub fn set(&mut self, liquid: &ContentRef, amount: f32) {
        if amount >= self.current_amount() {
            self.current = liquid.clone();
        }
        self.liquids[liquid.id() as usize] = amount;
    }
    pub fn clear(&mut self) {
        self.liquids.fill(0.0);
    }
    pub fn add(&mut self, liquid: &ContentRef, amount: f32) {
        self.liquids[liquid.id() as usize] += amount;
        self.current = liquid.clone();
        self.handle_flow(liquid, amount);
    }
    pub fn handle_flow(&mut self, liquid: &ContentRef, amount: f32) {
        if let Some(flow) = &mut self.flow {
            flow.add(liquid.id() as usize, crate::arc::math::Mathf::max_zero(amount));
        }
    }
    pub fn remove(&mut self, liquid: &ContentRef, amount: f32) {
        self.add(liquid, crate::arc::math::Mathf::max(-amount, -self.get(liquid)));
    }
    pub fn check_array_capacity(&mut self, size: usize) {
        self.liquids.resize(size, 0.0);
        FlowClass::Liquids.invalidate_arrays();
        self.flow = None;
    }
    pub fn each(&self, content: &LiquidStore, mut consumer: impl FnMut(ContentRef, f32)) {
        for (id, &amount) in self.liquids.iter().enumerate() {
            if amount > 0.0 {
                consumer(content.current_ref(id as ContentId), amount);
            }
        }
    }
    pub fn sum(&self, content: &LiquidStore, mut calculator: impl FnMut(ContentRef, f32) -> f32) -> f32 {
        let mut sum = 0.0;
        for (id, &amount) in self.liquids.iter().enumerate() {
            if amount > 0.0 {
                sum += calculator(content.current_ref(id as ContentId), amount);
            }
        }
        sum
    }
}
impl LiquidModule {
    /// Save content IDs are resolved before indexing the current content array.
    pub fn read_mapped<R: Read>(&mut self, input: &mut R, legacy: bool, mut map: impl FnMut(ContentId) -> Option<ContentRef>) -> io::Result<()> {
        self.liquids.fill(0.0);
        for _ in 0..read_count(input, legacy)? {
            let saved_id = read_count(input, legacy)? as ContentId;
            let liquid = map(saved_id);
            let amount = read_f32(input)?;
            if let Some(liquid) = liquid {
                self.liquids[liquid.id() as usize] = amount;
                if amount > self.current_amount() { self.current = liquid; }
            }
        }
        Ok(())
    }
}
impl LiquidModule {
    pub fn write<W: Write>(&self, output: &mut W) -> io::Result<()> {
        output
            .write_all(&(self.liquids.iter().filter(|&&n| n > 0.0).count() as i16).to_be_bytes())?;
        for (id, &amount) in self.liquids.iter().enumerate() {
            if amount > 0.0 {
                output.write_all(&(id as i16).to_be_bytes())?;
                output.write_all(&amount.to_be_bytes())?;
            }
        }
        Ok(())
    }
    pub fn read<R: Read>(&mut self, input: &mut R, legacy: bool, content: &LiquidStore) -> io::Result<()> {
        self.read_mapped(input, legacy, |id| content.get(id as usize).map(|liquid| liquid.reference()))
    }
}
