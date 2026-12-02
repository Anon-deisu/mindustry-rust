// Source: core/src/mindustry/io/JsonIO.java
use crate::{
    content::ContentRegistry,
    game::Rules,
    type_::{ItemStack, LiquidStack},
};
use serde_json::Value;

/// Content references need a registry context rather than global numeric serde IDs.
pub trait ContextJson: Sized {
    fn to_json(&self, registry: &ContentRegistry) -> Result<Value, String>;
    fn from_json(value: &Value, registry: &ContentRegistry) -> Result<Self, String>;
}
macro_rules! contextual {
    ($($ty:ty),* $(,)?) => { $(impl ContextJson for $ty {
        fn to_json(&self, registry: &ContentRegistry) -> Result<Value, String> { <$ty>::to_json(self, registry) }
        fn from_json(value: &Value, registry: &ContentRegistry) -> Result<Self, String> { <$ty>::from_json(value, registry) }
    })* };
}
contextual!(Rules, ItemStack, LiquidStack);

pub fn write<T: ContextJson>(value: &T, registry: &ContentRegistry) -> Result<String, String> {
    serde_json::to_string(&value.to_json(registry)?).map_err(|e| e.to_string())
}
pub fn read<T: ContextJson>(text: &str, registry: &ContentRegistry) -> Result<T, String> {
    let value =
        super::json_reader::parse(&text.replace("io.anuke.", "")).map_err(|e| e.to_string())?;
    T::from_json(&value, registry)
}
pub fn read_into<T: ContextJson>(
    base: &mut T,
    text: &str,
    registry: &ContentRegistry,
) -> Result<(), String> {
    let fields =
        super::json_reader::parse(&text.replace("io.anuke.", "")).map_err(|e| e.to_string())?;
    let mut value = base.to_json(registry)?;
    let destination = value.as_object_mut().ok_or("base is not an object")?;
    for (name, field) in fields.as_object().ok_or("input is not an object")? {
        destination.insert(name.clone(), field.clone());
    }
    *base = T::from_json(&value, registry)?;
    Ok(())
}
pub fn copy<T: ContextJson>(value: &T, registry: &ContentRegistry) -> Result<T, String> {
    T::from_json(&value.to_json(registry)?, registry)
}
pub fn print(text: &str) -> Result<String, String> {
    serde_json::to_string_pretty(&super::json_reader::parse(text).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}
