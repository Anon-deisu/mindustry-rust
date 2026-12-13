// Source: core/src/mindustry/input/InputHandler.java selectedUnits.
use crate::entities::unit_ref::UnitRef;
use std::{cell::RefCell, rc::Rc};

/// The one selectedUnits sequence shared by desktop input and objective readers.
/// Cloning this handle retains the sequence, not a snapshot of its membership.
pub type CommandSelection = Rc<RefCell<Vec<UnitRef>>>;
