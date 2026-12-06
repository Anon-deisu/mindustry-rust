// Source: core/src/mindustry/core/ContentLoader.java (current membership / removeLast)
// Source: core/src/mindustry/type/TeamEntry.java
use crate::{ContentId, ctype::ContentRef, type_::TeamEntry};
use std::collections::{BTreeMap, BTreeSet};

/// One owned body per original TeamEntry. Reusable loader ordinals are membership only.
#[derive(Debug, Default)]
pub struct TeamEntryStore {
    active: Vec<ContentRef>,
    objects: BTreeMap<u64, Box<TeamEntry>>,
}
impl TeamEntryStore {
    pub fn declare(&mut self, value: TeamEntry) -> ContentRef {
        let reference = value.reference();
        self.objects.insert(reference.object_id(), Box::new(value));
        self.active.push(reference.clone());
        reference
    }
    pub fn current(&self, id: ContentId) -> Option<ContentRef> {
        self.active.get(id as usize).cloned()
    }
    pub fn resolve(&self, reference: &ContentRef) -> &TeamEntry {
        &self.objects[&reference.object_id()]
    }
    pub fn resolve_mut(&mut self, reference: &ContentRef) -> &mut TeamEntry {
        self.objects.get_mut(&reference.object_id()).unwrap()
    }
    pub fn active_refs(&self) -> &[ContentRef] { &self.active }
    pub fn active(&self) -> impl DoubleEndedIterator<Item = &TeamEntry> + ExactSizeIterator {
        self.active.iter().map(|reference| self.resolve(reference))
    }
    pub fn objects(&self) -> impl DoubleEndedIterator<Item = &TeamEntry> + ExactSizeIterator {
        self.objects.values().map(Box::as_ref)
    }
    pub fn for_each_active_mut(&mut self, mut operation: impl FnMut(&mut TeamEntry)) {
        for reference in &self.active {
            operation(self.objects.get_mut(&reference.object_id()).unwrap());
        }
    }
    pub fn snapshot_membership(&self) -> Vec<ContentRef> { self.active.clone() }
    pub fn restore_membership(&mut self, active: Vec<ContentRef>) { self.active = active; }
    pub fn sweep_retired(&mut self, reachable: &BTreeSet<u64>) {
        let active: BTreeSet<_> = self.active.iter().map(ContentRef::object_id).collect();
        self.objects.retain(|id, _| active.contains(id) || reachable.contains(id));
    }
}
