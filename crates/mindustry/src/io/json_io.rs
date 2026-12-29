// Source: core/src/mindustry/io/JsonIO.java
use crate::{
    content::ContentRegistry,
    game::Rules,
    type_::{ItemStack, LiquidStack},
    world::BlockStore,
};
use serde_json::Value;

mod minimal;
pub use minimal::{pretty_print, write_value};

/// Content references need a registry context rather than global numeric serde IDs.
pub trait ContextJson: Sized {
    fn to_json(&self, registry: &ContentRegistry, blocks: &BlockStore) -> Result<Value, String>;
    fn from_json(value: &Value, registry: &ContentRegistry) -> Result<Self, String>;
    fn read_fields(&mut self, value: &Value, registry: &ContentRegistry) -> Result<(), String>;
}
macro_rules! contextual {
    ($($ty:ty),* $(,)?) => { $(impl ContextJson for $ty {
        fn to_json(&self, registry: &ContentRegistry, _blocks: &BlockStore) -> Result<Value, String> { <$ty>::to_json(self, registry) }
        fn from_json(value: &Value, registry: &ContentRegistry) -> Result<Self, String> { <$ty>::from_json(value, registry) }
        fn read_fields(&mut self, fields: &Value, registry: &ContentRegistry) -> Result<(), String> {
            let mut value = <$ty>::to_json(self, registry)?;
            let destination = value.as_object_mut().unwrap();
            for (name, field) in fields.as_object().ok_or("input is not an object")? {
                destination.insert(name.clone(), field.clone());
            }
            *self = <$ty>::from_json(&value, registry)?;
            Ok(())
        }
    })* };
}
contextual!(ItemStack, LiquidStack);
impl ContextJson for Rules {
    fn to_json(&self, registry: &ContentRegistry, blocks: &BlockStore) -> Result<Value, String> {
        Rules::to_json(self, registry, blocks)
    }
    fn from_json(value: &Value, registry: &ContentRegistry) -> Result<Self, String> {
        Rules::from_json(value, registry)
    }
    fn read_fields(&mut self, value: &Value, registry: &ContentRegistry) -> Result<(), String> {
        self.read_json_fields(value, registry)
    }
}

pub fn write<T: ContextJson>(
    value: &T,
    registry: &ContentRegistry,
    blocks: &BlockStore,
) -> Result<String, String> {
    Ok(write_value(&value.to_json(registry, blocks)?))
}
/// MapLocales and SaveMeta.mods have declared String leaf types.
pub fn read_strings<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    let value = super::json_reader::parse_string_values(&text.replace("io.anuke.", ""))
        .map_err(|e| e.to_string())?;
    serde_json::from_value(value).map_err(|e| e.to_string())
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
    _blocks: &BlockStore,
) -> Result<(), String> {
    let fields =
        super::json_reader::parse(&text.replace("io.anuke.", "")).map_err(|e| e.to_string())?;
    base.read_fields(&fields, registry)
}
pub fn copy<T: ContextJson>(
    value: &T,
    registry: &ContentRegistry,
    blocks: &BlockStore,
) -> Result<T, String> {
    read(&write(value, registry, blocks)?, registry)
}
pub fn print(text: &str) -> Result<String, String> {
    let value = super::json_reader::parse_document(text).map_err(|e| e.to_string())?;
    Ok(pretty_print(&value))
}
