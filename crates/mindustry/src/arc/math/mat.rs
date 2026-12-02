// Source: Arc/arc-core/src/arc/math/Mat.java
// Original author: mzechner.
use super::{Mathf, Vec2, Vec3};

/// Column-major 3×3 matrix. Translation occupies indices 6 and 7.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat {
    pub val: [f32; 9],
}
impl Default for Mat {
    fn default() -> Self {
        Self::new()
    }
}
impl Mat {
    pub const M00: usize = 0;
    pub const M01: usize = 3;
    pub const M02: usize = 6;
    pub const M10: usize = 1;
    pub const M11: usize = 4;
    pub const M12: usize = 7;
    pub const M20: usize = 2;
    pub const M21: usize = 5;
    pub const M22: usize = 8;
    pub const fn new() -> Self {
        Self {
            val: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        }
    }
    pub const fn from_values(val: [f32; 9]) -> Self {
        Self { val }
    }
    pub fn idt(&mut self) -> &mut Self {
        *self = Self::new();
        self
    }
    pub fn set(&mut self, other: &Self) -> &mut Self {
        self.val = other.val;
        self
    }
    pub fn set_values(&mut self, values: &[f32]) -> &mut Self {
        self.val.copy_from_slice(&values[..9]);
        self
    }
    pub fn set_affine(
        &mut self,
        m00: f32,
        m01: f32,
        m02: f32,
        m10: f32,
        m11: f32,
        m12: f32,
    ) -> &mut Self {
        self.val = [m00, m10, 0.0, m01, m11, 0.0, m02, m12, 1.0];
        self
    }
    pub fn set_ortho(&mut self, x: f32, y: f32, width: f32, height: f32) -> &mut Self {
        let right = x + width;
        let top = y + height;
        self.val[0] = 2.0 / (right - x);
        self.val[4] = 2.0 / (top - y);
        self.val[6] = -(right + x) / (right - x);
        self.val[7] = -(top + y) / (top - y);
        self.val[8] = 1.0;
        self
    }
    fn product(a: &[f32; 9], b: &[f32; 9]) -> [f32; 9] {
        let mut result = [0.0; 9];
        for column in 0..3 {
            for row in 0..3 {
                result[column * 3 + row] = a[row] * b[column * 3]
                    + a[3 + row] * b[column * 3 + 1]
                    + a[6 + row] * b[column * 3 + 2];
            }
        }
        result
    }
    pub fn mul(&mut self, other: &Self) -> &mut Self {
        self.val = Self::product(&self.val, &other.val);
        self
    }
    pub fn mul_left(&mut self, other: &Self) -> &mut Self {
        self.val = Self::product(&other.val, &self.val);
        self
    }
    pub fn set_to_rotation(&mut self, degrees: f32) -> &mut Self {
        self.set_to_rotation_rad(Mathf::DEG_RAD * degrees)
    }
    pub fn set_to_rotation_rad(&mut self, radians: f32) -> &mut Self {
        let cos = (radians as f64).cos() as f32;
        let sin = (radians as f64).sin() as f32;
        self.val = [cos, sin, 0.0, -sin, cos, 0.0, 0.0, 0.0, 1.0];
        self
    }
    pub fn set_to_rotation_axis(&mut self, axis: Vec3, degrees: f32) -> &mut Self {
        self.set_to_rotation_axis_trig(axis, Mathf::cos_deg(degrees), Mathf::sin_deg(degrees))
    }
    pub fn set_to_rotation_axis_trig(&mut self, axis: Vec3, cos: f32, sin: f32) -> &mut Self {
        let oc = 1.0 - cos;
        self.val = [
            oc * axis.x * axis.x + cos,
            oc * axis.x * axis.y - axis.z * sin,
            oc * axis.z * axis.x + axis.y * sin,
            oc * axis.x * axis.y + axis.z * sin,
            oc * axis.y * axis.y + cos,
            oc * axis.y * axis.z - axis.x * sin,
            oc * axis.z * axis.x - axis.y * sin,
            oc * axis.y * axis.z + axis.x * sin,
            oc * axis.z * axis.z + cos,
        ];
        self
    }
    pub fn set_to_translation(&mut self, x: f32, y: f32) -> &mut Self {
        self.val = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, 1.0];
        self
    }
    pub fn set_to_scaling(&mut self, x: f32, y: f32) -> &mut Self {
        self.val = [x, 0.0, 0.0, 0.0, y, 0.0, 0.0, 0.0, 1.0];
        self
    }
    pub fn det(self) -> f32 {
        let m = self.val;
        m[0] * m[4] * m[8] + m[3] * m[7] * m[2] + m[6] * m[1] * m[5]
            - m[0] * m[7] * m[5]
            - m[3] * m[1] * m[8]
            - m[6] * m[4] * m[2]
    }
    pub fn inv(&mut self) -> &mut Self {
        let determinant = self.det();
        assert!(determinant != 0.0, "Can't invert a singular matrix");
        let inverse = 1.0 / determinant;
        let m = self.val;
        let tmp = [
            m[4] * m[8] - m[5] * m[7],
            m[2] * m[7] - m[1] * m[8],
            m[1] * m[5] - m[2] * m[4],
            m[5] * m[6] - m[3] * m[8],
            m[0] * m[8] - m[2] * m[6],
            m[2] * m[3] - m[0] * m[5],
            m[3] * m[7] - m[4] * m[6],
            m[1] * m[6] - m[0] * m[7],
            m[0] * m[4] - m[1] * m[3],
        ];
        for (destination, value) in self.val.iter_mut().zip(tmp) {
            *destination = inverse * value;
        }
        self
    }
    pub fn trn(&mut self, x: f32, y: f32) -> &mut Self {
        self.val[6] += x;
        self.val[7] += y;
        self
    }
    pub fn translate(&mut self, x: f32, y: f32) -> &mut Self {
        let mut matrix = Self::new();
        matrix.set_to_translation(x, y);
        self.mul(&matrix)
    }
    pub fn rotate(&mut self, degrees: f32) -> &mut Self {
        self.rotate_rad(Mathf::DEG_RAD * degrees)
    }
    pub fn rotate_rad(&mut self, radians: f32) -> &mut Self {
        if radians == 0.0 {
            return self;
        }
        let mut matrix = Self::new();
        matrix.set_to_rotation_rad(radians);
        self.mul(&matrix)
    }
    pub fn scale(&mut self, x: f32, y: f32) -> &mut Self {
        let mut matrix = Self::new();
        matrix.set_to_scaling(x, y);
        self.mul(&matrix)
    }
    pub fn translation(self) -> Vec2 {
        Vec2::new(self.val[6], self.val[7])
    }
    pub fn get_scale(self) -> Vec2 {
        let m = self.val;
        Vec2::new(
            Mathf::sqrt(m[0] * m[0] + m[3] * m[3]),
            Mathf::sqrt(m[1] * m[1] + m[4] * m[4]),
        )
    }
    pub fn rotation(self) -> f32 {
        Mathf::RAD_DEG * self.rotation_rad()
    }
    pub fn rotation_rad(self) -> f32 {
        (self.val[1] as f64).atan2(self.val[0] as f64) as f32
    }
    pub fn scl(&mut self, scale: f32) -> &mut Self {
        self.scl_xy(scale, scale)
    }
    pub fn scl_xy(&mut self, x: f32, y: f32) -> &mut Self {
        self.val[0] *= x;
        self.val[4] *= y;
        self
    }
    pub fn transpose(&mut self) -> &mut Self {
        self.val.swap(1, 3);
        self.val.swap(2, 6);
        self.val.swap(5, 7);
        self
    }
}
impl std::fmt::Display for Mat {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let m = self.val;
        write!(
            out,
            "[{}|{}|{}]\n[{}|{}|{}]\n[{}|{}|{}]",
            m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8]
        )
    }
}
