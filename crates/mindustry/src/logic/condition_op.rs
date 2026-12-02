// Source: core/src/mindustry/logic/ConditionOp.java
use super::{LVar, LogicObject};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConditionOp {
    Equal,
    NotEqual,
    LessThan,
    LessThanEq,
    GreaterThan,
    GreaterThanEq,
    StrictEqual,
    Always,
}

impl ConditionOp {
    pub const ALL: &'static [Self] = &[
        Self::Equal,
        Self::NotEqual,
        Self::LessThan,
        Self::LessThanEq,
        Self::GreaterThan,
        Self::GreaterThanEq,
        Self::StrictEqual,
        Self::Always,
    ];
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|op| op.name() == name)
    }
    pub const fn name(self) -> &'static str {
        match self {
            Self::Equal => "equal",
            Self::NotEqual => "notEqual",
            Self::LessThan => "lessThan",
            Self::LessThanEq => "lessThanEq",
            Self::GreaterThan => "greaterThan",
            Self::GreaterThanEq => "greaterThanEq",
            Self::StrictEqual => "strictEqual",
            Self::Always => "always",
        }
    }
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Equal => "==",
            Self::NotEqual => "not",
            Self::LessThan => "<",
            Self::LessThanEq => "<=",
            Self::GreaterThan => ">",
            Self::GreaterThanEq => ">=",
            Self::StrictEqual => "===",
            Self::Always => "always",
        }
    }
    pub fn test(self, a: &LVar, b: &LVar) -> bool {
        if self == Self::StrictEqual {
            return a.isobj == b.isobj
                && if a.isobj {
                    LogicObject::equals(&a.objval, &b.objval)
                } else {
                    a.numval == b.numval
                };
        }
        if a.isobj && b.isobj {
            if self == Self::Equal {
                return LogicObject::equals(&a.objval, &b.objval);
            }
            if self == Self::NotEqual {
                return !LogicObject::equals(&a.objval, &b.objval);
            }
        }
        let (a, b) = (a.num(), b.num());
        match self {
            Self::Equal => (a - b).abs() < 0.000001,
            Self::NotEqual => (a - b).abs() >= 0.000001,
            Self::LessThan => a < b,
            Self::LessThanEq => a <= b,
            Self::GreaterThan => a > b,
            Self::GreaterThanEq => a >= b,
            Self::Always => true,
            Self::StrictEqual => unreachable!(),
        }
    }
}
