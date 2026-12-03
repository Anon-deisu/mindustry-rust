// Source: Arc/arc-core/src/arc/struct/IntFloatMap.java
// Source: Arc/arc-core/src/arc/struct/ObjectSet.java (tableSize)
//! Arc's Fibonacci-hashed, linear-probing integer/float map. Bucket order is
//! observable: entries visit key zero first, then occupied buckets ascending.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub key: i32,
    pub value: f32,
}

#[derive(Clone, Debug)]
pub struct IntFloatMap {
    pub size: usize,
    key_table: Vec<i32>,
    value_table: Vec<f32>,
    zero_value: f32,
    has_zero_value: bool,
    load_factor: f32,
    threshold: usize,
    shift: u32,
    mask: usize,
}

impl Default for IntFloatMap {
    fn default() -> Self {
        Self::new()
    }
}

impl IntFloatMap {
    pub fn new() -> Self {
        Self::with_load_factor(51, 0.8)
    }

    pub fn with_capacity(initial_capacity: i32) -> Self {
        Self::with_load_factor(initial_capacity, 0.8)
    }

    pub fn with_load_factor(initial_capacity: i32, load_factor: f32) -> Self {
        assert!(
            !(load_factor <= 0.0 || load_factor >= 1.0),
            "loadFactor must be > 0 and < 1: {load_factor}"
        );
        let table_size = table_size(initial_capacity, load_factor);
        Self {
            size: 0,
            key_table: vec![0; table_size],
            value_table: vec![0.0; table_size],
            zero_value: 0.0,
            has_zero_value: false,
            load_factor,
            threshold: (table_size as f32 * load_factor) as usize,
            shift: ((table_size - 1) as u64).leading_zeros(),
            mask: table_size - 1,
        }
    }

    pub fn table_capacity(&self) -> usize {
        self.key_table.len()
    }

