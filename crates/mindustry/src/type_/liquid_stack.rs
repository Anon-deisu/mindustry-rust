// Source: core/src/mindustry/type/LiquidStack.java
use crate::{ContentId, content::ContentRegistry, ctype::ContentType};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiquidStack {
    pub liquid: ContentId,
    pub amount: f32,
}
impl LiquidStack {
    pub const EMPTY: [Self; 0] = [];
    pub const fn new(liquid: ContentId, amount: f32) -> Self {
        Self { liquid, amount }
    }
    pub fn set(&mut self, liquid: ContentId, amount: f32) -> &mut Self {
        self.liquid = liquid;
        self.amount = amount;
        self
    }
    pub fn copy(&self) -> Self {
        *self
    }
    pub fn compare_to(&self, other: &Self) -> std::cmp::Ordering {
        self.liquid.cmp(&other.liquid)
    }
    pub fn mult(stacks: &[Self], amount: f32) -> Vec<Self> {
        stacks
            .iter()
            .map(|s| Self::new(s.liquid, s.amount * amount))
            .collect()
    }
    pub fn with(items: &[(ContentId, f32)]) -> Vec<Self> {
        items
            .iter()
            .map(|&(liquid, amount)| Self::new(liquid, amount))
            .collect()
    }
    pub fn list(items: &[(ContentId, f32)]) -> Vec<Self> {
        Self::with(items)
    }
    pub fn to_json(&self, registry: &ContentRegistry) -> Result<serde_json::Value, String> {
        let name = registry
            .name(ContentType::Liquid, self.liquid)
            .ok_or_else(|| format!("Unknown liquid ID {}", self.liquid))?;
        Ok(serde_json::json!({ "liquid": name, "amount": self.amount }))
    }
    pub fn from_json(
        value: &serde_json::Value,
        registry: &ContentRegistry,
    ) -> Result<Self, String> {
        let object = value
            .as_object()
            .ok_or("LiquidStack must be a JSON object")?;
        // LiquidStack uses ordinary field deserialization; the Liquid serializer maps unknowns to water.
        let name = match object.get("liquid") {
            None | Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::String(name)) => Some(name.clone()),
            Some(serde_json::Value::Bool(value)) => Some(value.to_string()),
            Some(serde_json::Value::Number(value)) => Some(value.to_string()),
            _ => return Err("LiquidStack.liquid cannot be an object or array".into()),
        };
        let liquid = name
            .as_deref()
            .and_then(|name| registry.id(ContentType::Liquid, name))
            .unwrap_or(crate::content::Liquids::WATER);
        let amount = match object.get("amount") {
            Some(value) => value
                .as_f64()
                .ok_or("LiquidStack.amount must be a number")? as f32,
            None => 0.0,
        };
        Ok(Self::new(liquid, amount))
    }
}
