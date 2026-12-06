// Source: core/src/mindustry/game/Rules.java
// Source: arc-core/src/arc/struct/ObjectMap.java (MapIterator)
//! Rules retain the actual Arc table. A script cursor only borrows that table
//! for one operation, so synchronous callbacks may access the same map.
use super::rules_collections::RuleCursor;
use crate::arc::structs::{object_map::{self, ObjectMap}, object_set::JavaHash};
use serde::{de::{MapAccess, Visitor}, ser::SerializeMap, Deserialize, Deserializer, Serialize, Serializer};
use std::{borrow::Borrow, cell::{Ref, RefCell, RefMut}, collections::HashMap, fmt, marker::PhantomData, ops::Index, rc::Rc};

/// Typed Rules fields have non-null values; the Arc table still owns its exact
/// probe layout. Other ObjectMap users retain the nullable-value API.
#[derive(Debug)]
pub struct RuleMapBody<K, V>(ObjectMap<K, V>);

impl<K, V> Default for RuleMapBody<K, V> { fn default() -> Self { Self(ObjectMap::new()) } }
impl<K, V> RuleMapBody<K, V> {
    pub fn len(&self) -> usize { self.0.len() }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    pub fn clear(&mut self) { self.0.clear(); }
    pub fn capacity(&self) -> usize { self.0.table_capacity() }
    pub fn iter(&self) -> RuleMapIter<'_, K, V> { RuleMapIter(self.0.iter()) }
    pub fn keys(&self) -> impl Iterator<Item = &K> { self.0.keys() }
    pub fn values(&self) -> impl Iterator<Item = &V> { self.iter().map(|(_, value)| value) }
}
impl<K: JavaHash + PartialEq, V> RuleMapBody<K, V> {
    pub fn get<Q: ?Sized + JavaHash + PartialEq>(&self, key: &Q) -> Option<&V> where K: Borrow<Q> {
        self.0.get_borrowed(key)
    }
    pub fn get_mut<Q: ?Sized + JavaHash + PartialEq>(&mut self, key: &Q) -> Option<&mut V> where K: Borrow<Q> {
        self.0.get_mut_borrowed(key)
    }
    pub fn contains_key<Q: ?Sized + JavaHash + PartialEq>(&self, key: &Q) -> bool where K: Borrow<Q> {
        self.0.contains_key_borrowed(key)
    }
    pub fn insert(&mut self, key: K, value: V) -> Option<V> { self.0.insert(key, value) }
    pub fn remove<Q: ?Sized + JavaHash + PartialEq>(&mut self, key: &Q) -> Option<V> where K: Borrow<Q> {
        self.0.remove_borrowed(key)
    }
    pub fn entry(&mut self, key: K) -> object_map::MapEntry<'_, K, V> { self.0.entry(key) }
    pub fn extend(&mut self, values: impl IntoIterator<Item = (K, V)>) {
        self.0.put_all_pairs(values);
    }
    pub fn retain(&mut self, mut predicate: impl FnMut(&K, &mut V) -> bool) {
        let mut next = self.0.next_occupied_index(0);
        while let Some(index) = next {
            let (key, value) = self.0.entry_at_mut(index).unwrap();
            if predicate(key, value.unwrap()) {
                next = self.0.next_occupied_index(index + 1);
            } else {
                let final_hole = self.0.remove_cursor_slot(index);
                next = self.0.next_occupied_index(if final_hole == index { index + 1 } else { index });
            }
        }
    }
    pub fn ensure_capacity(&mut self, additional: i32) { self.0.ensure_capacity(additional); }
    pub fn shrink(&mut self, maximum: i32) { self.0.shrink(maximum); }
    pub fn clear_with_capacity(&mut self, maximum: i32) { self.0.clear_with_capacity(maximum); }
}
impl<K: Clone, V: Clone> Clone for RuleMapBody<K, V> { fn clone(&self) -> Self { Self(self.0.clone()) } }
impl<K: JavaHash + PartialEq, V: PartialEq> PartialEq for RuleMapBody<K, V> { fn eq(&self, rhs: &Self) -> bool { self.0 == rhs.0 } }
impl<K: JavaHash + Eq, V: Eq> Eq for RuleMapBody<K, V> {}
impl<K: JavaHash + PartialEq, V, Q: ?Sized + JavaHash + PartialEq> Index<&Q> for RuleMapBody<K, V> where K: Borrow<Q> {
    type Output = V;
    fn index(&self, key: &Q) -> &V { self.get(key).expect("no entry found for key") }
}
impl<K: JavaHash + PartialEq, V> FromIterator<(K, V)> for RuleMapBody<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(values: I) -> Self {
        let mut body = Self::default(); body.extend(values); body
    }
}
impl<K: JavaHash + PartialEq, V> From<HashMap<K, V>> for RuleMapBody<K, V> {
    fn from(values: HashMap<K, V>) -> Self { values.into_iter().collect() }
}

