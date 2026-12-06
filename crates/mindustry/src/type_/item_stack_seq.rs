// Source: arc.struct.Seq<ItemStack> as held by Rules.loadout and LaunchPayload.stacks.
use super::{ItemStackRef, ItemStackArrayRef};
use std::{cell::{Ref, RefMut, RefCell}, rc::Rc};

#[derive(Clone, Debug)]
pub struct ItemStackSeqRef(Option<Rc<RefCell<Vec<Option<ItemStackRef>>>>>);
impl Default for ItemStackSeqRef { fn default() -> Self { Self::new() } }
impl ItemStackSeqRef {
    pub fn new() -> Self { Self::from_stacks(Vec::new()) }
    pub fn null() -> Self { Self(None) }
    pub fn is_null(&self) -> bool { self.0.is_none() }
    pub fn from_stacks(stacks: Vec<ItemStackRef>) -> Self {
        Self(Some(Rc::new(RefCell::new(stacks.into_iter().map(Some).collect()))))
    }
    pub fn from_entries(stacks: Vec<Option<ItemStackRef>>) -> Self { Self(Some(Rc::new(RefCell::new(stacks)))) }
    pub fn borrow(&self) -> Ref<'_, Vec<Option<ItemStackRef>>> { self.0.as_ref().unwrap().borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, Vec<Option<ItemStackRef>>> { self.0.as_ref().unwrap().borrow_mut() }
    pub fn ptr_eq(&self, other: &Self) -> bool { match (&self.0, &other.0) { (Some(left), Some(right)) => Rc::ptr_eq(left, right), (None, None) => true, _ => false } }
    pub fn allocation_id(&self) -> usize { self.0.as_ref().map_or(0, |sequence| Rc::as_ptr(sequence) as usize) }
    pub fn reference_count(&self) -> usize { self.0.as_ref().map_or(0, Rc::strong_count) }
    pub fn len(&self) -> usize { self.borrow().len() }
    pub fn is_empty(&self) -> bool { self.borrow().is_empty() }
    pub fn get(&self, index: usize) -> Option<ItemStackRef> { self.borrow()[index].clone() }
    pub fn set(&self, index: usize, value: Option<ItemStackRef>) { self.borrow_mut()[index] = value; }
    pub fn push(&self, value: ItemStackRef) { self.borrow_mut().push(Some(value)); }
    pub fn add(&self, value: Option<ItemStackRef>) { self.borrow_mut().push(value); }
    pub fn clear(&self) { self.borrow_mut().clear(); }
    pub fn remove(&self, index: usize) -> Option<ItemStackRef> { self.borrow_mut().remove(index) }
    pub fn retain(&self, mut predicate: impl FnMut(&ItemStackRef)->bool) {
        self.borrow_mut().retain(|entry| predicate(entry.as_ref().unwrap()));
    }
    pub fn sort_by_key<K: Ord>(&self, mut key: impl FnMut(&ItemStackRef)->K) {
        self.borrow_mut().sort_by_key(|entry| key(entry.as_ref().unwrap()));
    }
    pub fn extend(&self, values: impl IntoIterator<Item=ItemStackRef>) {
        self.borrow_mut().extend(values.into_iter().map(Some));
    }
    /// Source Seq.copy is a new sequence with the same original element references.
    pub fn shallow_copy(&self) -> Self { Self::from_entries(self.borrow().to_vec()) }
    /// Source Seq.toArray allocates an array without cloning element bodies.
    pub fn to_array(&self) -> ItemStackArrayRef { ItemStackArrayRef::new(self.borrow().to_vec()) }
    pub fn iter(&self) -> ItemStackSeqIter { ItemStackSeqIter { seq: self.clone(), index: 0 } }
}
pub struct ItemStackSeqIter { seq: ItemStackSeqRef, index: usize }
impl Iterator for ItemStackSeqIter {
    type Item = ItemStackRef;
    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.seq.len() { return None; }
        let stack = self.seq.get(self.index).unwrap(); self.index += 1; Some(stack)
    }
}
impl IntoIterator for &ItemStackSeqRef {
    type Item = ItemStackRef;
    type IntoIter = ItemStackSeqIter;
    fn into_iter(self) -> Self::IntoIter { self.iter() }
}
