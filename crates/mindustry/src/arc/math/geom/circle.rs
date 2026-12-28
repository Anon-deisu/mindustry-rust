// Source: Arc/arc-core/src/arc/math/geom/Circle.java
// Original author: mzechner.
use super::Vec2;
use crate::arc::{math::Mathf, util::floating_decimal::float_to_java_string};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Circle {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}

impl Circle {
    pub const fn new(x: f32, y: f32, radius: f32) -> Self {
        Self { x, y, radius }
    }

    pub const fn from_center(center: Vec2, radius: f32) -> Self {
        Self::new(center.x, center.y, radius)
    }

    pub fn from_edge(center: Vec2, edge: Vec2) -> Self {
        Self::from_center(center, Mathf::len(center.x - edge.x, center.y - edge.y))
    }

    pub fn set(&mut self, x: f32, y: f32, radius: f32) -> &mut Self {
        *self = Self::new(x, y, radius);
        self
    }

    pub fn set_position(&mut self, x: f32, y: f32) -> &mut Self {
        self.x = x;
        self.y = y;
        self
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        let dx = self.x - x;
        let dy = self.y - y;
        dx * dx + dy * dy <= self.radius * self.radius
    }

    pub fn contains_point(self, point: Vec2) -> bool {
        self.contains(point.x, point.y)
    }

    pub fn contains_circle(self, other: Self) -> bool {
        let diff = self.radius - other.radius;
        if diff < 0.0 {
            return false;
        }
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let distance = dx * dx + dy * dy;
        let sum = self.radius + other.radius;
        !(diff * diff < distance) && distance < sum * sum
    }

    pub fn overlaps(self, other: Self) -> bool {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let sum = self.radius + other.radius;
        dx * dx + dy * dy < sum * sum
    }

    pub fn circumference(self) -> f32 {
        self.radius * Mathf::PI2
    }

    pub fn area(self) -> f32 {
        self.radius * self.radius * Mathf::PI
    }

    pub fn java_hash_code(self) -> i32 {
        [self.radius, self.x, self.y]
            .into_iter()
            .fold(1i32, |hash, value| {
                hash.wrapping_mul(41).wrapping_add(value.to_bits() as i32)
            })
    }
}

impl std::fmt::Display for Circle {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            out,
            "{},{},{}",
            float_to_java_string(self.x),
            float_to_java_string(self.y),
            float_to_java_string(self.radius)
        )
    }
}
