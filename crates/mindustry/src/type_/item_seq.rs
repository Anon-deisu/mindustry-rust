// Source: core/src/mindustry/type/ItemSeq.java
use super::{ItemStackRef, ItemStackArrayRef, ItemStackSeqRef};
use crate::ctype::ContentRef;
use crate::ContentId;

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
    pub fn from_stacks(item_count: usize, stacks: &ItemStackArrayRef, resolve_id: impl FnMut(&ContentRef) -> ContentId) -> Self {
        let mut result = Self::new(item_count);
        result.add_stacks(stacks, resolve_id);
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
    pub fn each(&self, items: &super::ItemStore, mut consumer: impl FnMut(ContentRef, i32)) {
        for (id, &amount) in self.values.iter().enumerate() {
            if amount != 0 {
                consumer(items.current_ref(id as ContentId), amount);
            }
        }
    }
    pub fn clear(&mut self) {
        self.total = 0;
        self.values.fill(0);
    }
    pub fn to_seq(&self, mut bind: impl FnMut(ContentId) -> ContentRef) -> ItemStackSeqRef {
        ItemStackSeqRef::from_stacks(self.values.iter().enumerate().filter(|(_, amount)| **amount != 0)
            .map(|(id, &amount)| ItemStackRef::from_item(bind(id as ContentId), amount)).collect())
    }
    pub fn to_array(&self, bind: impl FnMut(ContentId) -> ContentRef) -> ItemStackArrayRef {
        self.to_seq(bind).to_array()
    }
    pub fn stack_count(&self) -> usize { self.values.iter().filter(|&&amount| amount != 0).count() }
    pub(crate) fn slot_count(&self) -> usize { self.values.len() }
    pub fn from_stack_seq(item_count: usize, stacks: &ItemStackSeqRef, mut resolve_id: impl FnMut(&ContentRef) -> ContentId) -> Self {
        let mut out = Self::new(item_count);
        for stack in stacks { out.add_stack(&stack, &mut resolve_id); }
        out
    }
    pub fn min(&mut self, number: i32, items: &super::ItemStore) {
        for item in items {
            self.set(item.id(), self.get(item.id()).min(number));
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
    pub fn add_stack(&mut self, stack: &ItemStackRef, mut resolve_id: impl FnMut(&ContentRef) -> ContentId) {
        let stack = stack.borrow();
        self.add(resolve_id(stack.item.as_ref().unwrap()), stack.amount);
    }
    pub fn add_stacks(&mut self, stacks: &ItemStackArrayRef, mut resolve_id: impl FnMut(&ContentRef) -> ContentId) {
        for stack in stacks {
            self.add_stack(&stack, &mut resolve_id);
        }
    }
    pub fn add_seq(&mut self, seq: &Self, items: &super::ItemStore) {
        seq.each(items, |item, amount| self.add(items.resolve(&item).id(), amount));
    }
    /// Java add(this) visits the same live array, including mutations through Item.id.
    pub fn add_self(&mut self, items: &super::ItemStore) {
        for index in 0..self.values.len() {
            let amount = self.values[index];
            if amount != 0 {
                let item = items.current_ref(index as ContentId);
                self.add(items.resolve(&item).id(), amount);
            }
        }
    }
    pub fn add_module(&mut self, module: &crate::world::modules::ItemModule, items: &super::ItemStore) {
        module.each(items, |item, amount| self.add(items.resolve(&item).id(), amount));
    }
    pub fn remove(&mut self, item: ContentId, amount: i32) {
        self.add(item, amount.wrapping_neg());
    }
    pub fn remove_one(&mut self, item: ContentId) {
        self.add(item, -1);
    }
    pub fn remove_stack(&mut self, stack: &ItemStackRef, mut resolve_id: impl FnMut(&ContentRef) -> ContentId) {
        let stack = stack.borrow();
        self.remove(resolve_id(stack.item.as_ref().unwrap()), stack.amount);
    }
    pub fn to_json(&self, items: &super::ItemStore) -> serde_json::Value {
        let mut map = serde_json::Map::new();
        for item in items {
            let id = item.id() as usize;
            let name = &item.name;
            if self.values[id] != 0 {
                map.insert(name.clone(), self.values[id].into());
            }
        }
        serde_json::Value::Object(map)
    }
    pub fn read_json(
        &mut self,
        value: &serde_json::Value,
        items: &super::ItemStore,
    ) -> Result<(), String> {
        let map = value.as_object().ok_or("ItemSeq must be a JSON object")?;
        self.read_values(items, |name| match map.get(name) {
            Some(value) => i32::try_from(
                value.as_i64().ok_or_else(|| format!("ItemSeq.{name} must be an integer"))?,
            ).map_err(|_| format!("ItemSeq.{name} exceeds Java int")),
            None => Ok(0),
        })
    }

    /// JsonSerializable.read assigns each live Item.id slot and then accumulates
    /// its amount. Duplicate public IDs must not go through set()/add().
    pub(crate) fn read_values<E>(
        &mut self,
        items: &super::ItemStore,
        mut value: impl FnMut(&str) -> Result<i32, E>,
    ) -> Result<(), E> {
        self.total = 0;
        for item in items {
            let id = item.id() as usize;
            self.values[id] = value(&item.name)?;
            self.total = self.total.wrapping_add(self.values[id]);
        }
        Ok(())
    }
}
