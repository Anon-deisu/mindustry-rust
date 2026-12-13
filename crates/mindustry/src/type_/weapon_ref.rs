// Source: core/src/mindustry/type/Weapon.java
//! Identity of the original mutable Weapon receiver.
use super::Weapon;
use crate::arc::graphics::Color;
use std::{cell::{Ref, RefCell, RefMut}, rc::Rc};

#[derive(Clone, Debug)]
pub struct WeaponRef(Rc<RefCell<Weapon>>);

impl WeaponRef {
    pub fn new(value: Weapon) -> Self { Self(Rc::new(RefCell::new(value))) }
    pub fn borrow(&self) -> Ref<'_, Weapon> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, Weapon> { self.0.borrow_mut() }
    pub fn read<R>(&self, read: impl FnOnce(&Weapon) -> R) -> R { read(&self.borrow()) }
    pub fn write<R>(&self, write: impl FnOnce(&mut Weapon) -> R) -> R { write(&mut self.borrow_mut()) }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
    /// Java Object.clone creates another Weapon with the same reference fields.
    pub fn source_copy(&self) -> Self { Self::new(self.borrow().clone()) }
    pub fn source_copy_shallow(&self) -> Self { self.source_copy() }
}
impl From<Weapon> for WeaponRef { fn from(value: Weapon) -> Self { Self::new(value) } }
impl PartialEq for WeaponRef { fn eq(&self, other: &Self) -> bool { self.ptr_eq(other) } }
impl Eq for WeaponRef {}
impl std::hash::Hash for WeaponRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) { std::hash::Hash::hash(&self.allocation_id(), state); }
}

/// Color is a mutable object field in Weapon and its subclasses. Rendering
/// receives its current packed-value projection; shallow Weapon copies share it.
#[derive(Clone, Debug)]
pub struct WeaponColorRef(Rc<RefCell<Color>>);
impl WeaponColorRef {
    pub fn new(value: Color) -> Self { Self(Rc::new(RefCell::new(value))) }
    pub fn borrow(&self) -> Ref<'_, Color> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, Color> { self.0.borrow_mut() }
    pub fn get(&self) -> Color { *self.0.borrow() }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
}
impl From<Color> for WeaponColorRef { fn from(value: Color) -> Self { Self::new(value) } }
