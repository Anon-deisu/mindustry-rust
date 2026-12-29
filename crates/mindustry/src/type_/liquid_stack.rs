// Source: core/src/mindustry/type/LiquidStack.java
// Source: core/src/mindustry/io/JsonIO.java
// Source: Arc/arc-core/src/arc/util/serialization/Json.java
use crate::{
    ContentId,
    content::{ContentRegistry, Liquids},
    ctype::ContentType,
    io::json_value::{as_string, float_json, read_float},
};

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
        // Unlike ItemStack, LiquidStack uses Json.writeFields. Arc omits
        // values equal to the serialization constructor's water and +0f.
        let mut fields = serde_json::Map::new();
        if self.liquid != Liquids::WATER {
            let name = registry
                .name(ContentType::Liquid, self.liquid)
                .ok_or_else(|| format!("Unknown liquid ID {}", self.liquid))?;
            fields.insert("liquid".into(), name.into());
        }
        if self.amount.to_bits() != 0 {
            fields.insert("amount".into(), float_json(self.amount));
        }
        Ok(serde_json::Value::Object(fields))
    }
    pub fn from_json(
        value: &serde_json::Value,
        registry: &ContentRegistry,
    ) -> Result<Self, String> {
        let object = value
            .as_object()
            .ok_or("LiquidStack must be a JSON object")?;
        // LiquidStack uses ordinary field deserialization; the Liquid serializer maps unknowns to water.
        let liquid = object
            .get("liquid")
            .map(|value| as_string(value, "LiquidStack.liquid"))
            .transpose()?
            .flatten()
            .as_deref()
            .and_then(|name| registry.id(ContentType::Liquid, name))
            .unwrap_or(Liquids::WATER);
        let amount = match object.get("amount") {
            Some(value) => read_float(value, "LiquidStack.amount")?,
            None => 0.0,
        };
        Ok(Self::new(liquid, amount))
    }
}
