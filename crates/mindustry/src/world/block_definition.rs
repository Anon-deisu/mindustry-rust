// Source: core/src/mindustry/world/Block.java (original subclass object fields)
//! Shared references to one original subclass configuration, not copied values.
use crate::ctype::ContentRef;
use std::{
    cell::{Ref, RefCell, RefMut},
    rc::Rc,
};

#[derive(Debug)]
struct DefinitionObject<T> {
    content: ContentRef,
    value: RefCell<T>,
}

/// One original configuration body and the original Block whose fields it extends.
/// Borrow guards end before callbacks; cloned handles can then reborrow the same body.
#[derive(Debug)]
pub struct Definition<T> {
    object: Rc<DefinitionObject<T>>,
}

impl<T> Clone for Definition<T> {
    fn clone(&self) -> Self {
        Self {
            object: self.object.clone(),
        }
    }
}

impl<T> Definition<T> {
    pub fn new(content: ContentRef, value: T) -> Self {
        Self {
            object: Rc::new(DefinitionObject {
                content,
                value: RefCell::new(value),
            }),
        }
    }

    pub fn borrow(&self) -> Ref<'_, T> {
        self.object.value.borrow()
    }

    pub fn borrow_mut(&self) -> RefMut<'_, T> {
        self.object.value.borrow_mut()
    }

    /// The one base-reference edge owned by this configuration allocation.
    pub fn content_ref(&self) -> &ContentRef {
        &self.object.content
    }

    pub fn object_id(&self) -> u64 {
        self.object.content.object_id()
    }

    /// Collector identity of the shared configuration allocation, not content ID.
    pub fn allocation_id(&self) -> usize {
        Rc::as_ptr(&self.object) as usize
    }

    pub fn reference_count(&self) -> usize {
        Rc::strong_count(&self.object)
    }

    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.object, &other.object)
    }
}
