// Source: Arc/arc-core/src/arc/struct/IntMap.java
// Source: Arc/arc-core/src/arc/struct/LongMap.java
// Source: Arc/arc-core/src/arc/struct/IntSet.java
// Original author: Nathan Sweet.
//! Arc's integer-key table. Iteration yields key zero first, then backing slots.
//! Values are moved during rehash/removal; canonical game objects are not cloned.
use std::ops::{Index, IndexMut};

pub type IntMap<V> = IntegerMap<i32, V>;
pub type LongMap<V> = IntegerMap<i64, V>;
pub type IntSet = IntMap<()>;

/// IntMap and LongMap have identical probing and traversal, but LongMap
/// folds the high bits into the key before Fibonacci placement.
pub trait IntegerKey: Eq + Copy + 'static {
    const ZERO: &'static Self;
    fn placement_key(self) -> u64;
}
impl IntegerKey for i32 {
    const ZERO: &'static Self = &0;
    fn placement_key(self) -> u64 {
        self as i64 as u64
    }
}
impl IntegerKey for i64 {
    const ZERO: &'static Self = &0;
    fn placement_key(self) -> u64 {
        (self as u64) ^ ((self as u64) >> 32)
    }
}

#[derive(Clone, Debug)]
pub struct IntegerMap<K, V> {
    keys: Vec<K>,
    values: Vec<Option<V>>,
    zero: Option<V>,
    size: usize,
    load_factor: f32,
    threshold: usize,
    mask: usize,
    shift: u32,
}

