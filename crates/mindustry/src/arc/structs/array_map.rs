// Source: Arc/arc-core/src/arc/struct/ArrayMap.java
//! An array-backed map whose insertion order and indexed access are observable.
//! `put` replaces the first matching slot, while `put_all` appends entries as
//! Arc's source implementation does.

use super::JavaHash;
use crate::arc::math::Rand;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::{fmt, marker::PhantomData};

#[derive(Clone, Debug)]
pub struct ArrayMap<K, V> {
    entries: Vec<(K, V)>,
    ordered: bool,
}

impl<K, V> Default for ArrayMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> From<Vec<(K, V)>> for ArrayMap<K, V> {
    fn from(entries: Vec<(K, V)>) -> Self {
        Self {
            entries,
            ordered: true,
        }
    }
}

impl<K, V> ArrayMap<K, V> {
    pub fn new() -> Self {
        Self::with_ordered_capacity(true, 16)
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self::with_ordered_capacity(true, capacity)
    }

    pub fn with_ordered_capacity(ordered: bool, capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
            ordered,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.entries.capacity()
    }

    pub fn ordered(&self) -> bool {
        self.ordered
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&K, &V)> {
        self.entries.iter().map(|(key, value)| (key, value))
    }

    pub fn keys(&self) -> impl ExactSizeIterator<Item = &K> {
        self.entries.iter().map(|(key, _)| key)
    }

    pub fn values(&self) -> impl ExactSizeIterator<Item = &V> {
        self.entries.iter().map(|(_, value)| value)
    }

    pub fn entries(&self) -> &[(K, V)] {
        &self.entries
    }

