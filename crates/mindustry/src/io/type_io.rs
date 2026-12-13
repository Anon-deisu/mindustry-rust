// Source: core/src/mindustry/io/TypeIO.java
//! Wire content ordinals bind to original Block and UnitType objects at the runtime boundary.
use super::data::{Reads, Writes};
use crate::arc::{
    graphics::Color,
    math::{Vec2, geom::Point2},
};
use crate::ctype::{ContentKey, ContentRef, ContentType};
use crate::content::TechNodeRef;
use crate::world::BuildingRef;
use crate::entities::UnitRef;
use crate::type_::{ItemStackRef, ItemStackArrayRef, LiquidStack};
use crate::{ContentId, EntityId, TeamId, TilePosition};
use std::io::{self, Read, Write};
use std::cell::{Ref, RefCell, RefMut};
use std::rc::Rc;

pub const MAX_ARRAY_SIZE: usize = 1000;
pub const MAX_BYTE_ARRAY_SIZE: usize = 40_000;
pub const MAX_SYNCED_PLANS: usize = 20;
pub const MAX_PLAYER_PREVIEW_PLANS: i16 = 1000;

/// A mutable Java object body. Cloning a configuration or retaining an event
/// keeps the same array/point allocation; only explicit copy operations allocate.
pub struct ObjectValueRef<T>(Rc<RefCell<T>>);
pub type ObjectArrayRef<T> = ObjectValueRef<Vec<T>>;
impl<T> Clone for ObjectValueRef<T> {
    fn clone(&self) -> Self { Self(self.0.clone()) }
}
impl<T> std::fmt::Debug for ObjectValueRef<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ObjectValueRef").field(&self.allocation_id()).finish()
    }
}
impl<T> From<T> for ObjectValueRef<T> {
    fn from(value: T) -> Self { Self(Rc::new(RefCell::new(value))) }
}
impl<T> ObjectValueRef<T> {
    pub fn borrow(&self) -> Ref<'_, T> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, T> { self.0.borrow_mut() }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
}
impl<T> ObjectValueRef<Vec<T>> {
    pub fn len(&self) -> usize { self.borrow().len() }
    pub fn is_empty(&self) -> bool { self.borrow().is_empty() }
}
impl<T> FromIterator<T> for ObjectValueRef<Vec<T>> {
    fn from_iter<I: IntoIterator<Item=T>>(items: I) -> Self {
        items.into_iter().collect::<Vec<_>>().into()
    }
}

#[derive(Clone, Debug)]
pub enum Object<B = ContentRef, E = BuildingRef, N = TechNodeRef> {
    Null,
    Integer(i32),
    Long(i64),
    Float(f32),
    String(String),
    StringUtf16(Vec<u16>),
    Block(B),
    Weather(ContentRef),
    TeamEntry(ContentRef),
    Item(ContentRef),
    Liquid(ContentRef),
    Status(ContentRef),
    UnitType(ContentRef),
    Content(ContentType, ContentId),
    IntSeq(ObjectArrayRef<i32>),
    Point2(ObjectValueRef<Point2>),
    Point2Array(ObjectArrayRef<ObjectValueRef<Point2>>),
    TechNode(N),
    Boolean(bool),
    Double(f64),
    Building(E),
    LAccess(i16),
    Bytes(ObjectArrayRef<u8>),
    Booleans(ObjectArrayRef<bool>),
    Unit(UnitRef),
    /// TypeIO.UnitBox retains a decoded unit ID until the original boxed-read boundary unboxes it.
    UnitBox(ObjectValueRef<EntityId>),
    Vec2Array(ObjectArrayRef<ObjectValueRef<Vec2>>),
    Vec2(ObjectValueRef<Vec2>),
    Team(TeamId),
    Ints(ObjectArrayRef<i32>),
    Objects(ObjectArrayRef<Object<B, E, N>>),
    UnitCommand(u16),
}
/// Pure decoded document values retain content coordinates and explicit UnitBox
/// values. Entity IDs bind through the original owner before entering runtime slots.
pub type WireObject = Object<ContentId, TilePosition, ContentKey>;
/// Runtime reads bind each tag-9 value immediately, while ordinary Block/entity
/// coordinates retain their existing later binding boundary.
pub type BoundWireObject = Object<ContentId, TilePosition>;

