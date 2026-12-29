// Source: core/src/mindustry/entities/EntityGroup.java
// Source: core/src/mindustry/entities/GroupDefs.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
// Source: Arc/arc-core/src/arc/struct/Seq.java
//! Groups.sync owns membership and lookup references, not entity bodies. Each
//! variant retains the allocation identity supplied by its canonical owner.
use super::{entity_group::GroupCursor, entity_pool::EntityHandle, unit_ref::UnitRef};
use crate::EntityId;
use std::{cell::RefCell, collections::HashMap, hash::Hash, rc::Rc};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SyncEntity {
    Unit(UnitRef),
    Player(EntityHandle),
    Fire(EntityHandle),
    Puddle(EntityHandle),
    Weather(EntityHandle),
    WorldLabel(EntityHandle),
}

impl SyncEntity {
    pub fn id(&self) -> EntityId {
        match self {
            Self::Unit(reference) => reference.id(),
            Self::Player(reference)
            | Self::Fire(reference)
            | Self::Puddle(reference)
            | Self::Weather(reference)
            | Self::WorldLabel(reference) => reference.id(),
        }
    }
}

/// The generated group's entity type determines whether EntityGroup creates
/// its optional IntMap. Both groups use the same Seq/index implementation.
pub trait GroupEntity: Clone + Eq + Hash {
    const MAPPING: bool;
    fn id(&self) -> EntityId;
}

impl GroupEntity for SyncEntity {
    const MAPPING: bool = true;

    fn id(&self) -> EntityId {
        Self::id(self)
    }
}

pub type SyncGroup = EntityReferenceGroup<SyncEntity>;

#[derive(Clone, Debug)]
pub struct EntityReferenceGroup<T: GroupEntity> {
    state: Rc<RefCell<EntityReferenceGroupState<T>>>,
}

#[derive(Debug)]
struct EntityReferenceGroupState<T: GroupEntity> {
    array: Vec<T>,
    map: Option<HashMap<EntityId, T>>,
    /// The generated index__group field, keyed by allocation rather than ID.
    indices: HashMap<T, i32>,
    cursor: GroupCursor,
    clearing: bool,
}

impl<T: GroupEntity> Default for EntityReferenceGroup<T> {
    fn default() -> Self {
        Self {
            state: Rc::new(RefCell::new(EntityReferenceGroupState {
                array: Vec::new(),
                map: T::MAPPING.then(HashMap::new),
                indices: HashMap::new(),
                cursor: GroupCursor::default(),
                clearing: false,
            })),
        }
    }
}

