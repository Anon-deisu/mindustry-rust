// Source: core/src/mindustry/io/TypeIO.java
// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/logic/MemoryBlock.java
use super::{LAccess, LVar, LogicObject, l_var::LogicData};
use crate::{
    ContentId, EntityId, TilePosition,
    world::building_ref::BuildingRef,
    ctype::{ContentRef, ContentType},
    io::{
        data::{Reads, Writes},
        type_io::{self, BoundWireObject, Object},
    },
};
use std::{
    io::{self, Read, Write},
    rc::Rc,
};

#[derive(Clone, Debug)]
pub enum SavedValue {
    Number(f64),
    String(Vec<u16>),
    Object(BoundWireObject),
}
impl SavedValue {
    pub fn read_memory<R: Read>(
        input: &mut Reads<R>,
        tech_node: &dyn Fn(crate::ctype::ContentKey) -> io::Result<Option<crate::content::TechNodeRef>>,
    ) -> io::Result<Self> {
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
        Ok(Self::Object(type_io::read_object_type_bound(
            input, kind, false, true, tech_node,
        )?))
    }
    pub fn read<R: Read>(
        input: &mut Reads<R>,
        tech_node: &dyn Fn(crate::ctype::ContentKey) -> io::Result<Option<crate::content::TechNodeRef>>,
    ) -> io::Result<Self> {
        let kind = input.read_u8()?;
        if kind == 4 {
            return if input.read_u8()? == 0 {
                Ok(Self::Object(Object::Null))
            } else {
                Ok(Self::String(input.read_utf16()?))
            };
        }
        Ok(match type_io::read_object_type_bound(input, kind, false, true, tech_node)? {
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
        reference: &impl Fn(ContentType, ContentId) -> Option<ContentRef>,
        building: &impl Fn(TilePosition) -> Option<BuildingRef>,
        unit: &impl Fn(EntityId) -> Option<crate::entities::unit_ref::UnitRef>,
    ) -> ResolvedValue {
        let mut value = self.resolve_boxed(content, reference);
        if let ResolvedValue::Object(object) = &mut value {
            unbox(object, building, unit);
        }
        value
    }
    /// TypeIO.readObject(..., box = true) binds content immediately while
    /// BuildingBox and UnitBox remain ordinary objects until afterReadAll.
    pub fn resolve_boxed(
        &self,
        content: &impl Fn(ContentType, ContentId) -> Option<ContentId>,
        reference: &impl Fn(ContentType, ContentId) -> Option<ContentRef>,
    ) -> ResolvedValue {
        match self {
            Self::Number(value) => ResolvedValue::Number(*value),
            Self::String(value) => {
                ResolvedValue::Object(Some(LogicObject::String(value.clone().into())))
            }
            Self::Object(object) => {
                ResolvedValue::Object(resolve_object(object, content, reference))
            }
        }
    }
}

pub(crate) fn unbox(
    value: &mut Option<LogicObject>,
    building: &impl Fn(TilePosition) -> Option<BuildingRef>,
    unit: &impl Fn(EntityId) -> Option<crate::entities::unit_ref::UnitRef>,
) {
    let Some(LogicObject::Data(data)) = value else { return };
    let unboxed = match &data.0 {
        Object::Building(position) => building(*position).map(LogicObject::Building),
        Object::UnitBox(id) => unit(*id.borrow()).map(LogicObject::Unit),
        _ => return,
    };
    *value = unboxed;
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
    object: &BoundWireObject,
    content: &impl Fn(ContentType, ContentId) -> Option<ContentId>,
    reference: &impl Fn(ContentType, ContentId) -> Option<ContentRef>,
) -> Option<LogicObject> {
    Some(match object {
        Object::Null => return None,
        Object::String(s) => LogicObject::string(s),
        Object::StringUtf16(units) => LogicObject::String(units.clone().into()),
        Object::Boolean(value) => LogicObject::Boolean(*value),
        Object::Unit(reference) => LogicObject::Unit(reference.clone()),
        Object::Team(id) => LogicObject::Team(*id),
        Object::Block(id) => return reference(ContentType::Block, *id).map(LogicObject::Block),
        Object::Content(kind, id) => {
            if *kind == ContentType::Item { return reference(*kind, *id).map(LogicObject::Item); }
            if *kind == ContentType::Liquid { return reference(*kind, *id).map(LogicObject::Liquid); }
            if *kind == ContentType::Status { return reference(*kind, *id).map(LogicObject::Status); }
            if *kind == ContentType::Weather {
                return reference(*kind, *id).map(LogicObject::Weather);
            }
            if *kind == ContentType::Team {
                return reference(*kind, *id).map(LogicObject::TeamEntry);
            }
            if *kind == ContentType::Unit {
                return reference(*kind, *id).map(LogicObject::UnitType);
            }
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
        Object::TechNode(reference) => {
            LogicObject::Data(Rc::new(LogicData(Object::TechNode(reference.clone()))))
        }
        Object::TeamEntry(reference) => LogicObject::TeamEntry(reference.clone()),
        Object::Weather(reference) => LogicObject::Weather(reference.clone()),
        Object::Item(reference) => LogicObject::Item(reference.clone()),
        Object::Liquid(reference) => LogicObject::Liquid(reference.clone()),
        Object::Status(reference) => LogicObject::Status(reference.clone()),
        Object::UnitType(reference) => LogicObject::UnitType(reference.clone()),
        object => LogicObject::Data(Rc::new(LogicData(resolve_data_content(
            object.clone().map_blocks(&mut |id| reference(ContentType::Block, id)),
            reference,
        )))),
    })
}
fn resolve_data_content(
    mut object: Object<ContentRef, TilePosition>,
    reference: &impl Fn(ContentType, ContentId) -> Option<ContentRef>,
) -> Object<ContentRef, TilePosition> {
    resolve_data_content_in_place(&mut object, reference);
    object
}
fn resolve_data_content_in_place(
    object: &mut Object<ContentRef, TilePosition>,
    reference: &impl Fn(ContentType, ContentId) -> Option<ContentRef>,
) {
    match object {
        Object::Content(ContentType::Team, id) => {
            *object = reference(ContentType::Team, *id).map_or(Object::Null, Object::TeamEntry);
        }
        Object::Content(ContentType::Item, id) => {
            *object = reference(ContentType::Item, *id).map_or(Object::Null, Object::Item);
        }
        Object::Content(ContentType::Liquid, id) => {
            *object = reference(ContentType::Liquid, *id).map_or(Object::Null, Object::Liquid);
        }
        Object::Content(ContentType::Status, id) => {
            *object = reference(ContentType::Status, *id).map_or(Object::Null, Object::Status);
        }
        Object::Content(ContentType::Unit, id) => {
            *object = reference(ContentType::Unit, *id).map_or(Object::Null, Object::UnitType);
        }
        Object::Content(ContentType::Weather, id) => {
            *object = reference(ContentType::Weather, *id).map_or(Object::Null, Object::Weather);
        }
        Object::Objects(values) => {
            for value in values.borrow_mut().iter_mut() {
                resolve_data_content_in_place(value, reference);
            }
        }
        _ => {}
    }
}
/// Captures the actual argument value, not LVar.num()'s object conversion.
pub fn capture_value(value: &LVar) -> ResolvedValue {
    if value.isobj {
        ResolvedValue::Object(value.objval.clone())
    } else {
        ResolvedValue::Number(value.numval)
    }
}

/// TypeIO.readObject(false), unlike the saved boxed-data path above.
/// Numeric values at the top level are Number values; numbers inside Object[]
/// retain their concrete boxed Number type in LogicData.
pub fn read_runtime<R: Read>(
    input: &mut Reads<R>,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    registry: &crate::content::ContentRegistry,
    tech_node: &dyn Fn(crate::ctype::ContentKey) -> io::Result<Option<crate::content::TechNodeRef>>,
) -> io::Result<ResolvedValue> {
    let value = read_runtime_object(input, world, units, registry, tech_node)?;
    if let Some(LogicObject::Data(data)) = &value {
        let number = match &data.0 {
            Object::Integer(value) => Some(*value as f64),
            Object::Long(value) => Some(*value as f64),
            Object::Float(value) => Some(*value as f64),
            Object::Double(value) => Some(*value),
            _ => None,
        };
        if let Some(number) = number {
            return Ok(ResolvedValue::Number(number));
        }
    }
    Ok(ResolvedValue::Object(value))
}

/// The actual readObject(false) value for RPC listeners. Unlike syncVariable's
/// assignment above, listeners receive boxed Numbers without numeric coercion.
pub fn read_runtime_object<R: Read>(
    input: &mut Reads<R>,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    registry: &crate::content::ContentRegistry,
    tech_node: &dyn Fn(crate::ctype::ContentKey) -> io::Result<Option<crate::content::TechNodeRef>>,
) -> io::Result<Option<LogicObject>> {
    let object = type_io::read_object_net(input, world, units, registry, tech_node)?;
    Ok(bind_runtime_object(object, world, units))
}

fn bind_runtime_object(
    object: Object,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
) -> Option<LogicObject> {
    Some(match object {
        Object::Null => return None,
        Object::String(value) => LogicObject::string(&value),
        Object::StringUtf16(value) => LogicObject::String(value.into()),
        Object::Building(reference) => LogicObject::Building(reference),
        Object::Unit(reference) => LogicObject::Unit(reference),
        Object::Team(id) => LogicObject::Team(id),
        Object::Block(reference) => LogicObject::Block(reference),
        Object::Weather(reference) => LogicObject::Weather(reference),
        Object::TeamEntry(reference) => LogicObject::TeamEntry(reference),
        Object::Item(reference) => LogicObject::Item(reference),
        Object::Liquid(reference) => LogicObject::Liquid(reference),
        Object::Status(reference) => LogicObject::Status(reference),
        Object::UnitType(reference) => LogicObject::UnitType(reference),
        Object::Content(kind, id) => LogicObject::Content { kind: kind as u8, id },
        Object::UnitCommand(id) => LogicObject::Content {
            kind: ContentType::UnitCommand as u8, id: id as ContentId,
        },
        Object::LAccess(id) => LogicObject::Access(LAccess::ALL[id as usize]),
        Object::Boolean(value) => LogicObject::Boolean(value),
        Object::Objects(values) => LogicObject::Array(Rc::new(super::l_var::LogicArray {
            items: std::cell::RefCell::new(values.borrow().iter().cloned()
                .map(|value| bind_runtime_object(value, world, units)).collect()),
        })),
        // The remaining types contain no entity fields. Preserve their original
        // numeric/array/point/tech-node variant, moving its data into the owner.
        object => LogicObject::Data(Rc::new(LogicData(object.map_buildings(&mut |reference| {
            Some(world.resolve_building_ref(units, &reference, None).tile)
        })))),
    })
}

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
        None | Some(LogicObject::Sequence(_) | LogicObject::Bullet(_)) => output.write_u8(0),
        Some(LogicObject::Array(array)) => {
            let values = array.items.borrow();
            if values.len() > type_io::MAX_ARRAY_SIZE {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Array size too large: {}", values.len()),
                ));
            }
            output.write_u8(22)?;
            output.write_i32(values.len() as i32)?;
            for value in values.iter() {
                write_object(output, value.as_ref(), position)?;
            }
            Ok(())
        }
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
        Some(LogicObject::Team(id)) => {
            output.write_u8(20)?;
            output.write_u8(*id)
        }
        Some(LogicObject::Block(reference)) => {
            output.write_u8(5)?;
            output.write_u8(ContentType::Block as u8)?;
            output.write_i16(reference.id())
        }
        Some(LogicObject::TeamEntry(reference)) => {
            output.write_u8(5)?;
            output.write_u8(ContentType::Team as u8)?;
            output.write_i16(reference.id())
        }
        Some(LogicObject::Weather(reference)) => {
            output.write_u8(5)?;
            output.write_u8(ContentType::Weather as u8)?;
            output.write_i16(reference.id())
        }
        Some(LogicObject::Item(reference)) => {
            output.write_u8(5)?;
            output.write_u8(ContentType::Item as u8)?;
            output.write_i16(reference.id())
        }
        Some(LogicObject::Liquid(reference)) => {
            output.write_u8(5)?;
            output.write_u8(ContentType::Liquid as u8)?;
            output.write_i16(reference.id())
        }
        Some(LogicObject::Status(reference)) => {
            output.write_u8(5)?;
            output.write_u8(ContentType::Status as u8)?;
            output.write_i16(reference.id())
        }
        Some(LogicObject::UnitType(reference)) => {
            output.write_u8(5)?;
            output.write_u8(ContentType::Unit as u8)?;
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
        },
    }
}