impl<B, E, N> Object<B, E, N> {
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
    pub fn map_blocks<C>(self, bind: &mut impl FnMut(B) -> Option<C>) -> Object<C, E, N>
    where B: Clone, E: Clone, N: Clone {
        match self {
            Self::Null => Object::Null,
            Self::Integer(value) => Object::Integer(value),
            Self::Long(value) => Object::Long(value),
            Self::Float(value) => Object::Float(value),
            Self::String(value) => Object::String(value),
            Self::StringUtf16(value) => Object::StringUtf16(value),
            Self::Block(value) => bind(value).map_or(Object::Null, Object::Block),
            Self::Weather(value) => Object::Weather(value),
            Self::TeamEntry(value) => Object::TeamEntry(value),
            Self::Item(value) => Object::Item(value),
            Self::Liquid(value) => Object::Liquid(value),
            Self::Status(value) => Object::Status(value),
            Self::UnitType(value) => Object::UnitType(value),
            Self::Content(kind, id) => Object::Content(kind, id),
            Self::IntSeq(value) => Object::IntSeq(value),
            Self::Point2(value) => Object::Point2(value),
            Self::Point2Array(value) => Object::Point2Array(value),
            Self::TechNode(value) => Object::TechNode(value),
            Self::Boolean(value) => Object::Boolean(value),
            Self::Double(value) => Object::Double(value),
            Self::Building(value) => Object::Building(value),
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
                values.borrow().iter().cloned().map(|value| value.map_blocks(bind)).collect(),
            ),
            Self::UnitCommand(value) => Object::UnitCommand(value),
        }
    }
}

impl<B, E, N> Object<B, E, N> {
    /// Binds decoded Building positions once, preserving each already-bound
    /// Block handle and moving the remaining values without an object copy.
    pub fn map_buildings<F>(self, bind: &mut impl FnMut(E) -> Option<F>) -> Object<B, F, N>
    where B: Clone, E: Clone, N: Clone {
        match self {
            Self::Null => Object::Null,
            Self::Integer(value) => Object::Integer(value),
            Self::Long(value) => Object::Long(value),
            Self::Float(value) => Object::Float(value),
            Self::String(value) => Object::String(value),
            Self::StringUtf16(value) => Object::StringUtf16(value),
            Self::Block(value) => Object::Block(value),
            Self::Weather(value) => Object::Weather(value),
            Self::TeamEntry(value) => Object::TeamEntry(value),
            Self::Item(value) => Object::Item(value),
            Self::Liquid(value) => Object::Liquid(value),
            Self::Status(value) => Object::Status(value),
            Self::UnitType(value) => Object::UnitType(value),
            Self::Content(kind, id) => Object::Content(kind, id),
            Self::IntSeq(value) => Object::IntSeq(value),
            Self::Point2(value) => Object::Point2(value),
            Self::Point2Array(value) => Object::Point2Array(value),
            Self::TechNode(value) => Object::TechNode(value),
            Self::Boolean(value) => Object::Boolean(value),
            Self::Double(value) => Object::Double(value),
            Self::Building(value) => bind(value).map_or(Object::Null, Object::Building),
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
                values.borrow().iter().cloned().map(|value| value.map_buildings(bind)).collect(),
            ),
            Self::UnitCommand(value) => Object::UnitCommand(value),
        }
    }
}

impl<N: Clone> Object<ContentId, TilePosition, N> {
    pub fn resolve_blocks(
        self,
        blocks: &crate::world::BlockStore,
        mut map_block: impl FnMut(ContentId) -> Option<ContentId>,
    ) -> Object<ContentRef, TilePosition, N> {
        self.map_blocks(&mut |id| {
            map_block(id).and_then(|id| blocks.get(id as usize).map(|block| block.reference()))
        })
    }
}

/// Save and schematic dictionaries remap ordinary content coordinates. A bound
/// TechNode retains its original identity; a pure wire node is mapped by its
/// actual node-reader callback when bind_tech_nodes consumes it.
pub fn map_wire_content<N>(
    object: &mut Object<ContentId, TilePosition, N>,
    map: &impl Fn(ContentType, ContentId) -> Option<ContentId>,
) {
    match object {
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
            for value in values.borrow_mut().iter_mut() {
                map_wire_content(value, map);
            }
        }
        _ => {}
    }
}

