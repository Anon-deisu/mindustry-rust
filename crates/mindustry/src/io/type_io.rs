// Source: core/src/mindustry/io/TypeIO.java
//! Wire content ordinals bind to original Block objects at the runtime boundary.
use super::data::{Reads, Writes};
use crate::arc::{
    graphics::Color,
    math::{Mathf, Vec2, geom::Point2},
};
use crate::ctype::{ContentRef, ContentType};
use crate::entities::UnitRef;
use crate::logic::LAccess;
use crate::type_::{ItemStack, LiquidStack};
use crate::world::{BuildingRef, Tile, TileRef, Tiles};
use crate::{ContentId, EntityId, TeamId, TilePosition};
use std::io::{self, Read, Write};

pub const MAX_ARRAY_SIZE: usize = 1000;
pub const MAX_BYTE_ARRAY_SIZE: usize = 40_000;
pub const MAX_SYNCED_PLANS: usize = 20;
pub const MAX_PLAYER_PREVIEW_PLANS: i16 = 1000;

#[derive(Clone, Debug)]
pub enum Object<B = ContentRef> {
    Null,
    Integer(i32),
    Long(i64),
    Float(f32),
    String(String),
    StringUtf16(Vec<u16>),
    /// Java Character is accepted by local LogicBlock.configured only.
    Character(u16),
    Block(B),
    Content(ContentType, ContentId),
    IntSeq(Vec<i32>),
    Point2(Point2),
    Point2Array(Vec<Point2>),
    BlockTechNode(B),
    TechNode(ContentType, ContentId),
    Boolean(bool),
    Double(f64),
    Building(BuildingRef),
    BuildingBox(TilePosition),
    LAccess(LAccess),
    Bytes(Vec<u8>),
    Booleans(Vec<bool>),
    Unit(UnitRef),
    UnitBox(EntityId),
    Vec2Array(Vec<Vec2>),
    Vec2(Vec2),
    Team(TeamId),
    Ints(Vec<i32>),
    Objects(Vec<Object<B>>),
    UnitCommand(u16),
}
/// Decoded content ordinals and TypeIO boxes await the reader's mapping
/// context. Only readObjectBoxed keeps boxes past the read boundary.
pub type WireObject = Object<ContentId>;

impl<B> Object<B> {
    /// Rust strings cover well-formed UTF-16; the second representation retains
    /// Java strings containing unpaired surrogate code units without alteration.
    pub fn from_utf16(units: Vec<u16>) -> Self {
        match String::from_utf16(&units) {
            Ok(text) => Self::String(text),
            Err(_) => Self::StringUtf16(units),
        }
    }

    /// Consumes a decoded value and binds each Block exactly once. Nested arrays
    /// move their other values unchanged; only actual content handles are cloned
    /// by callers that deliberately share an already resolved runtime object.
    pub fn map_blocks<C>(self, bind: &mut impl FnMut(B) -> Option<C>) -> Object<C> {
        match self {
            Self::Null => Object::Null,
            Self::Integer(value) => Object::Integer(value),
            Self::Long(value) => Object::Long(value),
            Self::Float(value) => Object::Float(value),
            Self::String(value) => Object::String(value),
            Self::StringUtf16(value) => Object::StringUtf16(value),
            Self::Character(value) => Object::Character(value),
            Self::Block(value) => bind(value).map_or(Object::Null, Object::Block),
            Self::Content(kind, id) => Object::Content(kind, id),
            Self::IntSeq(value) => Object::IntSeq(value),
            Self::Point2(value) => Object::Point2(value),
            Self::Point2Array(value) => Object::Point2Array(value),
            Self::BlockTechNode(value) => bind(value).map_or(Object::Null, Object::BlockTechNode),
            Self::TechNode(kind, id) => Object::TechNode(kind, id),
            Self::Boolean(value) => Object::Boolean(value),
            Self::Double(value) => Object::Double(value),
            Self::Building(value) => Object::Building(value),
            Self::BuildingBox(value) => Object::BuildingBox(value),
            Self::LAccess(value) => Object::LAccess(value),
            Self::Bytes(value) => Object::Bytes(value),
            Self::Booleans(value) => Object::Booleans(value),
            Self::Unit(value) => Object::Unit(value),
            Self::UnitBox(value) => Object::UnitBox(value),
            Self::Vec2Array(value) => Object::Vec2Array(value),
            Self::Vec2(value) => Object::Vec2(value),
            Self::Team(value) => Object::Team(value),
            Self::Ints(value) => Object::Ints(value),
            Self::Objects(values) => Object::Objects(
                values
                    .into_iter()
                    .map(|value| value.map_blocks(bind))
                    .collect(),
            ),
            Self::UnitCommand(value) => Object::UnitCommand(value),
        }
    }
}

