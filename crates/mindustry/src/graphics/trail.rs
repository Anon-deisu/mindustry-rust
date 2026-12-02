// Source: core/src/mindustry/graphics/Trail.java
use super::draw::DrawList;
use crate::arc::{graphics::Color, math::Mathf};

#[derive(Debug)]
pub struct Trail {
    pub length: i32,
    pub points: Vec<[f32; 3]>,
    pub last_x: f32,
    pub last_y: f32,
    pub last_angle: f32,
    pub counter: f32,
    pub last_w: f32,
}

impl Trail {
    pub fn new(length: i32) -> Self {
        Self {
            length,
            points: Vec::with_capacity(length as usize),
            last_x: -1.0,
            last_y: -1.0,
            last_angle: -1.0,
            counter: 0.0,
            last_w: 0.0,
        }
    }
    /// The upstream copy deliberately does not copy counter or lastW.
    pub fn copy(&self) -> Self {
        let mut result = Self::new(self.length);
        result.points.clone_from(&self.points);
        result.last_x = self.last_x;
        result.last_y = self.last_y;
        result.last_angle = self.last_angle;
        result
    }
    pub fn width(&self) -> f32 {
        self.last_w
    }
    pub fn clear(&mut self) {
        self.points.clear();
    }
    pub fn size(&self) -> usize {
        self.points.len()
    }
    pub fn draw_cap(&self, draw: &mut DrawList, color: Color, width: f32) {
        if let Some(&[x, y, w1]) = self.points.last() {
            draw.color = color;
            let index = (self.points.len() - 1) as f32;
            let width = w1 * width / self.points.len() as f32 * index * 2.0;
            if w1 <= 0.001 {
                return;
            }
            draw.sprite(
                "hcircle",
                x,
                y,
                width,
                width,
                -self.last_angle.to_degrees() + 180.0,
            );
            draw.reset();
        }
    }
    pub fn draw(&self, draw: &mut DrawList, color: Color, width: f32) {
        draw.color = color;
        let mut last_angle = self.last_angle;
        let size = width / self.points.len() as f32;
        for (index, &[mut x1, mut y1, mut w1]) in self.points.iter().enumerate() {
            let [x2, y2, w2] = if index + 1 < self.points.len() {
                let next = self.points[index + 1];
                if index == 0 && self.points.len() as i32 >= self.length - 1 {
                    x1 = lerp(x1, next[0], self.counter);
                    y1 = lerp(y1, next[1], self.counter);
                    w1 = lerp(w1, next[2], self.counter);
                }
                next
            } else {
                [self.last_x, self.last_y, self.last_w]
            };
            let z2 = -Mathf::atan2(x2 - x1, y2 - y1);
            let z1 = if index == 0 { z2 } else { last_angle };
            if w1 <= 0.001 || w2 <= 0.001 {
                continue;
            }
            let i = index as f32;
            let cx = Mathf::sin(z1) * i * size * w1;
            let cy = Mathf::cos(z1) * i * size * w1;
            let nx = Mathf::sin(z2) * (i + 1.0) * size * w2;
            let ny = Mathf::cos(z2) * (i + 1.0) * size * w2;
            draw.quad([
                [x1 - cx, y1 - cy],
                [x1 + cx, y1 + cy],
                [x2 + nx, y2 + ny],
                [x2 - nx, y2 - ny],
            ]);
            last_angle = z2;
        }
        draw.reset();
    }
    pub fn shorten(&mut self, delta: f32) {
        self.counter += delta;
        let count = self.counter as i32;
        self.counter -= count as f32;
        if count > 0 && !self.points.is_empty() {
            self.points.drain(..(count as usize).min(self.points.len()));
        }
    }
    pub fn update(&mut self, x: f32, y: f32, delta: f32) {
        self.update_width(x, y, 1.0, delta);
    }
    pub fn update_width(&mut self, x: f32, y: f32, width: f32, delta: f32) {
        self.counter += delta;
        let count = self.counter as i32;
        self.counter -= count as f32;
        if count > 0 {
            let to_remove = self.points.len() as i32 + count - 1 - self.length;
            if to_remove > 0 && !self.points.is_empty() {
                self.points
                    .drain(..(to_remove as usize).min(self.points.len()));
            }
            if count == 1 || self.last_x == -1.0 {
                self.points.push([x, y, width]);
            } else {
                for i in 0..count {
                    let f = (i as f32 + 1.0) / count as f32;
                    self.points.push([
                        lerp(self.last_x, x, f),
                        lerp(self.last_y, y, f),
                        lerp(self.last_w, width, f),
                    ]);
                }
            }
        }
        self.last_angle = -Mathf::atan2(self.last_x - x, self.last_y - y);
        self.last_x = x;
        self.last_y = y;
        self.last_w = width;
    }
}

fn lerp(from: f32, to: f32, progress: f32) -> f32 {
    from + (to - from) * progress
}
