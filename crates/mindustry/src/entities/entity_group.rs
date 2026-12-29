// Source: core/src/mindustry/entities/EntityGroup.java
// Source: Arc/arc-core/src/arc/struct/Seq.java
use crate::EntityId;
use std::sync::atomic::{AtomicI32, Ordering};

static LAST_ID: AtomicI32 = AtomicI32::new(0);

/// Shared generated-entity ID sequence, including the upstream wrap threshold.
pub fn next_id() -> EntityId {
    let previous = LAST_ID
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| {
            Some(if id >= i32::MAX - 2 { 1 } else { id + 1 })
        })
        .unwrap();
    if previous >= i32::MAX - 2 {
        0
    } else {
        previous
    }
}
pub fn check_next_id(id: EntityId) {
    LAST_ID.fetch_max(id.wrapping_add(1), Ordering::Relaxed);
}

use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// EntityGroup.each and update share an index. A callback may advance or
/// decrement it before the caller reads array.items[index] a second time.
/// Seq's unused slots remain addressable as null until the next resize.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GroupCursor {
    pub index: i32,
    pub capacity: usize,
}

impl Default for GroupCursor {
    fn default() -> Self {
        Self { index: 0, capacity: 32 }
    }
}

impl GroupCursor {
    pub fn adding_at(&mut self, size: usize) {
        if size == self.capacity {
            self.capacity = (size as f32 * 1.75) as usize;
        }
    }
}

/// Shared group membership, not a second entity store. Its unordered removal and
/// mutable iteration cursor match EntityGroup's Seq(false) update loop.
#[derive(Clone, Debug, Default)]
pub struct EntityIdGroup {
    state: Rc<RefCell<EntityIdGroupState>>,
}
#[derive(Debug, Default)]
struct EntityIdGroupState {
    array: Vec<EntityId>,
    indices: HashMap<EntityId, usize>,
    cursor: GroupCursor,
}
impl EntityIdGroup {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add(&self, id: EntityId) {
        let mut state = self.state.borrow_mut();
        let index = state.array.len();
        state.cursor.adding_at(index);
        state.array.push(id);
        state.indices.insert(id, index);
    }
    pub fn remove(&self, id: EntityId) -> bool {
        let mut state = self.state.borrow_mut();
        let Some(position) = state.indices.remove(&id) else {
            return false;
        };
        state.array.swap_remove(position);
        if position < state.array.len() {
            let swapped = state.array[position];
            state.indices.insert(swapped, position);
        }
        if state.cursor.index >= position as i32 {
            state.cursor.index -= 1;
        }
        true
    }
    pub fn contains(&self, id: EntityId) -> bool {
        self.state.borrow().indices.contains_key(&id)
    }
    /// Generated entity groups retain object identity when a payload assigns a
    /// fresh ID. Rename the lookup key without changing its Seq slot or cursor.
    pub fn rename_id(&self, old: EntityId, new: EntityId) {
        let mut state = self.state.borrow_mut();
        let position = state.indices.remove(&old).unwrap();
        state.array[position] = new;
        state.indices.insert(new, position);
    }
    pub fn size(&self) -> usize {
        self.state.borrow().array.len()
    }
    pub fn is_empty(&self) -> bool {
        self.state.borrow().array.is_empty()
    }
    pub(crate) fn group_cursor(&self) -> GroupCursor {
        self.state.borrow().cursor
    }
    pub fn begin_update(&self) {
        self.state.borrow_mut().cursor.index = -1;
    }
    pub fn next_update(&self) -> Option<EntityId> {
        let mut state = self.state.borrow_mut();
        state.cursor.index += 1;
        state.array.get(state.cursor.index as usize).copied()
    }
    pub fn index(&self, index: usize) -> EntityId {
        self.state.borrow().array[index]
    }
    pub fn copy(&self) -> Vec<EntityId> {
        self.state.borrow().array.clone()
    }
    pub fn clear(&self) {
        let mut state = self.state.borrow_mut();
        state.array.clear();
        state.indices.clear();
    }
}
