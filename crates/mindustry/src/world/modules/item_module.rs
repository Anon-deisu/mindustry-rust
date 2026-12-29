// Source: core/src/mindustry/world/modules/ItemModule.java
use super::{
    BlockModule,
    block_module::{read_count, read_i32},
    flow::{Flow, FlowClass},
};
use crate::{ContentId, type_::ItemStack};
use std::{
    cell::RefCell,
    io::{self, Read, Write},
    rc::Rc,
};

/// Cloning the handle shares the Java ItemModule object. `copy` creates the
/// independent inventory required by core upgrades and detached storage.
#[derive(Clone, Debug)]
pub struct ItemModule {
    data: Rc<RefCell<ItemData>>,
}
#[derive(Clone, Debug)]
struct ItemData {
    items: Vec<i32>,
    total: i32,
    take_rotation: usize,
    flow: Option<Flow>,
}

impl ItemModule {
    /// Stable Java-object identity for a retained host handle. Clones of this
    /// module share the same Rc-backed inventory allocation.
    pub fn allocation_id(&self) -> usize {
        Rc::as_ptr(&self.data) as usize
    }
    pub fn new(content_count: usize) -> Self {
        Self {
            data: Rc::new(RefCell::new(ItemData {
                items: vec![0; content_count],
                total: 0,
                take_rotation: 0,
                flow: None,
            })),
        }
    }
    pub fn share(&self) -> Self {
        Self {
            data: Rc::clone(&self.data),
        }
    }
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.data, &other.data)
    }
    pub fn copy(&self) -> Self {
        let mut result = Self::new(self.length());
        result.copy_from(self);
        result
    }
    pub fn detach(&mut self) {
        *self = self.copy();
    }
    pub fn copy_from(&mut self, other: &Self) {
        let (items, total, rotation) = {
            let data = other.data.borrow();
            (data.items.clone(), data.total, data.take_rotation)
        };
        let mut data = self.data.borrow_mut();
        data.total = total;
        data.take_rotation = rotation;
        data.items.copy_from_slice(&items);
    }
    pub fn update_flow(&mut self, time: f32) {
        self.update_flow_with_count(time, self.length());
    }
    pub fn update_flow_with_count(&mut self, time: f32, count: usize) {
        let mut data = self.data.borrow_mut();
        let ItemData { items, flow, .. } = &mut *data;
        Flow::update(flow, items, FlowClass::Items, time, count);
    }
    pub fn stop_flow(&mut self) {
        self.data.borrow_mut().flow = None;
    }
    pub fn get_flow_rate(&self, item: ContentId) -> f32 {
        self.data
            .borrow()
            .flow
            .as_ref()
            .map_or(-1.0, |flow| flow.rate(item as usize))
    }
    pub fn has_flow_item(&self, item: ContentId) -> bool {
        self.data
            .borrow()
            .flow
            .as_ref()
            .is_some_and(|flow| flow.has(item as usize))
    }
    pub fn length(&self) -> usize {
        self.data.borrow().items.len()
    }
    pub fn get(&self, item: ContentId) -> i32 {
        self.data.borrow().items[item as usize]
    }
    pub fn has(&self, item: ContentId) -> bool {
        self.get(item) > 0
    }
    pub fn has_amount(&self, item: ContentId, amount: i32) -> bool {
        self.get(item) >= amount
    }
    pub fn has_stacks(&self, stacks: &[ItemStack], multiplier: f32) -> bool {
        stacks.iter().all(|s| {
            (s.item as usize) < self.length()
                && self.has_amount(
                    s.item,
                    crate::world::consumers::ConsumeItems::required_amount(s.amount, multiplier),
                )
        })
    }
    pub fn has_one(&self, stacks: &[ItemStack]) -> bool {
        stacks.iter().all(|s| self.has(s.item))
    }
    pub fn empty(&self) -> bool {
        self.total() == 0
    }
    pub fn any(&self) -> bool {
        self.total() > 0
    }
    pub fn total(&self) -> i32 {
        self.data.borrow().total
    }
    pub fn first(&self) -> Option<ContentId> {
        self.data
            .borrow()
            .items
            .iter()
            .position(|&n| n > 0)
            .map(|id| id as ContentId)
    }
    pub fn take(&mut self) -> Option<ContentId> {
        let mut data = self.data.borrow_mut();
        for i in 0..data.items.len() {
            let mut index = i + data.take_rotation;
            if index >= data.items.len() {
                index -= data.items.len();
            }
            if data.items[index] > 0 {
                data.items[index] -= 1;
                data.total = data.total.wrapping_sub(1);
                data.take_rotation = index + 1;
                return Some(index as ContentId);
            }
        }
        None
    }
    pub fn set(&mut self, item: ContentId, amount: i32) {
        let mut data = self.data.borrow_mut();
        data.total = data.total.wrapping_add(amount.wrapping_sub(data.items[item as usize]));
        data.items[item as usize] = amount;
    }
    pub fn add(&mut self, item: ContentId, amount: i32) {
        let mut data = self.data.borrow_mut();
        data.items[item as usize] = data.items[item as usize].wrapping_add(amount);
        data.total = data.total.wrapping_add(amount);
        if let Some(flow) = &mut data.flow {
            flow.add(item as usize, amount as f32);
        }
    }
    pub fn add_stacks(&mut self, stacks: &[ItemStack]) {
        for stack in stacks {
            self.add(stack.item, stack.amount);
        }
    }
    pub fn add_module(&mut self, other: &Self) {
        for id in 0..other.length() {
            self.add(id as ContentId, other.get(id as ContentId));
        }
    }
    pub fn handle_flow(&mut self, item: ContentId, amount: i32) {
        if let Some(flow) = &mut self.data.borrow_mut().flow {
            flow.add(item as usize, amount as f32);
        }
    }
    pub fn undo_flow(&mut self, item: ContentId) {
        self.handle_flow(item, -1);
    }
    pub fn remove(&mut self, item: ContentId, amount: i32) {
        let mut data = self.data.borrow_mut();
        let amount = amount.min(data.items[item as usize]);
        data.items[item as usize] = data.items[item as usize].wrapping_sub(amount);
        data.total = data.total.wrapping_sub(amount);
    }
    pub fn remove_stacks(&mut self, stacks: &[ItemStack]) {
        for stack in stacks {
            self.remove(stack.item, stack.amount);
        }
    }
    pub fn clear(&mut self) {
        let mut data = self.data.borrow_mut();
        data.items.fill(0);
        data.total = 0;
    }
    pub fn check_array_capacity(&mut self, size: usize) {
        let mut data = self.data.borrow_mut();
        data.items.resize(size, 0);
        FlowClass::Items.invalidate_arrays();
        data.flow = None;
    }
    pub fn each(&self, mut consumer: impl FnMut(ContentId, i32)) {
        for id in 0..self.length() {
            let amount = self.get(id as ContentId);
            if amount != 0 {
                consumer(id as ContentId, amount);
            }
        }
    }
    pub fn sum(&self, mut calculator: impl FnMut(ContentId, i32) -> f32) -> f32 {
        let mut sum = 0.0;
        for id in 0..self.length() {
            let amount = self.get(id as ContentId);
            if amount > 0 {
                sum += calculator(id as ContentId, amount);
            }
        }
        sum
    }
}

