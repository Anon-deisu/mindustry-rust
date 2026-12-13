// Source: core/src/mindustry/core/ContentLoader.java
// Source: core/src/mindustry/mod/DataPatcher.java
//! Unique UnitType bodies, independent of current content-loader membership.
use crate::{ContentId, ctype::ContentRef, type_::UnitType};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::{Index, IndexMut},
};

/// Each original UnitType has one body. Reusing an ordinal changes membership,
/// not the object retained by an existing ContentRef.
#[derive(Debug, Default)]
pub struct UnitTypeStore {
    active: BTreeMap<ContentId, ContentRef>,
    builtins: BTreeMap<ContentId, ContentRef>,
    objects: BTreeMap<u64, Box<UnitType>>,
}

impl UnitTypeStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves the original declaration into its sole body slot.
    pub fn declare(&mut self, unit: UnitType) -> ContentRef {
        let reference = unit.unlockable.content.reference();
        self.objects.insert(reference.object_id(), Box::new(unit));
        self.active.insert(reference.key().id, reference.clone());
        reference
    }

    /// Original UnitTypes static fields do not follow current-loader replacement.
    pub fn builtin_ref(&self, id: ContentId) -> &ContentRef {
        &self.builtins[&id]
    }

    /// Source static roots; anonymous nested missile types are retained by their bullets.
    pub fn builtin_refs(&self) -> impl DoubleEndedIterator<Item = &ContentRef> + ExactSizeIterator {
        self.builtins.values()
    }

    pub fn current_ref(&self, id: ContentId) -> ContentRef {
        self.active[&id].clone()
    }

    pub fn current(&self, id: ContentId) -> &UnitType {
        self.resolve(&self.active[&id])
    }

    pub fn current_mut(&mut self, id: ContentId) -> &mut UnitType {
        let object_id = self.active[&id].object_id();
        self.objects.get_mut(&object_id).unwrap()
    }

    pub fn resolve(&self, reference: &ContentRef) -> &UnitType {
        &self.objects[&reference.object_id()]
    }

    pub fn resolve_mut(&mut self, reference: &ContentRef) -> &mut UnitType {
        self.objects.get_mut(&reference.object_id()).unwrap()
    }

    pub fn get(&self, id: &ContentId) -> Option<&UnitType> {
        self.active.get(id).map(|reference| self.resolve(reference))
    }

    pub fn get_mut(&mut self, id: &ContentId) -> Option<&mut UnitType> {
        let object_id = self.active.get(id)?.object_id();
        Some(self.objects.get_mut(&object_id).unwrap())
    }

    pub fn contains_key(&self, id: &ContentId) -> bool {
        self.active.contains_key(id)
    }

    pub fn keys(&self) -> impl DoubleEndedIterator<Item = &ContentId> + ExactSizeIterator {
        self.active.keys()
    }

    pub fn values(&self) -> impl DoubleEndedIterator<Item = &UnitType> + ExactSizeIterator {
        self.active.values().map(|reference| self.resolve(reference))
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&ContentId, &UnitType)> + ExactSizeIterator {
        self.active.iter().map(|(id, reference)| (id, self.resolve(reference)))
    }

    /// Mutates in ordinal order while retaining only one original body per object.
    pub fn for_each_active_mut(&mut self, mut operation: impl FnMut(&mut UnitType)) {
        for reference in self.active.values() {
            operation(self.objects.get_mut(&reference.object_id()).unwrap());
        }
    }

    pub fn len(&self) -> usize {
        self.active.len()
    }

    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    /// Removing content from the loader does not invalidate an existing reference.
    pub fn remove(&mut self, id: &ContentId) -> Option<ContentRef> {
        self.active.remove(id)
    }

    /// ContentLoader.remove removes this exact object from the ordered type
    /// sequence. Only sequence positions shift, not Content.id or the body.
    pub(crate) fn remove_map_definition(&mut self, reference: &ContentRef) {
        let index = self.active.iter()
            .find_map(|(&index, entry)| (entry == reference).then_some(index))
            .expect("map definition is active when removed");
        let mut tail = self.active.split_off(&index);
        tail.remove(&index);
        self.active.extend(tail.into_iter().map(|(id, entry)| (id - 1, entry)));
    }

    pub fn snapshot_membership(&self) -> BTreeMap<ContentId, ContentRef> {
        self.active.clone()
    }

    pub fn restore_membership(&mut self, active: BTreeMap<ContentId, ContentRef>) {
        self.active = active;
    }

    /// Includes retired originals for the same retained-object collection pass.
    pub fn objects(&self) -> impl DoubleEndedIterator<Item = &UnitType> + ExactSizeIterator {
        self.objects.values().map(Box::as_ref)
    }

    pub fn sweep_retired(&mut self, reachable: &BTreeSet<u64>) -> Vec<u64> {
        let active: BTreeSet<_> = self.active.values().map(ContentRef::object_id).collect();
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

impl Index<&ContentId> for UnitTypeStore {
    type Output = UnitType;

    fn index(&self, id: &ContentId) -> &Self::Output {
        self.current(*id)
    }
}

impl IndexMut<&ContentId> for UnitTypeStore {
    fn index_mut(&mut self, id: &ContentId) -> &mut Self::Output {
        self.current_mut(*id)
    }
}

impl FromIterator<UnitType> for UnitTypeStore {
    fn from_iter<T: IntoIterator<Item = UnitType>>(iter: T) -> Self {
        let mut store = Self::new();
        for unit in iter {
            let reference = store.declare(unit);
            if crate::content::UnitTypes::has_static_field(reference.key().id) {
                store.builtins.insert(reference.key().id, reference);
            }
        }
        store
    }
}
