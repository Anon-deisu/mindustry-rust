// Source: Arc/arc-core/src/arc/struct/ObjectMap.java
// Arc revision: 7445105cd2.
// Original author: Nathan Sweet.
//! Arc's Fibonacci-hashed, linear-probing object map. Keys are non-null;
//! occupied slots may contain null values. Resizing and backward-shift removal
//! preserve the source's backing-table traversal order.
//!
//! `JavaHash` and key equality belong to the source object, not its content or
//! entity ID. Canonical reference keys supply their actual identity hash through
//! that existing trait. The map does not manufacture identity hashes.

use super::object_set::{table_size, JavaHash};
use std::{borrow::Borrow, fmt};

#[derive(Debug)]
pub struct ObjectMap<K, V> {
    pub size: usize,
    key_table: Vec<Option<K>>,
    value_table: Vec<Option<V>>,
    load_factor: f32,
    threshold: usize,
    shift: u32,
    mask: usize,
}

impl<K, V> Default for ObjectMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> ObjectMap<K, V> {
    pub fn new() -> Self {
        Self::with_capacity_and_load_factor(51, 0.8)
    }

    pub fn with_capacity(initial_capacity: i32) -> Self {
        Self::with_capacity_and_load_factor(initial_capacity, 0.8)
    }

    pub fn with_capacity_and_load_factor(initial_capacity: i32, load_factor: f32) -> Self {
        assert!(
            !(load_factor <= 0.0 || load_factor >= 1.0),
            "loadFactor must be > 0 and < 1: {load_factor}"
        );
        let table_size = table_size(initial_capacity, load_factor);
        Self {
            size: 0,
            key_table: empty_table(table_size),
            value_table: empty_table(table_size),
            load_factor,
            threshold: (table_size as f32 * load_factor) as usize,
            shift: ((table_size - 1) as u64).leading_zeros(),
            mask: table_size - 1,
        }
    }

    pub fn len(&self) -> usize {
        self.size
    }

    pub fn not_empty(&self) -> bool {
        self.size > 0
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    pub fn table_capacity(&self) -> usize {
        self.key_table.len()
    }

    /// Short-lived access for retained script iterators over this actual table.
    pub(crate) fn entry_at(&self, index: usize) -> Option<(&K, Option<&V>)> {
        self.key_table[index].as_ref().map(|key| (key, self.value_table[index].as_ref()))
    }

    pub(crate) fn entry_at_mut(&mut self, index: usize) -> Option<(&K, Option<&mut V>)> {
        self.key_table[index].as_ref().map(|key| (key, self.value_table[index].as_mut()))
    }

    pub(crate) fn next_occupied_index(&self, from: usize) -> Option<usize> {
        self.key_table.iter().enumerate().skip(from)
            .find_map(|(index, key)| key.is_some().then_some(index))
    }

    pub fn clear(&mut self) {
        if self.size == 0 {
            return;
        }
        self.size = 0;
        for key in &mut self.key_table {
            *key = None;
        }
        for value in &mut self.value_table {
            *value = None;
        }
    }

    /// Independent, read-only entry traversal in increasing backing-slot order.
    /// `None` is a present Java null value, not a missing entry.
    pub fn iter(&self) -> Iter<'_, K, V> {
        Iter {
            keys: self.key_table.iter(),
            values: self.value_table.iter(),
        }
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.key_table.iter().filter_map(Option::as_ref)
    }

    pub fn values(&self) -> impl Iterator<Item = Option<&V>> {
        self.iter().map(|(_, value)| value)
    }

    pub fn each(&self, mut consumer: impl FnMut(&K, Option<&V>)) {
        for (key, value) in self {
            consumer(key, value);
        }
    }

