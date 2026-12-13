// Source: core/src/mindustry/type/UnitType.java
// Source: Arc/arc-core/src/arc/struct/Seq.java
use super::weapon_ref::WeaponRef;
use std::{cell::{Ref, RefCell, RefMut}, rc::Rc};

/// The original Seq allocation and its original Weapon objects are separate identities.
#[derive(Clone, Debug, Default)]
pub struct WeaponArray(Rc<RefCell<Vec<WeaponRef>>>);
impl WeaponArray {
    pub fn from_refs(values: Vec<WeaponRef>) -> Self { Self(Rc::new(RefCell::new(values))) }
    pub fn borrow(&self) -> Ref<'_, Vec<WeaponRef>> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, Vec<WeaponRef>> { self.0.borrow_mut() }
    pub fn len(&self) -> usize { self.0.borrow().len() }
    pub fn is_empty(&self) -> bool { self.0.borrow().is_empty() }
    pub fn get(&self, index: usize) -> WeaponRef { self.0.borrow()[index].clone() }
    pub fn first(&self) -> Option<WeaponRef> { self.0.borrow().first().cloned() }
    pub fn push(&self, value: impl Into<WeaponRef>) { self.0.borrow_mut().push(value.into()); }
    pub fn set(&self, index: usize, value: WeaponRef) { self.0.borrow_mut()[index] = value; }
    pub fn clear(&self) { self.0.borrow_mut().clear(); }
    pub fn extend(&self, values: impl IntoIterator<Item = WeaponRef>) { self.0.borrow_mut().extend(values); }
    pub fn source_copy_shallow(&self) -> Self { Self::from_refs(self.0.borrow().clone()) }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub(crate) fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub(crate) fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
    pub fn iter(&self) -> WeaponArrayIter { WeaponArrayIter { array: self.clone(), index: 0 } }
}
impl From<Vec<WeaponRef>> for WeaponArray {
    fn from(values: Vec<WeaponRef>) -> Self { Self::from_refs(values) }
}
impl FromIterator<WeaponRef> for WeaponArray {
    fn from_iter<T: IntoIterator<Item = WeaponRef>>(iter: T) -> Self {
        Self::from_refs(iter.into_iter().collect())
    }
}
/// SeqIterator reads the current size and member at each step. No borrow crosses its consumer.
pub struct WeaponArrayIter { array: WeaponArray, index: usize }
impl Iterator for WeaponArrayIter {
    type Item = WeaponRef;
    fn next(&mut self) -> Option<Self::Item> {
        let values = self.array.borrow();
        if self.index >= values.len() { return None; }
        let value = values[self.index].clone();
        self.index += 1;
        Some(value)
    }
}
impl IntoIterator for &WeaponArray {
    type Item = WeaponRef;
    type IntoIter = WeaponArrayIter;
    fn into_iter(self) -> Self::IntoIter { self.iter() }
}