impl WireObject {
    pub fn resolve_blocks(
        self,
        blocks: &crate::world::BlockStore,
        mut map_block: impl FnMut(ContentId) -> Option<ContentId>,
    ) -> Object {
        self.map_blocks(&mut |id| {
            map_block(id).and_then(|id| blocks.get(id as usize).map(|block| block.reference()))
        })
    }

    pub(crate) fn validate_block_tech_nodes(
        &self,
        blocks: &crate::world::BlockStore,
    ) -> io::Result<()> {
        match self {
            Self::BlockTechNode(id) if blocks.get(*id as usize).is_none() => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "TechNode content is not a live UnlockableContent",
                ));
            }
            Self::Objects(values) => {
                for value in values {
                    value.validate_block_tech_nodes(blocks)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// Apply the save's temporary content mapper before binding original Blocks.
/// Unlike contentType, techNodeType dereferences its result immediately.
pub fn map_wire_content(
    object: &mut WireObject,
    map: &impl Fn(ContentType, ContentId) -> Option<ContentId>,
) -> io::Result<()> {
    let missing_node_owner = || io::Error::new(
        io::ErrorKind::InvalidData,
        "TechNode content is not a live UnlockableContent",
    );
    match object {
        Object::BlockTechNode(id) => {
            *id = map(ContentType::Block, *id).ok_or_else(missing_node_owner)?;
        }
        Object::TechNode(kind, id) => {
            *id = map(*kind, *id).ok_or_else(missing_node_owner)?;
        }
        Object::Block(id) => match map(ContentType::Block, *id) {
            Some(mapped) => *id = mapped,
            None => *object = Object::Null,
        },
        Object::Content(kind, id) => match map(*kind, *id) {
            Some(mapped) => *id = mapped,
            None => *object = Object::Null,
        },
        Object::UnitCommand(id) => {
            *object = map(ContentType::UnitCommand, *id as ContentId)
                .map_or(Object::Null, |id| Object::UnitCommand(id as u16));
        }
        Object::Objects(values) => {
            for value in values {
                map_wire_content(value, map)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Applies readObject's immediate entity lookup after decoding a non-boxed value.
/// Logic memory uses boxed references and deliberately does not call this step.
pub fn resolve_object_entities(
    mut object: Object,
    building: &impl Fn(TilePosition) -> Option<BuildingRef>,
    unit: &impl Fn(EntityId) -> Option<UnitRef>,
) -> Object {
    match &mut object {
        Object::Objects(values) => {
            for value in values {
                unbox_entity(value, building, unit);
            }
        }
        value => unbox_entity(value, building, unit),
    }
    object
}

/// MemoryBlock.afterReadAll and LogicBlock.read unbox only the top-level object.
pub(crate) fn unbox_entity(
    object: &mut Object,
    building: &impl Fn(TilePosition) -> Option<BuildingRef>,
    unit: &impl Fn(EntityId) -> Option<UnitRef>,
) {
    match object {
        Object::BuildingBox(position) => {
            *object = building(*position).map_or(Object::Null, Object::Building);
        }
        Object::UnitBox(id) => *object = unit(*id).map_or(Object::Null, Object::Unit),
        _ => {}
    }
}

/// TypeIO's actual content owners, separate from the mutable gameplay
/// stores (notably world.processors while a MemoryBuild is being read).
pub struct ObjectContent<'a> {
    pub registry: &'a crate::content::ContentRegistry,
    pub blocks: &'a crate::world::BlockStore,
    pub items: &'a [crate::type_::Item],
    pub liquids: &'a [crate::type_::Liquid],
    pub weathers: &'a [crate::type_::Weather],
    pub planets: &'a [crate::type_::Planet],
    pub presets: &'a [crate::type_::SectorPreset],
}

impl<'a> ObjectContent<'a> {
    pub fn new(
        world: &'a crate::core::World,
        registry: &'a crate::content::ContentRegistry,
        weathers: &'a [crate::type_::Weather],
        services: &'a crate::core::runtime_context::RuntimeServices<'_>,
    ) -> Self {
        Self {
            registry,
            blocks: &world.blocks,
            items: &world.items,
            liquids: &world.liquids,
            weathers,
            planets: services.planets,
            presets: services.presets,
        }
    }

    pub(crate) fn tech_node_exists(
        &self,
        units: &crate::entities::UnitWorld,
        key: crate::ctype::ContentKey,
    ) -> io::Result<bool> {
        let index = key.id as usize;
        Ok(match key.content_type {
            ContentType::Block => self.blocks[index].tech_node.is_some(),
            ContentType::Item => self.items[index].unlockable.tech_node.is_some(),
            ContentType::Liquid => self.liquids[index].unlockable.tech_node.is_some(),
            ContentType::Unit => units.unit_type(key.id).unlockable.tech_node.is_some(),
            ContentType::Status => units.status_effects[index].unlockable.tech_node.is_some(),
            ContentType::Weather => self.weathers[index].unlockable.tech_node.is_some(),
            ContentType::Planet => self.planets[index].unlockable.tech_node.is_some(),
            ContentType::Sector => self.presets[index].unlockable.tech_node.is_some(),
            ContentType::Team => self.registry.team_entry_ref(key.id).tech_node.is_some(),
            _ => return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "TechNode content is not a live UnlockableContent",
            )),
        })
    }
}

/// TypeIO tag 9 reads the node on the original UnlockableContent, not the
/// unlocked/researched state used by NetworkIO's campaign writer.
pub fn tech_node_exists(
    logic: &crate::core::Logic,
    registry: &crate::content::ContentRegistry,
    planets: &[crate::type_::Planet],
    presets: &[crate::type_::SectorPreset],
    key: crate::ctype::ContentKey,
) -> io::Result<bool> {
    ObjectContent {
        registry,
        blocks: &logic.world.blocks,
        items: &logic.world.items,
        liquids: &logic.world.liquids,
        weathers: &logic.weather.definitions,
        planets,
        presets,
    }
    .tech_node_exists(&logic.units, key)
}

/// Resolves ContentLoader's live lookup. A TechNode tag dereferences an actual
/// UnlockableContent.techNode; an invalid content reference is not a null node.
pub fn resolve_object_content(
    object: &mut Object,
    registry: &crate::content::ContentRegistry,
    blocks: &crate::world::BlockStore,
    tech_node_exists: &impl Fn(crate::ctype::ContentKey) -> io::Result<bool>,
) -> io::Result<()> {
    match object {
        Object::Content(kind, id) => {
            if *id < 0 || *id as usize >= registry.count(*kind) {
                *object = Object::Null;
            }
        }
        Object::UnitCommand(id) => {
            if *id as usize >= registry.count(ContentType::UnitCommand) {
                *object = Object::Null;
            }
        }
        Object::TechNode(kind, id) => {
            if *id < 0
                || *id as usize >= registry.count(*kind)
                || !matches!(
                    *kind,
                    ContentType::Item
                        | ContentType::Block
                        | ContentType::Liquid
                        | ContentType::Status
                        | ContentType::Unit
                        | ContentType::Weather
                        | ContentType::Sector
                        | ContentType::Planet
                        | ContentType::Team
                )
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "TechNode content is not a live UnlockableContent",
                ));
            }
            if !tech_node_exists(crate::ctype::ContentKey {
                content_type: *kind,
                id: *id,
            })? {
                *object = Object::Null;
            }
        }
        Object::BlockTechNode(reference) => {
            if blocks.resolve(reference).tech_node.is_none() {
                *object = Object::Null;
            }
        }
        Object::Objects(values) => {
            for value in values {
                resolve_object_content(value, registry, blocks, tech_node_exists)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn read_object_net<R: Read>(
    input: &mut Reads<R>,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    registry: &crate::content::ContentRegistry,
    tech_node_exists: &impl Fn(crate::ctype::ContentKey) -> io::Result<bool>,
) -> io::Result<Object> {
    // Generated CallPacket.handled() uses TypeIO.readObjectSafe for Object fields.
    let object = read_object_safe(input)?;
    object.validate_block_tech_nodes(&world.blocks)?;
    let mut object = object.resolve_blocks(&world.blocks, Some);
    resolve_object_content(&mut object, registry, &world.blocks, tech_node_exists)?;
    Ok(resolve_object_entities(
        object,
        &|position| world.current_build_ref(position),
        &|id| units.unit_ref(id),
    ))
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

pub fn write_object<W: Write>(
    output: &mut Writes<W>,
    object: &Object,
    position: &impl Fn(&BuildingRef) -> TilePosition,
) -> io::Result<()> {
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
        Object::StringUtf16(value) => {
            output.write_u8(4)?;
            write_string_utf16(output, Some(value))
        }
        Object::Character(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unknown object type: class java.lang.Character",
        )),
        Object::Content(kind, id) => {
            output.write_u8(5)?;
            write_content(output, *kind, *id)
        }
        Object::Block(reference) => {
            output.write_u8(5)?;
            write_content(output, ContentType::Block, reference.id())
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
        Object::BlockTechNode(reference) => {
            output.write_u8(9)?;
            write_content(output, ContentType::Block, reference.id())
        }
        Object::Boolean(value) => {
            output.write_u8(10)?;
            output.write_bool(*value)
        }
        Object::Double(value) => {
            output.write_u8(11)?;
            output.write_f64(*value)
        }
        Object::Building(reference) => {
            output.write_u8(12)?;
            output.write_i32(position(reference))
        }
        Object::BuildingBox(saved) => {
            output.write_u8(12)?;
            output.write_i32(*saved)
        }
        Object::LAccess(access) => {
            output.write_u8(13)?;
            output.write_i16(*access as i16)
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
        Object::Unit(reference) => {
            output.write_u8(17)?;
            output.write_i32(reference.current_id())
        }
        Object::UnitBox(id) => {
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
                write_object(output, value, position)?;
            }
            Ok(())
        }
        Object::UnitCommand(id) => {
            // UnitCommand now extends MappableContent. The preceding Content
            // branch in Java handles it; tag 23 remains readable for old data.
            output.write_u8(5)?;
            write_content(output, ContentType::UnitCommand, *id as ContentId)
        }
    }
}

pub fn read_object<R: Read>(input: &mut Reads<R>) -> io::Result<WireObject> {
    read_object_with_options(input, false, true)
}
/// TypeIO.readObject(read, false, mapper). Only contentType consults the
/// supplied dictionary; techNodeType and legacy unitCommandType use Vars.content.
pub fn read_object_mapped<R: Read>(
    input: &mut Reads<R>,
    mapper: &dyn Fn(ContentType, ContentId) -> Option<ContentId>,
) -> io::Result<WireObject> {
    let kind = input.read_u8()?;
    read_object_type_mapped(input, kind, false, true, mapper)
}
pub fn read_object_safe<R: Read>(input: &mut Reads<R>) -> io::Result<WireObject> {
    read_object_with_options(input, true, true)
}
pub fn read_object_with_options<R: Read>(
    input: &mut Reads<R>,
    safe: bool,
    allow_arrays: bool,
) -> io::Result<WireObject> {
    let kind = input.read_u8()?;
    read_object_type(input, kind, safe, allow_arrays)
}
pub fn read_object_type<R: Read>(
    input: &mut Reads<R>,
    kind: u8,
    safe: bool,
    allow_arrays: bool,
) -> io::Result<WireObject> {
    read_object_type_mapped(input, kind, safe, allow_arrays, &|_, id| Some(id))
}
fn read_object_type_mapped<R: Read>(
    input: &mut Reads<R>,
    kind: u8,
    safe: bool,
    allow_arrays: bool,
    mapper: &dyn Fn(ContentType, ContentId) -> Option<ContentId>,
) -> io::Result<WireObject> {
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
                Object::from_utf16(input.read_utf16_limited(if safe { 1200 } else { 0 })?)
            }
        }
        5 => {
            let (kind, id) = read_content(input)?;
            let Some(id) = mapper(kind, id) else {
                return Ok(Object::Null);
            };
            if kind == ContentType::Block {
                Object::Block(id)
            } else if kind == ContentType::UnitCommand {
                Object::UnitCommand(id as u16)
            } else {
                Object::Content(kind, id)
            }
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
            if kind == ContentType::Block {
                Object::BlockTechNode(id)
            } else {
                Object::TechNode(kind, id)
            }
        }
        10 => Object::Boolean(input.read_bool()?),
        11 => Object::Double(input.read_f64()?),
        12 => Object::BuildingBox(input.read_i32()?),
        13 => {
            let ordinal = input.read_i16()?;
            Object::LAccess(*LAccess::ALL.get(ordinal as usize).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, format!("Unknown LAccess: {ordinal}"))
            })?)
        }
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
        17 => Object::UnitBox(input.read_i32()?),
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
                    .map(|_| {
                        let kind = input.read_u8()?;
                        read_object_type_mapped(input, kind, safe, false, mapper)
                    })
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
pub fn write_string_utf16<W: Write>(
    output: &mut Writes<W>,
    value: Option<&[u16]>,
) -> io::Result<()> {
    match value {
        Some(value) => {
            output.write_u8(1)?;
            output.write_utf16(value)
        }
        None => output.write_u8(0),
    }
}
pub fn read_string_utf16<R: Read>(input: &mut Reads<R>) -> io::Result<Option<Vec<u16>>> {
    if input.read_i8()? != 0 {
        Ok(Some(input.read_utf16()?))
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
pub fn write_tile<W: Write>(output: &mut Writes<W>, tile: Option<&TileRef>) -> io::Result<()> {
    output.write_i32(tile.map_or(-1, TileRef::pos))
}
pub fn read_tile<R: Read>(input: &mut Reads<R>, tiles: &Tiles) -> io::Result<Option<TileRef>> {
    Ok(tiles.getp(input.read_i32()?).map(Tile::object_ref))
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
pub fn read_item_stacks<R: Read>(
    input: &mut Reads<R>,
    item_count: usize,
) -> io::Result<Vec<ItemStack>> {
    let length = array_length(input.read_i16()? as i32)?;
    (0..length)
        .map(|_| {
            let mut stack = read_items(input)?;
            // readItems(read) constructs a new ItemStack, unlike the unit
            // mutator readItems(read, stack) which keeps a null item.
            if stack.item as usize >= item_count {
                stack.item = crate::content::Items::COPPER;
            }
            Ok(stack)
        })
        .collect()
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
pub fn read_liquid_stacks<R: Read>(
    input: &mut Reads<R>,
    liquid_count: usize,
) -> io::Result<Vec<LiquidStack>> {
    let length = array_length(input.read_i16()? as i32)?;
    (0..length)
        .map(|_| {
            let id = input.read_i16()?;
            let liquid = if id as usize >= liquid_count { -1 } else { id };
            Ok(LiquidStack::new(liquid, input.read_f32()?))
        })
        .collect()
}
pub fn write_color<W: Write>(output: &mut Writes<W>, color: Color) -> io::Result<()> {
    output.write_i32(color.rgba() as i32)
}
pub fn read_color<R: Read>(input: &mut Reads<R>) -> io::Result<Color> {
    Ok(Color::rgba8888(input.read_i32()? as u32))
}

pub fn write_marker_control<W: Write>(
    output: &mut Writes<W>,
    control: crate::logic::LMarkerControl,
) -> io::Result<()> {
    output.write_u8(control as u8)
}
pub fn read_marker_control<R: Read>(
    input: &mut Reads<R>,
) -> io::Result<crate::logic::LMarkerControl> {
    let index = input.read_u8()? as usize;
    crate::logic::LMarkerControl::ALL
        .get(index)
        .copied()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Unknown marker control"))
}

pub fn write_rules<W: Write>(
    output: &mut Writes<W>,
    rules: &crate::game::Rules,
    registry: &crate::content::ContentRegistry,
    blocks: &crate::world::BlockStore,
) -> io::Result<()> {
    let string = super::json_io::write(rules, registry, blocks)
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

// TypeIO sends objective data as length-prefixed UTF-8 JSON, not the UBJSON
// used by the save file's markers region or a TypeIO nullable string.
fn write_objective_json<W: Write>(
    output: &mut Writes<W>,
    value: Result<serde_json::Value, String>,
) -> io::Result<()> {
    let value = value.map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let text = super::json_io::write_value(&value);
    output.write_i32(text.len() as i32)?;
    output.write_all(text.as_bytes())
}
fn read_objective_json<R: Read>(
    input: &mut Reads<R>,
    length: usize,
) -> io::Result<serde_json::Value> {
    let bytes = input.read_bytes(length)?;
    super::json_reader::parse(&String::from_utf8_lossy(&bytes).replace("io.anuke.", ""))
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}
pub fn write_objectives<W: Write>(
    output: &mut Writes<W>,
    objectives: &crate::game::MapObjectives,
    registry: &crate::content::ContentRegistry,
    blocks: &crate::world::BlockStore,
) -> io::Result<()> {
    write_objective_json(output, objectives.to_json(registry, blocks))
}
pub fn read_objectives<R: Read>(
    input: &mut Reads<R>,
    registry: &crate::content::ContentRegistry,
) -> io::Result<crate::game::MapObjectives> {
    let length = array_length(input.read_i32()?)?;
    if length >= 60_000 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Objectives bytes too long: {length}"),
        ));
    }
    crate::game::MapObjectives::from_json(&read_objective_json(input, length)?, registry)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}
pub fn write_objective_marker<W: Write>(
    output: &mut Writes<W>,
    marker: &crate::game::ObjectiveMarker,
    registry: &crate::content::ContentRegistry,
    blocks: &crate::world::BlockStore,
) -> io::Result<()> {
    write_objective_json(output, marker.to_json(registry, blocks))
}
pub fn read_objective_marker<R: Read>(
    input: &mut Reads<R>,
    registry: &crate::content::ContentRegistry,
) -> io::Result<crate::game::ObjectiveMarker> {
    let length = array_length(input.read_i32()?)?;
    if length > MAX_BYTE_ARRAY_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Objective marker too long",
        ));
    }
    crate::game::ObjectiveMarker::from_json(&read_objective_json(input, length)?, registry)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