    /// Source `findKey(value, identity)` with an explicit reference-comparison
    /// provider. For canonical handles, supply their reference equality (for
    /// example `Rc::ptr_eq`), rather than comparing the addresses of Rust slots.
    pub fn find_key_by(
        &self,
        value: Option<&V>,
        mut equals: impl FnMut(&V, &V) -> bool,
    ) -> Option<&K> {
        for index in (0..self.value_table.len()).rev() {
            let matches = match (value, self.value_table[index].as_ref()) {
                (None, None) => self.key_table[index].is_some(),
                (Some(value), Some(other)) => equals(value, other),
                _ => false,
            };
            if matches {
                return self.key_table[index].as_ref();
            }
        }
        None
    }

    pub fn contains_value_by(&self, value: Option<&V>, equals: impl FnMut(&V, &V) -> bool) -> bool {
        self.find_key_by(value, equals).is_some()
    }

    pub fn find_key(&self, value: Option<&V>) -> Option<&K>
    where
        V: PartialEq,
    {
        self.find_key_by(value, V::eq)
    }

    pub fn contains_value(&self, value: Option<&V>) -> bool
    where
        V: PartialEq,
    {
        self.contains_value_by(value, V::eq)
    }
}

impl<K: JavaHash + PartialEq, V> ObjectMap<K, V> {
    fn place(&self, key: &K) -> usize {
        // Java widens the signed int hashCode to long before multiplying.
        ((key.java_hash_code() as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> self.shift)
            as usize
    }

    fn locate_key(&self, key: &K) -> Result<usize, usize> {
        let mut index = self.place(key);
        loop {
            match &self.key_table[index] {
                None => return Err(index),
                Some(other) if other == key => return Ok(index),
                Some(_) => index = (index + 1) & self.mask,
            }
        }
    }

    fn locate_key_borrowed<Q: ?Sized + JavaHash + PartialEq>(&self, key: &Q) -> Result<usize, usize>
    where K: Borrow<Q> {
        let mut index = ((key.java_hash_code() as i64 as u64)
            .wrapping_mul(0x9e37_79b9_7f4a_7c15) >> self.shift) as usize;
        loop {
            match &self.key_table[index] {
                None => return Err(index),
                Some(other) if other.borrow() == key => return Ok(index),
                Some(_) => index = (index + 1) & self.mask,
            }
        }
    }

    pub(crate) fn get_borrowed<Q: ?Sized + JavaHash + PartialEq>(&self, key: &Q) -> Option<&V>
    where K: Borrow<Q> {
        self.locate_key_borrowed(key).ok().and_then(|index| self.value_table[index].as_ref())
    }

    pub(crate) fn get_mut_borrowed<Q: ?Sized + JavaHash + PartialEq>(&mut self, key: &Q) -> Option<&mut V>
    where K: Borrow<Q> {
        let index = self.locate_key_borrowed(key).ok()?;
        self.value_table[index].as_mut()
    }

    pub(crate) fn contains_key_borrowed<Q: ?Sized + JavaHash + PartialEq>(&self, key: &Q) -> bool
    where K: Borrow<Q> {
        self.locate_key_borrowed(key).is_ok()
    }

    pub(crate) fn remove_borrowed<Q: ?Sized + JavaHash + PartialEq>(&mut self, key: &Q) -> Option<V>
    where K: Borrow<Q> {
        let index = self.locate_key_borrowed(key).ok()?;
        let value = self.value_table[index].take();
        self.remove_cursor_slot(index);
        value
    }

    /// The same slot deletion and size update used by MapIterator.remove.
    pub(crate) fn remove_cursor_slot(&mut self, index: usize) -> usize {
        let final_index = self.remove_index(index);
        self.size -= 1;
        final_index
    }

    /// Java `put`, for a non-null value. An existing key object is retained.
    pub fn put(&mut self, key: K, value: V) -> Option<V> {
        self.put_nullable(key, Some(value))
    }

    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.put(key, value)
    }

