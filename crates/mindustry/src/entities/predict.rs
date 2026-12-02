// Source: core/src/mindustry/entities/Predict.java
use crate::arc::math::{Mathf, Vec2};

pub struct Predict;
impl Predict {
    pub fn intercept(
        source: Vec2,
        target: Vec2,
        target_delta: Vec2,
        speed: f32,
        delta: f32,
    ) -> Vec2 {
        let vx = target_delta.x / delta;
        let vy = target_delta.y / delta;
        let tx = target.x - source.x;
        let ty = target.y - source.y;
        let a = vx * vx + vy * vy - speed * speed;
        let b = 2.0 * (vx * tx + vy * ty);
        let c = tx * tx + ty * ty;
        if let Some(times) = Self::quad(a, b, c) {
            let mut time = times.x.min(times.y);
            if time < 0.0 {
                time = times.x.max(times.y);
            }
            if time > 0.0 {
                return Vec2::new(target.x + vx * time, target.y + vy * time);
            }
        }
        target
    }
    pub fn intercept_moving(
        source: Vec2,
        source_delta: Vec2,
        target: Vec2,
        target_delta: Vec2,
        offset: Vec2,
        keep_velocity: bool,
        speed: f32,
        delta: f32,
    ) -> Vec2 {
        let relative = if keep_velocity {
            Vec2::new(
                target_delta.x - source_delta.x,
                target_delta.y - source_delta.y,
            )
        } else {
            target_delta
        };
        Self::intercept(
            source,
            Vec2::new(target.x + offset.x, target.y + offset.y),
            relative,
            speed,
            delta,
        )
    }
    /// Retains the distinct Hitboxc overload's upstream arithmetic, including its X term in Y.
    pub fn intercept_hitboxes(
        source: Vec2,
        source_delta: Vec2,
        target: Vec2,
        target_delta: Vec2,
        speed: f32,
        delta: f32,
    ) -> Vec2 {
        Self::intercept(
            source,
            target,
            Vec2::new(
                target_delta.x - source_delta.x / (2.0 * delta),
                target_delta.y - source_delta.x / (2.0 * delta),
            ),
            speed,
            delta,
        )
    }
    fn quad(a: f32, b: f32, c: f32) -> Option<Vec2> {
        if a.abs() < 0.000001 {
            if b.abs() < 0.000001 && c.abs() < 0.000001 {
                Some(Vec2::new(0.0, 0.0))
            } else {
                None
            }
            // In Java the linear branch writes the scratch vector but leaves sol null.
        } else {
            let discriminant = b * b - 4.0 * a * c;
            if discriminant >= 0.0 {
                let root = Mathf::sqrt(discriminant);
                Some(Vec2::new((-b - root) / (2.0 * a), (-b + root) / (2.0 * a)))
            } else {
                None
            }
        }
    }
}
