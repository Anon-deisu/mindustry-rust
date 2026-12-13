// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
// Source: Arc/arc-core/src/arc/util/pooling/Pool.java
//! Stable allocation identities are separate from generated entity IDs, which
//! change during reset. Delayed closures retain the allocation, as Java does.
use crate::EntityId;
use std::{
    cell::{Cell, RefCell},
    hash::{Hash, Hasher},
    rc::Rc,
};

#[derive(Clone, Debug)]
pub struct EntityHandle {
    current_id: Rc<Cell<EntityId>>,
}
#[derive(Clone, Debug)]
pub enum EntityPoolTask {
    Bullet(EntityHandle),
    Fire(EntityHandle),
    Puddle(EntityHandle),
    Weather(EntityHandle),
    Effect(EntityHandle),
    Decal(EntityHandle),
}
impl EntityHandle {
    pub fn new(id: EntityId) -> Self {
        Self {
            current_id: Rc::new(Cell::new(id)),
        }
    }
    pub fn id(&self) -> EntityId {
        self.current_id.get()
    }
    pub fn set_id(&self, id: EntityId) {
        self.current_id.set(id);
    }
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.current_id, &other.current_id)
    }
    pub fn allocation_id(&self) -> usize {
        Rc::as_ptr(&self.current_id) as usize
    }
    pub fn reference_count(&self) -> usize {
        Rc::strong_count(&self.current_id)
    }
}
impl PartialEq for EntityHandle {
    fn eq(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }
}
impl Eq for EntityHandle {}
impl Hash for EntityHandle {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Rc::as_ptr(&self.current_id).hash(state);
    }
}

pub struct EntityFreeQueue<T> {
    state: Rc<RefCell<FreeState<T>>>,
}
struct FreeState<T> {
    entries: Vec<T>,
    index: usize,
}
impl<T> Clone for EntityFreeQueue<T> {
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
        }
    }
}
impl<T> Default for EntityFreeQueue<T> {
    fn default() -> Self {
        Self {
            state: Rc::new(RefCell::new(FreeState {
                entries: Vec::new(),
                index: 0,
            })),
        }
    }
}
impl<T> EntityFreeQueue<T> {
    pub fn queue_free(&self, entry: T) {
        self.state.borrow_mut().entries.push(entry);
    }
    pub fn begin_update(&self) {
        self.state.borrow_mut().index = 0;
    }
    pub fn finish_update(&self) {
        self.state.borrow_mut().entries.clear();
    }
    pub fn len(&self) -> usize {
        self.state.borrow().entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.state.borrow().entries.is_empty()
    }
}
impl<T: Clone> EntityFreeQueue<T> {
    pub fn next(&self) -> Option<T> {
        let mut state = self.state.borrow_mut();
        if state.index < state.entries.len() {
            let entry = state.entries[state.index].clone();
            state.index += 1;
            Some(entry)
        } else {
            None
        }
    }
}
