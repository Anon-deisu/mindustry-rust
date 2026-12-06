// Source: core/src/mindustry/game/Rules.java
// Source: core/src/mindustry/core/GameState.java
use super::Rules;
use std::{cell::{Ref, RefCell, RefMut}, rc::Rc};

/// Retains the actual Rules object installed in GameState.
/// Rules.copy remains the explicit JSON copy boundary on the borrowed body.
#[derive(Clone, Debug)]
pub struct RulesRef(Rc<RefCell<Rules>>);

impl RulesRef {
    pub fn new(rules: Rules) -> Self {
        Self(Rc::new(RefCell::new(rules)))
    }
    pub fn borrow(&self) -> Ref<'_, Rules> {
        self.0.borrow()
    }
    pub fn borrow_mut(&self) -> RefMut<'_, Rules> {
        self.0.borrow_mut()
    }
    pub fn allocation_id(&self) -> usize {
        Rc::as_ptr(&self.0) as usize
    }
}

impl Default for RulesRef {
    fn default() -> Self {
        Self::new(Rules::default())
    }
}
impl PartialEq for RulesRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for RulesRef {}
