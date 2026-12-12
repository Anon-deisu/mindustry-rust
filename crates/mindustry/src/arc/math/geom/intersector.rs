// Source: Arc/arc-core/src/arc/math/geom/Intersector.java
// Original authors: badlogicgames@gmail.com, jan.stria, Nathan Sweet.
//! Polygon containment and collision operations. Other Intersector routines remain to port.
use super::{Rect, Vec2};
pub struct Intersector;
impl Intersector {
    /// Source: Intersector.overlaps(Circle, Rect). Tangency is not overlap.
    pub fn overlaps_circle_rectangle(x: f32, y: f32, radius: f32, rect: Rect) -> bool {
        let mut closest_x = x;
        let mut closest_y = y;
        if x < rect.x {
            closest_x = rect.x;
        } else if x > rect.x + rect.width {
            closest_x = rect.x + rect.width;
        }
        if y < rect.y {
            closest_y = rect.y;
        } else if y > rect.y + rect.height {
            closest_y = rect.y + rect.height;
        }
        closest_x -= x;
        closest_x *= closest_x;
        closest_y -= y;
        closest_y *= closest_y;
        closest_x + closest_y < radius * radius
    }
    /// Distance to the infinite line, not to the finite segment.
    pub fn distance_line_point(start: Vec2, end: Vec2, point: Vec2) -> f32 {
        let dx = end.x - start.x;
        let dy = end.y - start.y;
        let length = ((dx * dx + dy * dy) as f64).sqrt() as f32;
        ((point.x - start.x) * dy - (point.y - start.y) * dx).abs() / length
    }
    pub fn nearest_segment_point(start: Vec2, end: Vec2, point: Vec2) -> Vec2 {
        let length2 = start.dst2(end);
        if length2 == 0.0 {
            return start;
        }
        let t = ((point.x - start.x) * (end.x - start.x) + (point.y - start.y) * (end.y - start.y))
            / length2;
        if t < 0.0 {
            return start;
        }
        if t > 1.0 {
            return end;
        }
        Vec2::new(
            start.x + t * (end.x - start.x),
            start.y + t * (end.y - start.y),
        )
    }
    pub fn distance_segment_point(start: Vec2, end: Vec2, point: Vec2) -> f32 {
        Self::nearest_segment_point(start, end, point).dst(point)
    }
    pub fn intersect_segments(
        a: Vec2,
        b: Vec2,
        c: Vec2,
        d: Vec2,
        intersection: Option<&mut Vec2>,
    ) -> bool {
        let denominator = (d.y - c.y) * (b.x - a.x) - (d.x - c.x) * (b.y - a.y);
        if denominator == 0.0 {
            return false;
        }
        let yd = a.y - c.y;
        let xd = a.x - c.x;
        let ua = ((d.x - c.x) * yd - (d.y - c.y) * xd) / denominator;
        if ua < 0.0 || ua > 1.0 {
            return false;
        }
        let ub = ((b.x - a.x) * yd - (b.y - a.y) * xd) / denominator;
        if ub < 0.0 || ub > 1.0 {
            return false;
        }
        if let Some(intersection) = intersection {
            intersection.set(a.x + (b.x - a.x) * ua, a.y + (b.y - a.y) * ua);
        }
        true
    }
    /// The non-fast source routine tests all four edges before start containment.
    pub fn intersect_segment_rectangle(start: Vec2, end: Vec2, rect: Rect) -> bool {
        let end_x = rect.x + rect.width;
        let end_y = rect.y + rect.height;
        Self::intersect_segments(
            start,
            end,
            Vec2::new(rect.x, rect.y),
            Vec2::new(rect.x, end_y),
            None,
        ) || Self::intersect_segments(
            start,
            end,
            Vec2::new(rect.x, rect.y),
            Vec2::new(end_x, rect.y),
            None,
        ) || Self::intersect_segments(
            start,
            end,
            Vec2::new(end_x, rect.y),
            Vec2::new(end_x, end_y),
            None,
        ) || Self::intersect_segments(
            start,
            end,
            Vec2::new(rect.x, end_y),
            Vec2::new(end_x, end_y),
            None,
        ) || rect.contains(start.x, start.y)
    }
    /// Source: arc-core/src/arc/math/geom/Intersector.java, segment/rectangle fast path.
    pub fn intersect_segment_rectangle_fast(
        start_x: f32,
        start_y: f32,
        end_x: f32,
        end_y: f32,
        rect_x: f32,
        rect_y: f32,
        rect_w: f32,
        rect_h: f32,
    ) -> bool {
        let delta_x = end_x - start_x;
        let delta_y = end_y - start_y;
        let x = rect_x + rect_w / 2.0;
        let y = rect_y + rect_h / 2.0;
        let half_x = rect_w / 2.0;
        let half_y = rect_h / 2.0;
        let scale_x = 1.0 / delta_x;
        let scale_y = 1.0 / delta_y;
        let sign_x = crate::arc::math::Mathf::sign(scale_x) as f32;
        let sign_y = crate::arc::math::Mathf::sign(scale_y) as f32;
        let near_x = (x - sign_x * half_x - start_x) * scale_x;
        let near_y = (y - sign_y * half_y - start_y) * scale_y;
        let far_x = (x + sign_x * half_x - start_x) * scale_x;
        let far_y = (y + sign_y * half_y - start_y) * scale_y;
        near_x < far_y && near_y < far_x && near_x.max(near_y) < 1.0 && far_x.min(far_y) > 0.0
    }
    pub fn is_in_regular_polygon(
        sides: i32,
        cx: f32,
        cy: f32,
        radius: f32,
        rotation: f32,
        x: f32,
        y: f32,
    ) -> bool {
        let mut polygon = Vec::new();
        let mut vector = Vec2::ZERO;
        for i in 0..sides {
            vector.trns(i as f32 * 360.0 / sides as f32 + rotation, radius);
            polygon.push(cx + vector.x);
            polygon.push(cy + vector.y);
        }
        Self::is_in_polygon(&polygon, 0, polygon.len(), x, y)
    }
    pub fn is_in_polygon(polygon: &[f32], offset: usize, count: usize, x: f32, y: f32) -> bool {
        let mut odd_nodes = false;
        let mut j = offset as isize + count as isize - 2;
        let mut i = offset as isize;
        let n = j;
        while i <= n {
            let yi = polygon[i as usize + 1];
            let yj = polygon[j as usize + 1];
            if (yi < y && yj >= y) || (yj < y && yi >= y) {
                let xi = polygon[i as usize];
                if xi + (y - yi) / (yj - yi) * (polygon[j as usize] - xi) < x {
                    odd_nodes = !odd_nodes;
                }
            }
            j = i;
            i += 2;
        }
        odd_nodes
    }
    pub fn is_in_triangle(point: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
        let px1 = point.x - a.x;
        let py1 = point.y - a.y;
        let side12 = (b.x - a.x) * py1 - (b.y - a.y) * px1 > 0.0;
        if ((c.x - a.x) * py1 - (c.y - a.y) * px1 > 0.0) == side12 {
            return false;
        }
        ((c.x - b.x) * (point.y - b.y) - (c.y - b.y) * (point.x - b.x) > 0.0) == side12
    }
    pub fn point_line_side(line1: Vec2, line2: Vec2, point: Vec2) -> i32 {
        let value =
            (line2.x - line1.x) * (point.y - line1.y) - (line2.y - line1.y) * (point.x - line1.x);
        if value > 0.0 {
            1
        } else if value < 0.0 {
            -1
        } else {
            0
        }
    }
}
