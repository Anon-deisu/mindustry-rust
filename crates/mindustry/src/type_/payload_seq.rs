// Source: core/src/mindustry/type/PayloadSeq.java
use super::PayloadStack;
use crate::{
    ContentId,
    ctype::ContentType,
    world::blocks::payloads::PayloadContent,
    io::data::{Reads, Writes},
};
use std::{
    collections::HashMap,
    io::{self, Read, Write},
};

#[derive(Clone, Debug, Default)]
pub struct PayloadSeq {
    payloads: HashMap<PayloadContent, i32>,
    total: i32,
}
impl PayloadSeq {
    pub fn is_empty(&self) -> bool {
        self.total == 0
    }
    pub fn any(&self) -> bool {
        self.total > 0
    }
    pub fn total(&self) -> i32 {
        self.total
    }
    pub fn add(&mut self, content: PayloadContent, amount: i32) {
        let count = self.payloads.entry(content).or_default();
        *count = count.wrapping_add(amount);
        self.total = self.total.wrapping_add(amount);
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
        self.payloads.retain(|key, count| {
            if predicate(key) {
                self.total = self.total.wrapping_sub(*count);
                false
            } else {
                true
            }
        });
        self
    }
    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        for content in self.payloads.keys() {
            if let PayloadContent::Block(reference) = content { visitor(reference); }
        }
    }
    pub fn clear(&mut self) {
        self.payloads.clear();
        self.total = 0;
    }
    pub fn get(&self, content: &PayloadContent) -> i32 {
        self.payloads.get(content).copied().unwrap_or(0)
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
        output.write_i16((self.payloads.len() as i16).wrapping_neg())?;
        for (key, &amount) in &self.payloads {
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
            let amount = input.read_i32()?;
            if let Some(content) = resolve(kind, id) {
                self.add(content, amount);
            }
        }
        Ok(())
    }
}
