// Source: core/src/mindustry/io/TypeIO.java
// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/logic/MemoryBlock.java
use super::{LVar, LogicObject, l_var::LogicData};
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
        self,
        content: &impl Fn(ContentType, ContentId) -> Option<ContentId>,
        block: &impl Fn(ContentId) -> Option<ContentRef>,
        building: &impl Fn(TilePosition) -> Option<BuildingRef>,
        unit: &impl Fn(EntityId) -> Option<crate::entities::unit_ref::UnitRef>,
    ) -> ResolvedValue {
        match self {
            Self::Number(value) => ResolvedValue::Number(value),
            Self::String(value) => ResolvedValue::Object(Some(LogicObject::String(value.into()))),
            Self::Object(mut object) => {
                // The Block closure already applies the save's content dictionary.
                type_io::map_wire_content(&mut object, &|kind, id| {
                    if kind == ContentType::Block { Some(id) } else { content(kind, id) }
                });
                let mut object = object.map_blocks(&mut |id| block(id));
                type_io::unbox_entity(&mut object, building, unit);
                ResolvedValue::Object(logic_object(object))
            }
        }
    }
}
pub enum ResolvedValue {
    Number(f64),
    Object(Option<LogicObject>),
}
impl ResolvedValue {
    /// LExecutor.syncVariable converts only the top-level Number to a double.
    pub fn from_runtime(object: Object) -> Self {
        match object {
            Object::Integer(n) => Self::Number(n as f64),
            Object::Long(n) => Self::Number(n as f64),
            Object::Float(n) => Self::Number(n as f64),
            Object::Double(n) => Self::Number(n),
            object => Self::Object(logic_object(object)),
        }
    }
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
pub(crate) fn logic_object(object: Object) -> Option<LogicObject> {
    Some(match object {
        Object::Null => return None,
        Object::String(s) => LogicObject::string(&s),
        Object::StringUtf16(units) => LogicObject::String(units.into()),
        Object::Boolean(value) => LogicObject::Boolean(value),
        Object::Building(reference) => LogicObject::Building(reference),
        Object::Unit(reference) => LogicObject::Unit(reference),
        Object::Team(id) => LogicObject::Team(id),
        Object::Block(reference) => LogicObject::Block(reference),
        Object::Content(kind, id) => LogicObject::Content { kind: kind as u8, id },
        Object::UnitCommand(id) => LogicObject::Content {
            kind: ContentType::UnitCommand as u8,
            id: id as ContentId,
        },
        Object::LAccess(access) => LogicObject::Access(access),
        object => LogicObject::Data(Rc::new(LogicData(object))),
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
        Some(LogicObject::Data(data)) => type_io::write_object(output, &data.0, position),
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
