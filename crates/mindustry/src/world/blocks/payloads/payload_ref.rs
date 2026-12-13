// Source: core/src/mindustry/world/blocks/payloads/Payload.java
// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: Arc/arc-core/src/arc/struct/Seq.java
use super::Payload;
use std::{
    cell::{Ref, RefCell, RefMut},
    hash::{Hash, Hasher},
    rc::Rc,
};

/// One Java UnitPayload or BuildPayload allocation, independent of every holder.
#[derive(Clone)]
pub struct PayloadRef(Rc<RefCell<Payload>>);

impl std::fmt::Debug for PayloadRef {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_tuple("PayloadRef").field(&self.allocation_id()).finish()
    }
}

impl PayloadRef {
    pub fn new(payload: Payload) -> Self {
        Self(Rc::new(RefCell::new(payload)))
    }
    pub fn borrow(&self) -> Ref<'_, Payload> {
        self.0.borrow()
    }
    pub fn borrow_mut(&self) -> RefMut<'_, Payload> {
        self.0.borrow_mut()
    }
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
    pub(crate) fn allocation_id(&self) -> usize {
        Rc::as_ptr(&self.0) as usize
    }
    pub(crate) fn reference_count(&self) -> usize {
        Rc::strong_count(&self.0)
    }
}

impl PartialEq for PayloadRef {
    fn eq(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }
}
impl Eq for PayloadRef {}
impl Hash for PayloadRef {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.allocation_id().hash(state);
    }
}

/// The original mutable Seq allocation, not a copy of a Unit's current field.
#[derive(Clone, Default)]
pub struct PayloadSeq(Rc<RefCell<Vec<PayloadRef>>>);

impl PayloadSeq {
    pub fn from_refs(values: Vec<PayloadRef>) -> Self {
        Self(Rc::new(RefCell::new(values)))
    }
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
    pub fn get(&self, index: usize) -> Option<PayloadRef> {
        self.0.borrow().get(index).cloned()
    }
    pub fn index(&self, index: usize) -> PayloadRef {
        self.0.borrow()[index].clone()
    }
    pub fn first(&self) -> Option<PayloadRef> {
        self.0.borrow().first().cloned()
    }
    pub fn last(&self) -> Option<PayloadRef> {
        self.0.borrow().last().cloned()
    }
    pub fn push(&self, value: PayloadRef) {
        self.0.borrow_mut().push(value);
    }
    pub fn pop(&self) -> Option<PayloadRef> {
        self.0.borrow_mut().pop()
    }
    pub fn insert(&self, index: usize, value: PayloadRef) {
        self.0.borrow_mut().insert(index, value);
    }
    pub fn remove(&self, index: usize) -> PayloadRef {
        self.0.borrow_mut().remove(index)
    }
    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }
    pub fn borrow(&self) -> Ref<'_, [PayloadRef]> {
        Ref::map(self.0.borrow(), |values| values.as_slice())
    }
    pub fn iter(&self) -> PayloadIter {
        PayloadIter { sequence: self.clone(), index: 0 }
    }
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
    pub(crate) fn allocation_id(&self) -> usize {
        Rc::as_ptr(&self.0) as usize
    }
    pub(crate) fn reference_count(&self) -> usize {
        Rc::strong_count(&self.0)
    }
}

/// Arc Seq iteration observes the captured Seq's current size and elements.
pub struct PayloadIter {
    sequence: PayloadSeq,
    index: usize,
}
impl Iterator for PayloadIter {
    type Item = PayloadRef;
    fn next(&mut self) -> Option<Self::Item> {
        let value = self.sequence.get(self.index)?;
        self.index += 1;
        Some(value)
    }
}
impl IntoIterator for &PayloadSeq {
    type Item = PayloadRef;
    type IntoIter = PayloadIter;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl FromIterator<PayloadRef> for PayloadSeq {
    fn from_iter<T: IntoIterator<Item = PayloadRef>>(values: T) -> Self {
        Self::from_refs(values.into_iter().collect())
    }
}
