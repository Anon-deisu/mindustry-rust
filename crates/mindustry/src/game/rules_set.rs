// Source: core/src/mindustry/game/Rules.java (ObjectSet fields)
// Source: Arc/arc-core/src/arc/struct/ObjectSet.java
//! Shared Rules sets retain Arc's slot order and removable iterator state.
use super::rules_collections::{RuleCursor, RuleCursorRef};
use crate::arc::structs::object_set::{Iter, JavaHash, ObjectSet};
use serde::{Deserialize, Deserializer, Serialize, Serializer, ser::SerializeSeq};
use std::{
    borrow::Borrow,
    cell::{Ref, RefCell, RefMut},
    collections::HashSet,
    hash::Hash,
    rc::Rc,
};

/// Native operations use the same Arc body as retained script iterators.
#[derive(Debug)]
pub struct RuleSetBody<T>(ObjectSet<T>);

impl<T> RuleSetBody<T> {
    pub fn new() -> Self { Self(ObjectSet::new()) }
    pub fn len(&self) -> usize { self.0.len() }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    pub fn iter(&self) -> Iter<'_, T> { self.0.iter() }
    pub fn first(&self) -> &T { self.0.first() }
    pub fn clear(&mut self) { self.0.clear(); }
    pub fn table_capacity(&self) -> usize { self.0.table_capacity() }
    pub fn key_at(&self, index: usize) -> Option<&T> { self.0.key_at(index) }
    fn find_next(&self, cursor: &mut RuleCursor) {
        match self.0.next_occupied_index((cursor.next_index + 1) as usize) {
            Some(index) => { cursor.next_index = index as isize; cursor.has_next = true; }
            None => { cursor.next_index = self.0.table_capacity() as isize; cursor.has_next = false; }
        }
    }
    pub fn cursor_reset(&self, cursor: &mut RuleCursor) {
        cursor.current_index = -1;
        cursor.next_index = -1;
        self.find_next(cursor);
    }
}

impl<T: JavaHash + PartialEq> RuleSetBody<T> {
    pub fn insert(&mut self, value: T) -> bool { self.0.add(value) }
    pub fn contains<Q: ?Sized + JavaHash + PartialEq>(&self, value: &Q) -> bool
    where T: Borrow<Q> { self.0.contains_borrowed(value) }
    pub fn get<Q: ?Sized + JavaHash + PartialEq>(&self, value: &Q) -> Option<&T>
    where T: Borrow<Q> { self.0.get_borrowed(value) }
    pub fn remove<Q: ?Sized + JavaHash + PartialEq>(&mut self, value: &Q) -> bool
    where T: Borrow<Q> { self.0.remove_borrowed(value) }
    pub fn extend(&mut self, values: impl IntoIterator<Item = T>) {
        for value in values { self.0.add(value); }
    }
    pub fn retain(&mut self, mut predicate: impl FnMut(&T) -> bool) {
        let mut cursor = RuleCursor {
            current_index: -1, next_index: -1, has_next: false, valid: true,
        };
        self.cursor_reset(&mut cursor);
        while cursor.has_next {
            cursor.current_index = cursor.next_index;
            self.find_next(&mut cursor);
            if !predicate(self.0.key_at(cursor.current_index as usize).unwrap()) {
                self.cursor_remove(&mut cursor);
            }
        }
    }
    pub fn ensure_capacity(&mut self, additional: i32) { self.0.ensure_capacity(additional); }
    pub fn shrink(&mut self, maximum: i32) { self.0.shrink(maximum); }
    pub fn clear_with_capacity(&mut self, maximum: i32) { self.0.clear_with_capacity(maximum); }
    pub fn hash_code(&self) -> i32 { self.0.hash_code() }
    /// The public iterator adapter checks Java's next-before-remove contract.
    pub fn cursor_remove(&mut self, cursor: &mut RuleCursor) {
        let final_hole = self.0.remove_index(cursor.current_index as usize);
        self.0.size -= 1;
        if final_hole != cursor.current_index as usize { cursor.next_index -= 1; }
        cursor.current_index = -1;
    }
}

impl<T: Clone> RuleSetBody<T> {
    /// Copying a canonical key clones its handle, never its original object.
    pub fn cursor_next(&self, cursor: &mut RuleCursor) -> Option<T> {
        if !cursor.has_next { return None; }
        let value = self.0.key_at(cursor.next_index as usize).cloned();
        cursor.current_index = cursor.next_index;
        self.find_next(cursor);
        value
    }
}
impl<T: JavaHash + PartialEq + Clone> RuleSetBody<T> {
    pub fn copy(&self) -> Self { Self(self.0.copy()) }
}
impl<T> Default for RuleSetBody<T> { fn default() -> Self { Self::new() } }
impl<T: Clone> Clone for RuleSetBody<T> { fn clone(&self) -> Self { Self(self.0.clone()) } }
impl<T: JavaHash + PartialEq> PartialEq for RuleSetBody<T> {
    fn eq(&self, other: &Self) -> bool { self.0 == other.0 }
}
impl<T: JavaHash + Eq> Eq for RuleSetBody<T> {}
impl<T: JavaHash + PartialEq> FromIterator<T> for RuleSetBody<T> {
    fn from_iter<I: IntoIterator<Item = T>>(values: I) -> Self {
        let mut body = Self::new(); body.extend(values); body
    }
}
impl<T: JavaHash + PartialEq> Extend<T> for RuleSetBody<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, values: I) { RuleSetBody::extend(self, values); }
}
impl<T> IntoIterator for RuleSetBody<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter { self.0.into_keys().collect::<Vec<_>>().into_iter() }
}
impl<'a, T> IntoIterator for &'a RuleSetBody<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter { self.iter() }
}
impl<T: Serialize> Serialize for RuleSetBody<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut sequence = serializer.serialize_seq(Some(self.len()))?;
        for value in self { sequence.serialize_element(value)?; }
        sequence.end()
    }
}
impl<'de, T: JavaHash + PartialEq + Deserialize<'de>> Deserialize<'de> for RuleSetBody<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::<T>::deserialize(deserializer).map(|values| values.into_iter().collect())
    }
}

