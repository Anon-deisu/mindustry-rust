// Source: core/src/mindustry/io/TypeIO.java
// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/logic/MemoryBlock.java
use super::{LAccess, LVar, LogicObject, l_var::LogicData};
use crate::{
    ContentId, EntityId, TilePosition,
    ctype::{ContentRef, ContentType},
    io::{
        data::{Reads, Writes},
        type_io::{self, Object, WireObject},
    },
    world::building_ref::BuildingRef,
};
use std::{
    io::{self, Read, Write},
    rc::Rc,
};

#[derive(Clone, Debug)]
pub enum SavedValue {
    Number(f64),
    String(Vec<u16>),
    Object(WireObject),
}
impl SavedValue {
    pub fn read_memory<R: Read>(input: &mut Reads<R>) -> io::Result<Self> {
        let kind = input.read_u8()?;
        if kind == 11 {
            return Ok(Self::Number(input.read_f64()?));
        }
        if kind == 4 {
            return if input.read_u8()? == 0 {
                Ok(Self::Object(Object::Null))
            } else {
                Ok(Self::String(input.read_utf16()?))
            };
        }
        Ok(Self::Object(type_io::read_object_type(
            input, kind, false, true,
        )?))
    }
    pub fn read<R: Read>(input: &mut Reads<R>) -> io::Result<Self> {
        let kind = input.read_u8()?;
        if kind == 4 {
            return if input.read_u8()? == 0 {
                Ok(Self::Object(Object::Null))
            } else {
                Ok(Self::String(input.read_utf16()?))
            };
        }
        Ok(match type_io::read_object_type(input, kind, false, true)? {
            Object::Integer(n) => Self::Number(n as f64),
            Object::Long(n) => Self::Number(n as f64),
            Object::Float(n) => Self::Number(n as f64),
            Object::Double(n) => Self::Number(n),
            object => Self::Object(object),
        })
    }
    pub fn resolve(
        &self,
        content: &impl Fn(ContentType, ContentId) -> Option<ContentId>,
        block: &impl Fn(ContentId) -> Option<ContentRef>,
        building: &impl Fn(TilePosition) -> Option<BuildingRef>,
        unit: &impl Fn(EntityId) -> Option<crate::entities::unit_ref::UnitRef>,
    ) -> ResolvedValue {
        match self {
            Self::Number(value) => ResolvedValue::Number(*value),
            Self::String(value) => {
                ResolvedValue::Object(Some(LogicObject::String(value.clone().into())))
            }
            Self::Object(object) => {
                ResolvedValue::Object(resolve_object(object, content, block, building, unit))
            }
        }
    }
}
pub enum ResolvedValue {
    Number(f64),
    Object(Option<LogicObject>),
}
impl ResolvedValue {
    pub fn apply(self, variable: &mut LVar) {
        match self {
            Self::Number(value) => {
                variable.isobj = false;
                variable.numval = value;
            }
            Self::Object(value) => {
                variable.isobj = true;
                variable.objval = value;
            }
        }
    }
}
fn resolve_object(
    object: &WireObject,
    content: &impl Fn(ContentType, ContentId) -> Option<ContentId>,
    block: &impl Fn(ContentId) -> Option<ContentRef>,
    building: &impl Fn(TilePosition) -> Option<BuildingRef>,
    unit: &impl Fn(EntityId) -> Option<crate::entities::unit_ref::UnitRef>,
) -> Option<LogicObject> {
    Some(match object {
        Object::Null => return None,
        Object::String(s) => LogicObject::string(s),
        Object::StringUtf16(units) => LogicObject::String(units.clone().into()),
        Object::Boolean(value) => LogicObject::Boolean(*value),
        Object::Building(position) => return building(*position).map(LogicObject::Building),
        Object::Unit(id) => return unit(*id).map(LogicObject::Unit),
        Object::Team(id) => LogicObject::Team(*id),
        Object::Block(id) => return block(*id).map(LogicObject::Block),
        Object::Content(kind, id) => {
            return content(*kind, *id).map(|id| LogicObject::Content {
                kind: *kind as u8,
                id,
            });
        }
        Object::UnitCommand(id) => {
            return content(ContentType::UnitCommand, *id as ContentId).map(|id| {
                LogicObject::Content {
                    kind: ContentType::UnitCommand as u8,
                    id,
                }
            });
        }
        Object::LAccess(id) => LogicObject::Access(LAccess::ALL[*id as usize]),
        Object::BlockTechNode(id) => {
            return block(*id).map(|reference| {
                LogicObject::Data(Rc::new(LogicData(Object::BlockTechNode(reference))))
            });
        }
        Object::TechNode(kind, id) => {
            return content(*kind, *id)
                .map(|id| LogicObject::Data(Rc::new(LogicData(Object::TechNode(*kind, id)))));
        }
        object => LogicObject::Data(Rc::new(LogicData(
            object.clone().map_blocks(&mut |id| block(id)),
        ))),
    })
}
pub fn write_var<W: Write>(
    output: &mut Writes<W>,
    value: &LVar,
    position: &impl Fn(&BuildingRef) -> TilePosition,
) -> io::Result<()> {
    if value.isobj {
        write_object(output, value.objval.as_ref(), position)
    } else {
        output.write_u8(11)?;
        output.write_f64(value.numval)
    }
}
pub fn write_object<W: Write>(
    output: &mut Writes<W>,
    value: Option<&LogicObject>,
    position: &impl Fn(&BuildingRef) -> TilePosition,
) -> io::Result<()> {
    match value {
        None | Some(LogicObject::Sequence(_)) => output.write_u8(0),
        Some(LogicObject::String(value)) => {
            output.write_u8(4)?;
            output.write_u8(1)?;
            output.write_utf16(value)
        }
        Some(LogicObject::Building(reference)) => {
            output.write_u8(12)?;
            output.write_i32(position(reference))
        }
        Some(LogicObject::Unit(reference)) => {
            output.write_u8(17)?;
            output.write_i32(reference.current_id())
        }
        // TypeIO deliberately writes Bullet objects as null rather than syncing them.
        Some(LogicObject::Bullet(_)) => output.write_u8(0),
        Some(LogicObject::Team(id)) => {
            output.write_u8(20)?;
            output.write_u8(*id)
        }
        Some(LogicObject::Block(reference)) => {
            output.write_u8(5)?;
            output.write_u8(ContentType::Block as u8)?;
            output.write_i16(reference.id())
        }
        Some(LogicObject::Content { kind, id }) => {
            output.write_u8(5)?;
            output.write_u8(*kind)?;
            output.write_i16(*id)
        }
        Some(LogicObject::Access(access)) => {
            output.write_u8(13)?;
            output.write_i16(*access as i16)
        }
        Some(LogicObject::Boolean(value)) => {
            output.write_u8(10)?;
            output.write_bool(*value)
        }
        Some(LogicObject::Data(data)) => {
            type_io::write_object_with_buildings(output, &data.0, &|position| *position)
        }
        Some(LogicObject::Object(id)) => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Unknown object type: logic object {id}"),
        )),
    }
}

