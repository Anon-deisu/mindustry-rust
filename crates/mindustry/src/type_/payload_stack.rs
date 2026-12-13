// Source: core/src/mindustry/type/PayloadStack.java
use crate::{
    ContentId,
    ctype::{ContentKey, ContentType},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct PayloadStack {
    pub item: ContentKey,
    pub amount: i32,
}
impl Default for PayloadStack {
    fn default() -> Self {
        Self::default_for(crate::content::Blocks::ROUTER)
    }
}
impl PayloadStack {
    pub const fn new(item: ContentKey, amount: i32) -> Self {
        Self { item, amount }
    }
    pub const fn one(item: ContentKey) -> Self {
        Self::new(item, 1)
    }
    pub const fn default_for(router: ContentId) -> Self {
        Self::one(ContentKey {
            content_type: ContentType::Block,
            id: router,
        })
    }
    pub fn with(items: &[(ContentKey, i32)]) -> Vec<Self> {
        items
            .iter()
            .map(|&(item, amount)| Self::new(item, amount))
            .collect()
    }
    pub fn list(items: &[(ContentKey, i32)]) -> Vec<Self> {
        Self::with(items)
    }
    /// Content.compareTo only compares IDs, including when content types differ.
    pub fn compare_to(&self, other: &Self) -> std::cmp::Ordering {
        self.item.id.cmp(&other.item.id)
    }
}