impl ItemModule {
    /// Save content IDs are resolved before indexing the current content array.
    pub fn read_mapped<R: Read>(
        &mut self,
        input: &mut R,
        legacy: bool,
        mut map: impl FnMut(ContentId) -> Option<ContentId>,
    ) -> io::Result<()> {
        let mut data = self.data.borrow_mut();
        data.items.fill(0);
        let count = read_count(input, legacy)?;
        data.total = 0;
        for _ in 0..count {
            let saved_id = read_count(input, legacy)? as ContentId;
            let amount = read_i32(input)?;
            if let Some(id) =
                map(saved_id).filter(|id| *id >= 0 && (*id as usize) < data.items.len())
            {
                data.items[id as usize] = amount;
                data.total = data.total.wrapping_add(amount);
            }
        }
        Ok(())
    }
}
impl BlockModule for ItemModule {
    fn write<W: Write>(&self, output: &mut W) -> io::Result<()> {
        let data = self.data.borrow();
        output.write_all(&(data.items.iter().filter(|&&n| n > 0).count() as i16).to_be_bytes())?;
        for (id, &amount) in data.items.iter().enumerate() {
            if amount > 0 {
                output.write_all(&(id as i16).to_be_bytes())?;
                output.write_all(&amount.to_be_bytes())?;
            }
        }
        Ok(())
    }
    fn read<R: Read>(&mut self, input: &mut R, legacy: bool) -> io::Result<()> {
        self.read_mapped(input, legacy, Some)
    }
}