/// Captures the variable exactly as a TypeIO logic argument. Object values
/// remain objects; numeric NaN/Infinity are represented by the object flag in
/// the same way as the executor's wire writer.
pub fn capture_value(value: &LVar) -> ResolvedValue {
    if value.isobj {
        ResolvedValue::Object(value.objval.clone())
    } else {
        ResolvedValue::Number(value.numval)
    }
}

/// Reads a runtime TypeIO value and resolves its entity/content references at
/// the packet delivery boundary. Top level primitive numbers become logic
/// numbers, while all other values retain their object identity.
pub fn read_runtime<R: Read>(
    input: &mut Reads<R>,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    registry: &crate::content::ContentRegistry,
) -> io::Result<ResolvedValue> {
    let value = SavedValue::read(input)?;
    Ok(value.resolve(
        &|kind, id| {
            let valid = match kind {
                ContentType::Block => world.blocks.get(id as usize).is_some(),
                ContentType::Item => world.items.get(id as usize).is_some(),
                ContentType::Liquid => world.liquids.get(id as usize).is_some(),
                ContentType::Unit => units.unit_types.contains_key(&id),
                ContentType::Status => units.status_effects.get(id as usize).is_some(),
                _ => registry.name(kind, id).is_some(),
            };
            valid.then_some(id)
        },
        &|id| world.blocks.get(id as usize).map(|_| world.block_ref(id)),
        &|position| world.build_at(position).map(crate::world::Building::object_ref),
        &|id| units.unit_ref(id),
    ))
}

/// Serializes a captured runtime value using the TypeIO object layout.
pub fn write_value<W: Write>(
    output: &mut Writes<W>,
    value: &ResolvedValue,
    position: &impl Fn(&BuildingRef) -> TilePosition,
) -> io::Result<()> {
    match value {
        ResolvedValue::Number(value) => {
            output.write_u8(11)?;
            output.write_f64(*value)
        }
        ResolvedValue::Object(value) => write_object(output, value.as_ref(), position),
    }
}
