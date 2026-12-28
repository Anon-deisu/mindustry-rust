// Source: core/src/mindustry/logic/LVar.java
use super::LAccess;
use crate::{ContentId, TeamId, world::BuildingRef};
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
    Block(crate::ctype::ContentRef),
    /// Non-Block content retains its current numeric representation.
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
/// Non-top-level values from TypeIO.readObjectBoxed retain their BuildingBox
/// positions. Memory/processor afterRead unboxes the top-level value only.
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
    /// Only UnlockableContent implements both the logic-image and printchar
    /// contracts. Unit commands and stances are MappableContent, not icons.
    pub(crate) fn unlockable_key(&self) -> Option<crate::ctype::ContentKey> {
        use crate::ctype::{ContentKey, ContentType};
        let (content_type, id) = match self {
            Self::Block(block) => (ContentType::Block, block.id()),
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
