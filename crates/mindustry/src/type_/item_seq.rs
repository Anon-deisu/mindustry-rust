// Source: core/src/mindustry/type/ItemSeq.java
use super::ItemStack;
use crate::{ContentId, content::ContentRegistry, ctype::ContentType};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemSeq {
    values: Vec<i32>,
    pub total: i32,
}
impl ItemSeq {
    pub fn new(item_count: usize) -> Self {
        Self {
            values: vec![0; item_count],
            total: 0,
        }
    }
    pub fn from_stacks(item_count: usize, stacks: &[ItemStack]) -> Self {
        let mut result = Self::new(item_count);
        result.add_stacks(stacks);
        result
    }
    /// Matches upstream: clamping does not recompute the cached total.
    pub fn check_negative(&mut self) {
        for value in &mut self.values {
            if *value < 0 {
                *value = 0;
            }
        }
    }
    pub fn copy(&self) -> Self {
        self.clone()
    }
    pub fn each(&self, mut consumer: impl FnMut(ContentId, i32)) {
        for (id, &amount) in self.values.iter().enumerate() {
            if amount != 0 {
                consumer(id as ContentId, amount);
            }
        }
    }
    pub fn clear(&mut self) {
        self.total = 0;
        self.values.fill(0);
    }
    pub fn to_seq(&self) -> Vec<ItemStack> {
        self.values
            .iter()
            .enumerate()
            .filter(|(_, amount)| **amount != 0)
            .map(|(id, &amount)| ItemStack::new(id as ContentId, amount))
            .collect()
    }
    pub fn to_array(&self) -> Vec<ItemStack> {
        self.to_seq()
    }
    pub fn min(&mut self, number: i32) {
        for id in 0..self.values.len() {
            self.set(id as ContentId, self.values[id].min(number));
        }
    }
    pub fn has(&self, item: ContentId) -> bool {
        self.values[item as usize] > 0
    }
    pub fn has_amount(&self, item: ContentId, amount: i32) -> bool {
        self.values[item as usize] >= amount
    }
    pub fn has_seq(&self, seq: &Self) -> bool {
        self.values
            .iter()
            .enumerate()
            .all(|(id, have)| *have >= seq.values[id])
    }
    pub fn get(&self, item: ContentId) -> i32 {
        self.values[item as usize]
    }
    pub fn set(&mut self, item: ContentId, amount: i32) {
        self.add(item, amount.wrapping_sub(self.values[item as usize]));
    }
    pub fn add(&mut self, item: ContentId, amount: i32) {
        // Data patches can append new content after a sequence has been allocated.
        if item as i32 >= self.values.len() as i32 {
            return;
        }
        self.values[item as usize] = self.values[item as usize].wrapping_add(amount);
        self.total = self.total.wrapping_add(amount);
    }
    pub fn add_one(&mut self, item: ContentId) {
        self.add(item, 1);
    }
    pub fn add_stack(&mut self, stack: ItemStack) {
        self.add(stack.item, stack.amount);
    }
    pub fn add_stacks(&mut self, stacks: &[ItemStack]) {
        for &stack in stacks {
            self.add_stack(stack);
        }
    }
    pub fn add_seq(&mut self, seq: &Self) {
        seq.each(|item, amount| self.add(item, amount));
    }
    pub fn add_module(&mut self, module: &crate::world::modules::ItemModule) {
        module.each(|item, amount| self.add(item, amount));
    }
    pub fn remove(&mut self, item: ContentId, amount: i32) {
        self.add(item, amount.wrapping_neg());
    }
    pub fn remove_one(&mut self, item: ContentId) {
        self.add(item, -1);
    }
    pub fn remove_stack(&mut self, stack: ItemStack) {
        self.remove(stack.item, stack.amount);
    }
    pub fn to_json(&self, registry: &ContentRegistry) -> serde_json::Value {
        let mut map = serde_json::Map::new();
        for (id, name) in registry.names(ContentType::Item).iter().enumerate() {
            if self.values[id] != 0 {
                map.insert(name.clone(), self.values[id].into());
            }
        }
        serde_json::Value::Object(map)
    }
    pub fn read_json(
        &mut self,
        value: &serde_json::Value,
        registry: &ContentRegistry,
    ) -> Result<(), String> {
        let map = value.as_object().ok_or("ItemSeq must be a JSON object")?;
        self.total = 0;
        for (id, name) in registry.names(ContentType::Item).iter().enumerate() {
            self.values[id] = match map.get(name) {
                Some(value) => i32::try_from(
                    value
                        .as_i64()
                        .ok_or_else(|| format!("ItemSeq.{name} must be an integer"))?,
                )
                .map_err(|_| format!("ItemSeq.{name} exceeds Java int"))?,
                None => 0,
            };
            self.total = self.total.wrapping_add(self.values[id]);
        }
        Ok(())
    }
}
impl IntoIterator for &ItemSeq {
    type Item = ItemStack;
    type IntoIter = std::vec::IntoIter<ItemStack>;
    fn into_iter(self) -> Self::IntoIter {
        self.to_seq().into_iter()
    }
}
