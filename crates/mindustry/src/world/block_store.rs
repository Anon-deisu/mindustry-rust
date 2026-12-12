// Source: core/src/mindustry/core/ContentLoader.java
// Source: core/src/mindustry/mod/DataPatcher.java
//! Original Block bodies outlive their membership in the current content loader.
use super::{Block, BlockClass};
use crate::{ContentId, ctype::ContentRef};
use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    ops::{Index, IndexMut},
};

#[derive(Debug)]
struct BlockObject {
    body: Box<Block>,
    class: BlockClass,
}

/// The sole owner of every original Block base, including referenced retired ones.
/// Only the active membership sequence uses reusable content ordinals.
#[derive(Debug, Default)]
pub struct BlockStore {
    active: Vec<ContentRef>,
    objects: BTreeMap<u64, BlockObject>,
}

impl BlockStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves a newly constructed base into its original identity's only body slot.
    /// Its final concrete class is supplied before any later subclass initialization.
    pub fn declare(&mut self, block: Block, class: BlockClass) -> ContentRef {
        let reference = block.reference();
        match self.objects.entry(reference.object_id()) {
            Entry::Vacant(entry) => {
                entry.insert(BlockObject {
                    body: Box::new(block),
                    class,
                });
            }
            Entry::Occupied(_) => panic!("Block object already has a canonical body"),
        }
        self.active.push(reference.clone());
        reference
    }

    pub(crate) fn remove_map_definition(&mut self, reference: &ContentRef) {
        self.active.retain(|member| member != reference);
    }

    pub fn current_ref(&self, id: ContentId) -> ContentRef {
        self.active[id as usize].clone()
    }

    pub fn current(&self, id: ContentId) -> &Block {
        self.resolve(&self.active[id as usize])
    }

    pub fn current_mut(&mut self, id: ContentId) -> &mut Block {
        let object_id = self.active[id as usize].object_id();
        &mut self.objects.get_mut(&object_id).unwrap().body
    }

    pub fn resolve(&self, reference: &ContentRef) -> &Block {
        &self.objects[&reference.object_id()].body
    }

    pub fn resolve_mut(&mut self, reference: &ContentRef) -> &mut Block {
        &mut self.objects.get_mut(&reference.object_id()).unwrap().body
    }

    pub fn class(&self, reference: &ContentRef) -> BlockClass {
        self.objects[&reference.object_id()].class
    }

    pub fn snapshot_membership(&self) -> Vec<ContentRef> {
        self.active.clone()
    }

    /// Restores loader membership only. References to removed objects remain valid.
    pub fn restore_membership(&mut self, active: Vec<ContentRef>) {
        self.active = active;
    }

    pub fn active(&self) -> impl DoubleEndedIterator<Item = &Block> + ExactSizeIterator {
        self.active.iter().map(|reference| self.resolve(reference))
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Block> + ExactSizeIterator {
        self.active()
    }

    /// Mutates in loader order without creating a second contiguous body array.
    pub fn for_each_active_mut(&mut self, mut operation: impl FnMut(&mut Block)) {
        for reference in &self.active {
            operation(&mut self.objects.get_mut(&reference.object_id()).unwrap().body);
        }
    }

    pub fn len(&self) -> usize {
        self.active.len()
    }

    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&Block> {
        self.active
            .get(index)
            .map(|reference| self.resolve(reference))
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut Block> {
        let object_id = self.active.get(index)?.object_id();
        Some(&mut self.objects.get_mut(&object_id).unwrap().body)
    }

    /// Includes inactive originals so the retained-object graph can scan their edges.
    pub fn objects(&self) -> impl DoubleEndedIterator<Item = &Block> + ExactSizeIterator {
        self.objects.values().map(|object| object.body.as_ref())
    }

    /// Deletes unreachable inactive originals; the returned identities select their
    /// matching subclass configurations for removal by the same collection pass.
    pub fn sweep_retired(&mut self, reachable: &BTreeSet<u64>) -> Vec<u64> {
        let active: BTreeSet<_> = self.active.iter().map(ContentRef::object_id).collect();
        let mut removed = Vec::new();
        self.objects.retain(|&object_id, _| {
            let keep = active.contains(&object_id) || reachable.contains(&object_id);
            if !keep {
                removed.push(object_id);
            }
            keep
        });
        removed
    }
}

impl Index<usize> for BlockStore {
    type Output = Block;

    fn index(&self, index: usize) -> &Self::Output {
        self.resolve(&self.active[index])
    }
}

impl IndexMut<usize> for BlockStore {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        let object_id = self.active[index].object_id();
        &mut self.objects.get_mut(&object_id).unwrap().body
    }
}
