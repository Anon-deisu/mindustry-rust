// Source: core/src/mindustry/type/PayloadSeq.java
use super::PayloadStack;
use crate::{
    ContentId,
    ctype::ContentType,
    world::blocks::payloads::PayloadContent,
    io::data::{Reads, Writes},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    io::{self, Read, Write},
    rc::Rc,
};

/// Java's PayloadSeq is an object. Copies of this handle (including UI
/// predicates) retain the original inventory when a Building field is replaced.
#[derive(Clone, Debug, Default)]
pub struct PayloadSeq {
    data: Rc<RefCell<PayloadSeqData>>,
}

#[derive(Debug, Default)]
struct PayloadSeqData {
    payloads: HashMap<PayloadContent, i32>,
    total: i32,
}
impl PayloadSeq {
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.data, &other.data)
    }
    pub fn allocation_id(&self) -> usize {
        Rc::as_ptr(&self.data) as usize
    }
    pub fn reference_count(&self) -> usize {
        Rc::strong_count(&self.data)
    }
    pub fn is_empty(&self) -> bool {
        self.data.borrow().total == 0
    }
    pub fn any(&self) -> bool {
        self.data.borrow().total > 0
    }
    pub fn total(&self) -> i32 {
        self.data.borrow().total
    }
    pub fn add(&mut self, content: PayloadContent, amount: i32) {
        let mut data = self.data.borrow_mut();
        let count = data.payloads.entry(content).or_default();
        *count = count.wrapping_add(amount);
        data.total = data.total.wrapping_add(amount);
    }
    pub fn add_one(&mut self, content: PayloadContent) {
        self.add(content, 1);
    }
    pub fn remove(&mut self, content: PayloadContent, amount: i32) {
        self.add(content, amount.wrapping_neg());
    }
    pub fn remove_one(&mut self, content: PayloadContent) {
        self.add(content, -1);
    }
    pub fn remove_stacks(&mut self, stacks: &[PayloadStack]) {
        for stack in stacks {
            self.remove(stack.item.clone(), stack.amount);
        }
    }
    pub fn remove_all(&mut self, mut predicate: impl FnMut(&PayloadContent) -> bool) -> &mut Self {
        let mut data = self.data.borrow_mut();
        let PayloadSeqData { payloads, total } = &mut *data;
        payloads.retain(|key, count| {
            if predicate(key) {
                *total = total.wrapping_sub(*count);
                false
            } else {
                true
            }
        });
        drop(data);
        self
    }
    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        for content in self.data.borrow().payloads.keys() {
            if let PayloadContent::Block(reference) = content { visitor(reference); }
        }
    }
    pub fn visit_unit_refs(&self, visitor: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        for content in self.data.borrow().payloads.keys() {
            if let PayloadContent::Unit(reference) = content { visitor(reference); }
        }
    }
    pub fn clear(&mut self) {
        let mut data = self.data.borrow_mut();
        data.payloads.clear();
        data.total = 0;
    }
    pub fn get(&self, content: &PayloadContent) -> i32 {
        self.data.borrow().payloads.get(content).copied().unwrap_or(0)
    }
    pub fn contains_amount(&self, content: &PayloadContent, amount: i32) -> bool {
        self.get(content) >= amount
    }
    pub fn contains(&self, content: &PayloadContent) -> bool {
        self.get(content) >= 1
    }
    pub fn contains_stack(&self, stack: &PayloadStack) -> bool {
        self.get(&stack.item) >= stack.amount
    }
    pub fn contains_stacks(&self, stacks: &[PayloadStack]) -> bool {
        stacks.iter().all(|stack| self.contains_stack(stack))
    }
    pub fn write<W: Write>(&self, output: &mut Writes<W>) -> io::Result<()> {
        let data = self.data.borrow();
        output.write_i16((data.payloads.len() as i16).wrapping_neg())?;
        for (key, &amount) in &data.payloads {
            output.write_u8(key.content_type() as u8)?;
            output.write_i16(key.wire_id())?;
            output.write_i32(amount)?;
        }
        Ok(())
    }
    /// Resolve through the save's active content mapping; missing content is ignored, as in Java add(null).
    pub fn read<R: Read>(
        &mut self,
        input: &mut Reads<R>,
        mut resolve: impl FnMut(ContentType, ContentId) -> Option<PayloadContent>,
    ) -> io::Result<()> {
        self.clear();
        let count = input.read_i16()?;
        for _ in 0..i32::from(count).abs() {
            let kind = if count >= 0 {
                ContentType::Block
            } else {
                let ordinal = input.read_u8()?;
                ContentType::from_ordinal(ordinal).ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Invalid content type ordinal {ordinal}"),
                    )
                })?
            };
            let id = input.read_i16()?;
            let content = resolve(kind, id);
            let amount = input.read_i32()?;
            if let Some(content) = content {
                self.add(content, amount);
            }
        }
        Ok(())
    }
}
