// Source: core/src/mindustry/logic/LVar.java
use super::LAccess;
use crate::{ContentId, TeamId, ctype::{ContentKey, ContentType}, world::BuildingRef};
use std::rc::Rc;
pub type VarRef = Rc<std::cell::RefCell<LVar>>;

/// Unit and building references share canonical object identity.
/// Java strings are UTF-16 code units, including unpaired surrogate characters.
#[derive(Clone, Debug, PartialEq)]
pub enum LogicObject {
    String(Rc<[u16]>),
    Building(BuildingRef),
    Unit(crate::entities::unit_ref::UnitRef),
    Bullet(crate::entities::entity_pool::EntityHandle),
    Team(TeamId),
    Item(crate::ctype::ContentRef),
    Liquid(crate::ctype::ContentRef),
    Status(crate::ctype::ContentRef),
    Block(crate::ctype::ContentRef),
    TeamEntry(crate::ctype::ContentRef),
    Weather(crate::ctype::ContentRef),
    UnitType(crate::ctype::ContentRef),
    /// Content families not yet carrying an original handle retain their current representation.
    Content { kind: u8, id: ContentId },
    Access(LAccess),
    Sequence(Rc<LogicSequence>),
    Array(Rc<LogicArray>),
    Boolean(bool),
    Data(Rc<LogicData>),
}
/// Non-top-level values from TypeIO.readObjectBoxed retain their BuildingBox
/// positions and shared UnitBox bodies. Memory/processor afterRead unboxes the
/// top-level value only.
#[derive(Clone, Debug)]
pub struct LogicData(pub crate::io::type_io::Object<crate::ctype::ContentRef, crate::TilePosition>);
impl PartialEq for LogicData {
    fn eq(&self, other: &Self) -> bool {
        use crate::io::type_io::Object;
        if std::ptr::eq(self, other) {
            return true;
        }
        match (&self.0, &other.0) {
            (Object::Integer(a), Object::Integer(b)) => a == b,
            (Object::Long(a), Object::Long(b)) => a == b,
            (Object::Float(a), Object::Float(b)) => {
                (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
            }
            (Object::Double(a), Object::Double(b)) => {
                (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
            }
            (Object::Point2(a), Object::Point2(b)) => *a.borrow() == *b.borrow(),
            (Object::IntSeq(a), Object::IntSeq(b)) => *a.borrow() == *b.borrow(),
            (Object::Point2Array(a), Object::Point2Array(b)) => a.ptr_eq(b),
            (Object::Bytes(a), Object::Bytes(b)) => a.ptr_eq(b),
            (Object::Booleans(a), Object::Booleans(b)) => a.ptr_eq(b),
            (Object::Vec2Array(a), Object::Vec2Array(b)) => a.ptr_eq(b),
            (Object::Ints(a), Object::Ints(b)) => a.ptr_eq(b),
            (Object::Objects(a), Object::Objects(b)) => a.ptr_eq(b),
            (Object::Vec2(a), Object::Vec2(b)) => {
                let a = a.borrow();
                let b = b.borrow();
                ((a.x.is_nan() && b.x.is_nan()) || a.x.to_bits() == b.x.to_bits())
                    && ((a.y.is_nan() && b.y.is_nan()) || a.y.to_bits() == b.y.to_bits())
            }
            (Object::TechNode(a), Object::TechNode(b)) => a == b,
            (Object::Unit(a), Object::Unit(b)) => a == b,
            (Object::UnitBox(a), Object::UnitBox(b)) => a.ptr_eq(b),
            (Object::UnitCommand(a), Object::UnitCommand(b)) => a == b,
            _ => false,
        }
    }
}

impl LogicObject {
    pub fn content_key(&self) -> Option<ContentKey> {
        match self {
            Self::Item(reference) | Self::Liquid(reference) | Self::Status(reference)
            | Self::Block(reference) | Self::TeamEntry(reference) | Self::Weather(reference)
            | Self::UnitType(reference) => Some(reference.public_key()),
            Self::Content { kind, id } => Some(ContentKey {
                content_type: ContentType::ALL[*kind as usize],
                id: *id,
            }),
            _ => None,
        }
    }
    pub fn unlockable_key(&self) -> Option<ContentKey> {
        self.content_key().filter(|key| matches!(
            key.content_type,
            ContentType::Item | ContentType::Liquid | ContentType::Status | ContentType::Block
            | ContentType::Team | ContentType::Unit | ContentType::Weather | ContentType::Sector
            | ContentType::Planet
        ))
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
/// An actual Java Object[] allocation, distinct from the query Seq.
/// The outer Rc shares identity; mutation changes this one original array.
#[derive(Debug)]
pub struct LogicArray {
    pub items: std::cell::RefCell<Vec<Option<LogicObject>>>,
}
impl PartialEq for LogicArray {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

// Source: Arc/arc-core/src/arc/struct/Seq.java
#[derive(Clone, Debug)]
pub struct LogicSequence {
    pub ordered: bool,
    pub items: std::cell::RefCell<Vec<Option<LogicObject>>>,
}
impl PartialEq for LogicSequence {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
            || self.ordered && other.ordered && *self.items.borrow() == *other.items.borrow()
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