#[derive(Debug)]
struct RuleSetInner<T> {
    body: RefCell<RuleSetBody<T>>,
    iterators: RefCell<Option<[RuleCursorRef; 2]>>,
}
#[derive(Debug)]
pub struct RuleSet<T>(Rc<RuleSetInner<T>>);
impl<T> Clone for RuleSet<T> { fn clone(&self) -> Self { Self(self.0.clone()) } }
impl<T> Default for RuleSet<T> { fn default() -> Self { Self::new() } }
impl<T> RuleSet<T> {
    pub fn new() -> Self { Self::from(RuleSetBody::new()) }
    pub fn borrow(&self) -> Ref<'_, RuleSetBody<T>> { self.0.body.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, RuleSetBody<T>> { self.0.body.borrow_mut() }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
    pub fn len(&self) -> usize { self.borrow().len() }
    pub fn is_empty(&self) -> bool { self.borrow().is_empty() }
    pub fn clear(&self) { self.borrow_mut().clear(); }
    pub fn cursor_reset(&self, cursor: &mut RuleCursor) { self.borrow().cursor_reset(cursor); }
    /// Arc alternates two cached iterators and invalidates the previous one.
    /// Cache entries hold cursor state only; they never retain this set.
    pub fn iterator_cursor(&self) -> RuleCursorRef {
        let mut cache = self.0.iterators.borrow_mut();
        let pair = cache.get_or_insert_with(|| std::array::from_fn(|_| {
            let mut cursor = RuleCursor {
                current_index: -1, next_index: -1, has_next: false, valid: true,
            };
            self.cursor_reset(&mut cursor);
            Rc::new(RefCell::new(cursor))
        }));
        let selected = if !pair[0].as_ref().borrow().valid { 0 } else { 1 };
        {
            let mut cursor = pair[selected].borrow_mut();
            self.cursor_reset(&mut cursor);
            cursor.valid = true;
        }
        pair[1 - selected].borrow_mut().valid = false;
        pair[selected].clone()
    }
}
impl<T: JavaHash + PartialEq> RuleSet<T> {
    pub fn contains<Q: ?Sized + JavaHash + PartialEq>(&self, value: &Q) -> bool
    where T: Borrow<Q> { self.borrow().contains(value) }
    pub fn insert(&self, value: T) -> bool { self.borrow_mut().insert(value) }
    pub fn remove<Q: ?Sized + JavaHash + PartialEq>(&self, value: &Q) -> bool
    where T: Borrow<Q> { self.borrow_mut().remove(value) }
    pub fn extend(&self, values: impl IntoIterator<Item = T>) { self.borrow_mut().extend(values); }
    pub fn retain(&self, predicate: impl FnMut(&T) -> bool) { self.borrow_mut().retain(predicate); }
    pub fn cursor_remove(&self, cursor: &mut RuleCursor) { self.borrow_mut().cursor_remove(cursor); }
    pub fn ensure_capacity(&self, additional: i32) { self.borrow_mut().ensure_capacity(additional); }
    pub fn shrink(&self, maximum: i32) { self.borrow_mut().shrink(maximum); }
    pub fn clear_with_capacity(&self, maximum: i32) { self.borrow_mut().clear_with_capacity(maximum); }
}
impl<T: Clone> RuleSet<T> {
    pub fn cursor_next(&self, cursor: &mut RuleCursor) -> Option<T> { self.borrow().cursor_next(cursor) }
}
impl<T: JavaHash + PartialEq + Clone> RuleSet<T> {
    pub fn copy(&self) -> Self { Self::from(self.borrow().copy()) }
}
impl<T> From<RuleSetBody<T>> for RuleSet<T> {
    fn from(body: RuleSetBody<T>) -> Self {
        Self(Rc::new(RuleSetInner { body: RefCell::new(body), iterators: RefCell::new(None) }))
    }
}
impl<T: JavaHash + Eq + Hash> From<HashSet<T>> for RuleSet<T> {
    fn from(values: HashSet<T>) -> Self { values.into_iter().collect() }
}
impl<T: JavaHash + PartialEq> FromIterator<T> for RuleSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(values: I) -> Self {
        Self::from(values.into_iter().collect::<RuleSetBody<_>>())
    }
}
impl<T: Serialize> Serialize for RuleSet<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.borrow().serialize(serializer)
    }
}
impl<'de, T: JavaHash + PartialEq + Deserialize<'de>> Deserialize<'de> for RuleSet<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        RuleSetBody::deserialize(deserializer).map(Self::from)
    }
}
