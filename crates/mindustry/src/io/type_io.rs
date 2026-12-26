// Source: core/src/mindustry/io/TypeIO.java
//! Wire values preserve unresolved content/entity references; world lookup is explicit.
use super::data::{Reads, Writes};
use crate::arc::{
    graphics::Color,
    math::{Vec2, geom::Point2},
};
use crate::ctype::ContentType;
use crate::type_::{ItemStack, LiquidStack};
use crate::{ContentId, EntityId, TeamId, TilePosition};
use std::io::{self, Read, Write};

pub const MAX_ARRAY_SIZE: usize = 1000;
pub const MAX_BYTE_ARRAY_SIZE: usize = 40_000;
pub const MAX_SYNCED_PLANS: usize = 20;

#[derive(Clone, Debug)]
pub enum Object {
    Null,
    Integer(i32),
    Long(i64),
    Float(f32),
    String(String),
    Content(ContentType, ContentId),
    IntSeq(Vec<i32>),
    Point2(Point2),
    Point2Array(Vec<Point2>),
    TechNode(ContentType, ContentId),
    Boolean(bool),
    Double(f64),
    Building(TilePosition),
    LAccess(i16),
    Bytes(Vec<u8>),
    Booleans(Vec<bool>),
    Unit(EntityId),
    Vec2Array(Vec<Vec2>),
    Vec2(Vec2),
    Team(TeamId),
    Ints(Vec<i32>),
    Objects(Vec<Object>),
    UnitCommand(u16),
}

/// Applies readObject's immediate entity lookup after decoding a non-boxed value.
/// Logic memory uses boxed references and deliberately does not call this step.
pub fn resolve_object_entities(
    object: &mut Object,
    building_exists: &impl Fn(TilePosition) -> bool,
    unit_exists: &impl Fn(EntityId) -> bool,
) {
    match object {
        Object::Building(position) if !building_exists(*position) => *object = Object::Null,
        Object::Unit(id) if !unit_exists(*id) => *object = Object::Null,
        Object::Objects(values) => {
            for value in values {
                resolve_object_entities(value, building_exists, unit_exists);
            }
        }
        _ => {}
    }
}

pub fn array_length(value: i32) -> io::Result<usize> {
    usize::try_from(value).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Negative array size: {value}"),
        )
    })
}
fn limit(value: usize, maximum: usize) -> io::Result<()> {
    if value > maximum {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Invalid array size: {value}"),
        ));
    }
    Ok(())
}
fn array_allowed(allowed: bool) -> io::Result<()> {
    if !allowed {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Nested arrays are not allowed",
        ));
    }
    Ok(())
}

pub fn write_object<W: Write>(output: &mut Writes<W>, object: &Object) -> io::Result<()> {
    match object {
        Object::Null => output.write_u8(0),
        Object::Integer(value) => {
            output.write_u8(1)?;
            output.write_i32(*value)
        }
        Object::Long(value) => {
            output.write_u8(2)?;
            output.write_i64(*value)
        }
        Object::Float(value) => {
            output.write_u8(3)?;
            output.write_f32(*value)
        }
        Object::String(value) => {
            output.write_u8(4)?;
            write_string(output, Some(value))
        }
        Object::Content(kind, id) => {
            output.write_u8(5)?;
            write_content(output, *kind, *id)
        }
        Object::IntSeq(values) => {
            limit(values.len(), MAX_ARRAY_SIZE)?;
            output.write_u8(6)?;
            write_ints(output, values)
        }
        Object::Point2(point) => {
            output.write_u8(7)?;
            output.write_i32(point.x)?;
            output.write_i32(point.y)
        }
        Object::Point2Array(points) => {
            limit(points.len(), 255)?;
            output.write_u8(8)?;
            output.write_u8(points.len() as u8)?;
            for point in points {
                output.write_i32(point.packed())?;
            }
            Ok(())
        }
        Object::TechNode(kind, id) => {
            output.write_u8(9)?;
            write_content(output, *kind, *id)
        }
        Object::Boolean(value) => {
            output.write_u8(10)?;
            output.write_bool(*value)
        }
        Object::Double(value) => {
            output.write_u8(11)?;
            output.write_f64(*value)
        }
        Object::Building(position) => {
            output.write_u8(12)?;
            output.write_i32(*position)
        }
        Object::LAccess(id) => {
            output.write_u8(13)?;
            output.write_i16(*id)
        }
        Object::Bytes(bytes) => {
            limit(bytes.len(), MAX_BYTE_ARRAY_SIZE)?;
            output.write_u8(14)?;
            output.write_i32(bytes.len() as i32)?;
            output.write_all(bytes)
        }
        Object::Booleans(values) => {
            limit(values.len(), MAX_ARRAY_SIZE)?;
            output.write_u8(16)?;
            output.write_i32(values.len() as i32)?;
            for &value in values {
                output.write_bool(value)?;
            }
            Ok(())
        }
        Object::Unit(id) => {
            output.write_u8(17)?;
            output.write_i32(*id)
        }
        Object::Vec2Array(values) => {
            limit(values.len(), MAX_ARRAY_SIZE)?;
            output.write_u8(18)?;
            output.write_i16(values.len() as i16)?;
            for &value in values {
                write_vec2(output, Some(value))?;
            }
            Ok(())
        }
        Object::Vec2(value) => {
            output.write_u8(19)?;
            write_vec2(output, Some(*value))
        }
        Object::Team(id) => {
            output.write_u8(20)?;
            output.write_u8(*id)
        }
        Object::Ints(values) => {
            limit(values.len(), MAX_ARRAY_SIZE)?;
            output.write_u8(21)?;
            write_ints(output, values)
        }
        Object::Objects(values) => {
            limit(values.len(), MAX_ARRAY_SIZE)?;
            output.write_u8(22)?;
            output.write_i32(values.len() as i32)?;
            for value in values {
                write_object(output, value)?;
            }
            Ok(())
        }
        Object::UnitCommand(id) => {
            output.write_u8(23)?;
            output.write_u16(*id)
        }
    }
}