pub fn read_plan<R: Read>(
    input: &mut Reads<R>,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    header: &super::save_version::ContentHeader,
    content: &ObjectContent<'_>,
) -> io::Result<Option<crate::entities::units::BuildPlan>> {
    use crate::entities::units::BuildPlan;
    use std::rc::Rc;
    let kind = input.read_u8()?;
    let Point2 { x, y } = Point2::unpack(input.read_i32()?);
    // Matches TypeIO.readPlan's early return for plans outside the loaded world.
    if world.tile(x, y).is_none() {
        return Ok(None);
    }
    let plan = if kind == 1 {
        BuildPlan::breaking(x, y, world)
    } else {
        let block = header.map_id(content.registry, ContentType::Block, input.read_i16()?);
        let rotation = Mathf::modulo_int(input.read_i8()? as i32, 4);
        let has_config = input.read_u8()? == 1;
        let config = header.resolve_boxed_object(content, units, read_object_safe(input)?)?;
        let config = resolve_object_entities(
            config,
            &|position| world.current_build_ref(position),
            &|id| units.unit_ref(id),
        );
        let config = (has_config && !matches!(config, Object::Null)).then_some(Rc::new(config));
        match block {
            Some(block) => {
                BuildPlan::configured(x, y, rotation, &world.blocks[block as usize], config)
            }
            None => BuildPlan {
                x,
                y,
                config,
                ..BuildPlan::default()
            },
        }
    };
    Ok(Some(plan))
}