    /// Java `put`, including its nullable value. Its return is null both for an
    /// absent key and a replaced null value, as in the source.
    pub fn put_nullable(&mut self, key: K, value: Option<V>) -> Option<V> {
        let index = match self.locate_key(&key) {
            Ok(index) => return std::mem::replace(&mut self.value_table[index], value),
            Err(index) => index,
        };
        self.key_table[index] = Some(key);
        self.value_table[index] = value;
        self.size += 1;
        if self.size >= self.threshold {
            self.resize(self.key_table.len() << 1);
        }
        None
    }

    /// The nullable-key Java boundary retains `locateKey`'s null-key check.
    pub fn put_nullable_key(&mut self, key: Option<K>, value: Option<V>) -> Option<V> {
        self.put_nullable(key.expect("key cannot be null."), value)
    }

    /// Java `putMissing` does not replace a present null value.
    /// A reference is returned because Java returns the existing value without
    /// removing it from the table.
    pub fn put_missing(&mut self, key: K, value: V) -> Option<&V> {
        self.put_missing_nullable(key, Some(value))
    }

    pub fn put_missing_nullable(&mut self, key: K, value: Option<V>) -> Option<&V> {
        let index = match self.locate_key(&key) {
            Ok(index) => return self.value_table[index].as_ref(),
            Err(index) => index,
        };
        self.key_table[index] = Some(key);
        self.value_table[index] = value;
        self.size += 1;
        if self.size >= self.threshold {
            self.resize(self.key_table.len() << 1);
        }
        None
    }

    /// Rehash insertion skips equality checks, size changes, and growth checks.
    fn put_resize(&mut self, key: K, value: Option<V>) -> usize {
        let mut index = self.place(&key);
        loop {
            if self.key_table[index].is_none() {
                self.key_table[index] = Some(key);
                self.value_table[index] = value;
                return index;
            }
            index = (index + 1) & self.mask;
        }
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        match self.locate_key(key) {
            Ok(index) => self.value_table[index].as_ref(),
            Err(_) => None,
        }
    }

    pub fn get_nullable_key(&self, key: Option<&K>) -> Option<&V> {
        self.get(key.expect("key cannot be null."))
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        match self.locate_key(key) {
            Ok(index) => self.value_table[index].as_mut(),
            Err(_) => None,
        }
    }

