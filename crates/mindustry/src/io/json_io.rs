// Source: core/src/mindustry/io/JsonIO.java
use crate::{
    content::ContentRegistry,
    game::Rules,
    type_::{ItemStack, LiquidStack},
    world::BlockStore,
};
use serde_json::Value;

/// Source-owned services consulted by contextual JSON readers. All closures borrow
/// the current application owners at the original read point.
#[derive(Clone, Copy)]
pub struct JsonReadContext<'a> {
    pub building: &'a dyn Fn(crate::TilePosition) -> Option<crate::world::BuildingRef>,
    pub marker_textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'a>,
    pub unit_internal: &'a dyn Fn(&crate::ctype::ContentRef) -> bool,
}

/// Content references need a registry context rather than global numeric serde IDs.
pub trait ContextJson: Sized {
    fn to_json(&self, registry: &ContentRegistry, blocks: &BlockStore, position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition) -> Result<Value, String>;
    fn from_json(value: &Value, registry: &ContentRegistry, read: &crate::io::json_io::JsonReadContext<'_>) -> Result<Self, String>;
    fn read_fields(&mut self, value: &Value, registry: &ContentRegistry, read: &crate::io::json_io::JsonReadContext<'_>) -> Result<(), String>;
}
macro_rules! contextual {
    ($($ty:ty),* $(,)?) => { $(impl ContextJson for $ty {
        fn to_json(&self, registry: &ContentRegistry, _blocks: &BlockStore, _position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition) -> Result<Value, String> { <$ty>::to_json(self, registry) }
        fn from_json(value: &Value, registry: &ContentRegistry, _read: &crate::io::json_io::JsonReadContext<'_>) -> Result<Self, String> { <$ty>::from_json(value, registry) }
        fn read_fields(&mut self, fields: &Value, registry: &ContentRegistry, _read: &crate::io::json_io::JsonReadContext<'_>) -> Result<(), String> {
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
    fn to_json(&self, registry: &ContentRegistry, blocks: &BlockStore, position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition) -> Result<Value, String> {
        Rules::to_json(self, registry, blocks, position)
    }
    fn from_json(value: &Value, registry: &ContentRegistry, read: &crate::io::json_io::JsonReadContext<'_>) -> Result<Self, String> {
        Rules::from_json(value, registry, read)
    }
    fn read_fields(&mut self, value: &Value, registry: &ContentRegistry, read: &crate::io::json_io::JsonReadContext<'_>) -> Result<(), String> {
        self.read_json_fields(value, registry, read)
    }
}

pub fn write<T: ContextJson>(value: &T, registry: &ContentRegistry, blocks: &BlockStore, position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition) -> Result<String, String> {
    serde_json::to_string(&value.to_json(registry, blocks, position)?).map_err(|e| e.to_string())
}
pub fn read<T: ContextJson>(text: &str, registry: &ContentRegistry, read: &crate::io::json_io::JsonReadContext<'_>) -> Result<T, String> {
    let value =
        super::json_reader::parse(&text.replace("io.anuke.", "")).map_err(|e| e.to_string())?;
    T::from_json(&value, registry, read)
}
pub fn read_into<T: ContextJson>(
    base: &mut T,
    text: &str,
    registry: &ContentRegistry,
    _blocks: &BlockStore,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<(), String> {
    let fields =
        super::json_reader::parse(&text.replace("io.anuke.", "")).map_err(|e| e.to_string())?;
    base.read_fields(&fields, registry, read)
}
pub fn copy<T: ContextJson>(value: &T, registry: &ContentRegistry, blocks: &BlockStore, position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition, read: &crate::io::json_io::JsonReadContext<'_>) -> Result<T, String> {
    T::from_json(&value.to_json(registry, blocks, position)?, registry, read)
}
pub fn print(text: &str) -> Result<String, String> {
    serde_json::to_string_pretty(&super::json_reader::parse(text).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}