pub fn write_plan<W: Write>(
    out: &mut Writes<W>,
    plan: &crate::entities::units::BuildPlan,
    position: &impl Fn(&BuildingRef) -> TilePosition,
) -> io::Result<()> {
    out.write_u8(u8::from(plan.breaking))?;
    out.write_i32(crate::arc::math::geom::Point2::pack(plan.x, plan.y))?;
    if !plan.breaking {
        out.write_i16(plan.block.as_ref().unwrap().id())?;
        out.write_i8(plan.rotation as i8)?;
        out.write_u8(1)?;
        write_object(
            out,
            plan.config.as_deref().unwrap_or(&Object::Null),
            position,
        )?;
    }
    Ok(())
}

/// TypeIO.writePlans: a nullable short-count array, not the int-count builder queue.
pub fn write_plans<W: Write>(
    output: &mut Writes<W>,
    plans: Option<&[crate::entities::units::BuildPlanRef]>,
    position: &impl Fn(&BuildingRef) -> TilePosition,
) -> io::Result<()> {
    let Some(plans) = plans else {
        return output.write_i16(-1);
    };
    output.write_i16(plans.len() as i16)?;
    for plan in plans {
        write_plan(output, &plan.borrow(), position)?;
    }
    Ok(())
}
pub fn read_plans<R: Read>(
    input: &mut Reads<R>,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    header: &super::save_version::ContentHeader,
    content: &ObjectContent<'_>,
) -> io::Result<Option<Vec<Option<crate::entities::units::BuildPlanRef>>>> {
    let length = input.read_i16()?;
    if length == -1 {
        return Ok(None);
    }
    let mut plans = Vec::with_capacity(array_length(length as i32)?);
    for _ in 0..length {
        plans.push(read_plan(input, world, units, header, content)?.map(Into::into));
    }
    Ok(Some(plans))
}