    fn place(&self, key: i32) -> usize {
        // Java widens the signed int before the wrapping long multiplication.
        ((key as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> self.shift) as usize
    }

    fn locate_key(&self, key: i32) -> Result<usize, usize> {
        let mut index = self.place(key);
        loop {
            let other = self.key_table[index];
            if other == 0 {
                return Err(index);
            }
            if other == key {
                return Ok(index);
            }
            index = (index + 1) & self.mask;
        }
    }

    pub fn put(&mut self, key: i32, value: f32) {
        self.put_with_default(key, value, 0.0);
    }

    pub fn put_with_default(&mut self, key: i32, value: f32, default: f32) -> f32 {
        if key == 0 {
            let old = self.zero_value;
            self.zero_value = value;
            if !self.has_zero_value {
                self.has_zero_value = true;
                self.size += 1;
                return default;
            }
            return old;
        }
        match self.locate_key(key) {
            Ok(index) => std::mem::replace(&mut self.value_table[index], value),
            Err(index) => {
                self.insert_at(index, key, value);
                default
            }
        }
    }

    pub fn put_missing(&mut self, key: i32, value: f32) {
        self.put_missing_with_default(key, value, 0.0);
    }

    pub fn put_missing_with_default(&mut self, key: i32, value: f32, default: f32) -> f32 {
        if key == 0 {
            if !self.has_zero_value {
                self.zero_value = value;
                self.has_zero_value = true;
                self.size += 1;
                return default;
            }
            return self.zero_value;
        }
        match self.locate_key(key) {
            Ok(index) => self.value_table[index],
            Err(index) => {
                self.insert_at(index, key, value);
                default
            }
        }
    }

    fn insert_at(&mut self, index: usize, key: i32, value: f32) {
        self.key_table[index] = key;
        self.value_table[index] = value;
        self.size += 1;
        if self.size >= self.threshold {
            self.resize(self.key_table.len() << 1);
        }
    }

    pub fn put_all(&mut self, other: &Self) {
        self.ensure_capacity(other.size as i32);
        if other.has_zero_value {
            self.put(0, other.zero_value);
        }
        for (index, &key) in other.key_table.iter().enumerate() {
            if key != 0 {
                self.put(key, other.value_table[index]);
            }
        }
    }

    pub fn get(&self, key: i32) -> f32 {
        self.get_or(key, 0.0)
    }

    pub fn get_or(&self, key: i32, default: f32) -> f32 {
        if key == 0 {
            return if self.has_zero_value {
                self.zero_value
            } else {
                default
            };
        }
        match self.locate_key(key) {
            Ok(index) => self.value_table[index],
            Err(_) => default,
        }
    }

    pub fn increment(&mut self, key: i32) -> f32 {
        self.increment_from(key, 0.0, 1.0)
    }

    pub fn increment_by(&mut self, key: i32, increment: f32) -> f32 {
        self.increment_from(key, 0.0, increment)
    }

    pub fn increment_from(&mut self, key: i32, default: f32, increment: f32) -> f32 {
        if key == 0 {
            if !self.has_zero_value {
                self.has_zero_value = true;
                self.zero_value = default + increment;
                self.size += 1;
                return default;
            }
            let old = self.zero_value;
            self.zero_value += increment;
            return old;
        }
        match self.locate_key(key) {
            Ok(index) => {
                let old = self.value_table[index];
                self.value_table[index] += increment;
                old
            }
            Err(index) => {
                self.insert_at(index, key, default + increment);
                default
            }
        }
    }

    pub fn remove(&mut self, key: i32, default: f32) -> f32 {
        if key == 0 {
            if !self.has_zero_value {
                return default;
            }
            self.has_zero_value = false;
            self.size -= 1;
            return self.zero_value;
        }
        let Ok(index) = self.locate_key(key) else {
            return default;
        };
        let old = self.value_table[index];
        self.remove_index(index);
        self.size -= 1;
        old
    }

    fn remove_index(&mut self, mut index: usize) -> usize {
        let mut next = (index + 1) & self.mask;
        while self.key_table[next] != 0 {
            let key = self.key_table[next];
            let placement = self.place(key);
            if (next.wrapping_sub(placement) & self.mask)
                > (index.wrapping_sub(placement) & self.mask)
            {
                self.key_table[index] = key;
                self.value_table[index] = self.value_table[next];
                index = next;
            }
            next = (next + 1) & self.mask;
        }
        self.key_table[index] = 0;
        index
    }

    pub fn not_empty(&self) -> bool {
        self.size > 0
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    pub fn shrink(&mut self, maximum_capacity: i32) {
        assert!(
            maximum_capacity >= 0,
            "maximumCapacity must be >= 0: {maximum_capacity}"
        );
        let capacity = maximum_capacity.max(self.size as i32);
        let table_size = table_size(capacity, self.load_factor);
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
        self.has_zero_value = false;
        self.resize(table_size);
    }

    pub fn clear(&mut self) {
        if self.size == 0 {
            return;
        }
        self.key_table.fill(0);
        self.size = 0;
        self.has_zero_value = false;
    }

    pub fn contains_key(&self, key: i32) -> bool {
        if key == 0 {
            self.has_zero_value
        } else {
            self.locate_key(key).is_ok()
        }
    }

    pub fn contains_value(&self, value: f32) -> bool {
        self.find_value(|other| other == value).is_some()
    }

    pub fn contains_value_epsilon(&self, value: f32, epsilon: f32) -> bool {
        self.find_value(|other| (other - value).abs() <= epsilon)
            .is_some()
    }

    pub fn find_key(&self, value: f32, not_found: i32) -> i32 {
        match self.find_value(|other| other == value) {
            Some(key) => key,
            None => not_found,
        }
    }

    pub fn find_key_epsilon(&self, value: f32, epsilon: f32, not_found: i32) -> i32 {
        match self.find_value(|other| (other - value).abs() <= epsilon) {
            Some(key) => key,
            None => not_found,
        }
    }

    fn find_value(&self, matches: impl Fn(f32) -> bool) -> Option<i32> {
        if self.has_zero_value && matches(self.zero_value) {
            return Some(0);
        }
        for index in (0..self.key_table.len()).rev() {
            if self.key_table[index] != 0 && matches(self.value_table[index]) {
                return Some(self.key_table[index]);
            }
        }
        None
    }

    pub fn ensure_capacity(&mut self, additional_capacity: i32) {
        let capacity = (self.size as i32).wrapping_add(additional_capacity);
        let table_size = table_size(capacity, self.load_factor);
        if self.key_table.len() < table_size {
            self.resize(table_size);
        }
    }

    fn resize(&mut self, new_size: usize) {
        self.threshold = (new_size as f32 * self.load_factor) as usize;
        self.mask = new_size - 1;
        self.shift = (self.mask as u64).leading_zeros();
        let keys = std::mem::replace(&mut self.key_table, vec![0; new_size]);
        let values = std::mem::replace(&mut self.value_table, vec![0.0; new_size]);
        if self.size > 0 {
            for (old_index, key) in keys.into_iter().enumerate() {
                if key == 0 {
                    continue;
                }
                let mut index = self.place(key);
                while self.key_table[index] != 0 {
                    index = (index + 1) & self.mask;
                }
                self.key_table[index] = key;
                self.value_table[index] = values[old_index];
            }
        }
    }

    pub fn hash_code(&self) -> i32 {
        let mut hash = self.size as i32;
        if self.has_zero_value {
            hash = hash.wrapping_add(self.zero_value.to_bits() as i32);
        }
        for (index, &key) in self.key_table.iter().enumerate() {
            if key != 0 {
                hash = hash.wrapping_add(
                    key.wrapping_mul(31)
                        .wrapping_add(self.value_table[index].to_bits() as i32),
                );
            }
        }
        hash
    }

    pub fn entries(&self) -> Entries<'_> {
        Entries {
            map: self,
            next_index: -1,
        }
    }

    pub fn keys(&self) -> impl Iterator<Item = i32> + '_ {
        self.entries().map(|entry| entry.key)
    }

