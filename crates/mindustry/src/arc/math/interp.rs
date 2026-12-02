// Source: Arc/arc-core/src/arc/math/Interp.java
// Original author: Nathan Sweet.
use super::Mathf;

pub trait Interpolation {
    fn apply(&self, alpha: f32) -> f32;
    fn apply_range(&self, start: f32, end: f32, alpha: f32) -> f32 {
        start + (end - start) * self.apply(alpha)
    }
}
impl<F: Fn(f32) -> f32> Interpolation for F {
    fn apply(&self, alpha: f32) -> f32 {
        self(alpha)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    InOut,
    In,
    Out,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Interp {
    Linear,
    Reverse,
    Smooth,
    Smooth2,
    One,
    Zero,
    Slope,
    Smoother,
    Pow {
        power: f32,
        direction: Direction,
    },
    Pow2InInverse,
    Pow2OutInverse,
    Pow3InInverse,
    Pow3OutInverse,
    Sine(Direction),
    Exp {
        value: f32,
        power: f32,
        direction: Direction,
    },
    Circle(Direction),
    Elastic {
        value: f32,
        power: f32,
        bounces: i32,
        scale: f32,
        direction: Direction,
    },
    Swing {
        scale: f32,
        direction: Direction,
    },
    Bounce {
        count: i32,
        direction: Direction,
    },
}
impl Interp {
    pub const LINEAR: Self = Self::Linear;
    pub const REVERSE: Self = Self::Reverse;
    pub const SMOOTH: Self = Self::Smooth;
    pub const SMOOTH2: Self = Self::Smooth2;
    pub const ONE: Self = Self::One;
    pub const ZERO: Self = Self::Zero;
    pub const SLOPE: Self = Self::Slope;
    pub const SMOOTHER: Self = Self::Smoother;
    pub const FADE: Self = Self::Smoother;
    pub const POW2: Self = Self::Pow {
        power: 2.0,
        direction: Direction::InOut,
    };
    pub const POW2_IN: Self = Self::Pow {
        power: 2.0,
        direction: Direction::In,
    };
    pub const SLOW_FAST: Self = Self::POW2_IN;
    pub const POW2_OUT: Self = Self::Pow {
        power: 2.0,
        direction: Direction::Out,
    };
    pub const FAST_SLOW: Self = Self::POW2_OUT;
    pub const POW2_IN_INVERSE: Self = Self::Pow2InInverse;
    pub const POW2_OUT_INVERSE: Self = Self::Pow2OutInverse;
    pub const POW3: Self = Self::Pow {
        power: 3.0,
        direction: Direction::InOut,
    };
    pub const POW3_IN: Self = Self::Pow {
        power: 3.0,
        direction: Direction::In,
    };
    pub const POW3_OUT: Self = Self::Pow {
        power: 3.0,
        direction: Direction::Out,
    };
    pub const POW3_IN_INVERSE: Self = Self::Pow3InInverse;
    pub const POW3_OUT_INVERSE: Self = Self::Pow3OutInverse;
    pub const POW4: Self = Self::Pow {
        power: 4.0,
        direction: Direction::InOut,
    };
    pub const POW4_IN: Self = Self::Pow {
        power: 4.0,
        direction: Direction::In,
    };
    pub const POW4_OUT: Self = Self::Pow {
        power: 4.0,
        direction: Direction::Out,
    };
    pub const POW5: Self = Self::Pow {
        power: 5.0,
        direction: Direction::InOut,
    };
    pub const POW5_IN: Self = Self::Pow {
        power: 5.0,
        direction: Direction::In,
    };
    pub const POW5_OUT: Self = Self::Pow {
        power: 5.0,
        direction: Direction::Out,
    };
    pub const POW10_IN: Self = Self::Pow {
        power: 10.0,
        direction: Direction::In,
    };
    pub const POW10_OUT: Self = Self::Pow {
        power: 10.0,
        direction: Direction::Out,
    };
    pub const SINE: Self = Self::Sine(Direction::InOut);
    pub const SINE_IN: Self = Self::Sine(Direction::In);
    pub const SINE_OUT: Self = Self::Sine(Direction::Out);
    pub const EXP10: Self = Self::Exp {
        value: 2.0,
        power: 10.0,
        direction: Direction::InOut,
    };
    pub const EXP10_IN: Self = Self::Exp {
        value: 2.0,
        power: 10.0,
        direction: Direction::In,
    };
    pub const EXP10_OUT: Self = Self::Exp {
        value: 2.0,
        power: 10.0,
        direction: Direction::Out,
    };
    pub const EXP5: Self = Self::Exp {
        value: 2.0,
        power: 5.0,
        direction: Direction::InOut,
    };
    pub const EXP5_IN: Self = Self::Exp {
        value: 2.0,
        power: 5.0,
        direction: Direction::In,
    };
    pub const EXP5_OUT: Self = Self::Exp {
        value: 2.0,
        power: 5.0,
        direction: Direction::Out,
    };
    pub const CIRCLE: Self = Self::Circle(Direction::InOut);
    pub const CIRCLE_IN: Self = Self::Circle(Direction::In);
    pub const CIRCLE_OUT: Self = Self::Circle(Direction::Out);
    pub const ELASTIC: Self = Self::Elastic {
        value: 2.0,
        power: 10.0,
        bounces: 7,
        scale: 1.0,
        direction: Direction::InOut,
    };
    pub const ELASTIC_IN: Self = Self::Elastic {
        value: 2.0,
        power: 10.0,
        bounces: 6,
        scale: 1.0,
        direction: Direction::In,
    };
    pub const ELASTIC_OUT: Self = Self::Elastic {
        value: 2.0,
        power: 10.0,
        bounces: 7,
        scale: 1.0,
        direction: Direction::Out,
    };
    pub const SWING: Self = Self::Swing {
        scale: 1.5,
        direction: Direction::InOut,
    };
    pub const SWING_IN: Self = Self::Swing {
        scale: 2.0,
        direction: Direction::In,
    };
    pub const SWING_OUT: Self = Self::Swing {
        scale: 2.0,
        direction: Direction::Out,
    };
    pub const BOUNCE: Self = Self::Bounce {
        count: 4,
        direction: Direction::InOut,
    };
    pub const BOUNCE_IN: Self = Self::Bounce {
        count: 4,
        direction: Direction::In,
    };
    pub const BOUNCE_OUT: Self = Self::Bounce {
        count: 4,
        direction: Direction::Out,
    };

    pub fn apply(self, mut a: f32) -> f32 {
        use Direction::*;
        match self {
            Self::Linear => a,
            Self::Reverse => 1.0 - a,
            Self::Smooth => a * a * (3.0 - 2.0 * a),
            Self::Smooth2 => {
                a = a * a * (3.0 - 2.0 * a);
                a * a * (3.0 - 2.0 * a)
            }
            Self::One => 1.0,
            Self::Zero => 0.0,
            Self::Slope => Mathf::slope(a),
            Self::Smoother => a * a * a * (a * (a * 6.0 - 15.0) + 10.0),
            Self::Pow { power, direction } => match direction {
                InOut => {
                    if a <= 0.5 {
                        Mathf::pow(a * 2.0, power) / 2.0
                    } else {
                        Mathf::pow((a - 1.0) * 2.0, power)
                            / if power % 2.0 == 0.0 { -2.0 } else { 2.0 }
                            + 1.0
                    }
                }
                In => Mathf::pow(a, power),
                Out => {
                    Mathf::pow(a - 1.0, power) * if power % 2.0 == 0.0 { -1.0 } else { 1.0 } + 1.0
                }
            },
            Self::Pow2InInverse => Mathf::sqrt(a),
            Self::Pow2OutInverse => 1.0 - Mathf::sqrt(-(a - 1.0)),
            Self::Pow3InInverse => (a as f64).cbrt() as f32,
            Self::Pow3OutInverse => 1.0 - ((-(a - 1.0)) as f64).cbrt() as f32,
            Self::Sine(direction) => match direction {
                InOut => (1.0 - Mathf::cos(a * Mathf::PI)) / 2.0,
                In => 1.0 - Mathf::cos(a * Mathf::PI / 2.0),
                Out => Mathf::sin(a * Mathf::PI / 2.0),
            },
            Self::Exp {
                value,
                power,
                direction,
            } => {
                let min = Mathf::pow(value, -power);
                let scale = 1.0 / (1.0 - min);
                match direction {
                    InOut => {
                        if a <= 0.5 {
                            (Mathf::pow(value, power * (a * 2.0 - 1.0)) - min) * scale / 2.0
                        } else {
                            (2.0 - (Mathf::pow(value, -power * (a * 2.0 - 1.0)) - min) * scale)
                                / 2.0
                        }
                    }
                    In => (Mathf::pow(value, power * (a - 1.0)) - min) * scale,
                    Out => 1.0 - (Mathf::pow(value, -power * a) - min) * scale,
                }
            }
            Self::Circle(direction) => match direction {
                InOut => {
                    if a <= 0.5 {
                        a *= 2.0;
                        (1.0 - Mathf::sqrt(1.0 - a * a)) / 2.0
                    } else {
                        a -= 1.0;
                        a *= 2.0;
                        (Mathf::sqrt(1.0 - a * a) + 1.0) / 2.0
                    }
                }
                In => 1.0 - Mathf::sqrt(1.0 - a * a),
                Out => {
                    a -= 1.0;
                    Mathf::sqrt(1.0 - a * a)
                }
            },
            Self::Elastic {
                value,
                power,
                bounces,
                scale,
                direction,
            } => {
                let bounces =
                    bounces as f32 * Mathf::PI * if bounces % 2 == 0 { 1.0 } else { -1.0 };
                match direction {
                    InOut => {
                        if a <= 0.5 {
                            a *= 2.0;
                            Mathf::pow(value, power * (a - 1.0)) * Mathf::sin(a * bounces) * scale
                                / 2.0
                        } else {
                            a = 1.0 - a;
                            a *= 2.0;
                            1.0 - Mathf::pow(value, power * (a - 1.0))
                                * Mathf::sin(a * bounces)
                                * scale
                                / 2.0
                        }
                    }
                    In => {
                        if a as f64 >= 0.99 {
                            1.0
                        } else {
                            Mathf::pow(value, power * (a - 1.0)) * Mathf::sin(a * bounces) * scale
                        }
                    }
                    Out => {
                        if a == 0.0 {
                            0.0
                        } else {
                            a = 1.0 - a;
                            1.0 - Mathf::pow(value, power * (a - 1.0))
                                * Mathf::sin(a * bounces)
                                * scale
                        }
                    }
                }
            }
            Self::Swing { scale, direction } => match direction {
                InOut => {
                    let scale = scale * 2.0;
                    if a <= 0.5 {
                        a *= 2.0;
                        a * a * ((scale + 1.0) * a - scale) / 2.0
                    } else {
                        a -= 1.0;
                        a *= 2.0;
                        a * a * ((scale + 1.0) * a + scale) / 2.0 + 1.0
                    }
                }
                In => a * a * ((scale + 1.0) * a - scale),
                Out => {
                    a -= 1.0;
                    a * a * ((scale + 1.0) * a + scale) + 1.0
                }
            },
            Self::Bounce { count, direction } => {
                let (widths, heights) = bounce_parameters(count);
                bounce(
                    &widths[..count as usize],
                    &heights[..count as usize],
                    direction,
                    a,
                )
            }
        }
    }
    pub fn apply_range(self, start: f32, end: f32, alpha: f32) -> f32 {
        start + (end - start) * self.apply(alpha)
    }
}
impl Interpolation for Interp {
    fn apply(&self, alpha: f32) -> f32 {
        (*self).apply(alpha)
    }
}

/// The configurable Bounce/BounceIn/BounceOut constructors share these arrays.
#[derive(Clone, Debug)]
pub struct BounceCurve {
    pub widths: Vec<f32>,
    pub heights: Vec<f32>,
    pub direction: Direction,
}
impl BounceCurve {
    pub fn new(widths: Vec<f32>, heights: Vec<f32>, direction: Direction) -> Self {
        assert_eq!(
            widths.len(),
            heights.len(),
            "Must be the same number of widths and heights."
        );
        Self {
            widths,
            heights,
            direction,
        }
    }
    pub fn with_bounces(count: i32, direction: Direction) -> Self {
        let (widths, heights) = bounce_parameters(count);
        Self::new(
            widths[..count as usize].to_vec(),
            heights[..count as usize].to_vec(),
            direction,
        )
    }
}
impl Interpolation for BounceCurve {
    fn apply(&self, alpha: f32) -> f32 {
        bounce(&self.widths, &self.heights, self.direction, alpha)
    }
}

fn bounce_parameters(count: i32) -> ([f32; 5], [f32; 5]) {
    let (mut widths, heights) = match count {
        2 => ([0.6, 0.4, 0.0, 0.0, 0.0], [1.0, 0.33, 0.0, 0.0, 0.0]),
        3 => ([0.4, 0.4, 0.2, 0.0, 0.0], [1.0, 0.33, 0.1, 0.0, 0.0]),
        4 => ([0.34, 0.34, 0.2, 0.15, 0.0], [1.0, 0.26, 0.11, 0.03, 0.0]),
        5 => ([0.3, 0.3, 0.2, 0.1, 0.1], [1.0, 0.45, 0.3, 0.15, 0.06]),
        _ => panic!("bounces cannot be < 2 or > 5: {count}"),
    };
    widths[0] *= 2.0;
    (widths, heights)
}
fn bounce_out(widths: &[f32], heights: &[f32], mut alpha: f32) -> f32 {
    if alpha == 1.0 {
        return 1.0;
    }
    alpha += widths[0] / 2.0;
    let mut width = 0.0;
    let mut height = 0.0;
    for i in 0..widths.len() {
        width = widths[i];
        if alpha <= width {
            height = heights[i];
            break;
        }
        alpha -= width;
    }
    alpha /= width;
    let z = 4.0 / width * height * alpha;
    1.0 - (z - z * alpha) * width
}
fn bounce(widths: &[f32], heights: &[f32], direction: Direction, alpha: f32) -> f32 {
    let out = |alpha: f32| {
        let test = alpha + widths[0] / 2.0;
        if test < widths[0] {
            test / (widths[0] / 2.0) - 1.0
        } else {
            bounce_out(widths, heights, alpha)
        }
    };
    match direction {
        Direction::InOut => {
            if alpha <= 0.5 {
                (1.0 - out(1.0 - alpha * 2.0)) / 2.0
            } else {
                out(alpha * 2.0 - 1.0) / 2.0 + 0.5
            }
        }
        Direction::In => 1.0 - bounce_out(widths, heights, 1.0 - alpha),
        Direction::Out => bounce_out(widths, heights, alpha),
    }
}
