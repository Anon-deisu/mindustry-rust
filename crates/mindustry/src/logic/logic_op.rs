// Source: core/src/mindustry/logic/LogicOp.java
use super::{LVar, LogicObject};
use crate::arc::math::{
    Angles, Mathf, Rand,
    mathf::{DOUBLE_DEG_RAD, DOUBLE_RAD_DEG},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LogicOp {
    Add,
    Sub,
    Mul,
    Div,
    Idiv,
    Mod,
    Emod,
    Pow,
    Equal,
    NotEqual,
    Land,
    LessThan,
    LessThanEq,
    GreaterThan,
    GreaterThanEq,
    StrictEqual,
    Shl,
    Shr,
    Ushr,
    Or,
    And,
    Xor,
    Not,
    Max,
    Min,
    Angle,
    AngleDiff,
    Len,
    Noise,
    Abs,
    Sign,
    Log,
    Logn,
    Log10,
    Floor,
    Ceil,
    Round,
    Sqrt,
    Rand,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
}
impl std::fmt::Display for LogicOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.symbol())
    }
}
impl LogicOp {
    pub const ALL: &'static [Self] = &[
        Self::Add,
        Self::Sub,
        Self::Mul,
        Self::Div,
        Self::Idiv,
        Self::Mod,
        Self::Emod,
        Self::Pow,
        Self::Equal,
        Self::NotEqual,
        Self::Land,
        Self::LessThan,
        Self::LessThanEq,
        Self::GreaterThan,
        Self::GreaterThanEq,
        Self::StrictEqual,
        Self::Shl,
        Self::Shr,
        Self::Ushr,
        Self::Or,
        Self::And,
        Self::Xor,
        Self::Not,
        Self::Max,
        Self::Min,
        Self::Angle,
        Self::AngleDiff,
        Self::Len,
        Self::Noise,
        Self::Abs,
        Self::Sign,
        Self::Log,
        Self::Logn,
        Self::Log10,
        Self::Floor,
        Self::Ceil,
        Self::Round,
        Self::Sqrt,
        Self::Rand,
        Self::Sin,
        Self::Cos,
        Self::Tan,
        Self::Asin,
        Self::Acos,
        Self::Atan,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Mul => "mul",
            Self::Div => "div",
            Self::Idiv => "idiv",
            Self::Mod => "mod",
            Self::Emod => "emod",
            Self::Pow => "pow",
            Self::Equal => "equal",
            Self::NotEqual => "notEqual",
            Self::Land => "land",
            Self::LessThan => "lessThan",
            Self::LessThanEq => "lessThanEq",
            Self::GreaterThan => "greaterThan",
            Self::GreaterThanEq => "greaterThanEq",
            Self::StrictEqual => "strictEqual",
            Self::Shl => "shl",
            Self::Shr => "shr",
            Self::Ushr => "ushr",
            Self::Or => "or",
            Self::And => "and",
            Self::Xor => "xor",
            Self::Not => "not",
            Self::Max => "max",
            Self::Min => "min",
            Self::Angle => "angle",
            Self::AngleDiff => "angleDiff",
            Self::Len => "len",
            Self::Noise => "noise",
            Self::Abs => "abs",
            Self::Sign => "sign",
            Self::Log => "log",
            Self::Logn => "logn",
            Self::Log10 => "log10",
            Self::Floor => "floor",
            Self::Ceil => "ceil",
            Self::Round => "round",
            Self::Sqrt => "sqrt",
            Self::Rand => "rand",
            Self::Sin => "sin",
            Self::Cos => "cos",
            Self::Tan => "tan",
            Self::Asin => "asin",
            Self::Acos => "acos",
            Self::Atan => "atan",
        }
    }
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Idiv => "//",
            Self::Mod => "%",
            Self::Emod => "%%",
            Self::Pow => "^",
            Self::Equal => "==",
            Self::NotEqual => "not",
            Self::Land => "and",
            Self::LessThan => "<",
            Self::LessThanEq => "<=",
            Self::GreaterThan => ">",
            Self::GreaterThanEq => ">=",
            Self::StrictEqual => "===",
            Self::Shl => "<<",
            Self::Shr => ">>",
            Self::Ushr => ">>>",
            Self::Or => "or",
            Self::And => "b-and",
            Self::Xor => "xor",
            Self::Not => "flip",
            Self::Max => "max",
            Self::Min => "min",
            Self::Angle => "angle",
            Self::AngleDiff => "anglediff",
            Self::Len => "len",
            Self::Noise => "noise",
            Self::Abs => "abs",
            Self::Sign => "sign",
            Self::Log => "log",
            Self::Logn => "logn",
            Self::Log10 => "log10",
            Self::Floor => "floor",
            Self::Ceil => "ceil",
            Self::Round => "round",
            Self::Sqrt => "sqrt",
            Self::Rand => "rand",
            Self::Sin => "sin",
            Self::Cos => "cos",
            Self::Tan => "tan",
            Self::Asin => "asin",
            Self::Acos => "acos",
            Self::Atan => "atan",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|op| op.name() == name)
    }
    pub const fn unary(self) -> bool {
        matches!(
            self,
            Self::Not
                | Self::Abs
                | Self::Sign
                | Self::Log
                | Self::Log10
                | Self::Floor
                | Self::Ceil
                | Self::Round
                | Self::Sqrt
                | Self::Rand
                | Self::Sin
                | Self::Cos
                | Self::Tan
                | Self::Asin
                | Self::Acos
                | Self::Atan
        )
    }
    pub const fn func(self) -> bool {
        matches!(
            self,
            Self::Max | Self::Min | Self::Angle | Self::AngleDiff | Self::Len | Self::Noise
        )
    }
    pub fn eval(self, a: &LVar, b: &LVar, random: &mut Rand) -> f64 {
        if self == Self::StrictEqual {
            return f64::from(
                a.isobj == b.isobj
                    && if a.isobj {
                        LogicObject::equals(&a.objval, &b.objval)
                    } else {
                        a.numval == b.numval
                    },
            );
        }
        if self.unary() {
            return self.eval_unary(a.num(), random);
        }
        if a.isobj && b.isobj {
            if self == Self::Equal {
                return f64::from(LogicObject::equals(&a.objval, &b.objval));
            }
            if self == Self::NotEqual {
                return f64::from(!LogicObject::equals(&a.objval, &b.objval));
            }
        }
        self.numeric(a.num(), b.num(), random)
    }
    pub fn numeric(self, a: f64, b: f64, random: &mut Rand) -> f64 {
        match self {
            Self::Add => a + b,
            Self::Sub => a - b,
            Self::Mul => a * b,
            Self::Div => a / b,
            Self::Idiv => (a / b).floor(),
            Self::Mod => a % b,
            Self::Emod => ((a % b) + b) % b,
            Self::Pow => java_pow(a, b),
            Self::Equal => f64::from((a - b).abs() < 0.000001),
            Self::NotEqual => f64::from(!((a - b).abs() < 0.000001)),
            Self::Land => f64::from(a != 0.0 && b != 0.0),
            Self::LessThan => f64::from(a < b),
            Self::LessThanEq => f64::from(a <= b),
            Self::GreaterThan => f64::from(a > b),
            Self::GreaterThanEq => f64::from(a >= b),
            Self::StrictEqual => 0.0,
            Self::Shl => (a as i64).wrapping_shl(b as i64 as u32) as f64,
            Self::Shr => (a as i64).wrapping_shr(b as i64 as u32) as f64,
            Self::Ushr => ((a as i64 as u64).wrapping_shr(b as i64 as u32) as i64) as f64,
            Self::Or => ((a as i64) | (b as i64)) as f64,
            Self::And => ((a as i64) & (b as i64)) as f64,
            Self::Xor => ((a as i64) ^ (b as i64)) as f64,
            Self::Max => java_max(a, b),
            Self::Min => java_min(a, b),
            Self::Angle => Angles::angle(a as f32, b as f32) as f64,
            Self::AngleDiff => Angles::angle_dist(a as f32, b as f32) as f64,
            Self::Len => Mathf::len(a as f32, b as f32) as f64,
            Self::Noise => super::noise::Simplex::raw2d(0, a, b),
            Self::Logn => a.ln() / b.ln(),
            op => op.eval_unary(a, random),
        }
    }
    pub fn eval_unary(self, a: f64, random: &mut Rand) -> f64 {
        match self {
            Self::Not => (!(a as i64)) as f64,
            Self::Abs => a.abs(),
            Self::Sign => {
                if a == 0.0 || a.is_nan() {
                    a
                } else {
                    a.signum()
                }
            }
            Self::Log => a.ln(),
            Self::Log10 => a.log10(),
            Self::Floor => a.floor(),
            Self::Ceil => a.ceil(),
            Self::Round => java_round(a) as f64,
            Self::Sqrt => a.sqrt(),
            Self::Rand => random.next_double() * a,
            Self::Sin => (a * DOUBLE_DEG_RAD).sin(),
            Self::Cos => (a * DOUBLE_DEG_RAD).cos(),
            Self::Tan => (a * DOUBLE_DEG_RAD).tan(),
            Self::Asin => a.asin() * DOUBLE_RAD_DEG,
            Self::Acos => a.acos() * DOUBLE_RAD_DEG,
            Self::Atan => a.atan() * DOUBLE_RAD_DEG,
            _ => unreachable!(),
        }
    }
}
/// Java Math.round(double): nearest integer, ties toward positive infinity.
pub fn java_round(value: f64) -> i64 {
    let bits = value.to_bits();
    let shift = 1074 - ((bits >> 52) & 0x7ff) as i32;
    if (0..64).contains(&shift) {
        let mut r = ((bits & 0x000f_ffff_ffff_ffff) | 0x0010_0000_0000_0000) as i64;
        if bits >> 63 != 0 {
            r = -r;
        }
        ((r >> shift) + 1) >> 1
    } else {
        value as i64
    }
}
fn java_pow(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        1.0
    } else if b.is_nan() || (b.is_infinite() && a.abs() == 1.0) {
        f64::NAN
    } else {
        a.powf(b)
    }
}
pub fn java_double_string(value: f64) -> String {
    crate::arc::util::floating_decimal::double_to_java_string(value)
}
fn java_max(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        a
    } else if b.is_nan() {
        b
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_positive() || b.is_sign_positive() {
            0.0
        } else {
            -0.0
        }
    } else if a >= b {
        a
    } else {
        b
    }
}
fn java_min(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        a
    } else if b.is_nan() {
        b
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() || b.is_sign_negative() {
            -0.0
        } else {
            0.0
        }
    } else if a <= b {
        a
    } else {
        b
    }
}