/// Bind pure document tag-9 coordinates once through the actual owner.
pub fn bind_tech_nodes<B: Clone, E: Clone>(
    object: Object<B, E, ContentKey>,
    tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
) -> io::Result<Object<B, E>> {
    Ok(match object {
        Object::Null => Object::Null,
        Object::Integer(value) => Object::Integer(value),
        Object::Long(value) => Object::Long(value),
        Object::Float(value) => Object::Float(value),
        Object::String(value) => Object::String(value),
        Object::StringUtf16(value) => Object::StringUtf16(value),
        Object::Block(value) => Object::Block(value),
        Object::Weather(value) => Object::Weather(value),
        Object::TeamEntry(value) => Object::TeamEntry(value),
        Object::Item(value) => Object::Item(value),
            Object::Liquid(value) => Object::Liquid(value),
            Object::Status(value) => Object::Status(value),
            Object::UnitType(value) => Object::UnitType(value),
        Object::IntSeq(value) => Object::IntSeq(value),
        Object::Point2(value) => Object::Point2(value),
        Object::Point2Array(value) => Object::Point2Array(value),
        Object::Boolean(value) => Object::Boolean(value),
        Object::Double(value) => Object::Double(value),
        Object::Building(value) => Object::Building(value),
        Object::LAccess(value) => Object::LAccess(value),
        Object::Bytes(value) => Object::Bytes(value),
        Object::Booleans(value) => Object::Booleans(value),
        Object::Unit(value) => Object::Unit(value),
        Object::UnitBox(value) => Object::UnitBox(value),
        Object::Vec2Array(value) => Object::Vec2Array(value),
        Object::Vec2(value) => Object::Vec2(value),
        Object::Team(value) => Object::Team(value),
        Object::Ints(value) => Object::Ints(value),
        Object::UnitCommand(value) => Object::UnitCommand(value),
        Object::Content(kind, id) => Object::Content(kind, id),
        Object::TechNode(key) => tech_node(key)?.map_or(Object::Null, Object::TechNode),
        Object::Objects(values) => Object::Objects(
            values.borrow().iter().cloned().map(|value| bind_tech_nodes(value, tech_node))
                .collect::<io::Result<_>>()?,
        ),
    })
}

/// Applies readObject's immediate entity lookup after decoding a non-boxed value.
/// Unit objects retain the lookup result; later ID reuse does not replace them.
/// Logic memory uses boxed references and deliberately does not call this step.
pub fn resolve_object_entities(
    object: Object<ContentRef, TilePosition>,
    building: &impl Fn(TilePosition) -> Option<BuildingRef>,
    unit: &impl Fn(EntityId) -> Option<UnitRef>,
) -> Object {
    let mut object = object.map_buildings(&mut |position| building(position));
    resolve_object_units(&mut object, unit);
    object
}

fn resolve_object_units(object: &mut Object, unit: &impl Fn(EntityId) -> Option<UnitRef>) {
    match object {
        Object::UnitBox(value) => {
            let id = *value.borrow();
            *object = unit(id).map_or(Object::Null, Object::Unit);
        }
        Object::Objects(values) => {
            for value in values.borrow_mut().iter_mut() {
                resolve_object_units(value, unit);
            }
        }
        _ => {}
    }
}

