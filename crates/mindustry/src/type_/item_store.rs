// Source: core/src/mindustry/core/ContentLoader.java
// Source: core/src/mindustry/mod/DataPatcher.java
use super::{Item, ItemRef};
use crate::ContentId;
use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    ops::{Index, IndexMut},
    slice,
};

/// One canonical body per original Item; ordinals select active loader membership only.
#[derive(Debug, Default)]
pub struct ItemStore {
    active: Vec<ItemRef>,
    objects: BTreeMap<u64, Box<Item>>,
}

impl ItemStore {
    pub fn new() -> Self { Self::default() }

    /// Moves the newly constructed Item into its sole body allocation.
    pub fn declare(&mut self, item: Item) -> ItemRef {
        let reference = item.reference();
        match self.objects.entry(reference.object_id()) {
            Entry::Vacant(entry) => { entry.insert(Box::new(item)); }
            Entry::Occupied(_) => panic!("Item object already has a canonical body"),
        }
        self.active.push(reference.clone());
        reference
    }

    pub(crate) fn remove_map_definition(&mut self, reference: &ItemRef) {
        self.active.retain(|member| member != reference);
    }

    pub fn current_ref(&self, id: ContentId) -> ItemRef { self.active[id as usize].clone() }
    pub fn current(&self, id: ContentId) -> &Item { self.resolve(&self.active[id as usize]) }
    pub fn current_mut(&mut self, id: ContentId) -> &mut Item {
        let object_id = self.active[id as usize].object_id();
        self.objects.get_mut(&object_id).unwrap()
    }
    pub fn resolve(&self, reference: &ItemRef) -> &Item { &self.objects[&reference.object_id()] }
    pub fn resolve_mut(&mut self, reference: &ItemRef) -> &mut Item {
        self.objects.get_mut(&reference.object_id()).unwrap()
    }
    pub fn active_refs(&self) -> &[ItemRef] { &self.active }
    pub fn active(&self) -> ItemIter<'_> { ItemIter { store: self, references: self.active.iter() } }
    pub fn iter(&self) -> ItemIter<'_> { self.active() }
    pub fn for_each_active_mut(&mut self, mut operation: impl FnMut(&mut Item)) {
        for reference in &self.active {
            operation(self.objects.get_mut(&reference.object_id()).unwrap());
        }
    }
    pub fn len(&self) -> usize { self.active.len() }
    pub fn is_empty(&self) -> bool { self.active.is_empty() }
    pub fn get(&self, index: usize) -> Option<&Item> {
        self.active.get(index).map(|reference| self.resolve(reference))
    }
    pub fn get_mut(&mut self, index: usize) -> Option<&mut Item> {
        let object_id = self.active.get(index)?.object_id();
        Some(self.objects.get_mut(&object_id).unwrap())
    }
    pub fn objects(&self) -> impl DoubleEndedIterator<Item = &Item> + ExactSizeIterator {
        self.objects.values().map(Box::as_ref)
    }
    pub fn snapshot_membership(&self) -> Vec<ItemRef> { self.active.clone() }
    /// Restores membership without overwriting or dropping the removed original bodies.
    pub fn restore_membership(&mut self, active: Vec<ItemRef>) { self.active = active; }
    pub fn sweep_retired(&mut self, reachable: &BTreeSet<u64>) {
        let active: BTreeSet<_> = self.active.iter().map(ItemRef::object_id).collect();
        self.objects.retain(|id, _| active.contains(id) || reachable.contains(id));
    }
}

impl Index<usize> for ItemStore {
    type Output = Item;
    fn index(&self, index: usize) -> &Item { self.resolve(&self.active[index]) }
}
impl IndexMut<usize> for ItemStore {
    fn index_mut(&mut self, index: usize) -> &mut Item {
        let object_id = self.active[index].object_id();
        self.objects.get_mut(&object_id).unwrap()
    }
}

pub struct ItemIter<'a> {
    store: &'a ItemStore,
    references: slice::Iter<'a, ItemRef>,
}
impl<'a> Iterator for ItemIter<'a> {
    type Item = &'a Item;
    fn next(&mut self) -> Option<Self::Item> {
        self.references.next().map(|reference| self.store.resolve(reference))
    }
    fn size_hint(&self) -> (usize, Option<usize>) { self.references.size_hint() }
}
impl DoubleEndedIterator for ItemIter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.references.next_back().map(|reference| self.store.resolve(reference))
    }
}
impl ExactSizeIterator for ItemIter<'_> {}
impl<'a> IntoIterator for &'a ItemStore {
    type Item = &'a Item;
    type IntoIter = ItemIter<'a>;
    fn into_iter(self) -> Self::IntoIter { self.active() }
}
