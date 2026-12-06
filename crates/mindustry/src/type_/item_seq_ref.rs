// Source: core/src/mindustry/type/ItemSeq.java
// Source: core/src/mindustry/game/SectorInfo.java (items/lastImported)
use super::ItemSeq;
use std::{cell::{Ref, RefCell, RefMut}, rc::Rc};

/// One actual ItemSeq object. Clone retains its body; ItemSeq.copy allocates.
#[derive(Clone, Debug)]
pub struct ItemSeqRef(Rc<RefCell<ItemSeq>>);

impl ItemSeqRef {
    pub fn new(sequence: ItemSeq) -> Self { Self(Rc::new(RefCell::new(sequence))) }
    pub fn borrow(&self) -> Ref<'_, ItemSeq> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, ItemSeq> { self.0.borrow_mut() }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
}

impl PartialEq for ItemSeqRef {
    fn eq(&self, other: &Self) -> bool { self.ptr_eq(other) }
}
impl Eq for ItemSeqRef {}
impl std::hash::Hash for ItemSeqRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.allocation_id(), state);
    }
}
