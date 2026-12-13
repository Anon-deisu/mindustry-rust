// Source: Arc/arc-core/src/arc/struct/ObjectSet.java
// Arc revision: 7445105cd2.
// Original author: Nathan Sweet.
//! Arc's Fibonacci-hashed, linear-probing object set. Iteration visits occupied
//! backing slots in ascending order; clearing retains the table's capacity.
//!
//! Keys supply the source object's Java hash code and equality. In particular,
//! an entity's network ID is not its inherited Object.hashCode or identity.
use std::fmt;

/// The signed 32-bit value returned by the source object's `hashCode()`.
///
/// This is separate from Rust's `Hash`: neither a randomly seeded hasher nor an
/// entity ID reproduces the placement of Java object-reference keys.
pub trait JavaHash {
    fn java_hash_code(&self) -> i32;
}

impl<T: JavaHash + ?Sized> JavaHash for &T {
    fn java_hash_code(&self) -> i32 {
        (**self).java_hash_code()
    }
}

#[derive(Debug)]
pub struct ObjectSet<T> {
    pub size: usize,
    key_table: Vec<Option<T>>,
    load_factor: f32,
    threshold: usize,
    shift: u32,
    mask: usize,
}

impl<T> Default for ObjectSet<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> ObjectSet<T> {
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
            load_factor,
            threshold: (table_size as f32 * load_factor) as usize,
            shift: ((table_size - 1) as u64).leading_zeros(),
            mask: table_size - 1,
        }
    }

    pub fn len(&self) -> usize {
        self.size
    }

    pub fn any(&self) -> bool {
        self.size > 0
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

    /// Short backing-table access for source iterators whose callbacks borrow
    /// the containing owner mutably. The cursor stays with that original owner.
    pub(crate) fn key_at(&self, index: usize) -> Option<&T> {
        self.key_table[index].as_ref()
    }

    pub(crate) fn next_occupied_index(&self, from: usize) -> Option<usize> {
        self.key_table.iter().enumerate().skip(from)
            .find_map(|(index, key)| key.is_some().then_some(index))
    }

    pub(crate) fn into_keys(self) -> impl Iterator<Item = T> {
        self.key_table.into_iter().flatten()
    }

    pub fn clear(&mut self) {
        if self.size == 0 {
            return;
        }
        self.size = 0;
        for key in &mut self.key_table {
            *key = None;
        }
    }

    pub fn first(&self) -> &T {
        self.key_table
            .iter()
            .find_map(Option::as_ref)
            .expect("ObjectSet is empty.")
    }

    /// Independent read-only iteration, as with `new ObjectSetIterator(set)`.
    pub fn iter(&self) -> Iter<'_, T> {
        Iter {
            table: self.key_table.iter(),
        }
    }

    pub fn each(&self, mut consumer: impl FnMut(&T)) {
        for key in self {
            consumer(key);
        }
    }

    pub fn find(&self, mut predicate: impl FnMut(&T) -> bool) -> Option<&T> {
        self.iter().find(|key| predicate(key))
    }
}