impl<T: GroupEntity> EntityReferenceGroup<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Generated addIndex assignment. The entity owner's `added` condition is
    /// evaluated before this call; the group itself does not deduplicate.
    pub fn add(&self, entity: T) -> i32 {
        let mut state = self.state.borrow_mut();
        let position = state.array.len() as i32;
        state.cursor.adding_at(position as usize);
        state.array.push(entity.clone());
        if let Some(map) = &mut state.map {
            map.insert(entity.id(), entity.clone());
        }
        state.indices.insert(entity, position);
        position
    }

    /// Generated removeIndex followed by index__group = -1. Membership and the
    /// owner's `added` flag are independent, including displaced puddles.
    pub fn remove(&self, entity: &T) -> bool {
        let mut state = self.state.borrow_mut();
        let position = state.indices.get(entity).copied().unwrap_or(-1);
        let removed = state.remove_index(entity, position);
        state.indices.remove(entity);
        removed
    }

    /// EntityGroup.remove itself, used by source code that bypasses the
    /// generated remove method. Remaining copies keep the generated index.
    pub fn remove_direct(&self, entity: &T) -> bool {
        self.state.borrow_mut().remove_direct(entity)
    }

    /// IntMap keys change only at add/remove. Mutating an object's current ID
    /// does not rename an existing key, just as Entityc.id(int) does not.
    pub fn get_by_id(&self, id: EntityId) -> Option<T> {
        self.state.borrow().map.as_ref().unwrap().get(&id).cloned()
    }

    pub fn contains(&self, entity: &T) -> bool {
        let state = self.state.borrow();
        // The generated group index identifies the ordinary live slot. Its
        // identity check matters when source direct removal or duplicate add
        // has changed the Seq without updating this allocation's index field.
        if let Some(&index) = state.indices.get(entity) {
            if index >= 0 && state.array.get(index as usize) == Some(entity) {
                return true;
            }
        }
        state.array.contains(entity)
    }

    pub fn size(&self) -> usize {
        self.state.borrow().array.len()
    }

    pub fn is_empty(&self) -> bool {
        self.state.borrow().array.is_empty()
    }

    pub fn index(&self, index: usize) -> T {
        self.state.borrow().array[index].clone()
    }

    /// EntityGroup.copy: preserve the current Seq(false) slots, including
    /// duplicate identities/IDs and objects whose added flag is false.
    pub fn copy(&self) -> Vec<T> {
        self.state.borrow().array.clone()
    }

    /// Copies the current sequence into a caller-owned buffer.
    ///
    /// Update loops rebuild spatial indexes every tick.  Reusing their buffer
    /// avoids allocating a temporary `Vec` while preserving the exact sequence
    /// (including duplicate allocation identities and insertion order).
    pub fn copy_into(&self, output: &mut Vec<T>) {
        let state = self.state.borrow();
        output.clear();
        output.extend_from_slice(&state.array);
    }

    /// Copies only entity IDs into a caller-owned buffer.  Player and custom
    /// snapshot loops only need IDs; avoiding an intermediate `Vec<T>` keeps
    /// those loops allocation free after their first frame.
    pub fn copy_ids_into(&self, output: &mut Vec<EntityId>) {
        let state = self.state.borrow();
        output.clear();
        output.extend(state.array.iter().map(GroupEntity::id));
    }

    /// Copies while projecting each sequence entry into a caller-owned buffer.
    /// This is used when a spatial index stores a lightweight view of a group
    /// entry (for example a bullet handle rather than its wrapper reference).
    pub fn copy_into_with<U>(&self, output: &mut Vec<U>, mut map: impl FnMut(&T) -> U) {
        let state = self.state.borrow();
        output.clear();
        output.reserve(state.array.len().saturating_sub(output.capacity()));
        output.extend(state.array.iter().map(|entry| map(entry)));
    }

    pub(crate) fn group_cursor(&self) -> GroupCursor {
        self.state.borrow().cursor
    }

    pub fn begin_update(&self) {
        self.state.borrow_mut().cursor.index = -1;
    }

    pub fn next_update(&self) -> Option<T> {
        let mut state = self.state.borrow_mut();
        state.cursor.index += 1;
        state.array.get(state.cursor.index as usize).cloned()
    }

    pub fn each(&self, mut action: impl FnMut(T)) {
        self.begin_update();
        while let Some(entity) = self.next_update() {
            action(entity);
        }
    }

    /// EntityGroup.clear invokes canonical entity removal while suppressing
    /// removals from this group, then discards its references and ID mapping.
    pub fn clear(&self, mut remove: impl FnMut(T)) {
        match self.try_clear::<std::convert::Infallible>(|entity| {
            remove(entity);
            Ok(())
        }) {
            Ok(()) => {}
            Err(error) => match error {},
        }
    }

    /// Source exceptions stop the Seq traversal immediately. EntityGroup.clear
    /// has no finally block: an error leaves clearing set and references intact.
    pub fn try_clear<E>(&self, mut remove: impl FnMut(T) -> Result<(), E>) -> Result<(), E> {
        self.state.borrow_mut().clearing = true;
        let mut index = 0;
        loop {
            let entity = self.state.borrow().array.get(index).cloned();
            let Some(entity) = entity else {
                break;
            };
            remove(entity)?;
            index += 1;
        }
        let mut state = self.state.borrow_mut();
        state.array.clear();
        if let Some(map) = &mut state.map {
            map.clear();
        }
        state.indices.clear();
        state.clearing = false;
        Ok(())
    }
}

impl<T: GroupEntity> EntityReferenceGroupState<T> {
    fn remove_index(&mut self, entity: &T, position: i32) -> bool {
        if self.clearing {
            return false;
        }
        if position != -1 && position < self.array.len() as i32 {
            let position = position as usize;
            // EntityGroup.removeIndex explicitly uses its identity search when
            // the generated index no longer points to this allocation.
            if self.array[position] != *entity {
                return self.remove_direct(entity);
            }
            if self.array.len() > 1 {
                let head = self.array.last().unwrap().clone();
                self.indices.insert(head, position as i32);
            }
            self.array.swap_remove(position);
            self.removed_at(entity, position);
            true
        } else {
            false
        }
    }

    fn remove_direct(&mut self, entity: &T) -> bool {
        if self.clearing {
            return false;
        }
        if let Some(position) = self.array.iter().position(|entry| entry == entity) {
            self.array.swap_remove(position);
            if !self.array.is_empty() && position != self.array.len() {
                self.indices
                    .insert(self.array[position].clone(), position as i32);
            }
            self.removed_at(entity, position);
            // An index is metadata on the entity in Java, not another owner.
            // Once no Seq slot retains this object, discard that metadata.
            if !self.array.contains(entity) {
                self.indices.remove(entity);
            }
            true
        } else {
            false
        }
    }

    fn removed_at(&mut self, entity: &T, position: usize) {
        // This deliberately removes the current ID's entry even if a later
        // addition with the same ID made the map point at a different object.
        if let Some(map) = &mut self.map {
            map.remove(&entity.id());
        }
        if self.cursor.index >= position as i32 {
            self.cursor.index -= 1;
        }
    }
}