    /// Java `get(key, defaultValue)` returns the default for an absent or null
    /// key, but returns null when the key is present with a null value.
    pub fn get_or_default<'a>(
        &'a self,
        key: Option<&K>,
        default_value: Option<&'a V>,
    ) -> Option<&'a V> {
        let Some(key) = key else {
            return default_value;
        };
        match self.locate_key(key) {
            Ok(index) => self.value_table[index].as_ref(),
            Err(_) => default_value,
        }
    }

    /// Java `getThrow`: a present null value succeeds; only absence constructs
    /// and returns the supplied error.
    pub fn get_throw<E>(&self, key: &K, error: impl FnOnce() -> E) -> Result<Option<&V>, E> {
        if !self.contains_key(key) {
            return Err(error());
        }
        Ok(self.get(key))
    }

    /// Java `get(key, supplier)`. The provider runs for absence OR a present
    /// null value, unlike `putMissing` and Rust's occupied-entry test.
    pub fn get_or_insert_with(&mut self, key: K, supplier: impl FnOnce() -> V) -> &mut V {
        let index = self.get_or_insert_nullable_index(key, || Some(supplier()));
        self.value_table[index].as_mut().unwrap()
    }

    pub fn get_or_insert_nullable_with(
        &mut self,
        key: K,
        supplier: impl FnOnce() -> Option<V>,
    ) -> Option<&mut V> {
        let index = self.get_or_insert_nullable_index(key, supplier);
        self.value_table[index].as_mut()
    }

    fn get_or_insert_nullable_index(
        &mut self,
        key: K,
        supplier: impl FnOnce() -> Option<V>,
    ) -> usize {
        match self.locate_key(&key) {
            Ok(index) => {
                if self.value_table[index].is_none() {
                    self.value_table[index] = supplier();
                }
                index
            }
            Err(index) => {
                let value = supplier();
                self.key_table[index] = Some(key);
                self.value_table[index] = value;
                self.size += 1;
                if self.size >= self.threshold {
                    self.resize_tracking(self.key_table.len() << 1, Some(index))
                        .unwrap()
                } else {
                    index
                }
            }
        }
    }

    pub fn contains_key(&self, key: &K) -> bool {
        self.locate_key(key).is_ok()
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let index = self.locate_key(key).ok()?;
        let value = self.value_table[index].take();
        self.remove_index(index);
        self.size -= 1;
        value
    }

    /// Returns the final hole for MapIterator.remove's nextIndex correction.
    fn remove_index(&mut self, mut index: usize) -> usize {
        let mut next = (index + 1) & self.mask;
        while let Some(key) = &self.key_table[next] {
            let placement = self.place(key);
            if (next.wrapping_sub(placement) & self.mask)
                > (index.wrapping_sub(placement) & self.mask)
            {
                self.key_table[index] = self.key_table[next].take();
                self.value_table[index] = self.value_table[next].take();
                index = next;
            }
            next = (next + 1) & self.mask;
        }
        self.key_table[index] = None;
        self.value_table[index] = None;
        index
    }

    pub fn shrink(&mut self, maximum_capacity: i32) {
        assert!(
            maximum_capacity >= 0,
            "maximumCapacity must be >= 0: {maximum_capacity}"
        );
        let table_size = table_size(maximum_capacity.max(self.size as i32), self.load_factor);
        if self.key_table.len() > table_size {
            self.resize(table_size);
        }
    }

    pub fn clear_with_capacity(&mut self, maximum_capacity: i32) {
        let table_size = table_size(maximum_capacity, self.load_factor);
        if self.key_table.len() <= table_size {
            self.clear();
            return;
        }
        self.size = 0;
        self.resize(table_size);
    }

    pub fn ensure_capacity(&mut self, additional_capacity: i32) {
        let table_size = table_size(
            (self.size as i32).wrapping_add(additional_capacity),
            self.load_factor,
        );
        if self.key_table.len() < table_size {
            self.resize(table_size);
        }
    }

    fn resize(&mut self, new_size: usize) {
        self.resize_tracking(new_size, None);
    }

    /// The source resize pass; optionally track one moved slot so the supplier
    /// API can return a mutable value without cloning its canonical key.
    fn resize_tracking(&mut self, new_size: usize, tracked: Option<usize>) -> Option<usize> {
        self.threshold = (new_size as f32 * self.load_factor) as usize;
        self.mask = new_size - 1;
        self.shift = (self.mask as u64).leading_zeros();
        let old_keys = std::mem::replace(&mut self.key_table, empty_table(new_size));
        let old_values = std::mem::replace(&mut self.value_table, empty_table(new_size));
        let mut new_index = None;
        if self.size > 0 {
            for (index, (key, value)) in old_keys.into_iter().zip(old_values).enumerate() {
                if let Some(key) = key {
                    let destination = self.put_resize(key, value);
                    if tracked == Some(index) {
                        new_index = Some(destination);
                    }
                }
            }
        }
        new_index
    }

    pub fn hash_code(&self) -> i32
    where
        V: JavaHash,
    {
        let mut hash = self.size as i32;
        for (key, value) in self {
            hash = hash.wrapping_add(key.java_hash_code());
            if let Some(value) = value {
                hash = hash.wrapping_add(value.java_hash_code());
            }
        }
        hash
    }

    /// Source removable entry iterator. Its exclusive borrow makes the cached
    /// Java iterators' nested-use prohibition a compile-time constraint.
    pub fn entries(&mut self) -> Entries<'_, K, V> {
        Entries::new(self)
    }

    pub fn iterator(&mut self) -> Entries<'_, K, V> {
        self.entries()
    }

    pub fn keys_mut(&mut self) -> Keys<'_, K, V> {
        Keys::new(self)
    }

    pub fn values_mut(&mut self) -> Values<'_, K, V> {
        Values::new(self)
    }

    pub fn entry(&mut self, key: K) -> MapEntry<'_, K, V> {
        match self.locate_key(&key) {
            Ok(index) => MapEntry::Occupied(OccupiedEntry { map: self, index }),
            Err(index) => MapEntry::Vacant(VacantEntry {
                map: self,
                key,
                index,
            }),
        }
    }

    pub fn of(entries: impl IntoIterator<Item = (K, V)>) -> Self {
        let mut map = Self::new();
        map.put_all_pairs(entries);
        map
    }

    pub fn put_all_pairs(&mut self, entries: impl IntoIterator<Item = (K, V)>) {
        for (key, value) in entries {
            self.put(key, value);
        }
    }

    pub fn put_all_nullable_pairs(&mut self, entries: impl IntoIterator<Item = (K, Option<V>)>) {
        for (key, value) in entries {
            self.put_nullable(key, value);
        }
    }
}

