// Source: core/src/mindustry/type/Sector.java
use super::{Sector, SectorId};
use std::{cell::{Ref, RefCell, RefMut}, hash::{Hash, Hasher}, rc::Rc};

/// The Sector object held by Planet.sectors and retained by class events.
#[derive(Clone, Debug)]
pub struct SectorRef(Rc<RefCell<Sector>>);

impl SectorRef {
    pub fn new(sector: Sector) -> Self { Self(Rc::new(RefCell::new(sector))) }
    pub fn borrow(&self) -> Ref<'_, Sector> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, Sector> { self.0.borrow_mut() }
    pub fn key(&self) -> SectorId { self.0.borrow().key }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
}
impl PartialEq for SectorRef {
    fn eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
}
impl Eq for SectorRef {}
impl Hash for SectorRef {
    fn hash<H: Hasher>(&self, state: &mut H) { self.allocation_id().hash(state); }
}