/// TypeIO.readPlansQueue: the ordinary, unbounded builder queue. The queue and
/// each plan remain nullable; a plan outside the loaded world occupies its slot.
pub fn read_plans_queue<R: Read>(
    input: &mut Reads<R>,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    header: &super::save_version::ContentHeader,
    content: &ObjectContent<'_>,
) -> io::Result<Option<crate::entities::units::BuildPlanQueue>> {
    let length = input.read_i32()?;
    if length == -1 {
        return Ok(None);
    }
    let mut plans = std::collections::VecDeque::new();
    for _ in 0..length {
        plans.push_back(match read_plan(input, world, units, header, content)? {
            Some(plan) => plan.into(),
            None => crate::entities::units::BuildPlanRef::null(),
        });
    }
    Ok(Some(plans.into()))
}

/// Player cursor previews use their own compact layout, not BuilderComp's queue.
pub fn write_client_plans<W: Write>(
    output: &mut Writes<W>,
    plans: &[crate::entities::units::BuildPlan],
    world: &crate::core::World,
    position: &impl Fn(&BuildingRef) -> TilePosition,
) -> io::Result<()> {
    output.write_i16(plans.len() as i16)?;
    for plan in plans {
        if plan.breaking {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Breaking plans should not be sent.",
            ));
        }
        output.write_i32(Point2::pack(plan.x, plan.y))?;
        let block = world.resolve_block(plan.block.as_ref().unwrap());
        output.write_i16(block.id)?;
        if block.rotate {
            output.write_i8(plan.rotation as i8)?;
        }
        let config = plan.config.as_deref().unwrap_or(&Object::Null);
        write_object(
            output,
            match config {
                Object::Null
                | Object::Integer(_)
                | Object::Long(_)
                | Object::Float(_)
                | Object::Block(_)
                | Object::Content(_, _)
                | Object::UnitCommand(_)
                | Object::Boolean(_)
                | Object::Double(_) => config,
                _ => &Object::Null,
            },
            position,
        )?;
    }
    Ok(())
}