/// Resolve ordinary content coordinates. TechNode values have already captured
/// the original content.tech_node at their decoder's tag-9 boundary.
pub fn resolve_object_content<E>(
    object: &mut Object<ContentRef, E>,
    registry: &crate::content::ContentRegistry,
    blocks: &crate::world::BlockStore,
) -> io::Result<()> {
    match object {
        Object::Content(kind, id) => {
            if *id < 0 || *id as usize >= registry.count(*kind) {
                *object = Object::Null;
            } else if *kind == ContentType::Item {
                *object = Object::Item(registry.item_reference(*id));
            } else if *kind == ContentType::Liquid {
                *object = Object::Liquid(registry.liquid_reference(*id));
            } else if *kind == ContentType::Status {
                *object = Object::Status(registry.status_reference(*id));
            } else if *kind == ContentType::Weather {
                *object = Object::Weather(registry.weather_reference(*id));
            } else if *kind == ContentType::Team {
                *object = Object::TeamEntry(registry.team_entry_reference(*id));
            } else if *kind == ContentType::Unit {
                *object = Object::UnitType(registry.unit_reference(*id));
            }
        }
        Object::UnitCommand(id) => {
            if *id as usize >= registry.count(ContentType::UnitCommand) {
                *object = Object::Null;
            }
        }
        Object::Objects(values) => {
            for value in values.borrow_mut().iter_mut() {
                resolve_object_content(value, registry, blocks)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Bind TeamEntry wire ordinals at the read boundary against the live owner.
/// Already-bound values keep their original identity through later ID reuse.
pub fn bind_team_entries<E, N>(
    object: &mut Object<ContentRef, E, N>,
    entries: &crate::type_::TeamEntryStore,
) -> io::Result<()> {
    match object {
        Object::Content(ContentType::Team, id) => {
            *object = entries.current(*id).map_or(Object::Null, Object::TeamEntry);
        }
        Object::Objects(values) => {
            for value in values.borrow_mut().iter_mut() { bind_team_entries(value, entries)?; }
        }
        _ => {}
    }
    Ok(())
}

/// Binds remapped plan values to their actual UnitType, including nested configs.
pub fn bind_unit_types<E, N>(
    object: &mut Object<ContentRef, E, N>,
    units: &crate::entities::UnitWorld,
) {
    match object {
        Object::Content(ContentType::Unit, id) => {
            *object = Object::UnitType(units.unit_type_ref(*id));
        }
        Object::Objects(values) => {
            for value in values.borrow_mut().iter_mut() {
                bind_unit_types(value, units);
            }
        }
        _ => {}
    }
}

pub fn read_object_net<R: Read>(
    input: &mut Reads<R>,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    registry: &crate::content::ContentRegistry,
    tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
) -> io::Result<Object> {
    let object = read_object_bound(input, tech_node)?;
    let mut object = object.resolve_blocks(&world.blocks, Some);
    resolve_object_content(&mut object, registry, &world.blocks)?;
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
    write_object_with_buildings(output, object, position)
}

/// Building and BuildingBox share one wire layout. The caller supplies either
/// the original object's current pos() or the boxed value's saved position.
pub(crate) fn write_object_with_buildings<W: Write, E>(
    output: &mut Writes<W>,
    object: &Object<ContentRef, E>,
    position: &impl Fn(&E) -> TilePosition,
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
        Object::Content(kind, id) => {
            output.write_u8(5)?;
            write_content(output, *kind, *id)
        }
        Object::Block(reference) => {
            output.write_u8(5)?;
            write_content(output, ContentType::Block, reference.id())
        }
        Object::TeamEntry(reference) => {
            output.write_u8(5)?;
            write_content(output, ContentType::Team, reference.id())
        }
        Object::Weather(reference) => {
            output.write_u8(5)?;
            write_content(output, ContentType::Weather, reference.id())
        }
        Object::Item(reference) => {
            output.write_u8(5)?;
            write_content(output, ContentType::Item, reference.id())
        }
        Object::Liquid(reference) => {
            output.write_u8(5)?;
            write_content(output, ContentType::Liquid, reference.id())
        }
        Object::Status(reference) => {
            output.write_u8(5)?;
            write_content(output, ContentType::Status, reference.id())
        }
        Object::UnitType(reference) => {
            output.write_u8(5)?;
            write_content(output, ContentType::Unit, reference.id())
        }
        Object::IntSeq(values) => {
            limit(values.len(), MAX_ARRAY_SIZE)?;
            output.write_u8(6)?;
            write_ints(output, &values.borrow())
        }
        Object::Point2(point) => {
            output.write_u8(7)?;
            output.write_i32(point.borrow().x)?;
            output.write_i32(point.borrow().y)
        }
        Object::Point2Array(points) => {
            limit(points.len(), 255)?;
            output.write_u8(8)?;
            output.write_u8(points.len() as u8)?;
            for point in points.borrow().iter() {
                output.write_i32(point.borrow().packed())?;
            }
            Ok(())
        }
        Object::TechNode(reference) => {
            let content = reference.borrow().content.public_key();
            output.write_u8(9)?;
            write_content(output, content.content_type, content.id)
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
        Object::LAccess(id) => {
            output.write_u8(13)?;
            output.write_i16(*id)
        }
        Object::Bytes(bytes) => {
            limit(bytes.len(), MAX_BYTE_ARRAY_SIZE)?;
            output.write_u8(14)?;
            output.write_i32(bytes.len() as i32)?;
            output.write_all(&bytes.borrow())
        }
        Object::Booleans(values) => {
            limit(values.len(), MAX_ARRAY_SIZE)?;
            output.write_u8(16)?;
            output.write_i32(values.len() as i32)?;
            for &value in values.borrow().iter() {
                output.write_bool(value)?;
            }
            Ok(())
        }
        Object::Unit(reference) => {
            output.write_u8(17)?;
            output.write_i32(reference.id())
        }
        Object::UnitBox(value) => {
            output.write_u8(17)?;
            output.write_i32(*value.borrow())
        }
        Object::Vec2Array(values) => {
            limit(values.len(), MAX_ARRAY_SIZE)?;
            output.write_u8(18)?;
            output.write_i16(values.len() as i16)?;
            for value in values.borrow().iter() {
                write_vec2(output, Some(*value.borrow()))?;
            }
            Ok(())
        }
        Object::Vec2(value) => {
            output.write_u8(19)?;
            write_vec2(output, Some(*value.borrow()))
        }
        Object::Team(id) => {
            output.write_u8(20)?;
            output.write_u8(*id)
        }
        Object::Ints(values) => {
            limit(values.len(), MAX_ARRAY_SIZE)?;
            output.write_u8(21)?;
            write_ints(output, &values.borrow())
        }
        Object::Objects(values) => {
            limit(values.len(), MAX_ARRAY_SIZE)?;
            output.write_u8(22)?;
            output.write_i32(values.len() as i32)?;
            for value in values.borrow().iter() {
                write_object_with_buildings(output, value, position)?;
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
pub fn read_object_safe<R: Read>(input: &mut Reads<R>) -> io::Result<WireObject> {
    read_object_with_options(input, true, true)
}
pub fn read_object_with_options<R: Read>(
    input: &mut Reads<R>,
    safe: bool,
    allow_arrays: bool,
) -> io::Result<WireObject> {
    read_object_with_node(input, safe, allow_arrays, None, &|key| Ok(Some(key)))
}
pub fn read_object_type<R: Read>(
    input: &mut Reads<R>,
    kind: u8,
    safe: bool,
    allow_arrays: bool,
) -> io::Result<WireObject> {
    read_object_type_with_node(input, kind, safe, allow_arrays, None, &|key| Ok(Some(key)))
}

pub(crate) type ContentMapper<'a> = &'a dyn Fn(ContentType, ContentId) -> Option<ContentId>;

/// Runtime TypeIO.readObject binds tag9 before reading the next array element.
pub fn read_object_bound<R: Read>(
    input: &mut Reads<R>,
    tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
) -> io::Result<BoundWireObject> {
    read_object_with_node(input, false, true, None, tech_node)
}
pub(crate) fn read_object_bound_mapped<R: Read>(
    input: &mut Reads<R>,
    mapper: Option<ContentMapper<'_>>,
    tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
) -> io::Result<BoundWireObject> {
    read_object_with_node(input, false, true, mapper, tech_node)
}
pub fn read_object_type_bound<R: Read>(
    input: &mut Reads<R>,
    kind: u8,
    safe: bool,
    allow_arrays: bool,
    tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
) -> io::Result<BoundWireObject> {
    read_object_type_with_node(input, kind, safe, allow_arrays, None, tech_node)
}
fn read_object_with_node<R: Read, N>(
    input: &mut Reads<R>,
    safe: bool,
    allow_arrays: bool,
    mapper: Option<ContentMapper<'_>>,
    tech_node: &dyn Fn(ContentKey) -> io::Result<Option<N>>,
) -> io::Result<Object<ContentId, TilePosition, N>> {
    let kind = input.read_u8()?;
    read_object_type_with_node(input, kind, safe, allow_arrays, mapper, tech_node)
}
fn read_object_type_with_node<R: Read, N>(
    input: &mut Reads<R>,
    kind: u8,
    safe: bool,
    allow_arrays: bool,
    mapper: Option<ContentMapper<'_>>,
    tech_node: &dyn Fn(ContentKey) -> io::Result<Option<N>>,
) -> io::Result<Object<ContentId, TilePosition, N>> {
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
            // Map tag 5 here, while UnitCommand is still distinct from legacy tag 23.
            let id = match mapper {
                Some(map) => match map(kind, id) {
                    Some(mapped) => mapped,
                    None => return Ok(Object::Null),
                },
                None => id,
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
        7 => Object::Point2(Point2::new(input.read_i32()?, input.read_i32()?).into()),
        8 => {
            array_allowed(allow_arrays)?;
            let length = input.read_u8()? as usize;
            Object::Point2Array(
                (0..length)
                    .map(|_| Ok(Point2::unpack(input.read_i32()?).into()))
                    .collect::<io::Result<_>>()?,
            )
        }
        9 => {
            let (content_type, id) = read_content(input)?;
            tech_node(ContentKey { content_type, id })?.map_or(Object::Null, Object::TechNode)
        }
        10 => Object::Boolean(input.read_bool()?),
        11 => Object::Double(input.read_f64()?),
        12 => Object::Building(input.read_i32()?),
        13 => Object::LAccess(input.read_i16()?),
        14 => {
            array_allowed(allow_arrays)?;
            let length = array_length(input.read_i32()?)?;
            limit(length, MAX_BYTE_ARRAY_SIZE)?;
            Object::Bytes(input.read_bytes(length)?.into())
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
        17 => Object::UnitBox(input.read_i32()?.into()),
        18 => {
            array_allowed(allow_arrays)?;
            let length = array_length(input.read_i16()? as i32)?;
            limit(length, max)?;
            Object::Vec2Array(
                (0..length)
                    .map(|_| read_vec2(input).map(Into::into))
                    .collect::<io::Result<_>>()?,
            )
        }
        19 => Object::Vec2(read_vec2(input)?.into()),
        20 => Object::Team(input.read_u8()?),
        21 => Object::Ints(read_ints(input)?.into()),
        22 => {
            array_allowed(allow_arrays)?;
            let length = array_length(input.read_i32()?)?;
            limit(length, max)?;
            Object::Objects(
                (0..length)
                    .map(|_| read_object_with_node(input, safe, false, mapper, tech_node))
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
pub fn write_items<W: Write>(output: &mut Writes<W>, stack: &ItemStackRef, item_id: impl Fn(&crate::ctype::ContentRef) -> ContentId) -> io::Result<()> {
    let stack = stack.borrow();
    output.write_i16(stack.item.as_ref().map_or(-1, item_id))?;
    output.write_i32(stack.amount)
}
/// TypeIO.readItems(Reads, ItemStack): updates the supplied original object and preserves null item.
pub fn read_items_into<R: Read>(
    input: &mut Reads<R>, stack: &ItemStackRef,
    resolve_item: impl FnMut(ContentId) -> Option<crate::ctype::ContentRef>,
) -> io::Result<ItemStackRef> {
    let item = read_content_id(input)?.and_then(resolve_item);
    Ok(stack.set(item, input.read_i32()?))
}
/// TypeIO.readItems(Reads): allocates a new stack; its constructor normalizes null to static copper.
pub fn read_items<R: Read>(
    input: &mut Reads<R>,
    resolve_item: impl FnMut(ContentId) -> Option<crate::ctype::ContentRef>,
    copper: &crate::ctype::ContentRef,
) -> io::Result<ItemStackRef> {
    let item = read_content_id(input)?.and_then(resolve_item);
    Ok(ItemStackRef::new(item, input.read_i32()?, copper))
}
pub fn write_item_stacks<W: Write>(output: &mut Writes<W>, stacks: &ItemStackArrayRef, item_id: impl Fn(&crate::ctype::ContentRef) -> ContentId) -> io::Result<()> {
    output.write_i16(stacks.len() as i16)?;
    for stack in stacks { write_items(output, &stack, &item_id)?; }
    Ok(())
}
pub fn read_item_stacks<R: Read>(
    input: &mut Reads<R>,
    mut resolve_item: impl FnMut(ContentId) -> Option<crate::ctype::ContentRef>,
    copper: &crate::ctype::ContentRef,
) -> io::Result<ItemStackArrayRef> {
    let length = array_length(input.read_i16()? as i32)?;
    (0..length).map(|_| read_items(input, &mut resolve_item, copper)).collect::<io::Result<Vec<_>>>().map(ItemStackArrayRef::from_stacks)
}
pub fn write_liquid_stacks<W: Write>(
    output: &mut Writes<W>,
    stacks: &[LiquidStack],
) -> io::Result<()> {
    output.write_i16(stacks.len() as i16)?;
    for stack in stacks {
        output.write_i16(stack.liquid.id())?;
        output.write_f32(stack.amount)?;
    }
    Ok(())
}
pub fn read_liquid_stacks<R: Read>(input: &mut Reads<R>, registry: &crate::content::ContentRegistry) -> io::Result<Vec<LiquidStack>> {
    let length = array_length(input.read_i16()? as i32)?;
    (0..length)
        .map(|_| Ok(LiquidStack::new(registry.liquid_reference(input.read_i16()?), input.read_f32()?)))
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
    blocks: &crate::world::BlockStore,
        position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition,
    ) -> io::Result<()> {
    let string = super::json_io::write(rules, registry, blocks, position)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    output.write_i32(string.len() as i32)?;
    output.write_all(string.as_bytes())
}
pub fn read_rules<R: Read>(
    input: &mut Reads<R>,
    registry: &crate::content::ContentRegistry,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> io::Result<crate::game::Rules> {
    let length = array_length(input.read_i32()?)?;
    if length > 100_000 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Rules too long"));
    }
    let bytes = input.read_bytes(length)?;
    super::json_io::read(&String::from_utf8_lossy(&bytes), registry, read)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

pub fn write_marker_control<W: Write>(
    output: &mut Writes<W>,
    control: crate::logic::LMarkerControl,
) -> io::Result<()> {
    output.write_u8(control as u8)
}

pub fn read_marker_control<R: Read>(input: &mut Reads<R>) -> io::Result<crate::logic::LMarkerControl> {
    let ordinal = input.read_u8()?;
    crate::logic::LMarkerControl::ALL.get(ordinal as usize).copied().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, format!("Invalid marker control ordinal {ordinal}"))
    })
}

/// TypeIO.writeObjectiveMarker uses one polymorphic JSON value with a byte count.
pub fn write_objective_marker<W: Write>(
    output: &mut Writes<W>,
    marker: Option<&crate::game::ObjectiveMarker>,
    registry: &crate::content::ContentRegistry,
    blocks: &crate::world::BlockStore,
    position: &dyn Fn(&BuildingRef) -> TilePosition,
) -> io::Result<()> {
    let value = marker.map(|marker| marker.serialized(registry, blocks, position))
        .transpose().map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let bytes = serde_json::to_vec(&value)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    output.write_i32(bytes.len() as i32)?;
    output.write_all(&bytes)
}

pub fn read_objective_marker<R: Read>(
    input: &mut Reads<R>,
    registry: &crate::content::ContentRegistry,
    building: &dyn Fn(TilePosition) -> Option<BuildingRef>,
    textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'_>,
) -> io::Result<Option<crate::game::ObjectiveMarker>> {
    let length = array_length(input.read_i32()?)?;
    if length > MAX_BYTE_ARRAY_SIZE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Objective marker too long"));
    }
    let bytes = input.read_bytes(length)?;
    let text = String::from_utf8_lossy(&bytes).replace("io.anuke.", "");
    let value = super::json_reader::parse(&text)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if value.is_null() {
        return Ok(None);
    }
    crate::game::ObjectiveMarker::from_json(&value, registry, building, textures)
        .map(Some).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// Source rejects exactly 60,000 bytes as well as larger objective payloads.
pub fn read_objectives<R: Read>(
    input: &mut Reads<R>,
    registry: &crate::content::ContentRegistry,
    read: &crate::io::json_io::JsonReadContext<'_>,
) -> io::Result<crate::game::MapObjectives> {
    let length = array_length(input.read_i32()?)?;
    if length >= 60_000 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Objectives bytes too long: {length}"),
        ));
    }
    let bytes = input.read_bytes(length)?;
    // Java's String(byte[], UTF_8) replaces malformed sequences at this boundary.
    let text = String::from_utf8_lossy(&bytes).replace("io.anuke.", "");
    let value = super::json_reader::parse(&text)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    crate::game::MapObjectives::from_json(&value, registry, read)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub fn read_plan<R: Read>(
    input: &mut Reads<R>,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    header: &super::save_version::ContentHeader,
    registry: &crate::content::ContentRegistry,
    tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
) -> io::Result<Option<crate::entities::units::BuildPlan>> {
    use crate::entities::units::BuildPlan;
    use std::rc::Rc;
    let kind = input.read_u8()?;
    let pos = input.read_i32()?;
    // Matches TypeIO.readPlan's early return for plans outside the loaded world.
    if world.tile_at(pos).is_none() {
        return Ok(None);
    }
    let Point2 { x, y } = Point2::unpack(pos);
    let plan = if kind == 1 {
        BuildPlan::breaking(x, y, world)
    } else {
        let block = header.map_id(registry, ContentType::Block, input.read_i16()?);
        let rotation = input.read_i8()? as i32;
        let has_config = input.read_u8()? == 1;
        let mut config = read_object_with_node(input, true, true, None, &|key| {
            match header.map_id(registry, key.content_type, key.id) {
                Some(id) => tech_node(ContentKey { content_type: key.content_type, id }),
                None => Ok(None),
            }
        })?;
        map_wire_content(&mut config, &|kind, id| header.map_id(registry, kind, id));
        let mut config = config.resolve_blocks(&world.blocks, Some);
        resolve_object_content(&mut config, registry, &world.blocks)?;
        bind_team_entries(&mut config, &world.team_entries)?;
        bind_unit_types(&mut config, units);
        let config = resolve_object_entities(
            config,
            &|position| world.current_build_ref(position),
            &|id| units.unit_ref(id),
        );
        let config = (has_config && !matches!(config, Object::Null)).then_some(Rc::new(config));
        match block {
            Some(block) => BuildPlan::configured(
                x,
                y,
                rotation,
                &world.blocks[block as usize],
                config,
            ),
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
        write_object(out, plan.config.as_deref().unwrap_or(&Object::Null), position)?;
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
    registry: &crate::content::ContentRegistry,
    tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
) -> io::Result<Option<Vec<Option<crate::entities::units::BuildPlanRef>>>> {
    let length = input.read_i16()?;
    if length == -1 {
        return Ok(None);
    }
    let mut plans = Vec::with_capacity(array_length(length as i32)?);
    for _ in 0..length {
        plans.push(read_plan(input, world, units, header, registry, tech_node)?.map(Into::into));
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
    registry: &crate::content::ContentRegistry,
    tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
) -> io::Result<Option<crate::entities::units::BuildPlanQueue>> {
    let length = input.read_i32()?;
    if length == -1 {
        return Ok(None);
    }
    let mut plans = std::collections::VecDeque::new();
    for _ in 0..length {
        plans.push_back(match read_plan(input, world, units, header, registry, tech_node)? {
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
        output.write_i16(block.id())?;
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
                | Object::Weather(_)
                | Object::Item(_) | Object::Liquid(_) | Object::Status(_) | Object::UnitType(_)
                | Object::TeamEntry(_)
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
            input.read_i8()? as i32
        } else {
            0
        };
        let kind = input.read_u8()?;
        let mut config = read_client_plan_config(input, kind)?
            .resolve_blocks(&world.blocks, Some)
            .map_buildings(&mut |position| world.current_build_ref(position));
        bind_team_entries(&mut config, &world.team_entries)?;
        if let Object::Content(kind, id) = config {
            if id < 0 || id as usize >= registry.count(kind) {
                config = Object::Null;
            } else if kind == ContentType::Item {
                config = Object::Item(registry.item_reference(id));
            } else if kind == ContentType::Liquid {
                config = Object::Liquid(registry.liquid_reference(id));
            } else if kind == ContentType::Status {
                config = Object::Status(registry.status_reference(id));
            } else if kind == ContentType::Unit {
                config = Object::UnitType(registry.unit_reference(id));
            } else if kind == ContentType::Weather {
                config = Object::Weather(registry.weather_reference(id));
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

/// This compact protocol admits only scalar tags and ordinary Content, never tag9.
fn read_client_plan_config<R: Read>(input: &mut Reads<R>, kind: u8) -> io::Result<BoundWireObject> {
    Ok(match kind {
        0 => Object::Null,
        1 => Object::Integer(input.read_i32()?),
        2 => Object::Long(input.read_i64()?),
        3 => Object::Float(input.read_f32()?),
        5 => {
            let (kind, id) = read_content(input)?;
            if kind == ContentType::Block {
                Object::Block(id)
            } else if kind == ContentType::UnitCommand {
                Object::UnitCommand(id as u16)
            } else {
                Object::Content(kind, id)
            }
        }
        10 => Object::Boolean(input.read_bool()?),
        11 => Object::Double(input.read_f64()?),
        _ => return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Unknown plan config object type: {kind}"),
        )),
    })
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
    registry: &crate::content::ContentRegistry,
    tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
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
        plans.push_back(match read_plan(input, world, units, &live, registry, tech_node)? {
            Some(plan) => plan.into(),
            None => crate::entities::units::BuildPlanRef::null(),
        });
    }
    Ok(Some(plans.into()))
}
