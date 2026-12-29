// Source: Arc/arc-core/src/arc/math/Mathf.java
use super::{Rand, Vec2};
use std::sync::{Mutex, OnceLock};

pub const FLOAT_ROUNDING_ERROR: f32 = 0.000001;
pub const PI: f32 = 3.1415927;
pub const PI2: f32 = PI * 2.0;
pub const HALF_PI: f32 = PI / 2.0;
pub const E: f32 = 2.7182818;
pub const SQRT3: f32 = 1.7320508;
pub const RAD_DEG: f32 = 180.0 / PI;
pub const DEG_RAD: f32 = PI / 180.0;
pub const DOUBLE_DEG_RAD: f64 = 0.017453292519943295;
pub const DOUBLE_RAD_DEG: f64 = 57.29577951308232;
pub const SIGNS: [i32; 2] = [-1, 1];
pub const ZERO_ONE: [i32; 2] = [0, 1];
pub const BOOLEANS: [bool; 2] = [true, false];
const SIN_COUNT: usize = 1 << 14;
const SIN_MASK: i32 = (SIN_COUNT - 1) as i32;
const RAD_TO_INDEX: f32 = SIN_COUNT as f32 / PI2;
const DEG_TO_INDEX: f32 = SIN_COUNT as f32 / 360.0;
static SIN_TABLE: OnceLock<Box<[f32; SIN_COUNT]>> = OnceLock::new();
static RANDOM: OnceLock<Mutex<Rand>> = OnceLock::new();

fn table() -> &'static [f32; SIN_COUNT] {
    SIN_TABLE.get_or_init(|| {
        let mut table = Box::new([0.0; SIN_COUNT]);
        for (i, entry) in table.iter_mut().enumerate() {
            *entry = (((i as f32 + 0.5) / SIN_COUNT as f32 * PI2) as f64).sin() as f32;
        }
        table[0] = 0.0;
        table[(90.0 * DEG_TO_INDEX) as usize] = 1.0;
        table[(180.0 * DEG_TO_INDEX) as usize] = 0.0;
        table[(270.0 * DEG_TO_INDEX) as usize] = -1.0;
        table
    })
}