impl<T: JavaHash + PartialEq> ObjectSet<T> {
    fn place(&self, key: &T) -> usize {
        // Java sign-extends int to long before wrapping multiplication and >>>.
        ((key.java_hash_code() as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> self.shift)
            as usize
    }

    fn locate_key(&self, key: &T) -> Result<usize, usize> {
        self.locate_borrowed(key)
    }

    /// The same source lookup with a borrowed String key, without allocating
    /// a replacement key or changing the source table's placement.
    fn locate_borrowed<Q: ?Sized + JavaHash + PartialEq>(&self, key: &Q) -> Result<usize, usize>
    where
        T: std::borrow::Borrow<Q>,
    {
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

    pub(crate) fn contains_borrowed<Q: ?Sized + JavaHash + PartialEq>(&self, key: &Q) -> bool
    where
        T: std::borrow::Borrow<Q>,
    {
        self.locate_borrowed(key).is_ok()
    }

    pub(crate) fn get_borrowed<Q: ?Sized + JavaHash + PartialEq>(&self, key: &Q) -> Option<&T>
    where
        T: std::borrow::Borrow<Q>,
    {
        match self.locate_borrowed(key) {
            Ok(index) => self.key_table[index].as_ref(),
            Err(_) => None,
        }
    }

    pub(crate) fn remove_borrowed<Q: ?Sized + JavaHash + PartialEq>(&mut self, key: &Q) -> bool
    where
        T: std::borrow::Borrow<Q>,
    {
        let index = match self.locate_borrowed(key) {
            Ok(index) => index,
            Err(_) => return false,
        };
        self.remove_index(index);
        self.size -= 1;
        true
    }

    pub fn add(&mut self, key: T) -> bool {
        let index = match self.locate_key(&key) {
            Ok(_) => return false,
            Err(index) => index,
        };
        self.key_table[index] = Some(key);
        self.size += 1;
        if self.size >= self.threshold {
            self.resize(self.key_table.len() << 1);
        }
        true
    }

    /// Java `add(null)` returns false without attempting a lookup.
    pub fn add_nullable(&mut self, key: Option<T>) -> bool {
        match key {
            Some(key) => self.add(key),
            None => false,
        }
    }

    /// Rehash insertion: no duplicate lookup, size change, or threshold check.
    fn add_resize(&mut self, key: T) {
        let mut index = self.place(&key);
        loop {
            if self.key_table[index].is_none() {
                self.key_table[index] = Some(key);
                return;
            }
            index = (index + 1) & self.mask;
        }
    }

    pub fn contains(&self, key: &T) -> bool {
        self.locate_key(key).is_ok()
    }

    pub fn get(&self, key: &T) -> Option<&T> {
        match self.locate_key(key) {
            Ok(index) => self.key_table[index].as_ref(),
            Err(_) => None,
        }
    }

    pub fn remove(&mut self, key: &T) -> bool {
        let index = match self.locate_key(key) {
            Ok(index) => index,
            Err(_) => return false,
        };
        self.remove_index(index);
        self.size -= 1;
        true
    }

    /// Returns the final hole, used by ObjectSetIterator.remove's cursor fixup.
    pub(crate) fn remove_index(&mut self, mut index: usize) -> usize {
        let mut next = (index + 1) & self.mask;
        while let Some(key) = &self.key_table[next] {
            let placement = self.place(key);
            if (next.wrapping_sub(placement) & self.mask)
                > (index.wrapping_sub(placement) & self.mask)
            {
                self.key_table[index] = self.key_table[next].take();
                index = next;
            }
            next = (next + 1) & self.mask;
        }
        self.key_table[index] = None;
        index
    }

    pub fn remove_all(&mut self, keys: &[T]) {
        for key in keys {
            self.remove(key);
        }
    }

    pub fn remove_all_range(&mut self, keys: &[T], offset: usize, length: usize) {
        for index in offset..offset + length {
            self.remove(&keys[index]);
        }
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
        self.threshold = (new_size as f32 * self.load_factor) as usize;
        self.mask = new_size - 1;
        self.shift = (self.mask as u64).leading_zeros();
        let old_table = std::mem::replace(&mut self.key_table, empty_table(new_size));
        if self.size > 0 {
            for key in old_table.into_iter().flatten() {
                self.add_resize(key);
            }
        }
    }

    pub fn hash_code(&self) -> i32 {
        self.iter().fold(self.size as i32, |hash, key| {
            hash.wrapping_add(key.java_hash_code())
        })
    }

    /// Removable iteration. The exclusive borrow enforces the source's ban on
    /// nested use of its cached iterator without allocating iterator objects.
    pub fn iterator(&mut self) -> ObjectSetIterator<'_, T> {
        ObjectSetIterator::new(self)
    }
}

impl<T: JavaHash + PartialEq + Clone> ObjectSet<T> {
    pub fn with(keys: &[T]) -> Self {
        let mut set = Self::new();
        set.add_all(keys);
        set
    }

    pub fn add_all(&mut self, keys: &[T]) -> bool {
        self.add_all_range(keys, 0, keys.len())
    }

    pub fn add_all_range(&mut self, keys: &[T], offset: usize, length: usize) -> bool {
        self.ensure_capacity(length as i32);
        let old_size = self.size;
        for index in offset..offset + length {
            self.add(keys[index].clone());
        }
        self.size != old_size
    }

    pub fn add_all_set(&mut self, set: &Self) {
        self.ensure_capacity(set.size as i32);
        for key in set {
            self.add(key.clone());
        }
    }

    /// Source `copy()` reinserts into a default set; the copy constructor, and
    /// thus Rust `clone()`, preserves the backing slots instead.
    pub fn copy(&self) -> Self {
        let mut result = Self::new();
        result.add_all_set(self);
        result
    }

    pub fn select(&self, mut predicate: impl FnMut(&T) -> bool) -> Self {
        let mut result = Self::new();
        for key in self {
            if predicate(key) {
                result.add(key.clone());
            }
        }
        result
    }

