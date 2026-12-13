// Source: core/src/mindustry/type/ItemSeq.java:iterator
// Source: arc-core/src/arc/struct/Seq.java:SeqIterable.SeqIterator
use super::{
    console_host::{HostObject, error, object},
    script_host::{HostError, HostValue},
};
use crate::type_::{ItemStackRef, ItemStackSeqRef};
use std::{cell::RefCell, rc::Rc};

/// ItemSeq.iterator() owns the new Seq/new ItemStack bodies made by toSeq().
/// Cloning this handle preserves the iterator cursor and its retained sequence.
#[derive(Clone, Debug)]
pub struct ItemSeqIterator(Rc<RefCell<IteratorState>>);

#[derive(Debug)]
struct IteratorState {
    sequence: ItemStackSeqRef,
    index: i32,
    done: bool,
}

impl ItemSeqIterator {
    pub(super) fn new(sequence: ItemStackSeqRef) -> Self {
        Self(Rc::new(RefCell::new(IteratorState { sequence, index: 0, done: false })))
    }

    pub(super) fn identity_key(&self) -> String {
        format!("itemseq-iterator:{}", Rc::as_ptr(&self.0) as usize)
    }

    pub(super) fn class_name(&self) -> &'static str {
        "arc.struct.Seq$SeqIterable$SeqIterator"
    }

    pub(super) fn methods(&self) -> &'static [&'static str] {
        &["hasNext", "next", "remove", "equals", "hashCode", "toString", "__references"]
    }

    pub(super) fn display_string(&self) -> String {
        format!("{}@{:x}", self.class_name(), Rc::as_ptr(&self.0) as usize as u32)
    }

    pub(super) fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        Ok(match (name, args) {
            ("hasNext", []) => {
                let mut state = self.0.borrow_mut();
                let has_next = state.index < state.sequence.len() as i32;
                if !has_next { state.done = true; }
                HostValue::Bool(has_next)
            }
            ("next", []) => {
                let mut state = self.0.borrow_mut();
                if state.index >= state.sequence.len() as i32 {
                    return Err(error(format!("NoSuchElementException: {}", state.index)));
                }
                if state.index < 0 {
                    return Err(error(format!("ArrayIndexOutOfBoundsException: {}", state.index)));
                }
                let entry = state.sequence.borrow()[state.index as usize].clone();
                state.index += 1;
                item_value(entry)
            }
            ("remove", []) => {
                let mut state = self.0.borrow_mut();
                state.index -= 1;
                if state.index < 0 || state.index as usize >= state.sequence.len() {
                    return Err(error(format!("IndexOutOfBoundsException: {}", state.index)));
                }
                state.sequence.borrow_mut().remove(state.index as usize);
                HostValue::Undefined
            }
            ("equals", [HostValue::Object(HostObject::ItemSeqIterator(other))]) => {
                HostValue::Bool(Rc::ptr_eq(&self.0, &other.0))
            }
            ("equals", [_]) => HostValue::Bool(false),
            ("hashCode", []) => HostValue::Number(Rc::as_ptr(&self.0) as usize as i32 as f64),
            ("toString", []) => HostValue::String(self.display_string()),
            ("__references", []) => HostValue::Array(self.0.borrow().sequence.borrow()
                .iter().cloned().map(item_value).collect()),
            _ => return Err(error(format!("No Iterator.{name} overload for {} arguments", args.len()))),
        })
    }
}

fn item_value(value: Option<ItemStackRef>) -> HostValue {
    match value {
        Some(value) => object(HostObject::ItemStack(value)),
        None => HostValue::Null,
    }
}
