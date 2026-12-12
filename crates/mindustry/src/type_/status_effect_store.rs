// Source: core/src/mindustry/core/ContentLoader.java
// Source: core/src/mindustry/mod/DataPatcher.java
//! Loader membership and original StatusEffect allocation ownership are separate.
use super::{StatusEffect, StatusEffectRef};
use crate::ContentId;
use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    ops::{Index, IndexMut},
};

/// Sole owner of active and retained original StatusEffect bodies.
#[derive(Debug, Default)]
pub struct StatusEffectStore {
    active: Vec<StatusEffectRef>,
    objects: BTreeMap<u64, Box<StatusEffect>>,
}

impl StatusEffectStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Publishes a newly constructed original; an existing token cannot gain a second body.
    pub fn declare(&mut self, effect: StatusEffect) -> StatusEffectRef {
        let reference = effect.reference();
        match self.objects.entry(reference.object_id()) {
            Entry::Vacant(entry) => {
                entry.insert(Box::new(effect));
            }
            Entry::Occupied(_) => panic!("StatusEffect object already has a canonical body"),
        }
        self.active.push(reference.clone());
        reference
    }

    pub(crate) fn remove_map_definition(&mut self, reference: &StatusEffectRef) {
        self.active.retain(|member| member != reference);
    }

    /// Loader/wire binding: the result, not the ordinal, is retained by runtime owners.
    pub fn current_ref(&self, id: ContentId) -> StatusEffectRef {
        self.active[id as usize].clone()
    }

    pub fn current(&self, id: ContentId) -> &StatusEffect {
        self.resolve(&self.active[id as usize])
    }

    pub fn current_mut(&mut self, id: ContentId) -> &mut StatusEffect {
        let object_id = self.active[id as usize].object_id();
        self.objects.get_mut(&object_id).unwrap()
    }

    pub fn resolve(&self, reference: &StatusEffectRef) -> &StatusEffect {
        &self.objects[&reference.object_id()]
    }

    pub fn resolve_mut(&mut self, reference: &StatusEffectRef) -> &mut StatusEffect {
        self.objects.get_mut(&reference.object_id()).unwrap()
    }

    pub fn active_refs(&self) -> &[StatusEffectRef] {
        &self.active
    }

    pub fn active(&self) -> impl DoubleEndedIterator<Item = &StatusEffect> + ExactSizeIterator {
        self.active.iter().map(|reference| self.resolve(reference))
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &StatusEffect> + ExactSizeIterator {
        self.active()
    }

    pub fn for_each_active_mut(&mut self, mut operation: impl FnMut(&mut StatusEffect)) {
        for reference in &self.active {
            operation(self.objects.get_mut(&reference.object_id()).unwrap());
        }
    }

    /// Includes retired bodies so the common retained-object graph can trace their edges.
    pub fn objects(&self) -> impl DoubleEndedIterator<Item = &StatusEffect> + ExactSizeIterator {
        self.objects.values().map(Box::as_ref)
    }

    pub fn len(&self) -> usize {
        self.active.len()
    }

    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&StatusEffect> {
        self.active.get(index).map(|reference| self.resolve(reference))
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut StatusEffect> {
        let object_id = self.active.get(index)?.object_id();
        Some(self.objects.get_mut(&object_id).unwrap())
    }

    /// ContentLoader.copy() copies membership references, never original bodies.
    pub fn snapshot_membership(&self) -> Vec<StatusEffectRef> {
        self.active.clone()
    }

    /// Reset releases loader roots; held references still resolve to the same allocation.
    pub fn restore_membership(&mut self, active: Vec<StatusEffectRef>) {
        self.active = active;
    }

    pub fn sweep_retired(&mut self, reachable: &BTreeSet<u64>) {
        let active: BTreeSet<_> = self.active.iter().map(StatusEffectRef::object_id).collect();
        self.objects.retain(|id, _| active.contains(id) || reachable.contains(id));
    }
}

impl Index<usize> for StatusEffectStore {
    type Output = StatusEffect;

    fn index(&self, index: usize) -> &Self::Output {
        self.resolve(&self.active[index])
    }
}

impl IndexMut<usize> for StatusEffectStore {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        let object_id = self.active[index].object_id();
        self.objects.get_mut(&object_id).unwrap()
    }
}
