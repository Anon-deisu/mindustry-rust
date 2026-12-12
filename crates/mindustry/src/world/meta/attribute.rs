// Source: core/src/mindustry/world/meta/Attribute.java
use crate::world::blocks::Attributes;
use std::collections::HashMap;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attribute {
    pub id: usize,
    pub name: String,
}
impl Attribute {
    pub const HEAT: usize = 0;
    pub const SPORES: usize = 1;
    pub const WATER: usize = 2;
    pub const OIL: usize = 3;
    pub const LIGHT: usize = 4;
    pub const SAND: usize = 5;
    pub const STEAM: usize = 6;
    pub fn env(&self, attributes: Option<&Attributes>) -> f32 {
        attributes.map_or(0.0, |values| values.get(self.id))
    }
}
#[derive(Clone, Debug)]
pub struct AttributeRegistry {
    pub all: Vec<Attribute>,
    map: HashMap<String, usize>,
}
impl Default for AttributeRegistry {
    fn default() -> Self {
        let mut registry = Self {
            all: Vec::new(),
            map: HashMap::new(),
        };
        for name in ["heat", "spores", "water", "oil", "light", "sand", "steam"] {
            registry.add(name);
        }
        registry
    }
}
impl AttributeRegistry {
    /// ContentParser resolves the exact name before invoking Attribute.add.
    pub(crate) fn get_or_add(&mut self, name: &str) -> &Attribute {
        if let Some(&id) = self.map.get(name) {
            return &self.all[id];
        }
        self.add(name)
    }
    /// Data patches only append. Keep all pre-map entries and their original IDs.
    pub(crate) fn restore_membership(&mut self, count: usize) {
        self.all.truncate(count);
        self.map.clear();
        for entry in &self.all {
            self.map.insert(entry.name.clone(), entry.id);
        }
    }
    pub fn add(&mut self, name: impl Into<String>) -> &Attribute {
        let name = name.into();
        let id = self.all.len();
        self.map.insert(name.clone(), id);
        self.all.push(Attribute { id, name });
        &self.all[id]
    }
    pub fn get(&self, name: &str) -> &Attribute {
        &self.all[self.map[name]]
    }
    pub fn get_or_null(&self, name: &str) -> Option<&Attribute> {
        self.map.get(name).map(|&id| &self.all[id])
    }
    pub fn exists(&self, name: &str) -> bool {
        self.map.contains_key(name)
    }
}
