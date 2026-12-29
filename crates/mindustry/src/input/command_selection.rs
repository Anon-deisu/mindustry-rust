// Source: core/src/mindustry/input/InputHandler.java (selectedUnits, block)
// Source: core/src/mindustry/entities/comp/PlayerComp.java (unit)
use crate::{ctype::ContentRef, entities::unit_ref::UnitRef};
use std::{
    cell::{Ref, RefCell, RefMut},
    rc::Rc,
};

/// Control.input is shared with synchronous simulation events. Changing
/// units may clear the block while an objective is reading selectedUnits.
pub type CommandSelection = Rc<InputSelection>;

#[derive(Debug, Default)]
pub struct InputSelection {
    units: RefCell<Vec<UnitRef>>,
    pub(crate) block: RefCell<Option<ContentRef>>,
}

impl InputSelection {
    pub fn borrow(&self) -> Ref<'_, Vec<UnitRef>> {
        self.units.borrow()
    }

    pub fn borrow_mut(&self) -> RefMut<'_, Vec<UnitRef>> {
        self.units.borrow_mut()
    }
}
