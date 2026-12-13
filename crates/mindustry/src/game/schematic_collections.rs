// Source: core/src/mindustry/game/Schematic.java
// Source: arc-core/src/arc/struct/Seq.java
//! Schematic fields retain their actual mutable collection objects.
use std::{cell::{Ref, RefCell, RefMut}, rc::Rc};
use serde::{Serialize, Serializer};

#[derive(Debug)]
pub struct SchematicSeq<T>(Rc<RefCell<Vec<T>>>);

impl<T> Clone for SchematicSeq<T> {
    fn clone(&self) -> Self { Self(Rc::clone(&self.0)) }
}
impl<T> Default for SchematicSeq<T> {
    fn default() -> Self { Self::new() }
}
impl<T> SchematicSeq<T> {
    pub fn new() -> Self { Vec::new().into() }
    pub fn borrow(&self) -> Ref<'_, Vec<T>> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, Vec<T>> { self.0.borrow_mut() }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub fn len(&self) -> usize { self.borrow().len() }
    pub fn is_empty(&self) -> bool { self.borrow().is_empty() }
    pub fn clear(&self) { self.borrow_mut().clear(); }
    pub fn push(&self, value: T) { self.borrow_mut().push(value); }
    pub fn extend(&self, values: impl IntoIterator<Item = T>) { self.borrow_mut().extend(values); }
    pub fn retain(&self, predicate: impl FnMut(&T) -> bool) { self.borrow_mut().retain(predicate); }
}
impl<T: Clone> SchematicSeq<T> {
    pub fn get(&self, index: usize) -> T { self.borrow()[index].clone() }
}
impl<T: PartialEq> SchematicSeq<T> {
    pub fn contains(&self, value: &T) -> bool { self.borrow().contains(value) }
}
impl<T> From<Vec<T>> for SchematicSeq<T> {
    fn from(values: Vec<T>) -> Self { Self(Rc::new(RefCell::new(values))) }
}
impl<T> FromIterator<T> for SchematicSeq<T> {
    fn from_iter<I: IntoIterator<Item = T>>(values: I) -> Self {
        values.into_iter().collect::<Vec<_>>().into()
    }
}
impl<T: Serialize> Serialize for SchematicSeq<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.borrow().serialize(serializer)
    }
}

pub type SchematicMap = super::rules_collections::RuleMap<String, String>;