pub struct RuleMapIter<'a, K, V>(object_map::Iter<'a, K, V>);
impl<'a, K, V> Iterator for RuleMapIter<'a, K, V> {
    type Item = (&'a K, &'a V);
    fn next(&mut self) -> Option<Self::Item> { self.0.next().map(|(key, value)| (key, value.unwrap())) }
}
impl<'a, K, V> IntoIterator for &'a RuleMapBody<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = RuleMapIter<'a, K, V>;
    fn into_iter(self) -> Self::IntoIter { self.iter() }
}
pub struct RuleMapIntoIter<K, V>(object_map::IntoIter<K, V>);
impl<K, V> Iterator for RuleMapIntoIter<K, V> {
    type Item = (K, V);
    fn next(&mut self) -> Option<Self::Item> { self.0.next().map(|(key, value)| (key, value.unwrap())) }
}
impl<K, V> IntoIterator for RuleMapBody<K, V> {
    type Item = (K, V);
    type IntoIter = RuleMapIntoIter<K, V>;
    fn into_iter(self) -> Self::IntoIter { RuleMapIntoIter(self.0.into_iter()) }
}
impl<K: Serialize, V: Serialize> Serialize for RuleMapBody<K, V> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.len()))?;
        for (key, value) in self { map.serialize_entry(key, value)?; }
        map.end()
    }
}
impl<'de, K: JavaHash + PartialEq + Deserialize<'de>, V: Deserialize<'de>> Deserialize<'de> for RuleMapBody<K, V> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MapVisitor<K, V>(PhantomData<(K, V)>);
        impl<'de, K: JavaHash + PartialEq + Deserialize<'de>, V: Deserialize<'de>> Visitor<'de> for MapVisitor<K, V> {
            type Value = RuleMapBody<K, V>;
            fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result { out.write_str("a Rules object map") }
            fn visit_map<A: MapAccess<'de>>(self, mut values: A) -> Result<Self::Value, A::Error> {
                let mut body = RuleMapBody::default();
                while let Some((key, value)) = values.next_entry()? { body.insert(key, value); }
                Ok(body)
            }
        }
        deserializer.deserialize_map(MapVisitor(PhantomData))
    }
}

#[derive(Debug)]
pub struct RuleMapCursor<K, V> {
    pub position: RuleCursor,
    /// Entries.next updates this same retained Entry; reset leaves it intact.
    pub entry: Rc<RefCell<(Option<K>, Option<V>)>>,
}
pub type RuleMapCursorRef<K, V> = Rc<RefCell<RuleMapCursor<K, V>>>;