impl<K: JavaHash + PartialEq + Clone, V: Clone> ObjectMap<K, V> {
    pub fn put_all(&mut self, map: &Self) {
        self.ensure_capacity(map.size as i32);
        for (key, value) in map {
            self.put_nullable(key.clone(), value.cloned());
        }
    }

    pub fn merge(&mut self, map: &Self) -> &mut Self {
        self.put_all(map);
        self
    }

    pub fn set(&mut self, map: &Self) {
        self.clear();
        self.put_all(map);
    }
}

impl<K: Clone, V: Clone> ObjectMap<K, V> {
    pub fn copy(&self) -> Self {
        self.clone()
    }
}

impl<K: Clone, V: Clone> Clone for ObjectMap<K, V> {
    fn clone(&self) -> Self {
        let mut map = Self::with_capacity_and_load_factor(
            (self.key_table.len() as f32 * self.load_factor) as i32,
            self.load_factor,
        );
        map.key_table[..self.key_table.len()].clone_from_slice(&self.key_table);
        map.value_table[..self.value_table.len()].clone_from_slice(&self.value_table);
        map.size = self.size;
        map
    }
}

impl<K: JavaHash + PartialEq, V: PartialEq> PartialEq for ObjectMap<K, V> {
    fn eq(&self, other: &Self) -> bool {
        if self.size != other.size {
            return false;
        }
        for (key, value) in self {
            let Ok(index) = other.locate_key(key) else {
                return false;
            };
            if value != other.value_table[index].as_ref() {
                return false;
            }
        }
        true
    }
}

impl<K: JavaHash + Eq, V: Eq> Eq for ObjectMap<K, V> {}

impl<K: JavaHash + PartialEq, V: JavaHash> JavaHash for ObjectMap<K, V> {
    fn java_hash_code(&self) -> i32 {
        self.hash_code()
    }
}

impl<K: fmt::Display, V: fmt::Display> ObjectMap<K, V> {
    pub fn to_string_with_separator(&self, separator: &str) -> String {
        self.to_string_with_braces(separator, false)
    }

    pub fn to_string_with_braces(&self, separator: &str, braces: bool) -> String {
        use fmt::Write;
        let mut result = String::new();
        if braces {
            result.push('{');
        }
        let mut first = true;
        for index in (0..self.key_table.len()).rev() {
            let Some(key) = &self.key_table[index] else {
                continue;
            };
            if !first {
                result.push_str(separator);
            }
            first = false;
            write!(result, "{key}=").unwrap();
            match &self.value_table[index] {
                Some(value) => write!(result, "{value}").unwrap(),
                None => result.push_str("null"),
            }
        }
        if braces {
            result.push('}');
        }
        result
    }
}

impl<K: fmt::Display, V: fmt::Display> fmt::Display for ObjectMap<K, V> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.to_string_with_braces(", ", true))
    }
}

pub struct Iter<'a, K, V> {
    keys: std::slice::Iter<'a, Option<K>>,
    values: std::slice::Iter<'a, Option<V>>,
}

