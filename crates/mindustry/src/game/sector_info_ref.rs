// Source: core/src/mindustry/type/Sector.java: info/loadInfo/clearInfo
// Source: core/src/mindustry/game/SectorInfo.java
use super::SectorInfo;
use std::{cell::{Ref, RefCell, RefMut}, rc::Rc};

/// The actual mutable SectorInfo object. Replacing Sector.info leaves retained
/// references to its previous body alive, as an ordinary Java field does.
#[derive(Clone, Debug)]
pub struct SectorInfoRef(Rc<RefCell<SectorInfo>>);
impl SectorInfoRef {
    pub fn new(info: SectorInfo) -> Self { Self(Rc::new(RefCell::new(info))) }
    pub fn borrow(&self) -> Ref<'_, SectorInfo> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, SectorInfo> { self.0.borrow_mut() }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
}
impl PartialEq for SectorInfoRef {
    fn eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
}
impl Eq for SectorInfoRef {}
impl std::hash::Hash for SectorInfoRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.allocation_id(), state);
    }
}
