// Source: core/src/mindustry/entities/comp/HitboxComp.java
use crate::arc::math::geom::Rect;
use crate::arc::math::{Mathf, Vec2};

#[derive(Clone, Copy, Debug, Default)]
pub struct HitboxComp {
    pub last_x: f32,
    pub last_y: f32,
    pub delta_x: f32,
    pub delta_y: f32,
    pub hit_size: f32,
}
impl HitboxComp {
    pub fn update_last_position(&mut self, x: f32, y: f32) {
        self.delta_x = x - self.last_x;
        self.delta_y = y - self.last_y;
        self.last_x = x;
        self.last_y = y;
    }
    pub fn delta(&self) -> Vec2 {
        Vec2::new(self.delta_x, self.delta_y)
    }
    pub fn delta_len(&self) -> f32 {
        Mathf::len(self.delta_x, self.delta_y)
    }
    pub fn delta_angle(&self) -> f32 {
        Mathf::angle(self.delta_x, self.delta_y)
    }
    pub fn hitbox(&self, x: f32, y: f32) -> Rect {
        Rect::new(
            x - self.hit_size / 2.0,
            y - self.hit_size / 2.0,
            self.hit_size,
            self.hit_size,
        )
    }
    pub fn hitbox_tile(&self, x: f32, y: f32) -> Rect {
        let size = if self.hit_size.is_nan() {
            f32::NAN
        } else {
            (self.hit_size * 0.66).min(7.8)
        };
        Rect::new(x - size / 2.0, y - size / 2.0, size, size)
    }
}
