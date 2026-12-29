// Source: core/src/mindustry/world/blocks/Attributes.java
use crate::{arc::util::floating_decimal::float_to_java_string, world::meta::AttributeRegistry};
use serde_json::{Map, Value};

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
        // Java Attributes.check() grows old arrays when a mod adds an
        // Attribute; an untouched old floor therefore reads as zero.
        self.values.get(attribute).copied().unwrap_or(0.0)
    }
    pub fn set(&mut self, attribute: usize, value: f32) {
        if attribute >= self.values.len() {
            self.values.resize(attribute + 1, 0.0);
        }
        self.values[attribute] = value;
    }
    pub fn add(&mut self, other: &Self) {
        if other.values.len() > self.values.len() {
            self.values.resize(other.values.len(), 0.0);
        }
        for (i, value) in self.values.iter_mut().enumerate() {
            *value += other.values.get(i).copied().unwrap_or(0.0);
        }
    }
    pub fn add_scaled(&mut self, other: &Self, scale: f32) {
        if other.values.len() > self.values.len() {
            self.values.resize(other.values.len(), 0.0);
        }
        for (i, value) in self.values.iter_mut().enumerate() {
            *value += other.values.get(i).copied().unwrap_or(0.0) * scale;
        }
    }
    /// Attributes.write traverses Attribute.all in registration order.
    pub fn write_values(&self, attributes: &AttributeRegistry) -> Value {
        let mut values = Map::new();
        for attribute in &attributes.all {
            let value = self.get(attribute.id);
            if value != 0.0 {
                values.insert(attribute.name.clone(), Value::from(value));
            }
        }
        Value::Object(values)
    }
    /// JsonValue.getFloat(name, 0) only visits registered attributes. Other
    /// mods' keys are ignored, regardless of the type of their value.
    pub fn read_values(
        &mut self,
        attributes: &AttributeRegistry,
        data: &Value,
    ) -> Result<(), String> {
        self.resize(attributes.all.len());
        for attribute in &attributes.all {
            let value = data.as_object().and_then(|values| {
                values.iter().find_map(|(key, value)| {
                    key.eq_ignore_ascii_case(&attribute.name).then_some(value)
                })
            });
            self.values[attribute.id] = match value {
                Some(Value::Number(value)) => value
                    .as_i64()
                    .map_or_else(|| value.as_f64().unwrap() as f32, |v| v as f32),
                Some(Value::Bool(true)) => 1.0,
                Some(Value::String(value)) => {
                    let text = value.trim();
                    text.strip_suffix(['f', 'F', 'd', 'D'])
                        .unwrap_or(text)
                        .parse::<f32>()
                        .map_err(|error| format!("Attributes.{}: {error}", attribute.name))?
                }
                _ => 0.0,
            };
        }
        Ok(())
    }
    pub fn describe(&self, names: &[impl AsRef<str>]) -> String {
        let entries = self
            .values
            .iter()
            .enumerate()
            .filter(|(_, value)| **value != 0.0)
            .map(|(id, value)| format!("{}: {}", names[id].as_ref(), float_to_java_string(*value)))
            .collect::<Vec<_>>()
            .join(", ");
        format!("Attributes{{{entries}}}")
    }
}
