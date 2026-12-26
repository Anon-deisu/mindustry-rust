// Source: ItemStack[] / LiquidStack[] / Seq<PayloadStack> captured by the
// original dynamic consumers. Arrays and their mutable stack entries each have
// their own identity; replacing an entry does not redirect an existing UI closure.
use crate::type_::{ItemStack, LiquidStack, PayloadStack};
use std::{
    cell::{Ref, RefCell, RefMut},
    rc::Rc,
};

#[derive(Debug)]
pub struct RequirementRef<T>(Rc<RefCell<T>>);

impl<T> Clone for RequirementRef<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> RequirementRef<T> {
    pub fn new(value: T) -> Self {
        Self(Rc::new(RefCell::new(value)))
    }
    pub fn borrow(&self) -> Ref<'_, T> {
        self.0.borrow()
    }
    pub fn borrow_mut(&self) -> RefMut<'_, T> {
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

#[derive(Debug)]
pub struct RequirementArray<T>(Rc<RefCell<Vec<RequirementRef<T>>>>);

impl<T> Clone for RequirementArray<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> RequirementArray<T> {
    pub fn new(values: Vec<T>) -> Self {
        Self::from_refs(values.into_iter().map(RequirementRef::new).collect())
    }
    /// Java array copy changes the container identity while retaining its
    /// original object elements (System.arraycopy / Arrays.copyOf).
    pub fn from_refs(values: Vec<RequirementRef<T>>) -> Self {
        Self(Rc::new(RefCell::new(values)))
    }
    pub fn borrow(&self) -> Ref<'_, Vec<RequirementRef<T>>> {
        self.0.borrow()
    }
    pub fn borrow_mut(&self) -> RefMut<'_, Vec<RequirementRef<T>>> {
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
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
}

impl<T> From<Vec<T>> for RequirementArray<T> {
    fn from(values: Vec<T>) -> Self {
        Self::new(values)
    }
}

thread_local! {
    static EMPTY_ITEMS: RequirementArray<ItemStack> = RequirementArray::new(Vec::new());
    static EMPTY_LIQUIDS: RequirementArray<LiquidStack> = RequirementArray::new(Vec::new());
    static EMPTY_PAYLOADS: RequirementArray<PayloadStack> = RequirementArray::new(Vec::new());
}

pub fn empty_item_requirements() -> RequirementArray<ItemStack> {
    EMPTY_ITEMS.with(Clone::clone)
}
pub fn empty_liquid_requirements() -> RequirementArray<LiquidStack> {
    EMPTY_LIQUIDS.with(Clone::clone)
}
pub fn empty_payload_requirements() -> RequirementArray<PayloadStack> {
    EMPTY_PAYLOADS.with(Clone::clone)
}
