// Source: core/src/mindustry/logic/LVar.java
use super::LAccess;
use crate::{
    ContentId, TeamId,
    core::World,
    ctype::{ContentKey, ContentRef, ContentType},
    type_::{Item, Liquid},
    world::BuildingRef,
};
use std::{cell::RefCell, rc::Rc};
pub type VarRef = Rc<RefCell<LVar>>;

/// Unit and building references share canonical object identity.
/// Java strings are UTF-16 code units, including unpaired surrogate characters.
#[derive(Clone, Debug, PartialEq)]
pub enum LogicObject {
    String(Rc<[u16]>),
    Building(BuildingRef),
    Unit(crate::entities::unit_ref::UnitRef),
    /// Bullet objects are ephemeral identity handles; TypeIO writes them as null.
    Bullet(crate::entities::entity_pool::EntityHandle),
    Team(TeamId),
    Block(ContentRef),
    /// Data patches may reuse an Item/Liquid ID while a variable still owns
    /// the previous object. Both equality operators use ContentRef identity.
    Resource(ContentRef),
    /// Remaining non-Block, non-resource content.
    Content {
        kind: u8,
        id: ContentId,
    },
    Access(LAccess),
    Sequence(Rc<RefCell<LogicSequence>>),
    Boolean(bool),
    Data(Rc<LogicData>),
    Object(u64),
}
/// Arrays from TypeIO.readObjectBoxed keep their BuildingBox/UnitBox values,
/// while RPC arrays hold the live references resolved at packet delivery.
#[derive(Clone, Debug)]
pub struct LogicData(pub crate::io::type_io::Object);
impl PartialEq for LogicData {
    fn eq(&self, other: &Self) -> bool {
        use crate::io::type_io::Object;
        if std::ptr::eq(self, other) {
            return true;
        }
        match (&self.0, &other.0) {
            (Object::Integer(a), Object::Integer(b)) => a == b,
            (Object::Character(a), Object::Character(b)) => a == b,
            (Object::Long(a), Object::Long(b)) => a == b,
            (Object::Float(a), Object::Float(b)) => {
                (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
            }
            (Object::Double(a), Object::Double(b)) => {
                (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
            }
            // TypeIO reads IntSeq as ordered; unlike Java arrays it compares by value.
            (Object::IntSeq(a), Object::IntSeq(b)) => a == b,
            (Object::Point2(a), Object::Point2(b)) => a == b,
            (Object::Vec2(a), Object::Vec2(b)) => {
                ((a.x.is_nan() && b.x.is_nan()) || a.x.to_bits() == b.x.to_bits())
                    && ((a.y.is_nan() && b.y.is_nan()) || a.y.to_bits() == b.y.to_bits())
            }
            (Object::TechNode(ak, ai), Object::TechNode(bk, bi)) => ak == bk && ai == bi,
            (Object::BlockTechNode(a), Object::BlockTechNode(b)) => a == b,
            (Object::UnitCommand(a), Object::UnitCommand(b)) => a == b,
            _ => false,
        }
    }
}

impl LogicObject {
    /// Bind mapped IDs at the loader, sensor or TypeIO boundary, before a
    /// subsequent map can publish a different object in the same slot.
    pub(crate) fn from_content(
        kind: ContentType,
        id: ContentId,
        items: &[Item],
        liquids: &[Liquid],
    ) -> Self {
        match kind {
            ContentType::Item => Self::Resource(items[id as usize].reference()),
            ContentType::Liquid => Self::Resource(liquids[id as usize].reference()),
            _ => Self::Content { kind: kind as u8, id },
        }
    }

    /// An ordinal-only gameplay store can be addressed only by its actual
    /// member. Retired objects are still printable, comparable and senseable.
    pub(crate) fn current_content_key(&self, world: &World) -> Option<ContentKey> {
        match self {
            Self::Resource(reference) => {
                let key = reference.key();
                let index = key.id as usize;
                let identity = match key.content_type {
                    ContentType::Item => world.items.get(index)?.object_id(),
                    ContentType::Liquid => world.liquids.get(index)?.object_id(),
                    _ => unreachable!(),
                };
                (identity == reference.object_id()).then_some(key)
            }
            Self::Content { kind, id } => Some(ContentKey {
                content_type: ContentType::ALL[*kind as usize],
                id: *id,
            }),
            _ => None,
        }
    }

    pub(crate) fn current_item(&self, world: &World) -> Option<ContentId> {
        let key = self.current_content_key(world)?;
        (key.content_type == ContentType::Item).then_some(key.id)
    }

    pub fn resource_name<'a>(world: &'a World, reference: &ContentRef) -> &'a str {
        match reference.key().content_type {
            ContentType::Item => &world.resolve_item(reference).name,
            ContentType::Liquid => &world.resolve_liquid(reference).name,
            _ => unreachable!(),
        }
    }

