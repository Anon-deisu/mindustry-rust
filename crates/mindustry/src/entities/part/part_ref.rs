// Source: core/src/mindustry/type/Weapon.java (parts Seq shared by clone)
use super::DrawPart;
use std::{cell::{Ref, RefCell, RefMut}, rc::Rc};

#[derive(Clone, Debug)]
pub struct PartRef(Rc<RefCell<DrawPart>>);
impl PartRef {
    pub fn new(part: DrawPart) -> Self { Self(Rc::new(RefCell::new(part))) }
    pub fn borrow(&self) -> Ref<'_, DrawPart> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, DrawPart> { self.0.borrow_mut() }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
}
impl From<DrawPart> for PartRef { fn from(part: DrawPart) -> Self { Self::new(part) } }

#[derive(Clone, Debug, Default)]
pub struct PartArray(Rc<RefCell<Vec<PartRef>>>);
impl PartArray {
    pub fn from_refs(parts: Vec<PartRef>) -> Self { Self(Rc::new(RefCell::new(parts))) }
    pub fn borrow(&self) -> Ref<'_, Vec<PartRef>> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, Vec<PartRef>> { self.0.borrow_mut() }
    pub fn len(&self) -> usize { self.0.borrow().len() }
    pub fn is_empty(&self) -> bool { self.0.borrow().is_empty() }
    pub fn get(&self, index: usize) -> PartRef { self.0.borrow()[index].clone() }
    pub fn push(&self, part: DrawPart) { self.0.borrow_mut().push(PartRef::new(part)); }
    pub fn push_ref(&self, part: PartRef) { self.0.borrow_mut().push(part); }
    pub fn iter(&self) -> PartIter { PartIter { parts: self.clone(), index: 0 } }
    pub fn source_copy_shallow(&self) -> Self { Self::from_refs(self.0.borrow().clone()) }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
}
impl From<Vec<DrawPart>> for PartArray {
    fn from(parts: Vec<DrawPart>) -> Self { Self::from_refs(parts.into_iter().map(PartRef::new).collect()) }
}
pub struct PartIter { parts: PartArray, index: usize }
impl Iterator for PartIter {
    type Item = PartRef;
    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.parts.len() { return None; }
        let part = self.parts.get(self.index);
        self.index += 1;
        Some(part)
    }
}
impl IntoIterator for &PartArray {
    type Item = PartRef;
    type IntoIter = PartIter;
    fn into_iter(self) -> Self::IntoIter { self.iter() }
}