    pub fn values(&self) -> impl Iterator<Item = f32> + '_ {
        self.entries().map(|entry| entry.value)
    }

    pub fn entries_mut(&mut self) -> EntriesMut<'_> {
        let mut iterator = EntriesMut {
            map: self,
            current_index: -2,
            next_index: -1,
            has_next: true,
        };
        if !iterator.map.has_zero_value {
            iterator.find_next_index();
        }
        iterator
    }
}

impl PartialEq for IntFloatMap {
    fn eq(&self, other: &Self) -> bool {
        if std::ptr::eq(self, other) {
            return true;
        }
        if self.size != other.size || self.has_zero_value != other.has_zero_value {
            return false;
        }
        if self.has_zero_value && self.zero_value != other.zero_value {
            return false;
        }
        self.entries()
            .all(|entry| other.contains_key(entry.key) && other.get(entry.key) == entry.value)
    }
}

pub struct Entries<'a> {
    map: &'a IntFloatMap,
    next_index: isize,
}

impl Iterator for Entries<'_> {
    type Item = Entry;
    fn next(&mut self) -> Option<Entry> {
        if self.next_index == -1 {
            self.next_index = 0;
            if self.map.has_zero_value {
                return Some(Entry {
                    key: 0,
                    value: self.map.zero_value,
                });
            }
        }
        while (self.next_index as usize) < self.map.key_table.len() {
            let index = self.next_index as usize;
            self.next_index += 1;
            let key = self.map.key_table[index];
            if key != 0 {
                return Some(Entry {
                    key,
                    value: self.map.value_table[index],
                });
            }
        }
        None
    }
}

/// Mutable Arc iterator with its original backward-shift removal cursor fixup.
pub struct EntriesMut<'a> {
    map: &'a mut IntFloatMap,
    current_index: isize,
    next_index: isize,
    has_next: bool,
}

impl EntriesMut<'_> {
    fn find_next_index(&mut self) {
        self.next_index += 1;
        while (self.next_index as usize) < self.map.key_table.len()
            && self.map.key_table[self.next_index as usize] == 0
        {
            self.next_index += 1;
        }
        self.has_next = (self.next_index as usize) < self.map.key_table.len();
    }

    pub fn remove(&mut self) {
        if self.current_index == -1 && self.map.has_zero_value {
            self.map.has_zero_value = false;
        } else {
            assert!(
                self.current_index >= 0,
                "next must be called before remove."
            );
            let final_index = self.map.remove_index(self.current_index as usize);
            if final_index != self.current_index as usize {
                self.next_index -= 1;
            }
        }
        self.current_index = -2;
        self.map.size -= 1;
    }
}

impl Iterator for EntriesMut<'_> {
    type Item = Entry;
    fn next(&mut self) -> Option<Entry> {
        if !self.has_next {
            return None;
        }
        let entry = if self.next_index == -1 {
            Entry {
                key: 0,
                value: self.map.zero_value,
            }
        } else {
            let index = self.next_index as usize;
            Entry {
                key: self.map.key_table[index],
                value: self.map.value_table[index],
            }
        };
        self.current_index = self.next_index;
        self.find_next_index();
        Some(entry)
    }
}

fn table_size(capacity: i32, load_factor: f32) -> usize {
    assert!(capacity >= 0, "capacity must be >= 0: {capacity}");
    let requested = ((capacity as f32 / load_factor).ceil() as i32).max(2);
    let mut size = requested.wrapping_sub(1);
    size |= size >> 1;
    size |= size >> 2;
    size |= size >> 4;
    size |= size >> 8;
    size |= size >> 16;
    size = size.wrapping_add(1);
    assert!(
        size <= 1 << 30,
        "The required capacity is too large: {capacity}"
    );
    // A negative result has the same invalid-array-size failure as Java.
    usize::try_from(size).expect("negative backing array size")
}