#[derive(Debug)]
struct RuleMapInner<K, V> {
    body: RefCell<RuleMapBody<K, V>>,
    cursors: [[RuleMapCursorRef<K, V>; 2]; 3],
}
#[derive(Debug)]
pub struct RuleMap<K, V>(Rc<RuleMapInner<K, V>>);
impl<K, V> Clone for RuleMap<K, V> { fn clone(&self) -> Self { Self(self.0.clone()) } }
impl<K, V> Default for RuleMap<K, V> { fn default() -> Self { Self::new() } }
impl<K, V> RuleMap<K, V> {
    pub fn new() -> Self { Self::from(RuleMapBody::default()) }
    pub fn borrow(&self) -> Ref<'_, RuleMapBody<K, V>> { self.0.body.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, RuleMapBody<K, V>> { self.0.body.borrow_mut() }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
    pub fn len(&self) -> usize { self.borrow().len() }
    pub fn is_empty(&self) -> bool { self.borrow().is_empty() }
    pub fn clear(&self) { self.borrow_mut().clear(); }
    /// kind: 0=Entries, 1=Keys, 2=Values. Arc caches each pair independently.
    pub fn iterator_cursor(&self, kind: usize) -> RuleMapCursorRef<K, V> {
        let pair = &self.0.cursors[kind];
        let chosen = if !pair[0].as_ref().borrow().position.valid { 0 } else { 1 };
        let cursor = pair[chosen].clone();
        {
            let mut state = cursor.as_ref().borrow_mut();
            self.cursor_reset(&mut state);
            state.position.valid = true;
        }
        pair[1 - chosen].as_ref().borrow_mut().position.valid = false;
        cursor
    }
    pub fn cursor_reset(&self, cursor: &mut RuleMapCursor<K, V>) {
        cursor.position.current_index = -1;
        cursor.position.next_index = -1;
        self.cursor_advance(&mut cursor.position);
    }
    fn cursor_advance(&self, position: &mut RuleCursor) {
        let map = self.borrow();
        let next = map.0.next_occupied_index((position.next_index + 1) as usize);
        position.has_next = next.is_some();
        position.next_index = next.map_or(map.capacity(), |index| index) as isize;
    }
}
impl<K: JavaHash + PartialEq, V> RuleMap<K, V> {
    pub fn insert(&self, key: K, value: V) -> Option<V> { self.borrow_mut().insert(key, value) }
    pub fn contains_key<Q: ?Sized + JavaHash + PartialEq>(&self, key: &Q) -> bool where K: Borrow<Q> { self.borrow().contains_key(key) }
    pub fn remove<Q: ?Sized + JavaHash + PartialEq>(&self, key: &Q) -> Option<V> where K: Borrow<Q> { self.borrow_mut().remove(key) }
    pub fn extend(&self, values: impl IntoIterator<Item = (K, V)>) { self.borrow_mut().extend(values); }
    pub fn retain(&self, predicate: impl FnMut(&K, &mut V) -> bool) { self.borrow_mut().retain(predicate); }
    pub fn cursor_remove(&self, cursor: &mut RuleMapCursor<K, V>) {
        assert!(cursor.position.current_index >= 0, "next must be called before remove.");
        let current = cursor.position.current_index as usize;
        let final_hole = self.borrow_mut().0.remove_cursor_slot(current);
        if final_hole != current { cursor.position.next_index -= 1; }
        cursor.position.current_index = -1;
    }
}
impl<K: Clone, V: Clone> RuleMap<K, V> {
    pub fn cursor_next(&self, cursor: &mut RuleMapCursor<K, V>) -> Option<(K, V)> {
        if !cursor.position.has_next { return None; }
        let entry = {
            let map = self.borrow();
            // Java reads keyTable/valueTable at the cursor's previously found
            // slot. A callback may have deleted it since findNextIndex, in
            // which case next still advances and exposes the now-null entry.
            match map.0.entry_at(cursor.position.next_index as usize) {
                Some((key, value)) => (Some(key.clone()), value.cloned()),
                None => (None, None),
            }
        };
        cursor.position.current_index = cursor.position.next_index;
        self.cursor_advance(&mut cursor.position);
        *cursor.entry.borrow_mut() = entry.clone();
        entry.0.zip(entry.1)
    }
}
impl<K, V> From<RuleMapBody<K, V>> for RuleMap<K, V> {
    fn from(body: RuleMapBody<K, V>) -> Self {
        Self(Rc::new(RuleMapInner {
            body: RefCell::new(body),
            cursors: std::array::from_fn(|_| std::array::from_fn(|_| Rc::new(RefCell::new(RuleMapCursor {
                position: RuleCursor { current_index: -1, next_index: -1, has_next: false, valid: false },
                entry: Rc::new(RefCell::new((None, None))),
            })))),
        }))
    }
}
impl<K: JavaHash + PartialEq, V> From<HashMap<K, V>> for RuleMap<K, V> {
    fn from(values: HashMap<K, V>) -> Self { Self::from(RuleMapBody::from(values)) }
}
impl<K: JavaHash + PartialEq, V> FromIterator<(K, V)> for RuleMap<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(values: I) -> Self { Self::from(values.into_iter().collect::<RuleMapBody<_, _>>()) }
}
impl<K: Serialize, V: Serialize> Serialize for RuleMap<K, V> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> { self.borrow().serialize(serializer) }
}
impl<'de, K: JavaHash + PartialEq + Deserialize<'de>, V: Deserialize<'de>> Deserialize<'de> for RuleMap<K, V> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> { RuleMapBody::deserialize(deserializer).map(Self::from) }
}
