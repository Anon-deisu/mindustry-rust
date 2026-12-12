// Source: core/src/mindustry/core/ContentLoader.java
// Source: core/src/mindustry/mod/DataPatcher.java
//! Original Liquid bodies outlive their membership in the current content loader.
use super::Liquid;

/// A strong reference to the same original Liquid allocation.
pub type LiquidRef = ContentRef;
use crate::{ContentId, ctype::ContentRef};
use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    ops::{Index, IndexMut},
    slice,
};

#[derive(Debug)]
struct LiquidObject {
    body: Box<Liquid>,
}

/// The sole owner of every original Liquid base, including referenced retired ones.
/// Only the active membership sequence uses reusable content ordinals.
#[derive(Debug, Default)]
pub struct LiquidStore {
    active: Vec<ContentRef>,
    objects: BTreeMap<u64, LiquidObject>,
}

impl LiquidStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves a newly constructed base into its original identity's only body slot.
    pub fn declare(&mut self, liquid: Liquid) -> ContentRef {
        let reference = liquid.reference();
        match self.objects.entry(reference.object_id()) {
            Entry::Vacant(entry) => {
                entry.insert(LiquidObject {
                    body: Box::new(liquid),
                });
            }
            Entry::Occupied(_) => panic!("Liquid object already has a canonical body"),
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

    pub fn current(&self, id: ContentId) -> &Liquid {
        self.resolve(&self.active[id as usize])
    }

    pub fn current_mut(&mut self, id: ContentId) -> &mut Liquid {
        let object_id = self.active[id as usize].object_id();
        &mut self.objects.get_mut(&object_id).unwrap().body
    }

    pub fn resolve(&self, reference: &ContentRef) -> &Liquid {
        &self.objects[&reference.object_id()].body
    }

    pub fn resolve_mut(&mut self, reference: &ContentRef) -> &mut Liquid {
        &mut self.objects.get_mut(&reference.object_id()).unwrap().body
    }

    pub fn active_refs(&self) -> &[ContentRef] { &self.active }

    pub fn snapshot_membership(&self) -> Vec<ContentRef> {
        self.active.clone()
    }

    /// Restores loader membership only. References to removed objects remain valid.
    pub fn restore_membership(&mut self, active: Vec<ContentRef>) {
        self.active = active;
    }

    pub fn active(&self) -> LiquidIter<'_> {
        LiquidIter { store: self, references: self.active.iter() }
    }

    pub fn iter(&self) -> LiquidIter<'_> { self.active() }

    /// Mutates in loader order without creating a second contiguous body array.
    pub fn for_each_active_mut(&mut self, mut operation: impl FnMut(&mut Liquid)) {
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

    pub fn get(&self, index: usize) -> Option<&Liquid> {
        self.active
            .get(index)
            .map(|reference| self.resolve(reference))
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut Liquid> {
        let object_id = self.active.get(index)?.object_id();
        Some(&mut self.objects.get_mut(&object_id).unwrap().body)
    }

    /// Includes inactive originals so the retained-object graph can scan their edges.
    pub fn objects(&self) -> impl DoubleEndedIterator<Item = &Liquid> + ExactSizeIterator {
        self.objects.values().map(|object| object.body.as_ref())
    }

    /// Deletes unreachable inactive originals during the shared object-graph collection.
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

impl Index<usize> for LiquidStore {
    type Output = Liquid;

    fn index(&self, index: usize) -> &Self::Output {
        self.resolve(&self.active[index])
    }
}

impl IndexMut<usize> for LiquidStore {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        let object_id = self.active[index].object_id();
        &mut self.objects.get_mut(&object_id).unwrap().body
    }
}

/// Visits active original bodies without copying or reconstructing them.
pub struct LiquidIter<'a> {
    store: &'a LiquidStore,
    references: slice::Iter<'a, ContentRef>,
}
impl<'a> Iterator for LiquidIter<'a> {
    type Item = &'a Liquid;
    fn next(&mut self) -> Option<Self::Item> {
        self.references.next().map(|reference| self.store.resolve(reference))
    }
    fn size_hint(&self) -> (usize, Option<usize>) { self.references.size_hint() }
}
impl DoubleEndedIterator for LiquidIter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.references.next_back().map(|reference| self.store.resolve(reference))
    }
}
impl ExactSizeIterator for LiquidIter<'_> {}
impl<'a> IntoIterator for &'a LiquidStore {
    type Item = &'a Liquid;
    type IntoIter = LiquidIter<'a>;
    fn into_iter(self) -> Self::IntoIter { self.active() }
}
