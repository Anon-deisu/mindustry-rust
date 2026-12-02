// Source: core/src/mindustry/type/ItemStack.java
use crate::{ContentId, content::ContentRegistry, ctype::ContentType};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct ItemStack {
    pub item: ContentId,
    pub amount: i32,
}
impl ItemStack {
    pub const EMPTY: [Self; 0] = [];
    pub const fn new(item: ContentId, amount: i32) -> Self {
        Self { item, amount }
    }
    pub fn set(&mut self, item: ContentId, amount: i32) -> &mut Self {
        self.item = item;
        self.amount = amount;
        self
    }
    pub fn copy(&self) -> Self {
        *self
    }
    pub fn compare_to(&self, other: &Self) -> std::cmp::Ordering {
        self.item.cmp(&other.item)
    }
    pub fn mult(stacks: &[Self], amount: f32) -> Vec<Self> {
        stacks
            .iter()
            .map(|stack| {
                Self::new(
                    stack.item,
                    crate::arc::math::Mathf::round(stack.amount as f32 * amount),
                )
            })
            .collect()
    }
    pub fn with(items: &[(ContentId, i32)]) -> Vec<Self> {
        items
            .iter()
            .map(|&(item, amount)| Self::new(item, amount))
            .collect()
    }
    pub fn list(items: &[(ContentId, i32)]) -> Vec<Self> {
        Self::with(items)
    }
    pub fn copy_all(stacks: &[Self]) -> Vec<Self> {
        stacks.to_vec()
    }

    /// Java JSON stores the content name, not the runtime ID.
    pub fn to_json(&self, registry: &ContentRegistry) -> Result<serde_json::Value, String> {
        let name = registry
            .name(ContentType::Item, self.item)
            .ok_or_else(|| format!("Unknown item ID {}", self.item))?;
        Ok(serde_json::json!({ "item": name, "amount": self.amount }))
    }
    pub fn from_json(
        value: &serde_json::Value,
        registry: &ContentRegistry,
    ) -> Result<Self, String> {
        let object = value.as_object().ok_or("ItemStack must be a JSON object")?;
        // JsonIO's Item serializer maps null/unknown content to copper.
        let name = match object.get("item").ok_or("ItemStack.item is missing")? {
            serde_json::Value::Null => None,
            serde_json::Value::String(name) => Some(name.clone()),
            serde_json::Value::Bool(value) => Some(value.to_string()),
            serde_json::Value::Number(value) => Some(value.to_string()),
            _ => return Err("ItemStack.item cannot be an object or array".into()),
        };
        let item = name
            .as_deref()
            .and_then(|name| registry.id(ContentType::Item, name))
            .unwrap_or(crate::content::Items::COPPER);
        let amount = match object.get("amount").ok_or("ItemStack.amount is missing")? {
            serde_json::Value::String(value) => {
                value.parse::<i32>().map_err(|error| error.to_string())?
            }
            serde_json::Value::Bool(value) => i32::from(*value),
            serde_json::Value::Number(value) => {
                if let Some(value) = value.as_i64() {
                    value as i32
                } else {
                    value.as_f64().unwrap() as i32
                }
            }
            _ => return Err("ItemStack.amount must be an integer-compatible value".into()),
        };
        Ok(Self::new(item, amount))
    }
}
