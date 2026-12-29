// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/mod/{ContentParser,DataPatcher}.java
// Source: arc-core/src/arc/struct/EnumSet.java
use super::{
    block_content_fields::{assign_cache_layer, flag, group, visibility},
    patch_fields::{Field, array, index, integer, string},
};
use crate::{
    content::ContentRegistry,
    graphics::building_cache_layer::BuildingCacheLayer,
    io::json_reader::Jval,
    type_::Category,
    world::{
        Block,
        block::BlockFlagIndices,
        meta::{BlockFlag, BlockGroup, BuildVisibility},
    },
};

pub(crate) enum FlagField {
    Set,
    Size,
    Array,
    Entry(usize),
}

pub(crate) enum MetaField<'a> {
    Keybind(&'a mut Option<crate::input::Binding>),
    LastBridge(&'a mut Option<crate::world::BuildingRef>),
    CacheLayer(&'a mut i32),
    BuildingLayer(&'a mut BuildingCacheLayer),
    Category(&'a mut Category),
    Group(&'a mut BlockGroup),
    Visibility(&'a mut BuildVisibility),
    Flags(&'a mut Block, FlagField),
}

#[derive(Clone)]
pub(crate) enum MetaSnapshot {
    Keybind(Option<crate::input::Binding>),
    LastBridge(Option<crate::world::BuildingRef>),
    CacheLayer(i32),
    BuildingLayer(BuildingCacheLayer),
    Category(Category),
    Group(BlockGroup),
    Visibility(BuildVisibility),
    Flags(Option<Box<BlockFlagIndices>>),
}

fn read_flags(values: &[Jval]) -> Result<Vec<BlockFlag>, String> {
    values.iter().map(|v| flag(&string(v)?)).collect()
}

// EnumSet.of creates its private membership mask once. Editing size or
// replacing array does not change that mask, nor does it change the other
// public field. Keep the original Block.flags for contains() callers.
fn indices(block: &mut Block) -> &mut BlockFlagIndices {
    block.flag_indices.get_or_insert_with(|| {
        Box::new(BlockFlagIndices {
            size: block.flags.len() as i32,
            array: block.flags.clone(),
        })
    })
}

impl<'a> MetaField<'a> {
    pub(super) fn nested(&self) -> bool {
        matches!(self, Self::Flags(_, FlagField::Set | FlagField::Array))
    }

    pub(super) fn child(self, name: &str) -> Result<Field<'a>, String> {
        let (block, path) = match self {
            Self::Flags(block, FlagField::Set) => (
                block,
                match name {
                    "array" => FlagField::Array,
                    "size" => FlagField::Size,
                    "mask" => return Err("Field 'mask' cannot be edited (private)".into()),
                    _ => return Err(format!("Unknown EnumSet field '{name}'")),
                },
            ),
            Self::Flags(block, FlagField::Array) => {
                let i = index(name, block.indexed_flags().1.len())?;
                (block, FlagField::Entry(i))
            }
            _ => return Err(format!("Cannot resolve '{name}' on a block metadata value")),
        };
        Ok(Field::Meta(Self::Flags(block, path)))
    }

    pub(super) fn snapshot(&self) -> MetaSnapshot {
        use MetaSnapshot as S;
        match self {
            Self::Keybind(v) => S::Keybind(**v),
            Self::LastBridge(v) => S::LastBridge((**v).clone()),
            Self::CacheLayer(v) => S::CacheLayer(**v),
            Self::BuildingLayer(v) => S::BuildingLayer(**v),
            Self::Category(v) => S::Category(**v),
            Self::Group(v) => S::Group(**v),
            Self::Visibility(v) => S::Visibility(**v),
            Self::Flags(block, _) => S::Flags(block.flag_indices.clone()),
        }
    }

    pub(super) fn restore(self, previous: MetaSnapshot) -> Result<(), String> {
        use MetaSnapshot as S;
        match (self, previous) {
            (Self::Keybind(v), S::Keybind(p)) => *v = p,
            (Self::LastBridge(v), S::LastBridge(p)) => *v = p,
            (Self::CacheLayer(v), S::CacheLayer(p)) => *v = p,
            (Self::BuildingLayer(v), S::BuildingLayer(p)) => *v = p,
            (Self::Category(v), S::Category(p)) => *v = p,
            (Self::Group(v), S::Group(p)) => *v = p,
            (Self::Visibility(v), S::Visibility(p)) => *v = p,
            (Self::Flags(block, _), S::Flags(p)) => block.flag_indices = p,
            _ => return Err("Reset record does not match the block metadata field".into()),
        }
        Ok(())
    }

    pub(super) fn assign(self, value: &Jval, registry: &ContentRegistry) -> Result<(), String> {
        match self {
            // Both slots are nullable; Arc KeyBind is outside canParse and
            // an ItemBridgeBuild cannot be constructed without its block.
            Self::Keybind(v) if matches!(value, Jval::Null) => *v = None,
            Self::Keybind(_) => return Err("Cannot create arc.input.KeyBind from JSON".into()),
            Self::LastBridge(v) if matches!(value, Jval::Null) => *v = None,
            Self::LastBridge(_) => {
                return Err("ItemBridgeBuild requires an enclosing ItemBridge instance".into());
            }
            Self::CacheLayer(v) => assign_cache_layer(v, value, registry)?,
            Self::BuildingLayer(v) => {
                *v = match string(value)?.as_str() {
                    "under" => BuildingCacheLayer::Under,
                    "normal" => BuildingCacheLayer::Normal,
                    name => return Err(format!("Unknown BuildingCacheLayer: '{name}'")),
                };
            }
            Self::Category(v) => {
                let name = string(value)?;
                *v = Category::ALL
                    .into_iter()
                    .find(|entry| entry.name() == name)
                    .ok_or_else(|| format!("Unknown Category: '{name}'"))?;
            }
            Self::Group(v) => *v = group(&string(value)?)?,
            Self::Visibility(v) => *v = visibility(&string(value)?)?,
            Self::Flags(_, FlagField::Set) => {
                return Err("Cannot convert value to arc.struct.EnumSet".into());
            }
            Self::Flags(block, FlagField::Size) => indices(block).size = integer(value)?,
            Self::Flags(block, FlagField::Array) => {
                indices(block).array = read_flags(array(value)?)?
            }
            Self::Flags(block, FlagField::Entry(i)) => {
                indices(block).array[i] = flag(&string(value)?)?
            }
        }
        Ok(())
    }

    pub(super) fn append(self, values: &[Jval]) -> Result<(), String> {
        let Self::Flags(block, FlagField::Array) = self else {
            return Err("'+' is valid only for arrays, sequences and sets".into());
        };
        let added = read_flags(values)?;
        indices(block).array.extend(added);
        Ok(())
    }
}
