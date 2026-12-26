// Source: Arc/arc-core/src/arc/math/geom/Circle.java
// Source: Arc/arc-core/src/arc/math/geom/Shape2D.java
use super::Vec2;
use crate::arc::{math::Mathf, util::floating_decimal::float_to_java_string};

pub trait Shape2D {
    fn contains_point(&self, point: Vec2) -> bool;
    fn contains_xy(&self, x: f32, y: f32) -> bool;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Circle {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}

impl Circle {
    pub const fn new(x: f32, y: f32, radius: f32) -> Self {
        Self { x, y, radius }
    }

    pub const fn from_position(position: Vec2, radius: f32) -> Self {
        Self::new(position.x, position.y, radius)
    }

    pub const fn from_circle(circle: Self) -> Self {
        circle
    }

    pub fn from_center_edge(center: Vec2, edge: Vec2) -> Self {
        Self::from_position(center, Mathf::len(center.x - edge.x, center.y - edge.y))
    }

    pub fn set(&mut self, x: f32, y: f32, radius: f32) -> &mut Self {
        *self = Self::new(x, y, radius);
        self
    }

    pub fn set_vec(&mut self, position: Vec2, radius: f32) -> &mut Self {
        self.set(position.x, position.y, radius)
    }

    pub fn set_circle(&mut self, circle: Self) -> &mut Self {
        *self = circle;
        self
    }

    pub fn set_center_edge(&mut self, center: Vec2, edge: Vec2) -> &mut Self {
        self.set_circle(Self::from_center_edge(center, edge))
    }

    pub fn set_position(&mut self, x: f32, y: f32) -> &mut Self {
        self.x = x;
        self.y = y;
        self
    }

    pub fn set_x(&mut self, x: f32) {
        self.x = x;
    }

    pub fn set_y(&mut self, y: f32) {
        self.y = y;
    }

    pub fn set_position_vec(&mut self, position: Vec2) -> &mut Self {
        self.set_position(position.x, position.y)
    }

    pub fn set_radius(&mut self, radius: f32) {
        self.radius = radius;
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        let dx = self.x - x;
        let dy = self.y - y;
        dx * dx + dy * dy <= self.radius * self.radius
    }

    pub fn contains_vec(&self, point: Vec2) -> bool {
        self.contains(point.x, point.y)
    }

    /// Uses Arc's strict outer-radius comparison for circle containment.
    pub fn contains_circle(&self, other: &Self) -> bool {
        let radius_diff = self.radius - other.radius;
        if radius_diff < 0.0 {
            return false;
        }
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let distance = dx * dx + dy * dy;
        let radius_sum = self.radius + other.radius;
        !(radius_diff * radius_diff < distance) && distance < radius_sum * radius_sum
    }

    /// Circles tangent at one point do not overlap in Arc's implementation.
    pub fn overlaps(&self, other: &Self) -> bool {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let radius_sum = self.radius + other.radius;
        dx * dx + dy * dy < radius_sum * radius_sum
    }

    pub fn circumference(&self) -> f32 {
        self.radius * Mathf::PI2
    }

    pub fn area(&self) -> f32 {
        self.radius * self.radius * Mathf::PI
    }

    pub fn hash_code(&self) -> i32 {
        let mut result = 1_i32;
        result = result.wrapping_mul(41).wrapping_add(self.radius.to_bits() as i32);
        result = result.wrapping_mul(41).wrapping_add(self.x.to_bits() as i32);
        result.wrapping_mul(41).wrapping_add(self.y.to_bits() as i32)
    }
}

impl Shape2D for Circle {
    fn contains_point(&self, point: Vec2) -> bool {
        self.contains_vec(point)
    }

    fn contains_xy(&self, x: f32, y: f32) -> bool {
        self.contains(x, y)
    }
}

impl PartialEq for Circle {
    fn eq(&self, other: &Self) -> bool {
        self.x == other.x && self.y == other.y && self.radius == other.radius
    }
}

impl std::fmt::Display for Circle {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{},{},{}",
            float_to_java_string(self.x),
            float_to_java_string(self.y),
            float_to_java_string(self.radius),
        )
    }
}
