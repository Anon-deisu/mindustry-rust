// Source: Arc/arc-core/src/arc/math/geom/Vec3.java
// Original author: badlogicgames@gmail.com.
use super::vec2::java_float_bits;
use crate::arc::math::{Mat, Mathf, Rand};
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
impl Vec3 {
    pub const X: Self = Self::new(1.0, 0.0, 0.0);
    pub const Y: Self = Self::new(0.0, 1.0, 0.0);
    pub const Z: Self = Self::new(0.0, 0.0, 1.0);
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    pub fn cpy(&self) -> Self {
        *self
    }
    pub fn set(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        self.x = x;
        self.y = y;
        self.z = z;
        self
    }
    pub fn set_vec(&mut self, vector: Self) -> &mut Self {
        self.set(vector.x, vector.y, vector.z)
    }
    pub fn set_slice(&mut self, values: &[f32], offset: usize) -> &mut Self {
        self.set(values[offset], values[offset + 1], values[offset + 2])
    }
    pub fn set_zero(&mut self) -> &mut Self {
        self.set(0.0, 0.0, 0.0)
    }
    pub fn div(&mut self, other: Self) -> &mut Self {
        self.x /= other.x;
        self.y /= other.y;
        self.z /= other.z;
        self
    }
    pub fn set_from_spherical(&mut self, azimuth: f32, polar: f32) -> &mut Self {
        let cp = Mathf::cos(polar);
        let sp = Mathf::sin(polar);
        self.set(Mathf::cos(azimuth) * sp, Mathf::sin(azimuth) * sp, cp)
    }
    pub fn set_to_random_direction(&mut self, rand: &mut Rand) -> &mut Self {
        let u = rand.random_max(1.0);
        let v = rand.random_max(1.0);
        self.set_from_spherical(Mathf::PI2 * u, ((2.0 * v - 1.0) as f64).acos() as f32)
    }
    pub fn add(&mut self, vector: Self) -> &mut Self {
        self.add_xyz(vector.x, vector.y, vector.z)
    }
    pub fn add_xyz(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        self.set(self.x + x, self.y + y, self.z + z)
    }
    pub fn add_scalar(&mut self, value: f32) -> &mut Self {
        self.add_xyz(value, value, value)
    }
    pub fn add_scaled(&mut self, vector: Self, scale: f32) -> &mut Self {
        self.add_xyz(vector.x * scale, vector.y * scale, vector.z * scale)
    }
    pub fn sub(&mut self, vector: Self) -> &mut Self {
        self.sub_xyz(vector.x, vector.y, vector.z)
    }
    pub fn sub_xyz(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        self.set(self.x - x, self.y - y, self.z - z)
    }
    pub fn sub_scalar(&mut self, value: f32) -> &mut Self {
        self.sub_xyz(value, value, value)
    }
    pub fn sub_scaled(&mut self, vector: Self, scale: f32) -> &mut Self {
        self.sub_xyz(vector.x * scale, vector.y * scale, vector.z * scale)
    }
    pub fn scl(&mut self, scalar: f32) -> &mut Self {
        self.set(self.x * scalar, self.y * scalar, self.z * scalar)
    }
    pub fn scl_xyz(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        self.set(self.x * x, self.y * y, self.z * z)
    }
    pub fn scl_vec(&mut self, vector: Self) -> &mut Self {
        self.scl_xyz(vector.x, vector.y, vector.z)
    }
    pub fn mul_add(&mut self, vector: Self, scalar: f32) -> &mut Self {
        self.x += vector.x * scalar;
        self.y += vector.y * scalar;
        self.z += vector.z * scalar;
        self
    }
    pub fn mul_add_vec(&mut self, vector: Self, multiplier: Self) -> &mut Self {
        self.x += vector.x * multiplier.x;
        self.y += vector.y * multiplier.y;
        self.z += vector.z * multiplier.z;
        self
    }
    pub fn len(self) -> f32 {
        Mathf::sqrt(self.len2())
    }
    pub fn len2(self) -> f32 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }
    pub fn idt(self, vector: Self) -> bool {
        self.x == vector.x && self.y == vector.y && self.z == vector.z
    }
    pub fn dst2(self, other: Self) -> f32 {
        let x = other.x - self.x;
        let y = other.y - self.y;
        let z = other.z - self.z;
        x * x + y * y + z * z
    }
    pub fn dst(self, other: Self) -> f32 {
        Mathf::sqrt(self.dst2(other))
    }
    pub fn within(self, other: Self, distance: f32) -> bool {
        self.dst2(other) < distance * distance
    }
    pub fn nor(&mut self) -> &mut Self {
        let len2 = self.len2();
        if len2 == 0.0 || len2 == 1.0 {
            self
        } else {
            self.scl(1.0 / Mathf::sqrt(len2))
        }
    }
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }
    pub fn angle_rad(self, other: Self) -> f32 {
        let l = self.len();
        let l2 = other.len();
        ((self.x / l * (other.x / l2) + self.y / l * (other.y / l2) + self.z / l * (other.z / l2))
            as f64)
            .acos() as f32
    }
    pub fn angle(self, other: Self) -> f32 {
        self.angle_rad(other) * Mathf::RAD_DEG
    }
    pub fn crs(&mut self, vector: Self) -> &mut Self {
        self.set(
            self.y * vector.z - self.z * vector.y,
            self.z * vector.x - self.x * vector.z,
            self.x * vector.y - self.y * vector.x,
        )
    }
    pub fn mul4x3(&mut self, m: &[f32; 12]) -> &mut Self {
        self.set(
            self.x * m[0] + self.y * m[3] + self.z * m[6] + m[9],
            self.x * m[1] + self.y * m[4] + self.z * m[7] + m[10],
            self.x * m[2] + self.y * m[5] + self.z * m[8] + m[11],
        )
    }
    pub fn mul(&mut self, matrix: &Mat) -> &mut Self {
        let m = matrix.val;
        self.set(
            self.x * m[0] + self.y * m[3] + self.z * m[6],
            self.x * m[1] + self.y * m[4] + self.z * m[7],
            self.x * m[2] + self.y * m[5] + self.z * m[8],
        )
    }
    pub fn tra_mul(&mut self, matrix: &Mat) -> &mut Self {
        let m = matrix.val;
        self.set(
            self.x * m[0] + self.y * m[1] + self.z * m[2],
            self.x * m[3] + self.y * m[4] + self.z * m[5],
            self.x * m[6] + self.y * m[7] + self.z * m[8],
        )
    }
    pub fn rotate(&mut self, axis: Self, degrees: f32) -> &mut Self {
        let mut matrix = Mat::new();
        matrix.set_to_rotation_axis(axis, degrees);
        self.mul(&matrix)
    }
    pub fn is_unit(self) -> bool {
        self.is_unit_margin(0.000000001)
    }
    pub fn is_unit_margin(self, margin: f32) -> bool {
        (self.len2() - 1.0).abs() < margin
    }
    pub fn is_zero(self) -> bool {
        self.x == 0.0 && self.y == 0.0 && self.z == 0.0
    }
    pub fn is_zero_margin(self, margin: f32) -> bool {
        self.len2() < margin
    }
    pub fn is_on_line(self, other: Self, epsilon: f32) -> bool {
        self.cpy().crs(other).len2() <= epsilon
    }
    pub fn is_collinear(self, other: Self, epsilon: f32) -> bool {
        self.is_on_line(other, epsilon) && self.has_same_direction(other)
    }
    pub fn is_collinear_opposite(self, other: Self, epsilon: f32) -> bool {
        self.is_on_line(other, epsilon) && self.has_opposite_direction(other)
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
    pub fn lerp(&mut self, target: Self, alpha: f32) -> &mut Self {
        self.x += alpha * (target.x - self.x);
        self.y += alpha * (target.y - self.y);
        self.z += alpha * (target.z - self.z);
        self
    }
    pub fn interpolate(
        &mut self,
        target: Self,
        alpha: f32,
        interpolation: impl crate::arc::math::Interpolation,
    ) -> &mut Self {
        self.lerp(target, interpolation.apply_range(0.0, 1.0, alpha))
    }
    pub fn slerp(&mut self, target: Self, alpha: f32) -> &mut Self {
        let dot = self.dot(target);
        if dot as f64 > 0.9995 || (dot as f64) < -0.9995 {
            return self.lerp(target, alpha);
        }
        let theta0 = (dot as f64).acos() as f32;
        let theta = theta0 * alpha;
        let st = (theta as f64).sin() as f32;
        let tx = target.x - self.x * dot;
        let ty = target.y - self.y * dot;
        let tz = target.z - self.z * dot;
        let l2 = tx * tx + ty * ty + tz * tz;
        let dl = st
            * if l2 < 0.0001 {
                1.0
            } else {
                1.0 / Mathf::sqrt(l2)
            };
        self.scl((theta as f64).cos() as f32)
            .add_xyz(tx * dl, ty * dl, tz * dl)
            .nor()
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
    pub fn clamp(&mut self, min: f32, max: f32) -> &mut Self {
        let len2 = self.len2();
        if len2 == 0.0 {
            self
        } else if len2 > max * max {
            self.scl(Mathf::sqrt(max * max / len2))
        } else if len2 < min * min {
            self.scl(Mathf::sqrt(min * min / len2))
        } else {
            self
        }
    }
    pub fn epsilon_equals(self, other: Self, epsilon: f32) -> bool {
        !((other.x - self.x).abs() > epsilon
            || (other.y - self.y).abs() > epsilon
            || (other.z - self.z).abs() > epsilon)
    }
    pub fn java_hash_code(self) -> i32 {
        let mut result = 1i32;
        for value in [self.x, self.y, self.z] {
            result = result
                .wrapping_mul(31)
                .wrapping_add(java_float_bits(value) as i32);
        }
        result
    }
}
impl PartialEq for Vec3 {
    fn eq(&self, other: &Self) -> bool {
        java_float_bits(self.x) == java_float_bits(other.x)
            && java_float_bits(self.y) == java_float_bits(other.y)
            && java_float_bits(self.z) == java_float_bits(other.z)
    }
}
impl std::fmt::Display for Vec3 {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "({},{},{})", self.x, self.y, self.z)
    }
}
impl std::str::FromStr for Vec3 {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let malformed = || format!("Malformed Vec3: {value}");
        let inner = value
            .strip_prefix('(')
            .and_then(|value| value.strip_suffix(')'))
            .ok_or_else(malformed)?;
        let mut components = inner.splitn(3, ',');
        let x = components
            .next()
            .ok_or_else(malformed)?
            .parse()
            .map_err(|_| malformed())?;
        let y = components
            .next()
            .ok_or_else(malformed)?
            .parse()
            .map_err(|_| malformed())?;
        let z = components
            .next()
            .ok_or_else(malformed)?
            .parse()
            .map_err(|_| malformed())?;
        Ok(Self::new(x, y, z))
    }
}