    pub fn into_vec(self) -> Vec<(K, V)> {
        self.entries
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn clear_with_capacity(&mut self, maximum_capacity: usize) {
        self.entries.clear();
        if self.entries.capacity() > maximum_capacity {
            self.entries.shrink_to(maximum_capacity);
        }
    }

    pub fn shrink(&mut self) {
        self.entries.shrink_to_fit();
    }

    pub fn ensure_capacity(&mut self, additional_capacity: usize) {
        self.entries.reserve(additional_capacity);
    }

    pub fn truncate(&mut self, new_len: usize) {
        self.entries.truncate(new_len);
    }

    pub fn reverse(&mut self) {
        self.entries.reverse();
    }

    pub fn shuffle(&mut self, rand: &mut Rand) {
        for i in (0..self.len()).rev() {
            self.entries.swap(i, rand.random_int_max(i as i32) as usize);
        }
    }

    pub fn index_of_key(&self, key: &K) -> Option<usize>
    where
        K: PartialEq,
    {
        self.entries
            .iter()
            .position(|(candidate, _)| candidate == key)
    }

    pub fn index_of_value(&self, value: &V) -> Option<usize>
    where
        V: PartialEq,
    {
        self.entries
            .iter()
            .position(|(_, candidate)| candidate == value)
    }

    pub fn get(&self, key: &K) -> Option<&V>
    where
        K: PartialEq,
    {
        self.entries
            .iter()
            .rev()
            .find(|(candidate, _)| candidate == key)
            .map(|(_, value)| value)
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut V>
    where
        K: PartialEq,
    {
        self.entries
            .iter_mut()
            .rev()
            .find(|(candidate, _)| candidate == key)
            .map(|(_, value)| value)
    }

    pub fn get_key(&self, value: &V) -> Option<&K>
    where
        V: PartialEq,
    {
        self.entries
            .iter()
            .rev()
            .find(|(_, candidate)| candidate == value)
            .map(|(key, _)| key)
    }

    pub fn get_key_by(&self, value: &V, equals: impl Fn(&V, &V) -> bool) -> Option<&K> {
        self.entries
            .iter()
            .rev()
            .find(|(_, candidate)| equals(candidate, value))
            .map(|(key, _)| key)
    }

    pub fn get_key_at(&self, index: usize) -> &K {
        &self.entries[index].0
    }

    pub fn get_value_at(&self, index: usize) -> &V {
        &self.entries[index].1
    }

    pub fn get_value_at_mut(&mut self, index: usize) -> &mut V {
        &mut self.entries[index].1
    }

    pub fn first_key(&self) -> &K {
        &self.entries[0].0
    }

    pub fn first_value(&self) -> &V {
        &self.entries[0].1
    }

    pub fn peek_key(&self) -> &K {
        &self.entries[self.entries.len() - 1].0
    }

    pub fn peek_value(&self) -> &V {
        &self.entries[self.entries.len() - 1].1
    }

    pub fn set_key(&mut self, index: usize, key: K) {
        self.entries[index].0 = key;
    }

    pub fn set_value(&mut self, index: usize, value: V) {
        self.entries[index].1 = value;
    }

    pub fn contains_key(&self, key: &K) -> bool
    where
        K: PartialEq,
    {
        self.index_of_key(key).is_some()
    }

    pub fn contains_value(&self, value: &V) -> bool
    where
        V: PartialEq,
    {
        self.index_of_value(value).is_some()
    }

    pub fn contains_value_by(&self, value: &V, equals: impl Fn(&V, &V) -> bool) -> bool {
        self.entries
            .iter()
            .any(|(_, candidate)| equals(candidate, value))
    }

    pub fn put(&mut self, key: K, value: V) -> usize
    where
        K: PartialEq,
    {
        if let Some(index) = self.index_of_key(&key) {
            self.entries[index] = (key, value);
            index
        } else {
            let index = self.entries.len();
            self.entries.push((key, value));
            index
        }
    }

    pub fn put_at(&mut self, key: K, value: V, index: usize) -> usize
    where
        K: PartialEq,
    {
        if let Some(existing) = self.index_of_key(&key) {
            self.remove_index(existing);
        }
        self.entries.insert(index, (key, value));
        index
    }

    pub fn put_all(&mut self, entries: impl IntoIterator<Item = (K, V)>) {
        self.entries.extend(entries);
    }

    pub fn insert(&mut self, index: usize, key: K, value: V) {
        if self.ordered {
            self.entries.insert(index, (key, value));
        } else if index == self.entries.len() {
            self.entries.push((key, value));
        } else {
            let displaced = std::mem::replace(&mut self.entries[index], (key, value));
            self.entries.push(displaced);
        }
    }

    pub fn remove_index(&mut self, index: usize) -> (K, V) {
        if self.ordered {
            self.entries.remove(index)
        } else {
            self.entries.swap_remove(index)
        }
    }

    pub fn remove_key(&mut self, key: &K) -> Option<V>
    where
        K: PartialEq,
    {
        let index = self.index_of_key(key)?;
        Some(self.remove_index(index).1)
    }

    pub fn remove_value(&mut self, value: &V) -> bool
    where
        V: PartialEq,
    {
        let Some(index) = self.index_of_value(value) else {
            return false;
        };
        self.remove_index(index);
        true
    }

    pub fn remove_value_by(&mut self, value: &V, equals: impl Fn(&V, &V) -> bool) -> bool {
        let Some(index) = self
            .entries
            .iter()
            .position(|(_, candidate)| equals(candidate, value))
        else {
            return false;
        };
        self.remove_index(index);
        true
    }
}

impl<K: PartialEq, V: PartialEq> PartialEq for ArrayMap<K, V> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
            || (self.len() == other.len()
                && self
                    .iter()
                    .all(|(key, value)| other.get(key) == Some(value)))
    }
}

impl<K: JavaHash, V: JavaHash> JavaHash for ArrayMap<K, V> {
    fn java_hash_code(&self) -> i32 {
        self.iter().fold(0i32, |hash, (key, value)| {
            hash.wrapping_add(key.java_hash_code().wrapping_mul(31))
                .wrapping_add(value.java_hash_code())
        })
    }
}

impl<K: fmt::Display, V: fmt::Display> fmt::Display for ArrayMap<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("{")?;
        for (i, (key, value)) in self.iter().enumerate() {
            if i != 0 {
                f.write_str(", ")?;
            }
            write!(f, "{key}={value}")?;
        }
        f.write_str("}")
    }
}

impl<K: Serialize, V: Serialize> Serialize for ArrayMap<K, V> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.iter())
    }
}

impl<'de, K: Deserialize<'de> + PartialEq, V: Deserialize<'de>> Deserialize<'de>
    for ArrayMap<K, V>
{
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Entries<K, V>(PhantomData<(K, V)>);
        impl<'de, K: Deserialize<'de> + PartialEq, V: Deserialize<'de>> de::Visitor<'de> for Entries<K, V> {
            type Value = ArrayMap<K, V>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an ordered mapping")
            }
            fn visit_map<M: de::MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut entries = ArrayMap::new();
                while let Some((key, value)) = map.next_entry()? {
                    entries.put(key, value);
                }
                Ok(entries)
            }
        }
        deserializer.deserialize_map(Entries(PhantomData))
    }
}
