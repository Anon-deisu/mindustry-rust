// Source: core/src/mindustry/world/meta/Attribute.java
use crate::world::blocks::Attributes;
use std::collections::HashMap;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attribute {
    pub id: usize,
    pub name: String,
}
impl std::fmt::Display for Attribute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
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
    pub fn add(&mut self, name: impl Into<String>) -> &Attribute {
        let name = name.into();
        let id = self.all.len();
        self.map.insert(name.clone(), id);
        self.all.push(Attribute { id, name });
        &self.all[id]
    }
    pub fn get(&self, name: &str) -> &Attribute {
        self.get_or_null(name)
            .unwrap_or_else(|| panic!("Unknown Attribute type: {name}"))
    }
    pub fn get_or_null(&self, name: &str) -> Option<&Attribute> {
        self.map.get(name).map(|&id| &self.all[id])
    }
    pub fn exists(&self, name: &str) -> bool {
        self.map.contains_key(name)
    }
}