impl<K: IntegerKey, V> Default for IntegerMap<K, V> {
    fn default() -> Self {
        Self::with_capacity_and_load_factor(51, 0.8)
    }
}
impl<K: IntegerKey, V> IntegerMap<K, V> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_capacity(initial_capacity: i32) -> Self {
        Self::with_capacity_and_load_factor(initial_capacity, 0.8)
    }
    pub fn with_capacity_and_load_factor(initial_capacity: i32, load_factor: f32) -> Self {
        if load_factor <= 0.0 || load_factor >= 1.0 {
            panic!("loadFactor must be > 0 and < 1: {load_factor}");
        }
        let size = table_size(initial_capacity, load_factor);
        Self {
            keys: vec![*K::ZERO; size],
            values: empty_values(size),
            zero: None,
            size: 0,
            load_factor,
            threshold: (size as f32 * load_factor) as usize,
            mask: size - 1,
            shift: ((size - 1) as u64).leading_zeros(),
        }
    }
    fn place(&self, key: K) -> usize {
        (key.placement_key().wrapping_mul(0x9e3779b97f4a7c15) >> self.shift) as usize
    }
    fn locate(&self, key: K) -> Result<usize, usize> {
        let mut index = self.place(key);
        loop {
            let other = self.keys[index];
            if other == *K::ZERO {
                return Err(index);
            }
            if other == key {
                return Ok(index);
            }
            index = (index + 1) & self.mask;
        }
    }
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if key == *K::ZERO {
            let previous = self.zero.replace(value);
            if previous.is_none() {
                self.size += 1;
            }
            return previous;
        }
        match self.locate(key) {
            Ok(index) => self.values[index].replace(value),
            Err(index) => {
                self.keys[index] = key;
                self.values[index] = Some(value);
                self.size += 1;
                if self.size >= self.threshold {
                    self.resize(self.keys.len() << 1);
                }
                None
            }
        }
    }
    pub fn get(&self, key: &K) -> Option<&V> {
        if key == K::ZERO {
            return self.zero.as_ref();
        }
        self.locate(*key)
            .ok()
            .and_then(|index| self.values[index].as_ref())
    }
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        if key == K::ZERO {
            return self.zero.as_mut();
        }
        let index = self.locate(*key).ok()?;
        self.values[index].as_mut()
    }
    pub fn contains_key(&self, key: &K) -> bool {
        if key == K::ZERO {
            self.zero.is_some()
        } else {
            self.locate(*key).is_ok()
        }
    }
    pub fn remove(&mut self, key: &K) -> Option<V> {
        if key == K::ZERO {
            let value = self.zero.take()?;
            self.size -= 1;
            return Some(value);
        }
        let mut index = self.locate(*key).ok()?;
        let value = self.values[index].take();
        let mut next = (index + 1) & self.mask;
        while self.keys[next] != *K::ZERO {
            let placement = self.place(self.keys[next]);
            if (next.wrapping_sub(placement) & self.mask)
                > (index.wrapping_sub(placement) & self.mask)
            {
                self.keys[index] = self.keys[next];
                self.values[index] = self.values[next].take();
                index = next;
            }
            next = (next + 1) & self.mask;
        }
        self.keys[index] = *K::ZERO;
        self.values[index] = None;
        self.size -= 1;
        value
    }
    pub fn len(&self) -> usize {
        self.size
    }
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }
    pub fn clear(&mut self) {
        if self.size == 0 {
            return;
        }
        self.size = 0;
        self.keys.fill(*K::ZERO);
        self.values.iter_mut().for_each(|value| *value = None);
        self.zero = None;
    }
    pub fn clear_with_capacity(&mut self, maximum_capacity: i32) {
        let size = table_size(maximum_capacity, self.load_factor);
        if self.keys.len() <= size {
            self.clear();
            return;
        }
        self.size = 0;
        self.zero = None;
        self.resize(size);
    }
    pub fn shrink(&mut self, maximum_capacity: i32) {
        assert!(
            maximum_capacity >= 0,
            "maximumCapacity must be >= 0: {maximum_capacity}"
        );
        let size = table_size(maximum_capacity.max(self.size as i32), self.load_factor);
        if self.keys.len() > size {
            self.resize(size);
        }
    }
    pub fn ensure_capacity(&mut self, additional_capacity: i32) {
        let size = table_size(
            (self.size as i32).wrapping_add(additional_capacity),
            self.load_factor,
        );
        if self.keys.len() < size {
            self.resize(size);
        }
    }
    fn resize(&mut self, size: usize) {
        self.threshold = (size as f32 * self.load_factor) as usize;
        self.mask = size - 1;
        self.shift = (self.mask as u64).leading_zeros();
        let old_keys = std::mem::replace(&mut self.keys, vec![*K::ZERO; size]);
        let old_values = std::mem::replace(&mut self.values, empty_values(size));
        if self.size > 0 {
            for (key, value) in old_keys.into_iter().zip(old_values) {
                if key != *K::ZERO {
                    let index = self.locate(key).unwrap_err();
                    self.keys[index] = key;
                    self.values[index] = value;
                }
            }
        }
    }
    pub fn iter(&self) -> Entries<'_, V, K> {
        Entries {
            map: self,
            index: 0,
            zero_pending: true,
        }
    }
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.iter().map(|(key, _)| key)
    }
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, value)| value)
    }
    /// eachValue visits the zero slot first, then occupied slots in reverse.
    pub fn each_value(&self, mut consumer: impl FnMut(&V)) {
        if let Some(value) = &self.zero {
            consumer(value);
        }
        for value in self.values.iter().rev().flatten() {
            consumer(value);
        }
    }
    pub fn iter_mut<'a>(&'a mut self) -> impl Iterator<Item = (&'a K, &'a mut V)> {
        let zero: &'a K = K::ZERO;
        self.zero.iter_mut().map(move |value| (zero, value)).chain(
            self.keys
                .iter()
                .zip(self.values.iter_mut())
                .filter_map(|(key, value)| value.as_mut().map(|value| (key, value))),
        )
    }
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.iter_mut().map(|(_, value)| value)
    }
    pub fn find_key(&self, mut matches: impl FnMut(&V) -> bool) -> Option<K> {
        if self.zero.as_ref().is_some_and(&mut matches) {
            return Some(*K::ZERO);
        }
        self.keys
            .iter()
            .zip(&self.values)
            .rev()
            .find_map(|(&key, value)| value.as_ref().filter(|value| matches(value)).map(|_| key))
    }
}
impl IntegerMap<i32, ()> {
    pub fn add(&mut self, key: i32) -> bool {
        self.insert(key, ()).is_none()
    }
}
impl<K: IntegerKey, V> Index<&K> for IntegerMap<K, V> {
    type Output = V;
    fn index(&self, key: &K) -> &V {
        self.get(key).unwrap()
    }
}
impl<K: IntegerKey, V> IndexMut<&K> for IntegerMap<K, V> {
    fn index_mut(&mut self, key: &K) -> &mut V {
        self.get_mut(key).unwrap()
    }
}
impl<'a, K: IntegerKey, V> IntoIterator for &'a IntegerMap<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = Entries<'a, V, K>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
pub struct Entries<'a, V, K = i32> {
    map: &'a IntegerMap<K, V>,
    index: usize,
    zero_pending: bool,
}
impl<'a, K: IntegerKey, V> Iterator for Entries<'a, V, K> {
    type Item = (&'a K, &'a V);
    fn next(&mut self) -> Option<Self::Item> {
        if self.zero_pending {
            self.zero_pending = false;
            if let Some(value) = &self.map.zero {
                return Some((K::ZERO, value));
            }
        }
        while self.index < self.map.keys.len() {
            let index = self.index;
            self.index += 1;
            if self.map.keys[index] != *K::ZERO {
                return Some((
                    &self.map.keys[index],
                    self.map.values[index].as_ref().unwrap(),
                ));
            }
        }
        None
    }
}
fn empty_values<V>(size: usize) -> Vec<Option<V>> {
    std::iter::repeat_with(|| None).take(size).collect()
}
fn table_size(capacity: i32, load_factor: f32) -> usize {
    assert!(capacity >= 0, "capacity must be >= 0: {capacity}");
    let requested = ((capacity as f32 / load_factor).ceil() as i32).max(2);
    let size = crate::arc::math::Mathf::next_power_of_two(requested);
    assert!(
        size <= 1 << 30,
        "The required capacity is too large: {capacity}"
    );
    usize::try_from(size).unwrap()
}