pub fn read_object<R: Read>(input: &mut Reads<R>) -> io::Result<Object> {
    read_object_with_options(input, false, true)
}
pub fn read_object_safe<R: Read>(input: &mut Reads<R>) -> io::Result<Object> {
    read_object_with_options(input, true, true)
}
pub fn read_object_with_options<R: Read>(
    input: &mut Reads<R>,
    safe: bool,
    allow_arrays: bool,
) -> io::Result<Object> {
    let kind = input.read_u8()?;
    read_object_type(input, kind, safe, allow_arrays)
}
pub fn read_object_type<R: Read>(
    input: &mut Reads<R>,
    kind: u8,
    safe: bool,
    allow_arrays: bool,
) -> io::Result<Object> {
    // This intentionally follows upstream's safe ? 1000 : 200 limit.
    let max = if safe { MAX_ARRAY_SIZE } else { 200 };
    Ok(match kind {
        0 => Object::Null,
        1 => Object::Integer(input.read_i32()?),
        2 => Object::Long(input.read_i64()?),
        3 => Object::Float(input.read_f32()?),
        4 => {
            if input.read_i8()? == 0 {
                Object::Null
            } else {
                Object::String(input.read_utf_limited(if safe { 1200 } else { 0 })?)
            }
        }
        5 => {
            let (kind, id) = read_content(input)?;
            Object::Content(kind, id)
        }
        6 => {
            array_allowed(allow_arrays)?;
            let length = array_length(input.read_i16()? as i32)?;
            limit(length, max)?;
            Object::IntSeq(
                (0..length)
                    .map(|_| input.read_i32())
                    .collect::<io::Result<_>>()?,
            )
        }
        7 => Object::Point2(Point2::new(input.read_i32()?, input.read_i32()?)),
        8 => {
            array_allowed(allow_arrays)?;
            let length = input.read_u8()? as usize;
            Object::Point2Array(
                (0..length)
                    .map(|_| Ok(Point2::unpack(input.read_i32()?)))
                    .collect::<io::Result<_>>()?,
            )
        }
        9 => {
            let (kind, id) = read_content(input)?;
            Object::TechNode(kind, id)
        }
        10 => Object::Boolean(input.read_bool()?),
        11 => Object::Double(input.read_f64()?),
        12 => Object::Building(input.read_i32()?),
        13 => Object::LAccess(input.read_i16()?),
        14 => {
            array_allowed(allow_arrays)?;
            let length = array_length(input.read_i32()?)?;
            limit(length, MAX_BYTE_ARRAY_SIZE)?;
            Object::Bytes(input.read_bytes(length)?)
        }
        15 => {
            input.read_i8()?;
            Object::Null
        }
        16 => {
            array_allowed(allow_arrays)?;
            let length = array_length(input.read_i32()?)?;
            limit(length, max)?;
            Object::Booleans(
                (0..length)
                    .map(|_| input.read_bool())
                    .collect::<io::Result<_>>()?,
            )
        }
        17 => Object::Unit(input.read_i32()?),
        18 => {
            array_allowed(allow_arrays)?;
            let length = array_length(input.read_i16()? as i32)?;
            limit(length, max)?;
            Object::Vec2Array(
                (0..length)
                    .map(|_| read_vec2(input))
                    .collect::<io::Result<_>>()?,
            )
        }
        19 => Object::Vec2(read_vec2(input)?),
        20 => Object::Team(input.read_u8()?),
        21 => Object::Ints(read_ints(input)?),
        22 => {
            array_allowed(allow_arrays)?;
            let length = array_length(input.read_i32()?)?;
            limit(length, max)?;
            Object::Objects(
                (0..length)
                    .map(|_| read_object_with_options(input, safe, false))
                    .collect::<io::Result<_>>()?,
            )
        }
        23 => Object::UnitCommand(input.read_u16()?),
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Unknown object type: {kind}"),
            ));
        }
    })
}