impl<'a, K, V> Iterator for Iter<'a, K, V> {
    type Item = (&'a K, Option<&'a V>);

    fn next(&mut self) -> Option<Self::Item> {
        for (key, value) in self.keys.by_ref().zip(self.values.by_ref()) {
            if let Some(key) = key {
                return Some((key, value.as_ref()));
            }
        }
        None
    }
}

impl<'a, K, V> IntoIterator for &'a ObjectMap<K, V> {
    type Item = (&'a K, Option<&'a V>);
    type IntoIter = Iter<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Owning Rust traversal consumes the table; script iterators retain their
/// original map and use its slot cursor instead.
pub struct IntoIter<K, V> {
    keys: std::vec::IntoIter<Option<K>>,
    values: std::vec::IntoIter<Option<V>>,
}

impl<K, V> Iterator for IntoIter<K, V> {
    type Item = (K, Option<V>);
    fn next(&mut self) -> Option<Self::Item> {
        for (key, value) in self.keys.by_ref().zip(self.values.by_ref()) {
            if let Some(key) = key { return Some((key, value)); }
        }
        None
    }
}

impl<K, V> IntoIterator for ObjectMap<K, V> {
    type Item = (K, Option<V>);
    type IntoIter = IntoIter<K, V>;
    fn into_iter(self) -> Self::IntoIter {
        IntoIter { keys: self.key_table.into_iter(), values: self.value_table.into_iter() }
    }
}

/// Source `ObjectMap.Entry`. Cloning a canonical key or value copies its
/// reference, not the referenced game object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry<K, V> {
    pub key: K,
    pub value: Option<V>,
}

impl<K: fmt::Display, V: fmt::Display> fmt::Display for Entry<K, V> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}=", self.key)?;
        match &self.value {
            Some(value) => write!(out, "{value}"),
            None => out.write_str("null"),
        }
    }
}

struct MapIterator<'a, K, V> {
    map: &'a mut ObjectMap<K, V>,
    has_next: bool,
    next_index: isize,
    current_index: isize,
}

impl<'a, K: JavaHash + PartialEq, V> MapIterator<'a, K, V> {
    fn new(map: &'a mut ObjectMap<K, V>) -> Self {
        let mut iterator = Self {
            map,
            has_next: false,
            next_index: -1,
            current_index: -1,
        };
        iterator.reset();
        iterator
    }

    fn reset(&mut self) {
        self.current_index = -1;
        self.next_index = -1;
        self.find_next_index();
    }

    fn find_next_index(&mut self) {
        self.next_index += 1;
        while (self.next_index as usize) < self.map.key_table.len() {
            if self.map.key_table[self.next_index as usize].is_some() {
                self.has_next = true;
                return;
            }
            self.next_index += 1;
        }
        self.has_next = false;
    }

    fn next_slot(&mut self) -> Option<usize> {
        if !self.has_next {
            return None;
        }
        let index = self.next_index as usize;
        self.current_index = self.next_index;
        self.find_next_index();
        Some(index)
    }

    fn remove(&mut self) {
        assert!(
            self.current_index >= 0,
            "next must be called before remove."
        );
        let final_index = self.map.remove_index(self.current_index as usize);
        self.map.size -= 1;
        if final_index != self.current_index as usize {
            self.next_index -= 1;
        }
        self.current_index = -1;
    }
}

pub struct Entries<'a, K, V> {
    iterator: MapIterator<'a, K, V>,
    entry: Option<Entry<K, V>>,
}

impl<'a, K: JavaHash + PartialEq, V> Entries<'a, K, V> {
    pub fn new(map: &'a mut ObjectMap<K, V>) -> Self {
        Self {
            iterator: MapIterator::new(map),
            entry: None,
        }
    }

    pub fn has_next(&self) -> bool {
        self.iterator.has_next
    }

