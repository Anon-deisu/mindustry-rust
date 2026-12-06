// Source: core/src/mindustry/game/SectorInfo.java (ExportStat and ObjectMap fields)
use super::{ExportStat, rules_collections::RuleMap};
use crate::type_::ItemRef;
use std::{cell::{Ref, RefCell, RefMut}, rc::Rc};

/// A retained native ExportStat object; cloning shares its moving-average state.
#[derive(Clone, Debug)]
pub struct ExportStatRef(Rc<RefCell<ExportStat>>);
impl ExportStatRef {
    pub fn new(stat: ExportStat) -> Self { Self(Rc::new(RefCell::new(stat))) }
    pub fn borrow(&self) -> Ref<'_, ExportStat> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, ExportStat> { self.0.borrow_mut() }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
}
impl Default for ExportStatRef { fn default() -> Self { Self::new(ExportStat::default()) } }
impl PartialEq for ExportStatRef { fn eq(&self, other: &Self) -> bool { self.ptr_eq(other) } }
impl Eq for ExportStatRef {}
impl std::hash::Hash for ExportStatRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.allocation_id(), state);
    }
}
impl std::fmt::Display for ExportStatRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { self.borrow().fmt(f) }
}

/// The four SectorInfo statistic fields retain the existing Arc ObjectMap
/// owner and table implementation, keyed by the actual Item object identity.
pub type SectorStatMap = RuleMap<ItemRef, ExportStatRef>;
