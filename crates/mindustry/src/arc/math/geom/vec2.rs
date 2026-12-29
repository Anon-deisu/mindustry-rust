// Source: Arc/arc-core/src/arc/math/geom/Vec2.java
// Original author: badlogicgames@gmail.com.
use crate::arc::math::{Angles, Mat, Mathf, Rand};
use crate::arc::util::floating_decimal::float_to_java_string;

#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const X: Self = Self::new(1.0, 0.0);
    pub const Y: Self = Self::new(0.0, 1.0);
    pub const ZERO: Self = Self::new(0.0, 0.0);
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn cpy(&self) -> Self {
        *self
    }
    pub fn set(&mut self, x: f32, y: f32) -> &mut Self {
        self.x = x;
        self.y = y;
        self
    }
    pub fn set_vec(&mut self, vector: Self) -> &mut Self {
        self.set(vector.x, vector.y)
    }
    pub fn set_zero(&mut self) -> &mut Self {
        self.set(0.0, 0.0)
    }
    pub fn len(self) -> f32 {
        Mathf::sqrt(self.len2())
    }
    pub fn len2(self) -> f32 {
        self.x * self.x + self.y * self.y
    }
    pub fn trns(&mut self, angle: f32, amount: f32) -> &mut Self {
        self.set(amount, 0.0).rotate(angle)
    }
    pub fn trns_xy(&mut self, angle: f32, x: f32, y: f32) -> &mut Self {
        self.set(x, y).rotate(angle)
    }
    pub fn trns_exact(&mut self, angle: f32, amount: f32) -> &mut Self {
        self.set(amount, 0.0)
            .rotate_rad_exact(angle * Mathf::DEG_RAD)
    }
    pub fn snap(&mut self) -> &mut Self {
        self.set(self.x as i32 as f32, self.y as i32 as f32)
    }
    pub fn div(&mut self, other: Self) -> &mut Self {
        self.x /= other.x;
        self.y /= other.y;
        self
    }
    pub fn sub(&mut self, other: Self) -> &mut Self {
        self.sub_xy(other.x, other.y)
    }
    pub fn sub_xy(&mut self, x: f32, y: f32) -> &mut Self {
        self.x -= x;
        self.y -= y;
        self
    }
    pub fn add(&mut self, other: Self) -> &mut Self {
        self.add_xy(other.x, other.y)
    }
    pub fn add_xy(&mut self, x: f32, y: f32) -> &mut Self {
        self.x += x;
        self.y += y;
        self
    }
    pub fn add_scaled(&mut self, other: Self, scale: f32) -> &mut Self {
        self.x += other.x * scale;
        self.y += other.y * scale;
        self
    }
    pub fn nor(&mut self) -> &mut Self {
        let len = self.len();
        if len != 0.0 {
            self.x /= len;
            self.y /= len;
        }
        self
    }
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y
    }
    pub fn dot_xy(self, x: f32, y: f32) -> f32 {
        self.x * x + self.y * y
    }
    pub fn scl(&mut self, scalar: f32) -> &mut Self {
        self.x *= scalar;
        self.y *= scalar;
        self
    }
    pub fn scl_xy(&mut self, x: f32, y: f32) -> &mut Self {
        self.x *= x;
        self.y *= y;
        self
    }
    pub fn scl_vec(&mut self, other: Self) -> &mut Self {
        self.scl_xy(other.x, other.y)
    }
    pub fn inv(&mut self) -> &mut Self {
        self.scl(-1.0)
    }
    pub fn mul_add(&mut self, vector: Self, scalar: f32) -> &mut Self {
        self.add_scaled(vector, scalar)
    }
    pub fn mul_add_vec(&mut self, vector: Self, multiplier: Self) -> &mut Self {
        self.x += vector.x * multiplier.x;
        self.y += vector.y * multiplier.y;
        self
    }
    pub fn dst(self, other: Self) -> f32 {
        Mathf::sqrt(self.dst2(other))
    }
    pub fn dst_xy(self, x: f32, y: f32) -> f32 {
        Mathf::sqrt(self.dst2_xy(x, y))
    }
    pub fn dst2(self, other: Self) -> f32 {
        self.dst2_xy(other.x, other.y)
    }
    pub fn dst2_xy(self, x: f32, y: f32) -> f32 {
        let dx = x - self.x;
        let dy = y - self.y;
        dx * dx + dy * dy
    }
    pub fn clamp_length(&mut self, min: f32, max: f32) -> &mut Self {
        let len2 = self.len2();
        if len2 >= max * max {
            self.limit(max)
        } else if len2 <= min * min {
            self.set_length(min)
        } else {
            self
        }
    }
    pub fn limit(&mut self, limit: f32) -> &mut Self {
        self.limit2(limit * limit)
    }
    pub fn limit2(&mut self, limit2: f32) -> &mut Self {
        let len2 = self.len2();
        if len2 > limit2 {
            self.scl(Mathf::sqrt(limit2 / len2));
        }
        self
    }
    pub fn clamp(&mut self, min: f32, max: f32) -> &mut Self {
        let len2 = self.len2();
        if len2 == 0.0 {
            return self;
        }
        if len2 > max * max {
            return self.scl(Mathf::sqrt(max * max / len2));
        }
        if len2 < min * min {
            return self.scl(Mathf::sqrt(min * min / len2));
        }
        self
    }
    pub fn clamp_xy(&mut self, min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> &mut Self {
        self.x = Mathf::clamp_range(self.x, min_x, max_x);
        self.y = Mathf::clamp_range(self.y, min_y, max_y);
        self
    }
    pub fn set_length(&mut self, len: f32) -> &mut Self {
        self.set_length2(len * len)
    }
    pub fn set_length2(&mut self, len2: f32) -> &mut Self {
        let old = self.len2();
        if old == 0.0 || old == len2 {
            self
        } else {
            self.scl(Mathf::sqrt(len2 / old))
        }
    }
    pub fn mul(&mut self, matrix: &Mat) -> &mut Self {
        let m = matrix.val;
        self.set(
            self.x * m[0] + self.y * m[3] + m[6],
            self.x * m[1] + self.y * m[4] + m[7],
        )
    }
    pub fn crs(self, other: Self) -> f32 {
        self.x * other.y - self.y * other.x
    }
    pub fn crs_xy(self, x: f32, y: f32) -> f32 {
        self.x * y - self.y * x
    }
    pub fn angle(self) -> f32 {
        Mathf::angle(self.x, self.y)
    }
    pub fn angle_to(self, reference: Self) -> f32 {
        (self.crs(reference) as f64).atan2(self.dot(reference) as f64) as f32 * Mathf::RAD_DEG
    }
    pub fn angle_rad(self) -> f32 {
        (self.y as f64).atan2(self.x as f64) as f32
    }
    pub fn angle_rad_to(self, reference: Self) -> f32 {
        (self.crs(reference) as f64).atan2(self.dot(reference) as f64) as f32
    }
    pub fn set_angle(&mut self, degrees: f32) -> &mut Self {
        self.set_angle_rad(degrees * Mathf::DEG_RAD)
    }
    pub fn set_angle_rad(&mut self, radians: f32) -> &mut Self {
        self.set(self.len(), 0.0).rotate_rad(radians)
    }
    pub fn rotate_to(&mut self, angle: f32, speed: f32) -> &mut Self {
        self.set_angle(Angles::move_toward(self.angle(), angle, speed))
    }
    pub fn rotate(&mut self, degrees: f32) -> &mut Self {
        self.rotate_rad(degrees * Mathf::DEG_RAD)
    }
    pub fn rotate_around(&mut self, reference: Self, degrees: f32) -> &mut Self {
        self.sub(reference).rotate(degrees).add(reference)
    }
    pub fn rotate_around_rad(&mut self, reference: Self, radians: f32) -> &mut Self {
        self.sub(reference).rotate_rad(radians).add(reference)
    }
    pub fn rotate_rad(&mut self, radians: f32) -> &mut Self {
        let cos = Mathf::cos(radians);
        let sin = Mathf::sin(radians);
        self.set(self.x * cos - self.y * sin, self.x * sin + self.y * cos)
    }
    pub fn rotate_rad_exact(&mut self, radians: f32) -> &mut Self {
        let cos = (radians as f64).cos() as f32;
        let sin = (radians as f64).sin() as f32;
        self.set(self.x * cos - self.y * sin, self.x * sin + self.y * cos)
    }
    pub fn rotate90(&mut self, direction: i32) -> &mut Self {
        if direction >= 0 {
            self.set(-self.y, self.x)
        } else {
            self.set(self.y, -self.x)
        }
    }
    pub fn approach(&mut self, target: Self, alpha: f32) -> &mut Self {
        let mut dx = self.x - target.x;
        let mut dy = self.y - target.y;
        let alpha2 = alpha * alpha;
        let len2 = dx * dx + dy * dy;
        if len2 > alpha2 {
            let scale = Mathf::sqrt(alpha2 / len2);
            dx *= scale;
            dy *= scale;
            self.sub_xy(dx, dy)
        } else {
            self.set_vec(target)
        }
    }
    pub fn approach_delta(&mut self, target: Self, alpha: f32, delta: f32) -> &mut Self {
        self.approach(target, delta * alpha)
    }
    pub fn lerp_past(&mut self, target: Self, alpha: f32) -> &mut Self {
        self.x += (target.x - self.x) * alpha;
        self.y += (target.y - self.y) * alpha;
        self
    }
    pub fn lerp(&mut self, target: Self, alpha: f32) -> &mut Self {
        let inverse = 1.0 - alpha;
        self.x = self.x * inverse + target.x * alpha;
        self.y = self.y * inverse + target.y * alpha;
        self
    }
    pub fn lerp_delta(&mut self, target: Self, alpha: f32, delta: f32) -> &mut Self {
        self.lerp(target, Mathf::clamp(alpha * delta))
    }
    pub fn interpolate(
        &mut self,
        target: Self,
        alpha: f32,
        interpolation: impl crate::arc::math::Interpolation,
    ) -> &mut Self {
        self.lerp(target, interpolation.apply(alpha))
    }
    pub fn set_to_random_direction(&mut self, random: &mut Rand) -> &mut Self {
        let theta = random.random(0.0, Mathf::PI2);
        self.set(Mathf::cos(theta), Mathf::sin(theta))
    }
    pub fn rnd(&mut self, random: &mut Rand, length: f32) -> &mut Self {
        self.set_to_random_direction(random).scl(length)
    }
    pub fn epsilon_equals(self, other: Self, epsilon: f32) -> bool {
        !((other.x - self.x).abs() > epsilon || (other.y - self.y).abs() > epsilon)
    }
    pub fn is_nan(self) -> bool {
        self.x.is_nan() || self.y.is_nan()
    }
    pub fn is_infinite(self) -> bool {
        self.x.is_infinite() || self.y.is_infinite()
    }
    pub fn is_unit(self) -> bool {
        self.is_unit_margin(0.000000001)
    }
    pub fn is_unit_margin(self, margin: f32) -> bool {
        (self.len2() - 1.0).abs() < margin
    }
    pub fn is_zero(self) -> bool {
        self.x == 0.0 && self.y == 0.0
    }
    pub fn is_zero_margin(self, margin: f32) -> bool {
        self.len2() < margin
    }
    pub fn is_on_line(self, other: Self, epsilon: f32) -> bool {
        self.crs(other).abs() <= epsilon
    }
    pub fn is_collinear(self, other: Self, epsilon: f32) -> bool {
        self.is_on_line(other, epsilon) && self.dot(other) > 0.0
    }
    pub fn is_collinear_opposite(self, other: Self, epsilon: f32) -> bool {
        self.is_on_line(other, epsilon) && self.dot(other) < 0.0
    }
    pub fn is_perpendicular(self, other: Self, epsilon: f32) -> bool {
        self.dot(other).abs() <= epsilon
    }
    pub fn has_same_direction(self, other: Self) -> bool {
        self.dot(other) > 0.0
    }
    pub fn has_opposite_direction(self, other: Self) -> bool {
        self.dot(other) < 0.0
    }
    pub fn java_hash_code(self) -> i32 {
        31i32
            .wrapping_add(java_float_bits(self.x) as i32)
            .wrapping_mul(31)
            .wrapping_add(java_float_bits(self.y) as i32)
    }
}
pub(crate) fn java_float_bits(value: f32) -> u32 {
    if value.is_nan() {
        0x7fc00000
    } else {
        value.to_bits()
    }
}
impl PartialEq for Vec2 {
    fn eq(&self, other: &Self) -> bool {
        java_float_bits(self.x) == java_float_bits(other.x)
            && java_float_bits(self.y) == java_float_bits(other.y)
    }
}
impl std::fmt::Display for Vec2 {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            out,
            "({},{})",
            float_to_java_string(self.x),
            float_to_java_string(self.y)
        )
    }
}
impl std::str::FromStr for Vec2 {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let malformed = || format!("Malformed Vec2: {value}");
        let inner = value
            .strip_prefix('(')
            .and_then(|value| value.strip_suffix(')'))
            .ok_or_else(malformed)?;
        let (x, y) = inner.split_once(',').ok_or_else(malformed)?;
        Ok(Self::new(
            x.parse().map_err(|_| malformed())?,
            y.parse().map_err(|_| malformed())?,
        ))
    }
}