    /// Only UnlockableContent implements both the logic-image and printchar
    /// contracts. Unit commands and stances are MappableContent, not icons.
    pub(crate) fn unlockable_key(&self) -> Option<crate::ctype::ContentKey> {
        let (content_type, id) = match self {
            Self::Block(block) => (ContentType::Block, block.id()),
            Self::Resource(reference) => return Some(reference.key()),
            Self::Content { kind, id } => (ContentType::ALL[*kind as usize], *id),
            _ => return None,
        };
        match content_type {
            ContentType::Block
            | ContentType::Item
            | ContentType::Liquid
            | ContentType::Unit
            | ContentType::Status
            | ContentType::Weather
            | ContentType::Planet
            | ContentType::Sector
            | ContentType::Team => Some(ContentKey { content_type, id }),
            _ => None,
        }
    }
    pub fn string(value: &str) -> Self {
        Self::String(value.encode_utf16().collect::<Vec<_>>().into())
    }
    pub fn equals(a: &Option<Self>, b: &Option<Self>) -> bool {
        match (a, b) {
            (Some(Self::Sequence(a)), Some(Self::Sequence(b))) => Rc::ptr_eq(a, b) || a == b,
            _ => a == b,
        }
    }
}
// Source: Arc/arc-core/src/arc/struct/Seq.java
#[derive(Clone, Debug)]
pub struct LogicSequence {
    pub ordered: bool,
    pub items: Vec<Option<LogicObject>>,
}
impl PartialEq for LogicSequence {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other) || self.ordered && other.ordered && self.items == other.items
    }
}
impl std::ops::Deref for LogicSequence {
    type Target = Vec<Option<LogicObject>>;
    fn deref(&self) -> &Self::Target {
        &self.items
    }
}

#[derive(Clone, Debug)]
pub struct LVar {
    pub name: String,
    pub id: i32,
    pub isobj: bool,
    pub constant: bool,
    pub objval: Option<LogicObject>,
    pub numval: f64,
    pub sync_time: i64,
}

impl LVar {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            id: -1,
            isobj: false,
            constant: false,
            objval: None,
            numval: 0.0,
            sync_time: 0,
        }
    }
    pub fn building(&self) -> Option<BuildingRef> {
        match self.obj() {
            Some(LogicObject::Building(reference)) => Some(reference.clone()),
            _ => None,
        }
    }
    pub fn obj(&self) -> Option<&LogicObject> {
        if self.isobj {
            self.objval.as_ref()
        } else {
            None
        }
    }
    pub fn team(&self) -> Option<TeamId> {
        if self.isobj {
            match self.objval {
                Some(LogicObject::Team(id)) => Some(id),
                _ => None,
            }
        } else {
            let id = self.numval as i32;
            if (0..256).contains(&id) {
                Some(id as TeamId)
            } else {
                None
            }
        }
    }
    pub fn bool(&self) -> bool {
        if self.isobj {
            self.objval.is_some()
        } else {
            self.numval.abs() >= 0.00001
        }
    }
    pub fn num(&self) -> f64 {
        if self.isobj {
            f64::from(self.objval.is_some())
        } else if Self::invalid(self.numval) {
            0.0
        } else {
            self.numval
        }
    }
    pub fn num_or_nan(&self) -> f64 {
        if self.isobj {
            if self.objval.is_some() { 1.0 } else { f64::NAN }
        } else if Self::invalid(self.numval) {
            0.0
        } else {
            self.numval
        }
    }
    pub fn numf(&self) -> f32 {
        self.num() as f32
    }
    pub fn numf_world(&self) -> f32 {
        self.numf() * 8.0
    }
    pub fn numf_or_nan(&self) -> f32 {
        self.num_or_nan() as f32
    }
    pub fn numi(&self) -> i32 {
        self.num() as i32
    }
    pub fn setbool(&mut self, value: bool) {
        self.setnum(f64::from(value));
    }
    pub fn setnum(&mut self, value: f64) {
        if self.constant {
            return;
        }
        self.objval = None;
        if Self::invalid(value) {
            self.isobj = true;
        } else {
            self.numval = value;
            self.isobj = false;
        }
    }
    pub fn setobj(&mut self, value: Option<LogicObject>) {
        if self.constant {
            return;
        }
        self.objval = value;
        self.isobj = true;
    }
    pub fn setconst(&mut self, value: Option<LogicObject>) {
        self.objval = value;
        self.isobj = true;
    }
    pub fn setlink(&mut self, value: Option<LogicObject>) {
        self.isobj = true;
        self.constant = value.is_some();
        self.objval = value;
    }
    /// As upstream, callers perform the constant check. Setting an object to
    /// @counter intentionally retains its numeric instruction pointer.
    pub fn set(&mut self, other: &Self) {
        self.isobj = other.isobj;
        if self.isobj {
            self.objval = other.objval.clone();
        } else {
            self.numval = if Self::invalid(other.numval) {
                0.0
            } else {
                other.numval
            };
        }
    }
    pub fn invalid(value: f64) -> bool {
        !value.is_finite()
    }
}