/// Static mathematical operations.
pub struct Mathf;
impl Mathf {
    pub const PI: f32 = PI;
    pub const PI2: f32 = PI2;
    pub const SQRT3: f32 = SQRT3;
    pub const DEG_RAD: f32 = DEG_RAD;
    pub const RAD_DEG: f32 = RAD_DEG;
    pub const FLOAT_ROUNDING_ERROR: f32 = FLOAT_ROUNDING_ERROR;
    /// Arc Mathf.random(int,int), unlike Rand.random(int,int), always draws
    /// even when both endpoints are equal.
    pub fn random_int(rand: &mut Rand, start: i32, end: i32) -> i32 {
        start.wrapping_add(rand.next_int_bound(end.wrapping_sub(start).wrapping_add(1)))
    }
    /// Arc Mathf.random(float, float), using the process-global `Mathf.rand`.
    pub fn random_range(minimum: f32, maximum: f32) -> f32 {
        RANDOM
            .get_or_init(|| Mutex::new(Rand::default()))
            .lock()
            .unwrap()
            .random(minimum, maximum)
    }
    /// Arc Mathf.random(int), inclusive at both ends.
    pub fn random_int_max(maximum: i32) -> i32 {
        RANDOM
            .get_or_init(|| Mutex::new(Rand::default()))
            .lock()
            .unwrap()
            .random_int_max(maximum)
    }
    pub fn sin(radians: f32) -> f32 {
        table()[((radians * RAD_TO_INDEX) as i32 & SIN_MASK) as usize]
    }
    pub fn cos(radians: f32) -> f32 {
        table()[(((radians + HALF_PI) * RAD_TO_INDEX) as i32 & SIN_MASK) as usize]
    }
    pub fn sin_deg(degrees: f32) -> f32 {
        table()[((degrees * DEG_TO_INDEX) as i32 & SIN_MASK) as usize]
    }
    pub fn cos_deg(degrees: f32) -> f32 {
        table()[(((degrees + 90.0) * DEG_TO_INDEX) as i32 & SIN_MASK) as usize]
    }
    pub fn sin_scaled(input: f32, scale: f32, magnitude: f32) -> f32 {
        Self::sin(input / scale) * magnitude
    }
    pub fn cos_scaled(input: f32, scale: f32, magnitude: f32) -> f32 {
        Self::cos(input / scale) * magnitude
    }
    pub fn absin(input: f32, scale: f32, magnitude: f32) -> f32 {
        (Self::sin_scaled(input, scale * 2.0, magnitude) + magnitude) / 2.0
    }
    pub fn tan(input: f32, scale: f32, magnitude: f32) -> f32 {
        Self::sin(input / scale) / Self::cos(input / scale) * magnitude
    }
    pub fn angle(x: f32, y: f32) -> f32 {
        let result = Self::atan2(x, y) * RAD_DEG;
        if result < 0.0 { result + 360.0 } else { result }
    }
    pub fn angle_exact(x: f32, y: f32) -> f32 {
        let result = (y as f64).atan2(x as f64) as f32 * RAD_DEG;
        if result < 0.0 { result + 360.0 } else { result }
    }
    pub fn wrap_angle_around_zero(a: f32) -> f32 {
        let mut rotation = (if a >= 0.0 { a } else { -a }) % PI2;
        if rotation > PI {
            rotation -= PI2;
        }
        if a >= 0.0 { rotation } else { -rotation }
    }
    fn atn(i: f64) -> f32 {
        let n = i.abs();
        let c = (n - 1.0) / (n + 1.0);
        let c2 = c * c;
        let c3 = c * c2;
        let c5 = c3 * c2;
        let c7 = c5 * c2;
        let c9 = c7 * c2;
        let c11 = c9 * c2;
        ((std::f64::consts::PI * 0.25)
            + (0.99997726 * c - 0.33262347 * c3 + 0.19354346 * c5 - 0.11643287 * c7
                + 0.05265332 * c9
                - 0.0117212 * c11))
            .copysign(i) as f32
    }
    /// Arc's argument order is x, y (unlike std atan2).
    pub fn atan2(mut x: f32, y: f32) -> f32 {
        let mut n = y / x;
        if n.is_nan() {
            n = if y == x { 1.0 } else { -1.0 };
        } else if n.is_infinite() {
            x = 0.0;
        }
        if x > 0.0 {
            Self::atn(n as f64)
        } else if x < 0.0 {
            if y >= 0.0 {
                Self::atn(n as f64) + PI
            } else {
                Self::atn(n as f64) - PI
            }
        } else if y > 0.0 {
            x + HALF_PI
        } else if y < 0.0 {
            x - HALF_PI
        } else {
            x + y
        }
    }
    pub fn digits(n: i32) -> i32 {
        if n < 100000 {
            if n < 100 {
                if n < 10 { 1 } else { 2 }
            } else if n < 1000 {
                3
            } else if n < 10000 {
                4
            } else {
                5
            }
        } else if n < 10000000 {
            if n < 1000000 { 6 } else { 7 }
        } else if n < 100000000 {
            8
        } else if n < 1000000000 {
            9
        } else {
            10
        }
    }
    pub fn digits_long(n: i64) -> i32 {
        if n == 0 {
            1
        } else {
            ((n as f64).log10() + 1.0) as i32
        }
    }
    pub fn sqrt(x: f32) -> f32 {
        (x as f64).sqrt() as f32
    }
    pub fn sqr(x: f32) -> f32 {
        x * x
    }
    pub fn map(value: f32, from_a: f32, to_a: f32, from_b: f32, to_b: f32) -> f32 {
        from_b + (value - from_a) * (to_b - from_b) / (to_a - from_a)
    }
    pub fn map_unit(value: f32, from: f32, to: f32) -> f32 {
        Self::map(value, 0.0, 1.0, from, to)
    }
    pub fn sign(value: f32) -> i32 {
        if value < 0.0 { -1 } else { 1 }
    }
    pub fn sign_bool(value: bool) -> i32 {
        if value { 1 } else { -1 }
    }
    pub fn num(value: bool) -> i32 {
        value as i32
    }
    pub fn pow(a: f32, b: f32) -> f32 {
        (a as f64).powf(b as f64) as f32
    }
    pub fn pow_int(a: i32, b: i32) -> i32 {
        (a as f64).powf(b as f64).ceil() as i32
    }
    pub fn chance(rand: &mut Rand, chance: f64) -> bool {
        chance >= 1.0 || (rand.next_float() as f64) < chance
    }
    pub fn chance_delta(rand: &mut Rand, chance: f64, delta: f32) -> bool {
        (rand.next_float() as f64) < chance * delta as f64
    }
    pub fn random_seed_int(seed: i64, min: i32, max: i32) -> i32 {
        let mut random = Rand::new(seed);
        if Self::is_power_of_two(max) {
            random.next_int();
        }
        random
            .next_int_bound(max.wrapping_sub(min).wrapping_add(1))
            .wrapping_add(min)
    }
    pub fn random_seed_i32(seed: i64, min: i32, max: i32) -> i32 {
        Self::random_seed_int(seed, min, max)
    }
    pub fn random_seed_between(seed: i64, min: f32, max: f32) -> f32 {
        min + Rand::new(seed).next_float() * (max - min)
    }
    pub fn random_seed(seed: i64) -> f32 {
        Rand::new(seed.wrapping_mul(99999)).next_float()
    }
    pub fn random_seed_max(seed: i64, max: f32) -> f32 {
        Self::random_seed(seed) * max
    }
    pub fn random_seed_range(seed: i64, range: f32) -> f32 {
        range * (Self::random_seed(seed) - 0.5) * 2.0
    }
    pub fn random_triangular(rand: &mut Rand, min: f32, max: f32, mode: f32) -> f32 {
        let u = rand.next_float();
        let d = max - min;
        if u <= (mode - min) / d {
            min + Self::sqrt(u * d * (mode - min))
        } else {
            max - Self::sqrt((1.0 - u) * d * (max - mode))
        }
    }
    pub fn next_power_of_two(mut value: i32) -> i32 {
        if value == 0 {
            return 1;
        }
        value = value.wrapping_sub(1);
        value |= value >> 1;
        value |= value >> 2;
        value |= value >> 4;
        value |= value >> 8;
        value |= value >> 16;
        value.wrapping_add(1)
    }
    pub fn is_power_of_two(value: i32) -> bool {
        value != 0 && value & value.wrapping_sub(1) == 0
    }
    pub fn clamp(value: f32) -> f32 {
        Self::clamp_range(value, 0.0, 1.0)
    }
    /// Java Math.min(float, float), including NaN operand identity and -0.0.
    pub fn min(a: f32, b: f32) -> f32 {
        if a.is_nan() {
            return a;
        }
        if a == 0.0 && b == 0.0 && b.to_bits() == (-0.0f32).to_bits() {
            return b;
        }
        if a <= b { a } else { b }
    }
    /// Java Math.max(float, float), including NaN operand identity and +0.0.
    pub fn max(a: f32, b: f32) -> f32 {
        if a.is_nan() {
            return a;
        }
        if a == 0.0 && b == 0.0 && a.to_bits() == (-0.0f32).to_bits() {
            return b;
        }
        if a >= b { a } else { b }
    }
    pub fn clamp_range(value: f32, min: f32, max: f32) -> f32 {
        Self::max(Self::min(value, max), min)
    }
    pub fn clamp_int(value: i32, min: i32, max: i32) -> i32 {
        value.min(max).max(min)
    }
    pub fn max_zero(value: f32) -> f32 {
        Self::max(value, 0.0)
    }
    pub fn approach(from: f32, to: f32, speed: f32) -> f32 {
        from + Self::clamp_range(to - from, -speed, speed)
    }
    pub fn approach_delta(from: f32, to: f32, speed: f32, delta: f32) -> f32 {
        Self::approach(from, to, delta * speed)
    }
    pub fn lerp(from: f32, to: f32, progress: f32) -> f32 {
        from + (to - from) * progress
    }
    pub fn lerp_delta(from: f32, to: f32, progress: f32, delta: f32) -> f32 {
        Self::lerp(from, to, Self::clamp(progress * delta))
    }
    pub fn slerp_rad(from: f32, to: f32, progress: f32) -> f32 {
        let delta = ((to - from + PI2 + PI) % PI2) - PI;
        (from + delta * progress + PI2) % PI2
    }
    pub fn slerp(from: f32, to: f32, progress: f32) -> f32 {
        let delta = ((to - from + 360.0 + 180.0) % 360.0) - 180.0;
        (from + delta * progress + 360.0) % 360.0
    }
    pub fn slerp_delta(from: f32, to: f32, progress: f32, delta: f32) -> f32 {
        Self::slerp(from, to, Self::clamp(progress * delta))
    }
    pub fn floor(value: f32) -> i32 {
        ((value as f64 + 16384.0) as i32).wrapping_sub(16384)
    }
    pub fn floor_positive(value: f32) -> i32 {
        value as i32
    }
    pub fn ceil(value: f32) -> i32 {
        16384i32.wrapping_sub((16384.0 - value as f64) as i32)
    }
    pub fn ceil_positive(value: f32) -> i32 {
        (value as f64 + 0.9999999) as i32
    }
    pub fn round(value: f32) -> i32 {
        ((value as f64 + 16384.5) as i32).wrapping_sub(16384)
    }
    pub fn round_step(value: f32, step: f32) -> f32 {
        (value / step) as i32 as f32 * step
    }
    pub fn round_int_step(value: f32, step: i32) -> i32 {
        ((value / step as f32) as i32).wrapping_mul(step)
    }
    pub fn round_positive(value: f32) -> i32 {
        (value + 0.5) as i32
    }
    pub fn zero(value: f32) -> bool {
        value.abs() <= FLOAT_ROUNDING_ERROR
    }
    pub fn zero_tolerance(value: f32, tolerance: f32) -> bool {
        value.abs() <= tolerance
    }
    pub fn equal(a: f32, b: f32) -> bool {
        (a - b).abs() <= FLOAT_ROUNDING_ERROR
    }
    pub fn equal_tolerance(a: f32, b: f32, tolerance: f32) -> bool {
        (a - b).abs() <= tolerance
    }
    pub fn log(base: f32, value: f32) -> f32 {
        ((value as f64).ln() / (base as f64).ln()) as f32
    }
    pub fn log2(value: f32) -> f32 {
        Self::log(2.0, value)
    }
    pub fn log2_int(value: i32) -> i32 {
        if value == 0 {
            0
        } else {
            31 - value.leading_zeros() as i32
        }
    }
    pub fn modulo(value: f32, modulus: f32) -> f32 {
        ((value % modulus) + modulus) % modulus
    }
    pub fn modulo_int(value: i32, modulus: i32) -> i32 {
        (value.wrapping_rem(modulus).wrapping_add(modulus)).wrapping_rem(modulus)
    }
    pub fn sample(values: &[f32], time: f32) -> f32 {
        let time = Self::clamp(time);
        let pos = time * (values.len() - 1) as f32;
        let current = (pos as usize).min(values.len() - 1);
        let next = (current + 1).min(values.len() - 1);
        Self::lerp(values[current], values[next], pos - current as f32)
    }
    pub fn slope(fin: f32) -> f32 {
        1.0 - (fin - 0.5).abs() * 2.0
    }
    pub fn curve_from(value: f32, offset: f32) -> f32 {
        if value < offset {
            0.0
        } else {
            (value - offset) / (1.0 - offset)
        }
    }
    pub fn curve(value: f32, from: f32, to: f32) -> f32 {
        if value < from {
            0.0
        } else if value > to {
            1.0
        } else {
            (value - from) / (to - from)
        }
    }
    pub fn curve_margin(value: f32, left: f32, right: f32) -> f32 {
        if value < left {
            value / left * 0.5
        } else if value > 1.0 - right {
            (value - 1.0 + right) / right * 0.5 + 0.5
        } else {
            0.5
        }
    }
    pub fn len(x: f32, y: f32) -> f32 {
        Self::sqrt(x * x + y * y)
    }
    pub fn len2(x: f32, y: f32) -> f32 {
        x * x + y * y
    }
    pub fn dot(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
        x1 * x2 + y1 * y2
    }
    pub fn dst(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
        Self::sqrt(Self::dst2(x1, y1, x2, y2))
    }
    pub fn dst2(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
        let x = x2 - x1;
        let y = y2 - y1;
        x * x + y * y
    }
    pub fn dstm(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
        (x1 - x2).abs() + (y1 - y2).abs()
    }
    pub fn within(x1: f32, y1: f32, x2: f32, y2: f32, distance: f32) -> bool {
        Self::dst2(x1, y1, x2, y2) < distance * distance
    }
    pub fn arrive(
        position: Vec2,
        target: Vec2,
        velocity: Vec2,
        radius: f32,
        tolerance: f32,
        speed: f32,
        acceleration: f32,
    ) -> Vec2 {
        let mut to_target = target;
        to_target.sub(position);
        let distance = to_target.len();
        if distance <= tolerance {
            return Vec2::ZERO;
        }
        let target_speed = if distance <= radius {
            speed * distance / radius
        } else {
            speed
        };
        to_target
            .sub_xy(velocity.x / acceleration, velocity.y / acceleration)
            .limit(target_speed);
        to_target
    }
}