pub fn write_string<W: Write>(output: &mut Writes<W>, value: Option<&str>) -> io::Result<()> {
    match value {
        Some(value) => {
            output.write_u8(1)?;
            output.write_utf(value)
        }
        None => output.write_u8(0),
    }
}
pub fn read_string<R: Read>(input: &mut Reads<R>) -> io::Result<Option<String>> {
    if input.read_i8()? != 0 {
        Ok(Some(input.read_utf()?))
    } else {
        Ok(None)
    }
}
pub fn write_string_data<W: Write>(output: &mut Writes<W>, value: Option<&str>) -> io::Result<()> {
    match value {
        Some(value) => {
            output.write_i16(value.len() as i16)?;
            output.write_all(value.as_bytes())
        }
        None => output.write_i16(-1),
    }
}
pub fn read_string_data<R: Read>(input: &mut Reads<R>) -> io::Result<Option<String>> {
    let length = input.read_i16()?;
    if length == -1 {
        return Ok(None);
    }
    let bytes = input.read_bytes(array_length(length as i32)?)?;
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}
pub fn write_strings<W: Write>(
    output: &mut Writes<W>,
    values: &[Option<String>],
) -> io::Result<()> {
    output.write_u8(values.len() as u8)?;
    for value in values {
        write_string(output, value.as_deref())?;
    }
    Ok(())
}
pub fn write_strings_limited<W: Write>(
    output: &mut Writes<W>,
    values: &[Option<String>],
    maximum: usize,
) -> io::Result<()> {
    write_strings(output, &values[..values.len().min(maximum)])
}
pub fn read_strings<R: Read>(input: &mut Reads<R>) -> io::Result<Vec<Option<String>>> {
    let length = input.read_u8()?;
    (0..length).map(|_| read_string(input)).collect()
}
pub fn write_string_array<W: Write>(
    output: &mut Writes<W>,
    values: &[Vec<Option<String>>],
) -> io::Result<()> {
    output.write_u8(values.len() as u8)?;
    for row in values {
        write_strings(output, row)?;
    }
    Ok(())
}
pub fn read_string_array<R: Read>(input: &mut Reads<R>) -> io::Result<Vec<Vec<Option<String>>>> {
    let length = input.read_u8()?;
    (0..length).map(|_| read_strings(input)).collect()
}
pub fn write_bytes<W: Write>(output: &mut Writes<W>, bytes: &[u8]) -> io::Result<()> {
    output.write_i16(bytes.len() as i16)?;
    output.write_all(bytes)
}
pub fn read_bytes<R: Read>(input: &mut Reads<R>) -> io::Result<Vec<u8>> {
    let length = array_length(input.read_i16()? as i32)?;
    input.read_bytes(length)
}
pub fn write_ints<W: Write>(output: &mut Writes<W>, values: &[i32]) -> io::Result<()> {
    output.write_i16(values.len() as i16)?;
    for &value in values {
        output.write_i32(value)?;
    }
    Ok(())
}
pub fn read_ints<R: Read>(input: &mut Reads<R>) -> io::Result<Vec<i32>> {
    let length = array_length(input.read_i16()? as i32)?;
    (0..length).map(|_| input.read_i32()).collect()
}
pub fn write_shorts<W: Write>(output: &mut Writes<W>, values: &[i16]) -> io::Result<()> {
    output.write_i16(values.len() as i16)?;
    for &value in values {
        output.write_i16(value)?;
    }
    Ok(())
}
pub fn read_shorts<R: Read>(input: &mut Reads<R>) -> io::Result<Vec<i16>> {
    let length = array_length(input.read_i16()? as i32)?;
    (0..length).map(|_| input.read_i16()).collect()
}
pub fn write_int_seq<W: Write>(output: &mut Writes<W>, values: &[i32]) -> io::Result<()> {
    output.write_i32(values.len() as i32)?;
    for &value in values {
        output.write_i32(value)?;
    }
    Ok(())
}
pub fn read_int_seq<R: Read>(input: &mut Reads<R>) -> io::Result<Vec<i32>> {
    let length = array_length(input.read_i32()?)?;
    (0..length).map(|_| input.read_i32()).collect()
}
pub fn write_vec2<W: Write>(output: &mut Writes<W>, value: Option<Vec2>) -> io::Result<()> {
    let (x, y) = value.map_or((0.0, 0.0), |v| (v.x, v.y));
    output.write_f32(x)?;
    output.write_f32(y)
}
pub fn read_vec2<R: Read>(input: &mut Reads<R>) -> io::Result<Vec2> {
    Ok(Vec2::new(input.read_f32()?, input.read_f32()?))
}
pub fn write_vec_nullable<W: Write>(output: &mut Writes<W>, value: Option<Vec2>) -> io::Result<()> {
    let (x, y) = value.map_or((f32::NAN, f32::NAN), |v| (v.x, v.y));
    output.write_f32(x)?;
    output.write_f32(y)
}
pub fn read_vec_nullable<R: Read>(input: &mut Reads<R>) -> io::Result<Option<Vec2>> {
    let value = read_vec2(input)?;
    Ok(if value.x.is_nan() || value.y.is_nan() {
        None
    } else {
        Some(value)
    })
}
pub fn write_content<W: Write>(
    output: &mut Writes<W>,
    kind: ContentType,
    id: ContentId,
) -> io::Result<()> {
    output.write_u8(kind as u8)?;
    output.write_i16(id)
}
pub fn read_content<R: Read>(input: &mut Reads<R>) -> io::Result<(ContentType, ContentId)> {
    let ordinal = input.read_u8()?;
    let kind = ContentType::from_ordinal(ordinal).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Unknown content type: {ordinal}"),
        )
    })?;
    Ok((kind, input.read_i16()?))
}
pub fn write_content_id<W: Write>(
    output: &mut Writes<W>,
    value: Option<ContentId>,
) -> io::Result<()> {
    output.write_i16(value.unwrap_or(-1))
}
pub fn read_content_id<R: Read>(input: &mut Reads<R>) -> io::Result<Option<ContentId>> {
    let id = input.read_i16()?;
    Ok(if id == -1 { None } else { Some(id) })
}
pub fn write_items<W: Write>(output: &mut Writes<W>, stack: &ItemStack) -> io::Result<()> {
    output.write_i16(stack.item)?;
    output.write_i32(stack.amount)
}
pub fn read_items<R: Read>(input: &mut Reads<R>) -> io::Result<ItemStack> {
    Ok(ItemStack::new(input.read_i16()?, input.read_i32()?))
}
pub fn write_item_stacks<W: Write>(output: &mut Writes<W>, stacks: &[ItemStack]) -> io::Result<()> {
    output.write_i16(stacks.len() as i16)?;
    for stack in stacks {
        write_items(output, stack)?;
    }
    Ok(())
}
pub fn read_item_stacks<R: Read>(input: &mut Reads<R>) -> io::Result<Vec<ItemStack>> {
    let length = array_length(input.read_i16()? as i32)?;
    (0..length).map(|_| read_items(input)).collect()
}
pub fn write_liquid_stacks<W: Write>(
    output: &mut Writes<W>,
    stacks: &[LiquidStack],
) -> io::Result<()> {
    output.write_i16(stacks.len() as i16)?;
    for stack in stacks {
        output.write_i16(stack.liquid)?;
        output.write_f32(stack.amount)?;
    }
    Ok(())
}
pub fn read_liquid_stacks<R: Read>(input: &mut Reads<R>) -> io::Result<Vec<LiquidStack>> {
    let length = array_length(input.read_i16()? as i32)?;
    (0..length)
        .map(|_| Ok(LiquidStack::new(input.read_i16()?, input.read_f32()?)))
        .collect()
}
pub fn write_color<W: Write>(output: &mut Writes<W>, color: Color) -> io::Result<()> {
    output.write_i32(color.rgba() as i32)
}
pub fn read_color<R: Read>(input: &mut Reads<R>) -> io::Result<Color> {
    Ok(Color::rgba8888(input.read_i32()? as u32))
}

pub fn write_rules<W: Write>(
    output: &mut Writes<W>,
    rules: &crate::game::Rules,
    registry: &crate::content::ContentRegistry,
) -> io::Result<()> {
    let string = super::json_io::write(rules, registry)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    output.write_i32(string.len() as i32)?;
    output.write_all(string.as_bytes())
}
pub fn read_rules<R: Read>(
    input: &mut Reads<R>,
    registry: &crate::content::ContentRegistry,
) -> io::Result<crate::game::Rules> {
    let length = array_length(input.read_i32()?)?;
    if length > 100_000 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Rules too long"));
    }
    let bytes = input.read_bytes(length)?;
    super::json_io::read(&String::from_utf8_lossy(&bytes), registry)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}