pub fn read_client_plans<R: Read>(
    input: &mut Reads<R>,
    world: &crate::core::World,
    registry: &crate::content::ContentRegistry,
) -> io::Result<Option<Vec<crate::entities::units::BuildPlan>>> {
    use crate::entities::units::BuildPlan;
    use std::rc::Rc;
    let amount = input.read_i16()?;
    if amount == 0 {
        return Ok(None);
    }
    if amount > MAX_PLAYER_PREVIEW_PLANS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Too many plans: {amount}"),
        ));
    }
    let mut plans = Vec::new();
    for _ in 0..amount {
        let x = input.read_u16()? as i32;
        let y = input.read_u16()? as i32;
        let block = world.blocks.get(input.read_u16()? as usize).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid block ID in block plans! Client is likely using an incorrectly configured mod.",
            )
        })?;
        let rotation = if block.rotate {
            Mathf::modulo_int(input.read_i8()? as i32, 4)
        } else {
            0
        };
        let kind = input.read_u8()?;
        if !matches!(kind, 0 | 1 | 2 | 3 | 5 | 10 | 11) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Unknown plan config object type: {kind}"),
            ));
        }
        let mut config = read_object_type(input, kind, false, false)?
            .resolve_blocks(&world.blocks, Some);
        if let Object::Content(kind, id) = config {
            if id < 0 || id as usize >= registry.count(kind) {
                config = Object::Null;
            }
        }
        if let Object::UnitCommand(id) = config {
            if (id as i16) < 0 || id as usize >= registry.count(ContentType::UnitCommand) {
                config = Object::Null;
            }
        }
        plans.push(BuildPlan::configured(
            x,
            y,
            rotation,
            block,
            (!matches!(config, Object::Null)).then(|| Rc::new(config)),
        ));
    }
    Ok(Some(plans))
}

