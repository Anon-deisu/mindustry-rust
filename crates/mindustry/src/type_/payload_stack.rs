// Source: core/src/mindustry/type/PayloadStack.java
use crate::{ctype::ContentRef, world::blocks::payloads::PayloadContent};

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct PayloadStack {
    pub item: PayloadContent,
    pub amount: i32,
}
impl PayloadStack {
    pub fn new(item: PayloadContent, amount: i32) -> Self {
        Self { item, amount }
    }
    pub fn one(item: PayloadContent) -> Self {
        Self::new(item, 1)
    }
    pub fn default_for(router: ContentRef) -> Self {
        Self::one(PayloadContent::Block(router))
    }
    pub fn with(items: &[(PayloadContent, i32)]) -> Vec<Self> {
        items
            .iter()
            .map(|(item, amount)| Self::new(item.clone(), *amount))
            .collect()
    }
    pub fn list(items: &[(PayloadContent, i32)]) -> Vec<Self> {
        Self::with(items)
    }
    /// Content.compareTo compares the content ordinals, not object identity.
    /// Sorting does not resolve or replace either retained content object.
    pub fn compare_to(&self, other: &Self) -> std::cmp::Ordering {
        self.item.wire_id().cmp(&other.item.wire_id())
    }
}
