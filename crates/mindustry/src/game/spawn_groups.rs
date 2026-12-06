// Source: core/src/mindustry/game/Rules.java (spawns), game/Waves.java
// Source: Arc/arc-core/src/arc/struct/Seq.java (shared object and iteration)
use super::SpawnGroupRef;
use std::{cell::RefCell, cmp::Ordering, rc::Rc};

/// Nullable reference to the original Seq<SpawnGroup>, not a snapshot of Rules.spawns.
#[derive(Clone, Debug)]
pub struct SpawnGroups(Option<Rc<RefCell<Vec<SpawnGroupRef>>>>);
impl Default for SpawnGroups {
    fn default() -> Self { Self::new() }
}
impl SpawnGroups {
    pub fn new() -> Self { Self(Some(Rc::new(RefCell::new(Vec::new())))) }
    pub fn null() -> Self { Self(None) }
    pub fn is_null(&self) -> bool { self.0.is_none() }
    pub fn ptr_eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(self.0.as_ref().unwrap()) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(self.0.as_ref().unwrap()) }
    pub fn len(&self) -> usize { self.0.as_ref().unwrap().borrow().len() }
    pub fn is_empty(&self) -> bool { self.0.as_ref().unwrap().borrow().is_empty() }
    pub fn get(&self, index: usize) -> Option<SpawnGroupRef> {
        self.0.as_ref().unwrap().borrow().get(index).cloned()
    }
    pub fn iter(&self) -> SpawnGroupsIter {
        SpawnGroupsIter { groups: self.0.as_ref().unwrap().clone(), index: 0 }
    }
    pub fn push(&self, group: SpawnGroupRef) { self.0.as_ref().unwrap().borrow_mut().push(group); }
    pub fn insert(&self, index: usize, group: SpawnGroupRef) {
        self.0.as_ref().unwrap().borrow_mut().insert(index, group);
    }
    pub fn remove(&self, index: usize) -> SpawnGroupRef {
        self.0.as_ref().unwrap().borrow_mut().remove(index)
    }
    pub fn clear(&self) { self.0.as_ref().unwrap().borrow_mut().clear(); }
    pub fn retain(&self, mut predicate: impl FnMut(&SpawnGroupRef) -> bool) {
        let mut index = 0;
        while let Some(group) = self.get(index) {
            if predicate(&group) { index += 1; } else { self.remove(index); }
        }
    }
    pub fn reverse(&self) { self.0.as_ref().unwrap().borrow_mut().reverse(); }
    pub fn sort_by(&self, compare: impl FnMut(&SpawnGroupRef, &SpawnGroupRef) -> Ordering) {
        self.0.as_ref().unwrap().borrow_mut().sort_by(compare);
    }
}
impl From<Vec<SpawnGroupRef>> for SpawnGroups {
    fn from(groups: Vec<SpawnGroupRef>) -> Self { Self(Some(Rc::new(RefCell::new(groups)))) }
}
impl FromIterator<SpawnGroupRef> for SpawnGroups {
    fn from_iter<T: IntoIterator<Item = SpawnGroupRef>>(groups: T) -> Self {
        Self::from(groups.into_iter().collect::<Vec<_>>())
    }
}
pub struct SpawnGroupsIter {
    groups: Rc<RefCell<Vec<SpawnGroupRef>>>,
    index: usize,
}
impl Iterator for SpawnGroupsIter {
    type Item = SpawnGroupRef;
    fn next(&mut self) -> Option<Self::Item> {
        let group = self.groups.borrow().get(self.index).cloned();
        if group.is_some() { self.index += 1; }
        group
    }
}
impl IntoIterator for &SpawnGroups {
    type Item = SpawnGroupRef;
    type IntoIter = SpawnGroupsIter;
    fn into_iter(self) -> Self::IntoIter { self.iter() }
}
impl IntoIterator for SpawnGroups {
    type Item = SpawnGroupRef;
    type IntoIter = SpawnGroupsIter;
    fn into_iter(self) -> Self::IntoIter { self.iter() }
}
