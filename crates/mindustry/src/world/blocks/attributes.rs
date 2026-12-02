// Source: core/src/mindustry/world/blocks/Attributes.java
use std::collections::BTreeMap;

/// Per-floor and per-world values indexed by the active Attribute registry.
#[derive(Clone, Debug, PartialEq)]
pub struct Attributes {
    values: Vec<f32>,
}

impl Default for Attributes {
    fn default() -> Self {
        Self::new(7)
    }
}

impl Attributes {
    pub fn new(attribute_count: usize) -> Self {
        Self {
            values: vec![0.0; attribute_count],
        }
    }
    /// Called when the content registry changes, corresponding to Java `check`.
    pub fn resize(&mut self, attribute_count: usize) {
        self.values.resize(attribute_count, 0.0);
    }
    pub fn clear(&mut self) {
        self.values.fill(0.0);
    }
    pub fn get(&self, attribute: usize) -> f32 {
        self.values[attribute]
    }
    pub fn set(&mut self, attribute: usize, value: f32) {
        self.values[attribute] = value;
    }
    pub fn add(&mut self, other: &Self) {
        for (i, value) in self.values.iter_mut().enumerate() {
            *value += other.values[i];
        }
    }
    pub fn add_scaled(&mut self, other: &Self, scale: f32) {
        for (i, value) in self.values.iter_mut().enumerate() {
            *value += other.values[i] * scale;
        }
    }
    /// The serialized names come from Attribute.all, not from numeric IDs.
    pub fn write_values(&mut self, names: &[impl AsRef<str>]) -> BTreeMap<String, f32> {
        self.resize(names.len());
        names
            .iter()
            .enumerate()
            .filter_map(|(id, name)| {
                (self.values[id] != 0.0).then(|| (name.as_ref().to_owned(), self.values[id]))
            })
            .collect()
    }
    pub fn read_values(&mut self, names: &[impl AsRef<str>], values: &BTreeMap<String, f32>) {
        self.resize(names.len());
        for (id, name) in names.iter().enumerate() {
            self.values[id] = values.get(name.as_ref()).copied().unwrap_or(0.0);
        }
    }
    pub fn describe(&self, names: &[impl AsRef<str>]) -> String {
        let entries = self
            .values
            .iter()
            .enumerate()
            .filter(|(_, value)| **value != 0.0)
            .map(|(id, value)| format!("{}: {}", names[id].as_ref(), value))
            .collect::<Vec<_>>()
            .join(", ");
        format!("Attributes{{{entries}}}")
    }
}