    pub fn reset(&mut self) {
        self.iterator.reset();
    }

    pub fn remove(&mut self) {
        self.iterator.remove();
    }

    /// Borrow the actual key/value objects. This form also works when a value
    /// is an inline Rust collection rather than a clonable Java-style handle.
    pub fn next_entry_ref(&mut self) -> Entry<&K, &V> {
        let index = self.iterator.next_slot().expect("NoSuchElementException");
        Entry {
            key: self.iterator.map.key_table[index].as_ref().unwrap(),
            value: self.iterator.map.value_table[index].as_ref(),
        }
    }

    /// Mutating the returned value mutates the original mapped object, as with
    /// Java `entry.value`, without cloning a sequence or other inline value.
    pub fn next_entry_mut(&mut self) -> Entry<&K, &mut V> {
        let index = self.iterator.next_slot().expect("NoSuchElementException");
        Entry {
            key: self.iterator.map.key_table[index].as_ref().unwrap(),
            value: self.iterator.map.value_table[index].as_mut(),
        }
    }
}

impl<K: JavaHash + PartialEq + Clone, V: Clone> Entries<'_, K, V> {
    /// Java `Entries.next`: updates and returns the same entry instance each
    /// time. The borrow ends before another call can update that instance.
    pub fn next_entry(&mut self) -> &Entry<K, V> {
        let index = self.iterator.next_slot().expect("NoSuchElementException");
        self.entry = Some(Entry {
            key: self.iterator.map.key_table[index].as_ref().unwrap().clone(),
            value: self.iterator.map.value_table[index].clone(),
        });
        self.entry.as_ref().unwrap()
    }
}

impl<K: JavaHash + PartialEq + Clone, V: Clone> Iterator for Entries<'_, K, V> {
    type Item = Entry<K, V>;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.has_next() {
            return None;
        }
        Some(self.next_entry().clone())
    }
}

pub struct Keys<'a, K, V> {
    iterator: MapIterator<'a, K, V>,
}

impl<'a, K: JavaHash + PartialEq, V> Keys<'a, K, V> {
    pub fn new(map: &'a mut ObjectMap<K, V>) -> Self {
        Self {
            iterator: MapIterator::new(map),
        }
    }

    pub fn has_next(&self) -> bool {
        self.iterator.has_next
    }

    pub fn reset(&mut self) {
        self.iterator.reset();
    }

    pub fn remove(&mut self) {
        self.iterator.remove();
    }
}

impl<K: JavaHash + PartialEq + Clone, V> Keys<'_, K, V> {
    pub fn next_key(&mut self) -> K {
        self.next().expect("NoSuchElementException")
    }

    pub fn to_seq(&mut self) -> Vec<K> {
        let mut sequence = Vec::with_capacity(self.iterator.map.size);
        self.append_to_seq(&mut sequence);
        sequence
    }

    pub fn append_to_seq(&mut self, sequence: &mut Vec<K>) {
        while self.has_next() {
            sequence.push(self.next_key());
        }
    }
}

impl<K: JavaHash + PartialEq + Clone, V> Iterator for Keys<'_, K, V> {
    type Item = K;

    fn next(&mut self) -> Option<Self::Item> {
        let index = self.iterator.next_slot()?;
        Some(self.iterator.map.key_table[index].as_ref().unwrap().clone())
    }
}

pub struct Values<'a, K, V> {
    iterator: MapIterator<'a, K, V>,
}

impl<'a, K: JavaHash + PartialEq, V> Values<'a, K, V> {
    pub fn new(map: &'a mut ObjectMap<K, V>) -> Self {
        Self {
            iterator: MapIterator::new(map),
        }
    }

    pub fn has_next(&self) -> bool {
        self.iterator.has_next
    }

    pub fn reset(&mut self) {
        self.iterator.reset();
    }

    pub fn remove(&mut self) {
        self.iterator.remove();
    }
}