    pub fn to_seq(&self) -> Vec<T> {
        self.iter().cloned().collect()
    }
}

impl<T: Clone> Clone for ObjectSet<T> {
    fn clone(&self) -> Self {
        let mut set = Self::with_capacity_and_load_factor(
            (self.key_table.len() as f32 * self.load_factor) as i32,
            self.load_factor,
        );
        set.key_table[..self.key_table.len()].clone_from_slice(&self.key_table);
        set.size = self.size;
        set
    }
}

impl<T: JavaHash + PartialEq> PartialEq for ObjectSet<T> {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size && self.iter().all(|key| other.contains(key))
    }
}

impl<T: JavaHash + Eq> Eq for ObjectSet<T> {}

impl<T: JavaHash + PartialEq> JavaHash for ObjectSet<T> {
    fn java_hash_code(&self) -> i32 {
        self.hash_code()
    }
}

impl<T: fmt::Display> ObjectSet<T> {
    pub fn to_string_with_separator(&self, separator: &str) -> String {
        use fmt::Write;
        let mut result = String::new();
        for (index, key) in self.key_table.iter().rev().flatten().enumerate() {
            if index != 0 {
                result.push_str(separator);
            }
            write!(result, "{key}").unwrap();
        }
        result
    }
}

impl<T: fmt::Display> fmt::Display for ObjectSet<T> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{{{}}}", self.to_string_with_separator(", "))
    }
}

pub struct Iter<'a, T> {
    table: std::slice::Iter<'a, Option<T>>,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        self.table.find_map(Option::as_ref)
    }
}

impl<'a, T> IntoIterator for &'a ObjectSet<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// A source ObjectSetIterator with backward-shift removal. `next()` clones the
/// key, corresponding to copying a Java reference when keys are canonical handles.
pub struct ObjectSetIterator<'a, T> {
    set: &'a mut ObjectSet<T>,
    pub has_next: bool,
    next_index: isize,
    current_index: isize,
}

impl<'a, T: JavaHash + PartialEq> ObjectSetIterator<'a, T> {
    pub fn new(set: &'a mut ObjectSet<T>) -> Self {
        let mut iterator = Self {
            set,
            has_next: false,
            next_index: -1,
            current_index: -1,
        };
        iterator.reset();
        iterator
    }

    pub fn reset(&mut self) {
        self.current_index = -1;
        self.next_index = -1;
        self.find_next_index();
    }

    fn find_next_index(&mut self) {
        self.next_index += 1;
        while (self.next_index as usize) < self.set.key_table.len() {
            if self.set.key_table[self.next_index as usize].is_some() {
                self.has_next = true;
                return;
            }
            self.next_index += 1;
        }
        self.has_next = false;
    }

    pub fn has_next(&self) -> bool {
        self.has_next
    }

    pub fn remove(&mut self) {
        assert!(
            self.current_index >= 0,
            "next must be called before remove."
        );
        let final_index = self.set.remove_index(self.current_index as usize);
        self.set.size -= 1;
        if final_index != self.current_index as usize {
            self.next_index -= 1;
        }
        self.current_index = -1;
    }
}

impl<T: JavaHash + PartialEq + Clone> ObjectSetIterator<'_, T> {
    /// The Java `next()` contract, including its exhausted-iterator check.
    pub fn next_key(&mut self) -> T {
        self.next().expect("NoSuchElementException")
    }

    pub fn to_seq(&mut self) -> Vec<T> {
        let mut result = Vec::with_capacity(self.set.size);
        self.append_to_seq(&mut result);
        result
    }

    pub fn append_to_seq(&mut self, sequence: &mut Vec<T>) {
        while self.has_next {
            sequence.push(self.next_key());
        }
    }
}

impl<T: JavaHash + PartialEq + Clone> Iterator for ObjectSetIterator<'_, T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        // Keep this flag separate: a wrapped deletion can decrement next_index
        // after findNextIndex has already reached the end of the table.
        if !self.has_next {
            return None;
        }
        let key = self.set.key_table[self.next_index as usize]
            .as_ref()
            .unwrap()
            .clone();
        self.current_index = self.next_index;
        self.find_next_index();
        Some(key)
    }
}

fn empty_table<T>(size: usize) -> Vec<Option<T>> {
    std::iter::repeat_with(|| None).take(size).collect()
}

pub(crate) fn table_size(capacity: i32, load_factor: f32) -> usize {
    assert!(capacity >= 0, "capacity must be >= 0: {capacity}");
    let requested = ((capacity as f32 / load_factor).ceil() as i32).max(2);
    let size = crate::arc::math::Mathf::next_power_of_two(requested);
    assert!(
        size <= 1 << 30,
        "The required capacity is too large: {capacity}"
    );
    usize::try_from(size).expect("negative backing array size")
}