/// Original getMaxPlans includes the plan which first exceeds 500 config bytes/chars.
pub fn max_synced_plans(
    plans: &std::collections::VecDeque<crate::entities::units::BuildPlanRef>,
) -> usize {
    let mut used = plans.len().min(MAX_SYNCED_PLANS);
    let mut total = 0;
    for (index, plan) in plans.iter().take(used).enumerate() {
        match plan.borrow().config.as_deref() {
            Some(Object::Bytes(bytes)) => total += bytes.len(),
            Some(Object::String(text)) => total += text.encode_utf16().count(),
            Some(Object::StringUtf16(text)) => total += text.len(),
            _ => {}
        }
        if total > 500 {
            used = index + 1;
            break;
        }
    }
    used
}
pub fn write_plans_queue_net<W: Write>(
    output: &mut Writes<W>,
    plans: Option<&crate::entities::units::BuildPlanQueue>,
    position: &impl Fn(&BuildingRef) -> TilePosition,
) -> io::Result<()> {
    let Some(queue) = plans.filter(|queue| !queue.is_null()) else {
        return output.write_i32(-1);
    };
    let plans = queue.as_option().unwrap();
    let used = max_synced_plans(plans);
    output.write_i32(used as i32)?;
    for plan in plans.iter().take(used) {
        write_plan(output, &plan.borrow(), position)?;
    }
    Ok(())
}

pub fn read_plans_queue_net<R: Read>(
    input: &mut Reads<R>,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    content: &ObjectContent<'_>,
) -> io::Result<Option<crate::entities::units::BuildPlanQueue>> {
    let used = input.read_i32()?;
    if used == -1 {
        return Ok(None);
    }
    if used > MAX_SYNCED_PLANS as i32 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Queue too long: {used}"),
        ));
    }
    let live = super::save_version::ContentHeader {
        entries: Vec::new(),
        mapped: None,
    };
    let mut plans = std::collections::VecDeque::new();
    for _ in 0..used {
        plans.push_back(match read_plan(input, world, units, &live, content)? {
            Some(plan) => plan.into(),
            None => crate::entities::units::BuildPlanRef::null(),
        });
    }
    Ok(Some(plans.into()))
}

#[cfg(test)]
mod plan_tests {
    use super::*;
    use crate::{
        content::ContentRegistry,
        core::{Logic, World},
        entities::{
            Unit,
            units::{BuildPlan, BuildPlanQueue, unit_controller::UnitControllerKind},
        },
        io::{
            entity_save::{EntityWriter, with_entity_reader, with_test_services},
            entity_sync::{read_unit_sync_fields, write_unit_sync},
            save_version::ContentHeader,
        },
        type_::UnitType,
        world::{Block, BlockClass, BlockStore},
    };

    fn world() -> (World, ContentRegistry) {
        let mut registry = ContentRegistry::new();
        let mut blocks = BlockStore::new();
        registry.register(ContentType::Block, "air").unwrap();
        registry.register(ContentType::Block, "belt").unwrap();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut belt = Block::new(1, "belt");
        belt.rotate = true;
        blocks.declare(belt, BlockClass::Block);
        (World::new(blocks, 0, 0), registry)
    }

