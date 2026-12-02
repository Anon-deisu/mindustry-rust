// Source: core/src/mindustry/graphics/InverseKinematics.java
use crate::arc::math::Vec2;

pub struct InverseKinematics;

impl InverseKinematics {
    pub fn solve(length_a: f32, length_b: f32, end: Vec2, side: bool, result: &mut Vec2) -> bool {
        let mut attractor = end;
        attractor.rotate(if side { 1.0 } else { -1.0 });
        attractor.set_length(length_a + length_b);
        attractor.x += end.x / 2.0;
        attractor.y += end.y / 2.0;
        Self::solve_attractor(length_a, length_b, end, attractor, result)
    }

    pub fn solve_attractor(
        length_a: f32,
        length_b: f32,
        end: Vec2,
        attractor: Vec2,
        result: &mut Vec2,
    ) -> bool {
        let mut axis = end;
        axis.nor();
        let projection = attractor.x * axis.x + attractor.y * axis.y;
        let mut axis2 = Vec2 {
            x: attractor.x - axis.x * projection,
            y: attractor.y - axis.y * projection,
        };
        axis2.nor();
        result.x = axis.x * end.x + axis.y * end.y;
        result.y = axis2.x * end.x + axis2.y * end.y;
        let length = (result.x * result.x + result.y * result.y).sqrt();
        // Java Math.min/max propagate NaN, unlike Rust f32::min/max.
        let projected = (length + (length_a * length_a - length_b * length_b) / length) / 2.0;
        let distance = if projected.is_nan() || length_a.is_nan() {
            f32::NAN
        } else {
            projected.min(length_a).max(0.0)
        };
        let height = (length_a * length_a - distance * distance).sqrt();
        result.x = axis.x * distance + axis2.x * height;
        result.y = axis.y * distance + axis2.y * height;
        distance > 0.0 && distance < length_a
    }
}
