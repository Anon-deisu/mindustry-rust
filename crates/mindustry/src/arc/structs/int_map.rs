// Source: Arc/arc-core/src/arc/struct/IntMap.java
// Original author: Nathan Sweet.
//! Arc's integer-key table. Iteration yields key zero first, then backing slots.
//! Values are moved during rehash/removal; canonical game objects are not cloned.
use std::ops::{Index, IndexMut};

#[derive(Clone, Debug)]
pub struct IntMap<V> {
    keys: Vec<i32>,
    values: Vec<Option<V>>,
    zero: Option<V>,
    size: usize,
    load_factor: f32,
    threshold: usize,
    mask: usize,
    shift: u32,
}

impl<V> Default for IntMap<V> {
    fn default() -> Self {
        Self::with_capacity_and_load_factor(51, 0.8)
    }
}
impl<V> IntMap<V> {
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
            keys: vec![0; size],
            values: empty_values(size),
            zero: None,
            size: 0,
            load_factor,
            threshold: (size as f32 * load_factor) as usize,
            mask: size - 1,
            shift: ((size - 1) as u64).leading_zeros(),
        }
    }
    fn place(&self, key: i32) -> usize {
        ((key as i64 as u64).wrapping_mul(0x9e3779b97f4a7c15) >> self.shift) as usize
    }
    fn locate(&self, key: i32) -> Result<usize, usize> {
        let mut index = self.place(key);
        loop {
            let other = self.keys[index];
            if other == 0 {
                return Err(index);
            }
            if other == key {
                return Ok(index);
            }
            index = (index + 1) & self.mask;
        }
    }
    pub fn insert(&mut self, key: i32, value: V) -> Option<V> {
        if key == 0 {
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
    pub fn get(&self, key: &i32) -> Option<&V> {
        if *key == 0 {
            return self.zero.as_ref();
        }
        self.locate(*key)
            .ok()
            .and_then(|index| self.values[index].as_ref())
    }
    pub fn get_mut(&mut self, key: &i32) -> Option<&mut V> {
        if *key == 0 {
            return self.zero.as_mut();
        }
        let index = self.locate(*key).ok()?;
        self.values[index].as_mut()
    }
    pub fn contains_key(&self, key: &i32) -> bool {
        if *key == 0 {
            self.zero.is_some()
        } else {
            self.locate(*key).is_ok()
        }
    }
    pub fn remove(&mut self, key: &i32) -> Option<V> {
        if *key == 0 {
            let value = self.zero.take()?;
            self.size -= 1;
            return Some(value);
        }
        let mut index = self.locate(*key).ok()?;
        let value = self.values[index].take();
        let mut next = (index + 1) & self.mask;
        while self.keys[next] != 0 {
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
        self.keys[index] = 0;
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
        self.keys.fill(0);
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
        let old_keys = std::mem::replace(&mut self.keys, vec![0; size]);
        let old_values = std::mem::replace(&mut self.values, empty_values(size));
        if self.size > 0 {
            for (key, value) in old_keys.into_iter().zip(old_values) {
                if key != 0 {
                    let index = self.locate(key).unwrap_err();
                    self.keys[index] = key;
                    self.values[index] = value;
                }
            }
        }
    }
    pub fn iter(&self) -> Entries<'_, V> {
        Entries {
            map: self,
            index: 0,
            zero_pending: true,
        }
    }
    pub fn keys(&self) -> impl Iterator<Item = &i32> {
        self.iter().map(|(key, _)| key)
    }
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, value)| value)
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&i32, &mut V)> {
        self.zero.iter_mut().map(|value| (&0, value)).chain(
            self.keys
                .iter()
                .zip(self.values.iter_mut())
                .filter_map(|(key, value)| value.as_mut().map(|value| (key, value))),
        )
    }
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.iter_mut().map(|(_, value)| value)
    }
    pub fn find_key(&self, mut matches: impl FnMut(&V) -> bool) -> Option<i32> {
        if self.zero.as_ref().is_some_and(&mut matches) {
            return Some(0);
        }
        self.keys
            .iter()
            .zip(&self.values)
            .rev()
            .find_map(|(&key, value)| value.as_ref().filter(|value| matches(value)).map(|_| key))
    }
}
impl<V> Index<&i32> for IntMap<V> {
    type Output = V;
    fn index(&self, key: &i32) -> &V {
        self.get(key).unwrap()
    }
}
impl<V> IndexMut<&i32> for IntMap<V> {
    fn index_mut(&mut self, key: &i32) -> &mut V {
        self.get_mut(key).unwrap()
    }
}
impl<'a, V> IntoIterator for &'a IntMap<V> {
    type Item = (&'a i32, &'a V);
    type IntoIter = Entries<'a, V>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
pub struct Entries<'a, V> {
    map: &'a IntMap<V>,
    index: usize,
    zero_pending: bool,
}
impl<'a, V> Iterator for Entries<'a, V> {
    type Item = (&'a i32, &'a V);
    fn next(&mut self) -> Option<Self::Item> {
        if self.zero_pending {
            self.zero_pending = false;
            if let Some(value) = &self.map.zero {
                return Some((&0, value));
            }
        }
        while self.index < self.map.keys.len() {
            let index = self.index;
            self.index += 1;
            if self.map.keys[index] != 0 {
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