impl<K: JavaHash + PartialEq, V: Clone> Values<'_, K, V> {
    pub fn next_value(&mut self) -> Option<V> {
        self.next().expect("NoSuchElementException")
    }

    pub fn to_seq(&mut self) -> Vec<Option<V>> {
        let mut sequence = Vec::with_capacity(self.iterator.map.size);
        self.append_to_seq(&mut sequence);
        sequence
    }

    pub fn append_to_seq(&mut self, sequence: &mut Vec<Option<V>>) {
        while self.has_next() {
            sequence.push(self.next_value());
        }
    }
}

impl<K: JavaHash + PartialEq, V: Clone> Iterator for Values<'_, K, V> {
    type Item = Option<V>;

    fn next(&mut self) -> Option<Self::Item> {
        let index = self.iterator.next_slot()?;
        Some(self.iterator.map.value_table[index].clone())
    }
}

/// Rust entry access retains the source distinction between absent keys and
/// occupied keys with null values. Java's supplier overload is provided above.
pub enum MapEntry<'a, K, V> {
    Occupied(OccupiedEntry<'a, K, V>),
    Vacant(VacantEntry<'a, K, V>),
}

impl<'a, K: JavaHash + PartialEq, V> MapEntry<'a, K, V> {
    pub fn or_insert_nullable(self, value: Option<V>) -> &'a mut Option<V> {
        match self {
            Self::Occupied(entry) => entry.into_mut(),
            Self::Vacant(entry) => entry.insert_nullable(value),
        }
    }

    pub fn or_insert_with(self, supplier: impl FnOnce() -> V) -> &'a mut V {
        match self {
            Self::Occupied(entry) => entry.into_mut().get_or_insert_with(supplier),
            Self::Vacant(entry) => entry.insert_nullable(Some(supplier())).as_mut().unwrap(),
        }
    }

    pub fn or_insert(self, value: V) -> &'a mut V {
        self.or_insert_with(|| value)
    }
}

pub struct OccupiedEntry<'a, K, V> {
    map: &'a mut ObjectMap<K, V>,
    index: usize,
}

impl<'a, K: JavaHash + PartialEq, V> OccupiedEntry<'a, K, V> {
    pub fn key(&self) -> &K {
        self.map.key_table[self.index].as_ref().unwrap()
    }

    pub fn get(&self) -> Option<&V> {
        self.map.value_table[self.index].as_ref()
    }

    pub fn get_mut(&mut self) -> Option<&mut V> {
        self.map.value_table[self.index].as_mut()
    }

    pub fn into_mut(self) -> &'a mut Option<V> {
        &mut self.map.value_table[self.index]
    }

    pub fn insert_nullable(&mut self, value: Option<V>) -> Option<V> {
        std::mem::replace(&mut self.map.value_table[self.index], value)
    }

    pub fn remove(self) -> Option<V> {
        let value = self.map.value_table[self.index].take();
        self.map.remove_index(self.index);
        self.map.size -= 1;
        value
    }
}

pub struct VacantEntry<'a, K, V> {
    map: &'a mut ObjectMap<K, V>,
    key: K,
    index: usize,
}

impl<'a, K: JavaHash + PartialEq, V> VacantEntry<'a, K, V> {
    pub fn key(&self) -> &K {
        &self.key
    }

    pub fn insert_nullable(self, value: Option<V>) -> &'a mut Option<V> {
        let mut index = self.index;
        self.map.key_table[index] = Some(self.key);
        self.map.value_table[index] = value;
        self.map.size += 1;
        if self.map.size >= self.map.threshold {
            index = self
                .map
                .resize_tracking(self.map.key_table.len() << 1, Some(index))
                .unwrap();
        }
        &mut self.map.value_table[index]
    }

    pub fn insert(self, value: V) -> &'a mut V {
        self.insert_nullable(Some(value)).as_mut().unwrap()
    }
}

fn empty_table<T>(size: usize) -> Vec<Option<T>> {
    std::iter::repeat_with(|| None).take(size).collect()
}
