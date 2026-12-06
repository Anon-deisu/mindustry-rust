// Source: core/src/mindustry/entities/abilities/Ability.java
// Source: core/src/mindustry/entities/comp/UnitComp.java:abilities/setType
use super::Ability;
use std::rc::Rc;

/// One original per-unit Ability object. Cloning a reference retains the
/// object; copying a UnitType prototype creates a distinct Ability allocation.
/// Runtime fields use Cells, so a synchronous effect/event can read or invoke
/// this same ability while its original update is still on the call stack.
#[derive(Clone, Debug)]
pub struct AbilityRef(Rc<Ability>);

impl AbilityRef {
    pub fn new(ability: Ability) -> Self {
        Self(Rc::new(ability))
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

impl std::ops::Deref for AbilityRef {
    type Target = Ability;

    fn deref(&self) -> &Ability {
        &self.0
    }
}

impl PartialEq for AbilityRef {
    fn eq(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }
}

impl Eq for AbilityRef {}

impl std::hash::Hash for AbilityRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.allocation_id(), state);
    }
}
