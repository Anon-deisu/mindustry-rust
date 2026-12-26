// Source: core/src/mindustry/entities/EntityCollisions.java
use crate::{
    EntityId,
    arc::math::{
        Mathf, Vec2,
        geom::{Geometry, Rect},
    },
};

#[derive(Clone, Copy, Debug)]
pub struct CollisionSnapshot {
    pub id: EntityId,
    pub position: Vec2,
    pub last_position: Vec2,
    pub hit_size: f32,
}
impl CollisionSnapshot {
    pub fn hitbox(&self) -> Rect {
        Rect::new(
            self.position.x - self.hit_size / 2.0,
            self.position.y - self.hit_size / 2.0,
            self.hit_size,
            self.hit_size,
        )
    }
    pub fn previous_hitbox(&self) -> Rect {
        Rect::new(
            self.last_position.x - self.hit_size / 2.0,
            self.last_position.y - self.hit_size / 2.0,
            self.hit_size,
            self.hit_size,
        )
    }
    pub fn swept_bounds(&self) -> Rect {
        let mut rect = self.hitbox();
        rect.merge(self.previous_hitbox());
        rect
    }
}

#[derive(Default)]
pub struct EntityCollisions {
    scratch_rect: Rect,
}
impl EntityCollisions {
    pub fn move_entity(
        position: &mut Vec2,
        hit_size: f32,
        delta_x: f32,
        delta_y: f32,
        solid: impl FnMut(i32, i32) -> bool,
    ) {
        Self::default().move_with_state(position, hit_size, delta_x, delta_y, solid);
    }
    pub fn move_check(
        &mut self,
        position: &mut Vec2,
        hit_size: f32,
        delta_x: f32,
        delta_y: f32,
        mut solid: impl FnMut(i32, i32) -> bool,
    ) {
        if !solid(round(position.x / 8.0), round(position.y / 8.0)) {
            self.move_with_state(position, hit_size, delta_x, delta_y, solid);
        }
    }
    pub fn move_with_state(
        &mut self,
        position: &mut Vec2,
        hit_size: f32,
        mut delta_x: f32,
        mut delta_y: f32,
        mut solid: impl FnMut(i32, i32) -> bool,
    ) {
        // This rejection and the 1000-unit clamp are part of the original algorithm.
        if (delta_x.abs() < 0.0001 && delta_y.abs() < 0.0001)
            || delta_x.is_nan()
            || delta_y.is_nan()
        {
            return;
        }
        delta_x = delta_x.clamp(-1000.0, 1000.0);
        delta_y = delta_y.clamp(-1000.0, 1000.0);
        let size = (hit_size * 0.66).min(7.8);
        self.scratch_rect = tile_hitbox(*position, size);
        let radius = round(self.scratch_rect.width / 8.0).max(1);
        let mut moved_x = false;
        while delta_x.abs() > 0.0 || !moved_x {
            moved_x = true;
            self.move_delta(
                position,
                size,
                delta_x.abs().min(1.0) * Mathf::sign(delta_x) as f32,
                0.0,
                radius,
                true,
                &mut solid,
            );
            if delta_x.abs() >= 1.0 {
                delta_x -= Mathf::sign(delta_x) as f32;
            } else {
                delta_x = 0.0;
            }
        }
        let mut moved_y = false;
        while delta_y.abs() > 0.0 || !moved_y {
            moved_y = true;
            self.move_delta(
                position,
                size,
                0.0,
                delta_y.abs().min(1.0) * Mathf::sign(delta_y) as f32,
                radius,
                false,
                &mut solid,
            );
            if delta_y.abs() >= 1.0 {
                delta_y -= Mathf::sign(delta_y) as f32;
            } else {
                delta_y = 0.0;
            }
        }
    }
    fn move_delta(
        &mut self,
        position: &mut Vec2,
        size: f32,
        delta_x: f32,
        delta_y: f32,
        radius: i32,
        x_axis: bool,
        solid: &mut impl FnMut(i32, i32) -> bool,
    ) {
        let previous = tile_hitbox(*position, size);
        self.scratch_rect = previous;
        self.scratch_rect.x += delta_x;
        self.scratch_rect.y += delta_y;
        let tile_x = round((self.scratch_rect.x + self.scratch_rect.width / 2.0) / 8.0);
        let tile_y = round((self.scratch_rect.y + self.scratch_rect.height / 2.0) / 8.0);
        for dx in -radius..=radius {
            for dy in -radius..=radius {
                let (x, y) = (tile_x + dx, tile_y + dy);
                if solid(x, y) {
                    let tile = Rect::new(x as f32 * 8.0 - 4.0, y as f32 * 8.0 - 4.0, 8.0, 8.0);
                    if tile.overlaps(self.scratch_rect) {
                        let correction = Geometry::overlap(self.scratch_rect, tile, x_axis);
                        self.scratch_rect.x += correction.x;
                        self.scratch_rect.y += correction.y;
                    }
                }
            }
        }
        position.x += self.scratch_rect.x - previous.x;
        position.y += self.scratch_rect.y - previous.y;
    }
    pub fn overlaps_tile(
        &self,
        rect: Rect,
        mut solid: Option<&mut dyn FnMut(i32, i32) -> bool>,
    ) -> bool {
        let Some(solid) = solid.as_mut() else {
            return false;
        };
        // Upstream intentionally uses the scratch r1 width from the preceding movement query.
        let radius = round(self.scratch_rect.width / 8.0).max(1);
        let center = rect.center();
        let tile_x = round(center.x / 8.0);
        let tile_y = round(center.y / 8.0);
        for dx in -radius..=radius {
            for dy in -radius..=radius {
                let (x, y) = (tile_x + dx, tile_y + dy);
                if solid(x, y)
                    && Rect::new(x as f32 * 8.0 - 4.0, y as f32 * 8.0 - 4.0, 8.0, 8.0)
                        .overlaps(rect)
                {
                    return true;
                }
            }
        }
        false
    }
    /// Narrow-phase collision after both entities' collides filters have accepted the pair.
    pub fn collision_point(a: CollisionSnapshot, b: CollisionSnapshot) -> Option<Vec2> {
        if a.id == b.id {
            return None;
        }
        let a_rect = a.previous_hitbox();
        let b_rect = b.previous_hitbox();
        if a_rect.overlaps(b_rect) {
            Some(a.position)
        } else {
            Self::swept_collision(
                a_rect,
                Vec2::new(
                    a.position.x - a.last_position.x,
                    a.position.y - a.last_position.y,
                ),
                b_rect,
                Vec2::new(
                    b.position.x - b.last_position.x,
                    b.position.y - b.last_position.y,
                ),
            )
        }
    }
    pub fn swept_collision(a: Rect, velocity_a: Vec2, b: Rect, velocity_b: Vec2) -> Option<Vec2> {
        let vx = velocity_a.x - velocity_b.x;
        let vy = velocity_a.y - velocity_b.y;
        let (x_inverse_entry, x_inverse_exit) = if vx > 0.0 {
            (b.x - (a.x + a.width), b.x + b.width - a.x)
        } else {
            (b.x + b.width - a.x, b.x - (a.x + a.width))
        };
        let (y_inverse_entry, y_inverse_exit) = if vy > 0.0 {
            (b.y - (a.y + a.height), b.y + b.height - a.y)
        } else {
            (b.y + b.height - a.y, b.y - (a.y + a.height))
        };
        let x_entry = x_inverse_entry / vx;
        let x_exit = x_inverse_exit / vx;
        let y_entry = y_inverse_entry / vy;
        let y_exit = y_inverse_exit / vy;
        let entry = if x_entry.is_nan() || y_entry.is_nan() {
            f32::NAN
        } else {
            x_entry.max(y_entry)
        };
        let exit = if x_exit.is_nan() || y_exit.is_nan() {
            f32::NAN
        } else {
            x_exit.min(y_exit)
        };
        if entry > exit || x_exit < 0.0 || y_exit < 0.0 || x_entry > 1.0 || y_entry > 1.0 {
            None
        } else {
            Some(Vec2::new(
                a.x + a.width / 2.0 + velocity_a.x * entry,
                a.y + a.height / 2.0 + velocity_a.y * entry,
            ))
        }
    }
}
fn round(value: f32) -> i32 {
    (value + 0.5).floor() as i32
}
fn tile_hitbox(position: Vec2, size: f32) -> Rect {
    Rect::new(position.x - size / 2.0, position.y - size / 2.0, size, size)
}