    #[test]
    fn unit_save_and_sync_keep_plan_slots_and_normalize_signed_rotations() -> io::Result<()> {
        let (world, mut registry) = world();
        registry.register(ContentType::Unit, "builder").unwrap();
        let mut logic = Logic::new(world, vec![], 1);
        let local_player = logic.players.create();
        let def = UnitType::new(0, "builder");
        let mut unit = Unit::new(7, &def, 1);
        logic.units.unit_types.insert(0, def.into());
        let reference = unit.unit_ref();
        logic.world.resize(3, 1);
        let (world, units) = (&logic.world, &logic.units);
        let belt = &world.blocks[1];
        unit.plans.extend([
            BuildPlan::new(0, 0, -1, belt).into(),
            BuildPlan::breaking(2, 0, world).into(),
            BuildPlan::new(1, 0, 6, belt).into(),
        ]);
        let mut save = Vec::new();
        let mut sync = Vec::new();
        let mut null_sync = Vec::new();
        let writer = EntityWriter {
            world,
            units,
            registry: &registry,
            fog: false,
        };
        writer.write_unit(&mut save, &unit, None)?;
        write_unit_sync(&unit, world, units, false, &registry, None, &mut sync)?;
        unit.plans = BuildPlanQueue::null();
        write_unit_sync(&unit, world, units, false, &registry, None, &mut null_sync)?;
        logic.units.store_group_unit(unit);

        // The middle removal is outside the receiving world. It still owns a slot.
        logic.world.resize(2, 1);
        let header = ContentHeader {
            entries: vec![],
            mapped: None,
        };
        let loaded = with_test_services(&registry, |services| {
            with_entity_reader(&mut logic, &registry, &header, services, |reader| {
                reader.read_unit(&mut save.as_slice(), 3, Some(8))
            })
        })?;
        let receive = |logic: &mut Logic, mut packet: &[u8], local| {
            with_test_services(&registry, |services| {
                read_unit_sync_fields(&reference, logic, &registry, &mut packet, local, 1, services)
            })
        };
        receive(&mut logic, &sync, local_player)?;
        let loaded = logic.units.resolve_ref(&logic.world, &loaded, None);
        for queue in [&loaded.plans, &logic.units.units[&7].plans] {
            let plans = queue.as_option().unwrap();
            assert_eq!(plans.len(), 3);
            assert!(plans[1].is_null());
            for (index, x, rotation) in [(0, 0, 3), (2, 1, 2)] {
                let plan = plans[index].borrow();
                assert_eq!((plan.x, plan.rotation), (x, rotation));
                assert_eq!(plan.block, Some(logic.world.block_ref(1)));
            }
        }
        let unit = logic.units.units.get_mut(&7).unwrap();
        let first = unit.plans.front().unwrap().clone();
        unit.controller = UnitControllerKind::Player(
            logic.players.player(local_player).reference.clone(),
        );
        unit.x = 12.0;
        unit.rotation = 45.0;
        receive(&mut logic, &null_sync, local_player)?;
        let unit = &logic.units.units[&7];
        assert!(unit.plans.front().unwrap().ptr_eq(&first));
        assert_eq!((unit.x, unit.x_last, unit.x_target), (12.0, 12.0, 12.0));
        assert_eq!(
            (unit.rotation, unit.rotation_last, unit.rotation_target),
            (45.0, 45.0, 45.0)
        );
        // A different allocation reusing the local ID is not the local controller.
        logic.units.units.get_mut(&7).unwrap().controller =
            UnitControllerKind::Player(logic.players.create_pending(local_player));
        receive(&mut logic, &null_sync, local_player)?;
        let unit = &logic.units.units[&7];
        assert!(unit.plans.is_null());
        assert_eq!((unit.x, unit.x_last, unit.x_target), (12.0, 12.0, 0.0));
        Ok(())
    }

    #[test]
    fn preview_normalizes_only_present_rotation_bytes() -> io::Result<()> {
        let (world, registry) = world();
        let bytes = [
            0, 2, // count
            0, 1, 0, 2, 0, 1, 0xfb, 0, // belt: -5 mod 4
            0, 2, 0, 2, 0, 0, 10, 1, // air: no rotation, boolean config
        ];
        let plans =
            read_client_plans(&mut Reads::new(bytes.as_slice()), &world, &registry)?.unwrap();
        assert_eq!((plans[0].rotation, plans[1].rotation), (3, 0));
        assert!(matches!(
            plans[1].config.as_deref(),
            Some(Object::Boolean(true))
        ));
        Ok(())
    }
}
