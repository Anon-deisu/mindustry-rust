// Source: Arc/arc-core/src/arc/math/geom/Point2.java
// Original author: badlogic.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct Point2 {
    pub x: i32,
    pub y: i32,
}
impl Point2 {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
    pub const fn unpack(position: i32) -> Self {
        Self::new(Self::x(position) as i32, Self::y(position) as i32)
    }
    pub const fn pack(x: i32, y: i32) -> i32 {
        ((x as i16 as i32) << 16) | ((y as i16 as i32) & 0xffff)
    }
    pub const fn packed(self) -> i32 {
        Self::pack(self.x, self.y)
    }
    pub const fn x(position: i32) -> i16 {
        ((position as u32) >> 16) as i16
    }
    pub const fn y(position: i32) -> i16 {
        position as i16
    }
    pub fn set(&mut self, x: i32, y: i32) -> &mut Self {
        self.x = x;
        self.y = y;
        self
    }
    pub fn set_point(&mut self, other: Self) -> &mut Self {
        self.set(other.x, other.y)
    }
    pub fn dst2(self, other: Self) -> f32 {
        self.dst2_xy(other.x, other.y)
    }
    pub fn dst2_xy(self, x: i32, y: i32) -> f32 {
        let dx = x.wrapping_sub(self.x);
        let dy = y.wrapping_sub(self.y);
        dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as f32
    }
    pub fn dst(self, other: Self) -> f32 {
        self.dst_xy(other.x, other.y)
    }
    pub fn dst_xy(self, x: i32, y: i32) -> f32 {
        let dx = x.wrapping_sub(self.x);
        let dy = y.wrapping_sub(self.y);
        (dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as f64).sqrt() as f32
    }
    pub fn add(&mut self, other: Self) -> &mut Self {
        self.add_xy(other.x, other.y)
    }
    pub fn add_xy(&mut self, x: i32, y: i32) -> &mut Self {
        self.x = self.x.wrapping_add(x);
        self.y = self.y.wrapping_add(y);
        self
    }
    pub fn sub(&mut self, other: Self) -> &mut Self {
        self.sub_xy(other.x, other.y)
    }
    pub fn sub_xy(&mut self, x: i32, y: i32) -> &mut Self {
        self.x = self.x.wrapping_sub(x);
        self.y = self.y.wrapping_sub(y);
        self
    }
    pub fn cpy(&self) -> Self {
        *self
    }
    pub fn rotate(&mut self, steps: i32) -> &mut Self {
        for _ in 0..steps.wrapping_abs() {
            let x = self.x;
            if steps >= 0 {
                self.x = self.y.wrapping_neg();
                self.y = x;
            } else {
                self.x = self.y;
                self.y = x.wrapping_neg();
            }
        }
        self
    }
    pub fn equals_xy(self, x: i32, y: i32) -> bool {
        self.x == x && self.y == y
    }
    pub fn java_hash_code(self) -> i32 {
        self.x
            .wrapping_mul(0xc13f)
            .wrapping_add(self.y.wrapping_mul(0x91e1))
    }
}
impl std::fmt::Display for Point2 {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "({}, {})", self.x, self.y)
    }
}
